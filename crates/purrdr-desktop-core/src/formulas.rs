use std::collections::HashMap;
use std::fmt;
use std::ops::Range;

use markdown::mdast::Node;
use serde::{Deserialize, Serialize};

use crate::markdown::place;

const MARK: char = '\u{f8f0}';
const MARK_START: &str = "![";
const MARK_END: &str = "](formula)";
const LONGEST: usize = 4000;

#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Formula {
    pub source: String,
    pub stands_alone: bool,
}

impl fmt::Debug for Formula {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Formula(..)")
    }
}

impl Formula {
    pub fn written(&self) -> String {
        match self.stands_alone {
            true => format!("$${}$$", self.source),
            false => format!("${}$", self.source),
        }
    }

    pub fn is_too_long(&self) -> bool {
        self.source.chars().count() > LONGEST
    }

    fn marked(&self) -> String {
        let kind = if self.stands_alone { 'b' } else { 'i' };
        let mut marked = format!("{MARK_START}{MARK}{kind}");
        for byte in self.source.bytes() {
            marked.push_str(&format!("{byte:02x}"));
        }
        marked.push_str(MARK_END);
        marked
    }
}

pub fn formula_in_mark(node: &Node) -> Option<Formula> {
    let Node::Image(mark) = node else {
        return None;
    };
    formula_in(&mark.alt)
}

fn formula_in(mark: &str) -> Option<Formula> {
    let mut marked = mark.strip_prefix(MARK)?.chars();
    let stands_alone = marked.next()? == 'b';
    let digits = marked.as_str().as_bytes();
    let bytes = digits.chunks(2).map(|pair| {
        let pair = std::str::from_utf8(pair).ok()?;
        u8::from_str_radix(pair, 16).ok()
    });
    let source = String::from_utf8(bytes.collect::<Option<_>>()?).ok()?;
    Some(Formula {
        source,
        stands_alone,
    })
}

fn marks_in(text: &str) -> impl Iterator<Item = (Range<usize>, Formula)> {
    text.match_indices(MARK_START).filter_map(|(start, _)| {
        let marked = &text[start + MARK_START.len()..];
        let marked = &marked[..marked.find(MARK_END)?];
        let end = start + MARK_START.len() + marked.len() + MARK_END.len();
        Some((start..end, formula_in(marked)?))
    })
}

pub fn formulas_in(text: &str) -> Vec<Formula> {
    marks_in(text).map(|(_, formula)| formula).collect()
}

pub fn without_formula_marks(text: &str) -> String {
    let changes = marks_in(text).map(|(place, formula)| (place, formula.written()));
    changed(text, changes)
}

fn changed(text: &str, changes: impl IntoIterator<Item = (Range<usize>, String)>) -> String {
    let mut whole = String::with_capacity(text.len());
    let mut done = 0;
    for (place, instead) in changes {
        whole.push_str(&text[done..place.start]);
        whole.push_str(&instead);
        done = place.end;
    }
    whole.push_str(&text[done..]);
    whole
}

pub(crate) fn may_have_formulas(text: &str) -> bool {
    ["$", "\\(", "\\["].iter().any(|start| text.contains(start))
}

pub(crate) fn mark_formulas(text: &str, blocks: &[Node]) -> String {
    let mut changes = Vec::new();
    let mut waiting: Vec<_> = blocks.iter().map(|block| (block, 0)).collect();
    while let Some((node, quotes)) = waiting.pop() {
        let children = node.children().map(Vec::as_slice).unwrap_or_default();
        match node {
            Node::Paragraph(_) | Node::Heading(_) | Node::TableCell(_) => {
                let (Some(first), Some(last)) = (children.first(), children.last()) else {
                    continue;
                };
                let words = Words {
                    text: &text[..place(last).end],
                    passed_over: passed_over(text, children),
                    quotes,
                    is_cell: matches!(node, Node::TableCell(_)),
                };
                changes.extend(words.changes(start_of(text, first)));
            }
            Node::Blockquote(_) => {
                waiting.extend(children.iter().map(|child| (child, quotes + 1)));
            }
            _ => waiting.extend(children.iter().map(|child| (child, quotes))),
        }
    }
    changes.sort_by_key(|(place, _)| place.start);
    changed(text, changes)
}

fn start_of(text: &str, first: &Node) -> usize {
    let start = place(first).start;
    start - usize::from(text[..start].ends_with('\\'))
}

