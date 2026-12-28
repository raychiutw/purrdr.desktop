use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{Config, Osc52, Term, TermMode, point_to_viewport};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor, Rgb};

pub const FOREGROUND: u32 = 0xd4d4d4;
pub const BACKGROUND: u32 = 0x1e1e1e;

const MIN_COLUMNS: usize = 2;
const MIN_ROWS: usize = 1;
const HISTORY: usize = 10_000;

const PALETTE: [u32; 16] = [
    0x000000, 0xcd3131, 0x0dbc79, 0xe5e510, 0x2472c8, 0xbc3fbc, 0x11a8cd, 0xe5e5e5, 0x666666,
    0xf14c4c, 0x23d18b, 0xf5f543, 0x3b8eea, 0xd670d6, 0x29b8db, 0xffffff,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenCell {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenPoint {
    pub row: usize,
    pub column: usize,
    pub right_half: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionUnit {
    Character,
    Word,
    Line,
}

struct ScreenSize {
    columns: usize,
    rows: usize,
}

impl ScreenSize {
    fn new(columns: usize, rows: usize) -> Self {
        Self {
            columns: columns.max(MIN_COLUMNS),
            rows: rows.max(MIN_ROWS),
        }
    }
}

impl Dimensions for ScreenSize {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

pub struct TerminalScreen {
    term: Term<VoidListener>,
    parser: Processor,
}

impl TerminalScreen {
    pub fn new(columns: usize, rows: usize) -> Self {
        let config = Config {
            scrolling_history: HISTORY,
            osc52: Osc52::Disabled,
            ..Default::default()
        };
        Self {
            term: Term::new(config, &ScreenSize::new(columns, rows), VoidListener),
            parser: Processor::new(),
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
    }

    pub fn resize(&mut self, columns: usize, rows: usize) {
        self.term.resize(ScreenSize::new(columns, rows));
    }

    pub fn columns(&self) -> usize {
        self.term.columns()
    }

    pub fn rows(&self) -> usize {
        self.term.screen_lines()
    }

    pub fn cells(&self) -> Vec<ScreenCell> {
        let content = self.term.renderable_content();
        let selection = content.selection;
        let mut cells = Vec::new();
        for indexed in content.display_iter {
            let cell = indexed.cell;
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let Some(position) = point_to_viewport(content.display_offset, indexed.point) else {
                continue;
            };
            let width = if cell.flags.contains(Flags::WIDE_CHAR) {
                2
            } else {
                1
            };
            let selected = selection.is_some_and(|range| {
                (0..width).any(|offset| {
                    range.contains(Point::new(
                        indexed.point.line,
                        indexed.point.column + offset,
                    ))
                })
            });
            let (foreground, background) = cell_colors(cell, content.colors);
            let underline = cell.flags.intersects(Flags::ALL_UNDERLINES);
            let strikeout = cell.flags.contains(Flags::STRIKEOUT);
            let blank = cell.c == ' ' || cell.c == '\t' || cell.flags.contains(Flags::HIDDEN);
            if blank && background.is_none() && !selected && !underline && !strikeout {
                continue;
            }
            cells.push(ScreenCell {
                row: position.line,
                column: position.column.0,
                width,
                text: if blank { " ".into() } else { cell_text(cell) },
                foreground,
                background,
                bold: cell.flags.contains(Flags::BOLD),
                italic: cell.flags.contains(Flags::ITALIC),
                underline,
                strikeout,
                selected,
            });
        }
        cells
    }

    pub fn row_text(&self, row: usize) -> String {
        let line = self.grid_line(row);
        let end = Point::new(line, self.term.last_column());
        self.text_between(Point::new(line, Column(0)), end)
            .trim_end()
            .to_owned()
    }

    pub fn cursor(&self) -> Option<(usize, usize)> {
        let grid = self.term.grid();
        let position = point_to_viewport(grid.display_offset(), grid.cursor.point)?;
        (position.line < self.rows()).then_some((position.line, position.column.0))
    }

    pub fn insertion_point(&self) -> Option<(usize, usize)> {
        let (row, column) = self.cursor()?;
        if self.term.grid().cursor.input_needs_wrap {
            return Some((row + 1, 0));
        }
        Some((row, column))
    }

    pub fn shows_cursor(&self) -> bool {
        self.term.mode().contains(TermMode::SHOW_CURSOR)
    }

    pub fn is_full_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    pub fn uses_application_cursor_keys(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    pub fn start_selection(&mut self, unit: SelectionUnit, point: ScreenPoint) {
        let kind = match unit {
            SelectionUnit::Character => SelectionType::Simple,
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

    pub fn scroll(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }

    pub fn scroll_to_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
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

    fn grid_line(&self, row: usize) -> Line {
        Line(row.min(self.rows() - 1) as i32 - self.term.grid().display_offset() as i32)
    }

    fn grid_point(&self, point: ScreenPoint) -> (Point, Side) {
        let column = Column(point.column.min(self.columns() - 1));
        let side = if point.right_half {
            Side::Right
        } else {
            Side::Left
        };
        (Point::new(self.grid_line(point.row), column), side)
    }
}

fn cell_text(cell: &Cell) -> String {
    std::iter::once(cell.c)
        .chain(cell.zerowidth().into_iter().flatten().copied())
        .collect()
}

fn cell_colors(cell: &Cell, overrides: &Colors) -> (u32, Option<u32>) {
    let mut foreground = resolve(cell.fg, overrides);
    if cell.flags.contains(Flags::DIM) {
        foreground = dim(foreground);
    }
    let background = resolve(cell.bg, overrides);
    if cell.flags.contains(Flags::INVERSE) {
        return (background, Some(foreground));
    }
    (foreground, (background != BACKGROUND).then_some(background))
}

fn resolve(color: Color, overrides: &Colors) -> u32 {
    let overridden = |index: usize| overrides[index].map(rgb);
    match color {
        Color::Spec(color) => rgb(color),
        Color::Indexed(index) => {
            overridden(index.into()).unwrap_or_else(|| indexed_color(index.into()))
        }
        Color::Named(name) => overridden(name as usize).unwrap_or_else(|| named_color(name)),
    }
}

fn named_color(name: NamedColor) -> u32 {
    match name {
        NamedColor::Background => BACKGROUND,
        NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor => FOREGROUND,
        NamedColor::DimForeground => dim(FOREGROUND),
        name if (name as usize) < PALETTE.len() => PALETTE[name as usize],
        name => dim(PALETTE[name as usize - NamedColor::DimBlack as usize]),
    }
}

fn indexed_color(index: usize) -> u32 {
    match index {
        0..16 => PALETTE[index],
        16..232 => {
            let level = |value: usize| {
                if value == 0 {
                    0
                } else {
                    55 + 40 * value as u32
                }
            };
            let index = index - 16;
            level(index / 36) << 16 | level(index / 6 % 6) << 8 | level(index % 6)
        }
        _ => (8 + 10 * (index as u32 - 232)) * 0x010101,
    }
}

fn dim(color: u32) -> u32 {
    let channel = |shift: u32| (color >> shift & 0xff) * 2 / 3;
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

fn rgb(color: Rgb) -> u32 {
    u32::from(color.r) << 16 | u32::from(color.g) << 8 | u32::from(color.b)
}
