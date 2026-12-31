use gpui_kit::accesskit::{Node, Rect, Role, TextDirection, TextPosition, TextSelection};
use gpui_kit::{A11ySubtreeBuilder, Bounds, Pixels};
use purrdr_desktop_core::{ScreenLetter, TerminalScreen};

use crate::terminal_paint::Grid;

const LONGEST_RUN: usize = u8::MAX as usize;
const LINE_BREAK: &str = "\n";

struct Run {
    letters: Vec<ScreenLetter>,
    word_starts: Vec<u8>,
    bounds: Bounds<Pixels>,
    goes_on: bool,
}

pub struct TerminalText {
    runs: Vec<Run>,
    caret: Option<(usize, usize)>,
    cell: Pixels,
    scale: f32,
}

impl TerminalText {
    pub fn of(screen: &TerminalScreen, rows: usize, grid: Grid, scale: f32) -> Self {
        let cursor = screen.cursor().filter(|cursor| cursor.row < rows);
        let mut runs: Vec<Run> = Vec::new();
        let mut caret = None;
        for row in 0..rows {
            let here = cursor.filter(|cursor| cursor.row == row);
            let mut letters = screen.letters(row, here.map_or(0, |cursor| cursor.column));
            if let Some(cursor) = here {
                let before = letters.iter();
                let before = before.filter(|letter| letter.column < cursor.column);
                let before = before.count();
                caret = Some((runs.len() + before / LONGEST_RUN, before % LONGEST_RUN));
            }
            let end = letters.last();
            letters.push(ScreenLetter {
                text: LINE_BREAK.into(),
                column: end.map_or(0, |last| last.column + last.width),
                width: 0,
            });
            let count = letters.len().div_ceil(LONGEST_RUN);
            let mut after_space = row > 0;
            for (nth, letters) in letters.chunks(LONGEST_RUN).enumerate() {
                let mut word_starts = Vec::new();
                for (place, letter) in letters.iter().enumerate() {
                    let is_space = letter.text.trim().is_empty();
                    if after_space && !is_space {
                        word_starts.push(place as u8);
                    }
                    after_space = is_space;
                }
                let first = letters[0].column;
                let width = letters.iter().map(|letter| letter.width).sum();
                runs.push(Run {
                    letters: letters.to_vec(),
                    word_starts,
                    bounds: grid.bounds(row, first, width),
                    goes_on: nth + 1 < count,
                });
            }
        }
        Self {
            runs,
            caret,
            cell: grid.cell.width,
            scale,
        }
    }

    pub fn push(&self, tree: &mut A11ySubtreeBuilder) {
        let ids = 0..self.runs.len();
        let ids: Vec<_> = ids.map(|run| tree.synthetic_node_id(run)).collect();
        for (place, run) in self.runs.iter().enumerate() {
            let mut node = self.node(run);
            if run.goes_on {
                node.set_next_on_line(ids[place + 1]);
            }
            if place > 0 && self.runs[place - 1].goes_on {
                node.set_previous_on_line(ids[place - 1]);
            }
            tree.push_child(ids[place], node);
        }
        if let Some((run, character_index)) = self.caret {
            let caret = TextPosition {
                node: ids[run],
                character_index,
            };
            tree.parent_node().set_text_selection(TextSelection {
                anchor: caret,
                focus: caret,
            });
        }
    }

    fn node(&self, run: &Run) -> Node {
        let cells = |count: usize| self.cell.as_f32() * self.scale * count as f32;
        let edge = |length: Pixels| f64::from(length.as_f32() * self.scale);
        let first = run.letters[0].column;
        let letters = run.letters.iter();
        let text: String = letters.clone().map(|letter| &*letter.text).collect();
        let lengths = letters.clone().map(|letter| letter.text.len() as u8);
        let positions = letters.clone().map(|letter| cells(letter.column - first));
        let widths = letters.map(|letter| cells(letter.width));
        let mut node = Node::new(Role::TextRun);
        node.set_text_direction(TextDirection::LeftToRight);
        node.set_value(text);
        node.set_character_lengths(lengths.collect::<Vec<_>>());
        node.set_word_starts(run.word_starts.clone());
        node.set_character_positions(positions.collect::<Vec<_>>());
        node.set_character_widths(widths.collect::<Vec<_>>());
        node.set_bounds(Rect {
            x0: edge(run.bounds.left()),
            y0: edge(run.bounds.top()),
            x1: edge(run.bounds.right()),
            y1: edge(run.bounds.bottom()),
        });
        node
    }
}
