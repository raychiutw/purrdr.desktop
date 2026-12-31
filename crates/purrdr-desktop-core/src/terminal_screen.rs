use std::fmt;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::{Dimensions, Row, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config, Osc52, Term, TermMode, point_to_viewport};
use alacritty_terminal::vte::ansi::{self, Color, Processor};
use purrdr_relay_client::TerminalSize;

use crate::terminal_colors::cell_colors;
use crate::terminal_look::TerminalColors;
use crate::{KeyModifiers, TerminalKey};

const HISTORY: usize = 10_000;
const FEWEST_COLUMNS: u16 = 2;
const FEWEST_ROWS: u16 = 1;
pub(crate) const MOST_COLUMNS: u16 = 500;
pub(crate) const MOST_ROWS: u16 = 200;
const CLEAR_SCREEN: &[u8] = b"\x1b[2J";

#[derive(Clone, PartialEq, Eq)]
pub struct ScreenRun {
    pub row: usize,
    pub column: usize,
    pub width: usize,
    pub text: String,
    pub foreground: u32,
    pub background: Option<u32>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikeout: bool,
    pub selected: bool,
}

impl fmt::Debug for ScreenRun {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ScreenRun")
            .field("row", &self.row)
            .field("column", &self.column)
            .field("width", &self.width)
            .finish_non_exhaustive()
    }
}

impl ScreenRun {
    fn is_plain(&self) -> bool {
        self.background.is_none() && !self.underline && !self.strikeout && !self.selected
    }

    fn goes_on_with(&self, next: &Self) -> bool {
        let style = |run: &Self| {
            let lines = (run.underline, run.strikeout);
            let face = (run.bold, run.italic, run.selected);
            (run.row, run.foreground, run.background, face, lines)
        };
        self.column + self.width == next.column
            && self.text.is_ascii()
            && next.text.is_ascii()
            && style(self) == style(next)
    }