fn passed_over(text: &str, children: &[Node]) -> HashMap<usize, usize> {
    let mut passed_over = HashMap::new();
    let mut waiting: Vec<_> = children.iter().collect();
    while let Some(node) = waiting.pop() {
        let whole = place(node);
        let children = node.children().map(Vec::as_slice).unwrap_or_default();
        match node {
            Node::InlineCode(_) | Node::Html(_) | Node::Image(_) | Node::ImageReference(_) => {
                passed_over.insert(whole.start, whole.end);
            }
            Node::Link(_) | Node::LinkReference(_) => match children.last() {
                Some(last) if text[whole.start..].starts_with('[') => {
                    passed_over.insert(place(last).end, whole.end);
                    waiting.extend(children);
                }
                _ => {
                    passed_over.insert(whole.start, whole.end);
                }
            },
            _ => waiting.extend(children),
        }
    }
    passed_over
}

struct Words<'a> {
    text: &'a str,
    passed_over: HashMap<usize, usize>,
    quotes: usize,
    is_cell: bool,
}

impl Words<'_> {
    fn changes(&self, from: usize) -> Vec<(Range<usize>, String)> {
        let bytes = self.text.as_bytes();
        let mut changes = Vec::new();
        let mut unclosed = Vec::new();
        let mut at = from;
        while at < bytes.len() {
            if let Some(end) = self.passed_over.get(&at) {
                at = *end;
                continue;
            }
            if !matches!(bytes[at], b'\\' | b'$') {
                at += 1;
                continue;
            }
            if let Some((end, formula)) = self.formula(at, &mut unclosed) {
                changes.push((at..end, formula.marked()));
                at = end;
                continue;
            }
            let is_pair = bytes.get(at + 1) == Some(&b'$');
            if bytes[at] == b'$' && is_pair && self.starts_line(at, from) {
                changes.push((at..at, "\\".to_owned()));
            }
            at += if bytes[at] == b'\\' || is_pair { 2 } else { 1 };
        }
        changes
    }

    fn starts_line(&self, at: usize, from: usize) -> bool {
        let before = self.text[from..at].rsplit('\n').next();
        before.is_none_or(|before| before.trim_matches([' ', '\t', '>']).is_empty())
    }

    fn formula(&self, at: usize, unclosed: &mut Vec<[u8; 2]>) -> Option<(usize, Formula)> {
        let bytes = self.text.as_bytes();
        let (closing, stands_alone) = match bytes.get(at..at + 2)? {
            b"\\(" => (*b"\\)", false),
            b"\\[" => (*b"\\]", true),
            b"$$" => (*b"$$", true),
            [b'$', _] => {
                let end = after_dollar(bytes, at)?;
                return Some((end + 1, self.made(at + 1..end, false)?));
            }
            _ => return None,
        };
        if unclosed.contains(&closing) {
            return None;
        }
        let Some(end) = closed(bytes, at + 2, closing) else {
            unclosed.push(closing);
            return None;
        };
        Some((end + 2, self.made(at + 2..end, stands_alone)?))
    }

    fn made(&self, place: Range<usize>, stands_alone: bool) -> Option<Formula> {
        let mut lines = self.text[place].split('\n');
        let mut source = lines.next().unwrap_or_default().to_owned();
        for mut line in lines {
            for _ in 0..self.quotes {
                line = line.trim_start().strip_prefix('>').unwrap_or(line);
            }
            source.push('\n');
            source.push_str(line);
        }
        if self.is_cell {
            source = source.replace("\\|", "|");
        }
        let source = source.trim();
        (!source.is_empty()).then(|| Formula {
            source: source.to_owned(),
            stands_alone,
        })
    }
}

fn closed(bytes: &[u8], from: usize, closing: [u8; 2]) -> Option<usize> {
    let mut next = from;
    while let Some(pair) = bytes.get(next..next + 2) {
        if pair == closing {
            return Some(next);
        }
        next += if pair[0] == b'\\' { 2 } else { 1 };
    }
    None
}

fn after_dollar(bytes: &[u8], at: usize) -> Option<usize> {
    if is_space(*bytes.get(at + 1)?) {
        return None;
    }
    let mut next = at + 1;
    loop {
        match *bytes.get(next)? {
            b'\n' => return None,
            b'\\' => next += 2,
            b'$' => {
                let is_amount = bytes.get(next + 1).is_some_and(u8::is_ascii_digit);
                return (!is_space(bytes[next - 1]) && !is_amount).then_some(next);
            }
            _ => next += 1,
        }
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}
