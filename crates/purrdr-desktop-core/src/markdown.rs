use std::ops::Range;

use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};

use crate::clean::opens_outside;
use crate::highlight::colors;
use crate::{Code, RowContent};

const TAB: &str = "    ";
const LONGEST_PROSE: usize = 3500;
const LONGEST_TEXT: usize = 256 * 1024;
const DEEPEST_NODE: usize = 48;
const DEEPEST_LINE: usize = 32;
const MOST_MARKS: usize = 4000;
const PICTURE_ROUNDS: usize = 4;

pub(crate) fn pieces(text: &str) -> Vec<RowContent> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let Some((text, blocks)) = parsed(text) else {
        return vec![code(None, text)];
    };
    let definitions: Vec<_> = blocks
        .iter()
        .filter(|block| matches!(block, Node::Definition(_)))
        .map(|block| &text[place(block)])
        .collect();
    let mut prose = Prose {
        definitions: definitions.join("\n"),
        text: String::new(),
        pieces: Vec::new(),
    };
    for block in &blocks {
        match block {
            Node::Definition(_) => {}
            Node::Code(block) => prose.stands_alone(code(block.lang.as_deref(), &block.value)),
            Node::Table(_) => {
                let table = text[place(block)].to_owned();
                prose.stands_alone(RowContent::Table(table));
            }
            _ => prose.add(&text[whole_line(&text, place(block))]),
        }
    }
    prose.finish();
    prose.pieces
}

struct Prose {
    definitions: String,
    text: String,
    pieces: Vec<RowContent>,
}

impl Prose {
    fn add(&mut self, block: &str) {
        if self.text.len() + block.len() > LONGEST_PROSE {
            self.finish();
        }
        if !self.text.is_empty() {
            self.text.push_str("\n\n");
        }
        self.text.push_str(block);
    }

    fn stands_alone(&mut self, piece: RowContent) {
        self.finish();
        self.pieces.push(piece);
    }

    fn finish(&mut self) {
        let mut text = std::mem::take(&mut self.text);
        if text.is_empty() {
            return;
        }
        if text.contains('[') && !self.definitions.is_empty() {
            text.push_str("\n\n");
            text.push_str(&self.definitions);
        }
        self.pieces.push(RowContent::Prose(text));
    }
}

fn code(language: Option<&str>, text: &str) -> RowContent {
    let is_end = |letter: char| letter.is_whitespace() || ",{:".contains(letter);
    let language = language
        .and_then(|language| language.split(is_end).next())
        .filter(|language| !language.is_empty());
    let shown = text.replace('\t', TAB);
    RowContent::Code(Code {
        language: language.map(str::to_owned),
        text: text.to_owned(),
        colors: language.map_or_else(Vec::new, |language| colors(language, &shown)),
        shown,
    })
}

fn parsed(text: &str) -> Option<(String, Vec<Node>)> {
    let mut text = text.to_owned();
    for _ in 0..PICTURE_ROUNDS {
        if is_too_much(&text) {
            return None;
        }
        let Ok(Node::Root(root)) = to_mdast(&text, &ParseOptions::gfm()) else {
            return None;
        };
        let pictures = pictures(&root.children)?;
        if pictures.is_empty() {
            return Some((text, root.children));
        }
        for (place, instead) in pictures.into_iter().rev() {
            text.replace_range(place, &instead);
        }
    }
    None
}

fn is_too_much(text: &str) -> bool {
    let nests = |line: &str| {
        let starts = line.trim_start_matches(|letter: char| {
            letter.is_ascii_digit() || " \t>-*+.)".contains(letter)
        });
        let starts = &line[..line.len() - starts.len()];
        let marks = starts.chars().filter(|letter| ">-*+.)".contains(*letter));
        marks.count() > DEEPEST_LINE && starts.contains(['>', ' '])
    };
    let marks = |block: &str| block.matches(['*', '_', '~', '[']).count();
    text.len() > LONGEST_TEXT
        || text.lines().any(nests)
        || text.split("\n\n").any(|block| marks(block) > MOST_MARKS)
}

fn pictures(blocks: &[Node]) -> Option<Vec<(Range<usize>, String)>> {
    let mut pictures = Vec::new();
    let mut waiting: Vec<_> = blocks.iter().map(|node| (node, 1, false)).collect();
    while let Some((node, depth, in_link)) = waiting.pop() {
        if depth > DEEPEST_NODE {
            return None;
        }
        let mark = place(node).start..place(node).start + 1;
        match node {
            Node::Image(picture) if in_link => pictures.push((place(node), plain(&picture.alt))),
            Node::ImageReference(picture) if in_link => {
                pictures.push((place(node), plain(&picture.alt)));
            }
            Node::Image(picture) if picture.alt.is_empty() => {
                let link = &picture.url;
                let instead = match opens_outside(link) && !link.contains(['<', '>']) {
                    true => format!("<{link}>"),
                    false => plain(link),
                };
                pictures.push((place(node), instead));
            }
            Node::Image(_) | Node::ImageReference(_) => pictures.push((mark, String::new())),
            _ => {
                let in_link = in_link || matches!(node, Node::Link(_) | Node::LinkReference(_));
                let children = node.children().into_iter().flatten();
                waiting.extend(children.map(|child| (child, depth + 1, in_link)));
            }
        }
    }
    pictures.sort_by_key(|(place, _)| place.start);
    Some(pictures)
}

fn plain(text: &str) -> String {
    let mut escaped = String::new();
    for letter in text.chars() {
        if letter.is_ascii_punctuation() {
            escaped.push('\\');
        }
        escaped.push(if letter == '\n' { ' ' } else { letter });
    }
    escaped
}

fn place(node: &Node) -> Range<usize> {
    node.position()
        .map_or(0..0, |place| place.start.offset..place.end.offset)
}

fn whole_line(text: &str, place: Range<usize>) -> Range<usize> {
    let before = text[..place.start].trim_end_matches([' ', '\t']).len();
    before..place.end
}