    fn without_trailing_blanks(mut self) -> Option<Self> {
        if self.is_plain() {
            let text = self.text.trim_end_matches(' ').len();
            self.width -= self.text.len() - text;
            self.text.truncate(text);
        }
        (!self.text.is_empty()).then_some(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    Block,
    Bar,
    Underline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub row: usize,
    pub column: usize,
    pub width: usize,
    pub shape: CursorShape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenPoint {
    pub row: usize,
    pub column: usize,
    pub right_half: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ScreenLetter {
    pub text: String,
    pub column: usize,
    pub width: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionUnit {
    Letter,
    Word,
    Line,
}

struct Size(TerminalSize);

impl Size {
    fn new(size: TerminalSize) -> Self {
        Self(TerminalSize {
            columns: size.columns.clamp(FEWEST_COLUMNS, MOST_COLUMNS),
            rows: size.rows.clamp(FEWEST_ROWS, MOST_ROWS),
        })
    }
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        self.0.rows.into()
    }

    fn columns(&self) -> usize {
        self.0.columns.into()
    }
}

pub struct TerminalScreen {
    term: Term<VoidListener>,
    parser: Processor,
    size: TerminalSize,
}

impl fmt::Debug for TerminalScreen {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TerminalScreen")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl TerminalScreen {
    pub fn new(size: TerminalSize) -> Self {
        let config = Config {
            scrolling_history: HISTORY,
            osc52: Osc52::Disabled,
            ..Default::default()
        };
        let size = Size::new(size);
        Self {
            term: Term::new(config, &size, VoidListener),
            parser: Processor::new(),
            size: size.0,
        }
    }

    pub fn remembered(size: TerminalSize, output: &[u8]) -> Self {
        let mut screen = Self::new(size);
        screen.feed(output);
        screen
    }

    pub fn show(&mut self, size: TerminalSize, output: &[u8]) {
        let size = Size::new(size);
        let resized = size.0 != self.size;
        if resized {
            self.size = size.0;
            self.term.resize(size);
        }
        let selected = self.selected_text();
        let selection = self.term.selection.take();
        let before = (!resized && !self.is_full_screen()).then(|| self.lines());
        let kept = self.term.history_size();
        match find(output, CLEAR_SCREEN) {
            Some(start) => {
                self.feed(&output[..start]);
                self.feed(&self.clear_every_row());
                self.feed(&output[start + CLEAR_SCREEN.len()..]);
            }
            None => self.feed(output),
        }
        let gone = before.map_or(0, |before| self.keep_scrolled_off(before, kept));
        let region = Line(0)..Line(self.size.rows.into());
        self.term.selection =
            selection.and_then(|selection| selection.rotate(&self.term, &region, gone as i32));
        if self.selected_text() != selected {
            self.clear_selection();
        }
    }

    pub(crate) fn show_as_it_comes(&mut self, size: TerminalSize, output: &[u8]) {
        let size = Size::new(size);
        if size.0 != self.size {
            self.size = size.0;
            self.term.resize(size);
        }
        self.parser.advance(&mut self.term, output);
    }

    fn feed(&mut self, output: &[u8]) {
        self.parser.advance(&mut self.term, output);
        self.parser.stop_sync(&mut self.term);
    }

    fn clear_every_row(&self) -> Vec<u8> {
        let rows = 1..=self.size.rows;
        rows.flat_map(|row| format!("\x1b[{row};1H\x1b[2K").into_bytes())
            .chain(*b"\x1b[H")
            .collect()
    }

    fn lines(&self) -> Vec<Row<Cell>> {
        let grid = self.term.grid();
        let lines = 0..i32::from(self.size.rows);
        lines.map(|line| grid[Line(line)].clone()).collect()
    }

    fn last_kept(&self, count: usize) -> Vec<Row<Cell>> {
        let grid = self.term.grid();
        let lines = -(count as i32)..0;
        lines.map(|line| grid[Line(line)].clone()).collect()
    }

    fn keep_scrolled_off(&mut self, before: Vec<Row<Cell>>, kept: usize) -> usize {
        let pushed = self.term.history_size().saturating_sub(kept);
        if pushed > 0 {
            return pushed;
        }
        let after = self.lines();
        let Some(gone) = scrolled(&before, &after) else {
            return 0;
        };
        if kept == HISTORY && self.last_kept(gone) == before[..gone] {
            return gone;
        }
        let region = Line(0)..Line(after.len() as i32);
        let grid = self.term.grid_mut();
        grid.scroll_up::<Color>(&region, gone);
        let history = before.into_iter().take(gone);
        let first = -(gone as i32);
        for (line, row) in (first..).zip(history.chain(after)) {
            grid[Line(line)] = row;
        }
        gone
    }

    pub fn size(&self) -> TerminalSize {
        self.size
    }

    pub fn runs(&self) -> Vec<ScreenRun> {
        self.runs_in(TerminalColors::Default)
    }

    pub fn runs_in(&self, colors: TerminalColors) -> Vec<ScreenRun> {
        let content = self.term.renderable_content();
        let mut runs = Vec::new();
        let mut current: Option<ScreenRun> = None;
        for indexed in content.display_iter {
            let cell = indexed.cell;
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let Some(place) = point_to_viewport(content.display_offset, indexed.point) else {
                continue;
            };
            let width = cell_width(cell);
            let selected = content.selection.is_some_and(|range| {
                let Point { line, column } = indexed.point;
                (0..width).any(|offset| range.contains(Point::new(line, column + offset)))
            });
            let (foreground, background) = cell_colors(cell, colors);
            let next = ScreenRun {
                row: place.line,
                column: place.column.0,
                width,
                text: cell_text(cell),
                foreground,
                background,
                bold: cell.flags.contains(Flags::BOLD),
                italic: cell.flags.contains(Flags::ITALIC),
                underline: cell.flags.intersects(Flags::ALL_UNDERLINES),
                strikeout: cell.flags.contains(Flags::STRIKEOUT),
                selected,
            };
            match &mut current {
                Some(run) if run.goes_on_with(&next) => {
                    run.width += next.width;
                    run.text.push_str(&next.text);
                }
                _ => {
                    let starts = next.text != " " || !next.is_plain();
                    let ended = std::mem::replace(&mut current, starts.then_some(next));
                    runs.extend(ended.and_then(ScreenRun::without_trailing_blanks));
                }
            }
        }
        runs.extend(current.and_then(ScreenRun::without_trailing_blanks));
        runs
    }

    pub fn row_text(&self, row: usize) -> String {
        let line = self.line(row);
        let end = Point::new(line, self.term.last_column());
        self.text_between(Point::new(line, Column(0)), end)
            .trim_end()
            .to_owned()
    }

    pub fn letters(&self, row: usize) -> Vec<ScreenLetter> {
        let cursor = self.cursor().filter(|cursor| cursor.row == row);
        let reaches = cursor.map_or(0, |cursor| cursor.column);
        let row = &self.term.grid()[self.line(row)];
        let spacers = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
        let cells = row.into_iter().enumerate();
        let cells = cells.filter(|(_, cell)| !cell.flags.intersects(spacers));
        let mut letters: Vec<_> = cells
            .map(|(column, cell)| ScreenLetter {
                text: cell_text(cell),
                column,
                width: cell_width(cell),
            })
            .collect();
        let is_wanted = |letter: &ScreenLetter| letter.column < reaches || letter.text != " ";
        let wanted = letters.iter().rposition(is_wanted);
        letters.truncate(wanted.map_or(0, |last| last + 1));
        letters
    }

    pub fn letter_at_cursor(&self) -> Option<(usize, usize)> {
        let cursor = self.cursor()?;
        let letters = self.letters(cursor.row);
        let is_after_all = self.term.grid().cursor.input_needs_wrap;
        let is_before = |letter: &&ScreenLetter| is_after_all || letter.column < cursor.column;
        Some((cursor.row, letters.iter().filter(is_before).count()))
    }

    pub(crate) fn rows_from(&self, first: usize) -> Vec<String> {
        let rows = usize::from(self.size().rows);
        (first..rows).map(|row| self.row_text(row)).collect()
    }

    pub fn cursor(&self) -> Option<Cursor> {
        if !self.term.mode().contains(TermMode::SHOW_CURSOR) {
            return None;
        }
        let shape = match self.term.cursor_style().shape {
            ansi::CursorShape::Hidden => return None,
            ansi::CursorShape::Beam => CursorShape::Bar,
            ansi::CursorShape::Underline => CursorShape::Underline,
            ansi::CursorShape::Block | ansi::CursorShape::HollowBlock => CursorShape::Block,
        };
        let (row, column) = self.cursor_place()?;
        let grid = self.term.grid();
        Some(Cursor {
            row,
            column,
            width: cell_width(&grid[grid.cursor.point]),
            shape,
        })
    }

    pub fn insertion_point(&self) -> (usize, usize) {
        let last = (usize::from(self.size.rows) - 1, 0);
        self.cursor_place().map_or(last, |(row, column)| {
            if self.term.grid().cursor.input_needs_wrap {
                (row + 1, 0)
            } else {
                (row, column)
            }
        })
    }

    pub fn select(&mut self, unit: SelectionUnit, point: ScreenPoint) {
        let kind = match unit {
            SelectionUnit::Letter => SelectionType::Simple,
            SelectionUnit::Word => SelectionType::Semantic,
            SelectionUnit::Line => SelectionType::Lines,
        };
        let (point, side) = self.grid_point(point);
        self.term.selection = Some(Selection::new(kind, point, side));
    }

    pub fn extend_selection(&mut self, point: ScreenPoint) {
        let (point, side) = self.grid_point(point);
        if let Some(selection) = &mut self.term.selection {
            selection.update(point, side);
        }
    }

    pub fn clear_selection(&mut self) {
        self.term.selection = None;
    }

    pub fn selected_text(&self) -> Option<String> {
        let selection = self.term.selection.as_ref()?;
        let range = selection.to_range(&self.term)?;
        let mut text = self.text_between(range.start, range.end);
        if selection.ty == SelectionType::Lines {
            text.push('\n');
        }
        (!text.is_empty()).then_some(text)
    }

    pub fn has_history(&self) -> bool {
        !self.is_full_screen() && self.term.grid().history_size() > 0
    }

    pub fn scroll(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }

    pub fn scroll_to_latest(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    pub fn is_at_latest(&self) -> bool {
        self.term.grid().display_offset() == 0
    }

    pub(crate) fn uses_application_cursor_keys(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    pub(crate) fn takes_bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }

    pub(crate) fn wheel_sent(&self, up: bool, point: ScreenPoint) -> Option<String> {
        let mode = self.term.mode();
        if mode.intersects(TermMode::MOUSE_MODE) {
            let button = if up { 64 } else { 65 };
            let (column, row) = (point.column + 1, point.row + 1);
            if mode.contains(TermMode::SGR_MOUSE) {
                return Some(format!("\x1b[<{button};{column};{row}M"));
            }
            let place = |cell: usize| u8::try_from(cell + 32).ok().filter(u8::is_ascii);
            let (column, row) = place(column).zip(place(row))?;
            let button = char::from(button + 32);
            return Some(format!(
                "\x1b[M{button}{}{}",
                char::from(column),
                char::from(row)
            ));
        }
        let scrolls = mode.contains(TermMode::ALTERNATE_SCROLL) && self.is_full_screen();
        let key = if up {
            TerminalKey::Up
        } else {
            TerminalKey::Down
        };
        let keys = KeyModifiers::default();
        scrolls.then(|| key.sent(keys, self.uses_application_cursor_keys()))
    }

    pub(crate) fn is_full_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    fn cursor_place(&self) -> Option<(usize, usize)> {
        let grid = self.term.grid();
        let place = point_to_viewport(grid.display_offset(), grid.cursor.point)?;
        (place.line < self.term.screen_lines()).then_some((place.line, place.column.0))
    }

    fn text_between(&self, start: Point, mut end: Point) -> String {
        let last = &self.term.grid()[end.line][end.column];
        if last.flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
            if start == end {
                return String::new();
            }
            end.column -= 1;
        }
        self.term.bounds_to_string(start, end)
    }

    fn line(&self, row: usize) -> Line {
        let row = row.min(usize::from(self.size.rows) - 1);
        Line(row as i32 - self.term.grid().display_offset() as i32)
    }

    fn grid_point(&self, point: ScreenPoint) -> (Point, Side) {
        let column = Column(point.column.min(self.term.columns() - 1));
        let side = if point.right_half {
            Side::Right
        } else {
            Side::Left
        };
        (Point::new(self.line(point.row), column), side)
    }
}

fn cell_width(cell: &Cell) -> usize {
    if cell.flags.contains(Flags::WIDE_CHAR) {
        2
    } else {
        1
    }
}

fn cell_text(cell: &Cell) -> String {
    if cell.c.is_control() || cell.flags.contains(Flags::HIDDEN) {
        return " ".into();
    }
    let joined = cell.zerowidth().into_iter().flatten();
    std::iter::once(cell.c).chain(joined.copied()).collect()
}

fn scrolled(before: &[Row<Cell>], after: &[Row<Cell>]) -> Option<usize> {
    let letters = |row: &Row<Cell>| -> Vec<char> { row.into_iter().map(|cell| cell.c).collect() };
    let before: Vec<_> = before.iter().map(letters).collect();
    let after: Vec<_> = after.iter().map(letters).collect();
    if before == after {
        return None;
    }
    let has_text = |rows: &[Vec<char>]| rows.iter().flatten().any(|letter| *letter != ' ');
    (1..before.len())
        .find(|&gone| before[gone..] == after[..before.len() - gone] && has_text(&before[gone..]))
}

fn find(output: &[u8], wanted: &[u8]) -> Option<usize> {
    output.windows(wanted.len()).position(|part| part == wanted)
}
