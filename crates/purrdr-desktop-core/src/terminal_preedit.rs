use std::fmt;
use std::ops::Range;

use unicode_width::UnicodeWidthChar;

#[derive(Clone, PartialEq, Eq)]
pub struct PreeditCell {
    pub row: usize,
    pub column: usize,
    pub width: usize,
    pub text: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Preedit {
    text: String,
    selection: Range<usize>,
}

pub struct PreeditLayout {
    pub cells: Vec<PreeditCell>,
    positions: Vec<(usize, usize)>,
}

impl fmt::Debug for Preedit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Preedit(..)")
    }
}

impl Preedit {
    pub fn new(text: &str, selection: Option<Range<usize>>) -> Self {
        let length = text.encode_utf16().count();
        let selection = selection.unwrap_or(length..length);
        let end = selection.end.min(length);
        Self {
            text: text.to_owned(),
            selection: selection.start.min(end)..end,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn length(&self) -> usize {
        self.text.encode_utf16().count()
    }

    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    pub fn layout(&self, cursor: (usize, usize), columns: usize, rows: usize) -> PreeditLayout {
        let (mut row, mut column) = cursor;
        let mut cells: Vec<PreeditCell> = Vec::new();
        let mut positions = Vec::new();
        for character in self.text.chars() {
            let width = character.width().unwrap_or(0);
            if width == 0
                && let Some(previous) = cells.last_mut()
            {
                previous.text.push(character);
            } else {
                if column + width > columns {
                    row += 1;
                    column = 0;
                }
                cells.push(PreeditCell {
                    row,
                    column,
                    width,
                    text: character.into(),
                });
                column += width;
            }
            let last = cells.last().expect("剛放進一格");
            positions.extend(std::iter::repeat_n(
                (last.row, last.column),
                character.len_utf16(),
            ));
        }
        positions.push((row, column.min(columns.saturating_sub(1))));

        let overflow = (row + 1).saturating_sub(rows);
        cells.retain(|cell| cell.row >= overflow);
        for cell in &mut cells {
            cell.row -= overflow;
        }
        for position in &mut positions {
            *position = match position.0.checked_sub(overflow) {
                Some(row) => (row, position.1),
                None => (0, 0),
            };
        }
        PreeditLayout { cells, positions }
    }
}

impl PreeditLayout {
    pub fn position(&self, offset: usize) -> (usize, usize) {
        self.positions[offset.min(self.positions.len() - 1)]
    }
}
