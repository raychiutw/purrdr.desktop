use std::ops::Range;

use markdown::mdast::Node;
use markdown::{Constructs, ParseOptions, to_mdast};

use crate::clean::opens_outside;
use crate::formulas::{formula_in_mark, mark_formulas, may_have_formulas, without_formula_marks};
use crate::message::HostPicture;
use crate::path_mentions::{link_to, paths_in, whole_path};
use crate::{Code, OutsidePicture, RowContent};

const LONGEST_PROSE: usize = 3500;
const LONGEST_TEXT: usize = 256 * 1024;
const DEEPEST_NODE: usize = 48;
const DEEPEST_LINE: usize = 32;
const MOST_MARKS: usize = 4000;
const PICTURE_ROUNDS: usize = 5;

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
            Node::Code(block) if is_diagram(block.lang.as_deref()) => {
                prose.stands_alone(RowContent::Diagram(block.value.clone()));
            }
            Node::Code(block) => {
                let text = without_formula_marks(&block.value);
                prose.stands_alone(code(block.lang.as_deref(), &text));
            }
            Node::Table(_) => {
                let table = text[place(block)].to_owned();
                prose.stands_alone(RowContent::Table(table));
            }
            Node::Paragraph(_) if let Some(pictures) = standing_alone(block) => {
                for picture in pictures {
                    prose.stands_alone(picture);
                }
            }
            Node::Paragraph(paragraph) => {
                let mut from = whole_line(&text, place(block)).start;
                for node in &paragraph.children {
                    let formula = formula_in_mark(node);
                    if let Some(formula) = formula.filter(|formula| formula.stands_alone) {
                        prose.add_words(&text[from..place(node).start]);
                        prose.stands_alone(RowContent::Formula(formula));
                        from = place(node).end;
                    }
                }
                prose.add_words(&text[from..place(block).end]);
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

    fn add_words(&mut self, words: &str) {
        if !words.trim().is_empty() {
            self.add(words.trim());
        }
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

fn is_diagram(language: Option<&str>) -> bool {
    language.is_some_and(|language| language.trim().eq_ignore_ascii_case("mermaid"))
}

fn code(language: Option<&str>, text: &str) -> RowContent {
    let is_end = |letter: char| letter.is_whitespace() || ",{:".contains(letter);
    let language = language
        .and_then(|language| language.split(is_end).next())
        .filter(|language| !language.is_empty());
    RowContent::Code(Code::new(language.map(str::to_owned), text.to_owned()))
}

fn parsed(text: &str) -> Option<(String, Vec<Node>)> {
    let mut text = text.to_owned();
    if may_have_formulas(&text) && !is_too_much(&text) {
        let without_underlined_headings = ParseOptions {
            constructs: Constructs {
                heading_setext: false,
                ..Constructs::gfm()
            },
            ..ParseOptions::gfm()
        };
        let Ok(Node::Root(root)) = to_mdast(&text, &without_underlined_headings) else {
            return None;
        };
        text = mark_formulas(&text, &root.children);
    }
    let mut is_linked = false;
    for _ in 0..PICTURE_ROUNDS {
        if is_too_much(&text) {
            return None;
        }
        let Ok(Node::Root(root)) = to_mdast(&text, &ParseOptions::gfm()) else {
            return None;
        };
        let mut changes = pictures(&root.children)?;
        if changes.is_empty() && !is_linked {
            changes = path_links(&text, &root.children);
            is_linked = true;
        }
        if changes.is_empty() {
            return Some((text, root.children));
        }
        for (place, instead) in changes.into_iter().rev() {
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
    let blocks = blocks
        .iter()
        .filter(|block| standing_alone(block).is_none());
    let mut waiting: Vec<_> = blocks.map(|node| (node, 1, false)).collect();
    while let Some((node, depth, in_link)) = waiting.pop() {
        if depth > DEEPEST_NODE {
            return None;
        }
        let mark = place(node).start..place(node).start + 1;
        match node {
            _ if formula_in_mark(node).is_some() => {}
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

fn standing_alone(block: &Node) -> Option<Vec<RowContent>> {
    let Node::Paragraph(paragraph) = block else {
        return None;
    };
    let mut alone: Vec<RowContent> = Vec::new();
    for node in &paragraph.children {
        match node {
            Node::Text(between) if between.value.trim().is_empty() => {}
            Node::Break(_) => {}
            Node::Image(picture) => match (whole_path(&picture.url), alone.last_mut()) {
                (Some(path), Some(RowContent::Pictures(paths))) => {
                    paths.push(HostPicture::new(path, &picture.alt));
                }
                (Some(path), _) => {
                    let picture = HostPicture::new(path, &picture.alt);
                    alone.push(RowContent::Pictures(vec![picture]));
                }
                (None, _) if opens_outside(&picture.url) => {
                    alone.push(RowContent::OutsidePicture(OutsidePicture {
                        told: picture.alt.trim().to_owned(),
                        link: picture.url.clone(),
                    }));
                }
                _ => return None,
            },
            _ => return None,
        }
    }
    (!alone.is_empty()).then_some(alone)
}

fn path_links(text: &str, blocks: &[Node]) -> Vec<(Range<usize>, String)> {
    let mut links = Vec::new();
    let mut waiting: Vec<_> = blocks.iter().collect();
    while let Some(node) = waiting.pop() {
        let place = place(node);
        match node {
            Node::Text(words) if text.get(place.clone()) == Some(&words.value) => {
                links.extend(paths_in(&words.value).into_iter().map(|(found, path)| {
                    let found = place.start + found.start..place.start + found.end;
                    let link = format!("[{}]({})", &text[found.clone()], link_to(&path));
                    (found, link)
                }));
            }
            Node::InlineCode(code) => {
                if let Some(path) = whole_path(&code.value) {
                    let link = format!("[{}]({})", &text[place.clone()], link_to(path));
                    links.push((place, link));
                }
            }
            Node::Link(_) | Node::LinkReference(_) | Node::Definition(_) => {}
            _ => waiting.extend(node.children().into_iter().flatten()),
        }
    }
    links.sort_by_key(|(place, _)| place.start);
    links
}

pub(crate) fn words(text: &str) -> String {
    let mut words = String::new();
    match to_mdast(text, &ParseOptions::gfm()) {
        Ok(root) => read_out(&root, &mut words),
        Err(_) => words.push_str(text),
    }
    words
}

fn read_out(node: &Node, words: &mut String) {
    match node {
        Node::Text(text) => words.push_str(&text.value),
        Node::InlineCode(code) => words.push_str(&code.value),
        _ if let Some(formula) = formula_in_mark(node) => words.push_str(&formula.written()),
        Node::Code(code) => words.push_str(&code.value),
        Node::Html(html) => words.push_str(&html.value),
        Node::Break(_) => words.push('\n'),
        _ => {
            for child in node.children().into_iter().flatten() {
                read_out(child, words);
            }
            let is_inside = matches!(
                node,
                Node::Link(_)
                    | Node::LinkReference(_)
                    | Node::Emphasis(_)
                    | Node::Strong(_)
                    | Node::Delete(_)
            );
            if !is_inside {
                words.push('\n');
            }
        }
    }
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

pub(crate) fn place(node: &Node) -> Range<usize> {
    node.position()
        .map_or(0..0, |place| place.start.offset..place.end.offset)
}

fn whole_line(text: &str, place: Range<usize>) -> Range<usize> {
    let before = text[..place.start].trim_end_matches([' ', '\t']).len();
    before..place.end
}
