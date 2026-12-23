use gpui_kit::{
    App, Bounds, Font, FontStyle, FontWeight, Hsla, Pixels, SharedString, Size, TextAlign, TextRun,
    Window, fill, font, outline, point, px, rgb, size,
};

use crate::terminal_preedit::PreeditCell;
use crate::terminal_screen::{BACKGROUND, FOREGROUND, ScreenCell};

const FONT_SIZE: Pixels = px(14.);
const SELECTION: u32 = 0x264f78;
const PREEDIT_BACKGROUND: u32 = 0x4b3a00;
const PREEDIT_FOREGROUND: u32 = 0xffe08a;

pub struct Frame {
    pub cells: Vec<ScreenCell>,
    pub preedit: Vec<PreeditCell>,
    pub caret: Option<(usize, usize)>,
    pub block_cursor: Option<(usize, usize)>,
    pub focused: bool,
}

pub struct GridFont {
    font: Font,
    pub cell: Size<Pixels>,
}

impl GridFont {
    pub fn new(family: SharedString, window: &Window) -> Self {
        let font = font(family);
        let text = window.text_system();
        let id = text.resolve_font(&font);
        let scale = window.scale_factor();
        let snap = |length: Pixels| px((length.as_f32() * scale).ceil().max(1.) / scale);
        let width = text.ch_advance(id, FONT_SIZE).unwrap_or(FONT_SIZE * 0.6);
        let height = text.ascent(id, FONT_SIZE) + text.descent(id, FONT_SIZE).abs();
        Self {
            font,
            cell: size(snap(width), snap(height)),
        }
    }

    pub fn cell_bounds(
        &self,
        grid: Bounds<Pixels>,
        row: usize,
        column: usize,
        width: usize,
    ) -> Bounds<Pixels> {
        cell_bounds(grid, self.cell, row, column, width)
    }
}

pub fn cell_bounds(
    grid: Bounds<Pixels>,
    cell: Size<Pixels>,
    row: usize,
    column: usize,
    width: usize,
) -> Bounds<Pixels> {
    Bounds::new(
        grid.origin + point(cell.width * column as f32, cell.height * row as f32),
        size(cell.width * width as f32, cell.height),
    )
}

pub fn paint(
    frame: &Frame,
    font: &GridFont,
    grid: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    window.paint_quad(fill(grid, rgb(BACKGROUND)));
    paint_backgrounds(&frame.cells, font, grid, window);
    if let Some((row, column)) = frame.block_cursor {
        let width = frame
            .cells
            .iter()
            .find(|cell| (cell.row, cell.column) == (row, column))
            .map_or(1, |cell| cell.width);
        let bounds = font.cell_bounds(grid, row, column, width);
        let color = Hsla::from(rgb(FOREGROUND));
        window.paint_quad(if frame.focused {
            fill(bounds, color.opacity(0.5))
        } else {
            outline(bounds, color, Default::default())
        });
    }
    for run in text_runs(&frame.cells) {
        paint_run(run, font, grid, window, cx);
    }
    for cell in &frame.preedit {
        let bounds = font.cell_bounds(grid, cell.row, cell.column, cell.width);
        window.paint_quad(fill(bounds, rgb(PREEDIT_BACKGROUND)));
        let style = TextStyle {
            foreground: PREEDIT_FOREGROUND,
            ..Default::default()
        };
        paint_text(cell.text.clone(), &style, false, bounds, font, window, cx);
        paint_line_at(
            bounds,
            bounds.size.height - px(1.),
            PREEDIT_FOREGROUND,
            window,
        );
    }
    if let Some((row, column)) = frame.caret {
        let mut bounds = font.cell_bounds(grid, row, column, 1);
        bounds.size.width = px(2.);
        window.paint_quad(fill(bounds, rgb(PREEDIT_FOREGROUND)));
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct TextStyle {
    foreground: u32,
    bold: bool,
    italic: bool,
}

impl From<&ScreenCell> for TextStyle {
    fn from(cell: &ScreenCell) -> Self {
        Self {
            foreground: cell.foreground,
            bold: cell.bold,
            italic: cell.italic,
        }
    }
}

fn paint_backgrounds(
    cells: &[ScreenCell],
    font: &GridFont,
    grid: Bounds<Pixels>,
    window: &mut Window,
) {
    let color = |cell: &ScreenCell| {
        if cell.selected {
            Some(SELECTION)
        } else {
            cell.background
        }
    };
    for run in cells.chunk_by(|left, right| follows(left, right) && color(left) == color(right)) {
        if let Some(color) = color(&run[0]) {
            let width = run.iter().map(|cell| cell.width).sum();
            let bounds = font.cell_bounds(grid, run[0].row, run[0].column, width);
            window.paint_quad(fill(bounds, rgb(color)));
        }
    }
}

fn text_runs(cells: &[ScreenCell]) -> impl Iterator<Item = &[ScreenCell]> {
    cells.chunk_by(|left, right| {
        follows(left, right)
            && left.text.is_ascii()
            && right.text.is_ascii()
            && TextStyle::from(left) == TextStyle::from(right)
            && (left.underline, left.strikeout) == (right.underline, right.strikeout)
    })
}

fn follows(left: &ScreenCell, right: &ScreenCell) -> bool {
    left.row == right.row && left.column + left.width == right.column
}

fn paint_run(
    run: &[ScreenCell],
    font: &GridFont,
    grid: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let first = &run[0];
    let width = run.iter().map(|cell| cell.width).sum();
    let bounds = font.cell_bounds(grid, first.row, first.column, width);
    let text: String = run.iter().map(|cell| cell.text.as_str()).collect();
    if let Some(arms) = box_arms(&text) {
        paint_box(arms, first.foreground, bounds, window);
    } else {
        let monospaced = text.is_ascii();
        paint_text(text, &first.into(), monospaced, bounds, font, window, cx);
    }
    if first.underline {
        paint_line_at(
            bounds,
            bounds.size.height - px(1.),
            first.foreground,
            window,
        );
    }
    if first.strikeout {
        paint_line_at(bounds, bounds.size.height * 0.5, first.foreground, window);
    }
}

fn paint_text(
    text: String,
    style: &TextStyle,
    monospaced: bool,
    bounds: Bounds<Pixels>,
    font: &GridFont,
    window: &mut Window,
    cx: &mut App,
) {
    if text.trim().is_empty() {
        return;
    }
    let mut face = font.font.clone();
    if style.bold {
        face.weight = FontWeight::BOLD;
    }
    if style.italic {
        face.style = FontStyle::Italic;
    }
    let run = TextRun {
        len: text.len(),
        font: face,
        color: rgb(style.foreground).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        text.into(),
        FONT_SIZE,
        &[run],
        monospaced.then_some(font.cell.width),
    );
    let margin = if monospaced {
        px(0.)
    } else {
        ((bounds.size.width - line.width()) * 0.5).max(px(0.))
    };
    line.paint(
        bounds.origin + point(margin, px(0.)),
        bounds.size.height,
        TextAlign::Left,
        None,
        window,
        cx,
    )
    .ok();
}

fn paint_line_at(bounds: Bounds<Pixels>, top: Pixels, color: u32, window: &mut Window) {
    window.paint_quad(fill(
        Bounds::new(
            bounds.origin + point(px(0.), top),
            size(bounds.size.width, px(1.)),
        ),
        rgb(color),
    ));
}

struct BoxArms {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
}

fn box_arms(text: &str) -> Option<BoxArms> {
    let (left, right, up, down) = match text {
        "─" => (true, true, false, false),
        "│" => (false, false, true, true),
        "┌" => (false, true, false, true),
        "┐" => (true, false, false, true),
        "└" => (false, true, true, false),
        "┘" => (true, false, true, false),
        "├" => (false, true, true, true),
        "┤" => (true, false, true, true),
        "┬" => (true, true, false, true),
        "┴" => (true, true, true, false),
        "┼" => (true, true, true, true),
        _ => return None,
    };
    Some(BoxArms {
        left,
        right,
        up,
        down,
    })
}

fn paint_box(arms: BoxArms, color: u32, bounds: Bounds<Pixels>, window: &mut Window) {
    let scale = window.scale_factor();
    let half = |length: Pixels| px((length.as_f32() * scale * 0.5).floor() / scale);
    let (width, height) = (bounds.size.width, bounds.size.height);
    let (x, y) = (half(width), half(height));
    let thickness = px(1.);
    if arms.left || arms.right {
        let start = if arms.left { px(0.) } else { x };
        let end = if arms.right { width } else { x + thickness };
        window.paint_quad(fill(
            Bounds::new(
                bounds.origin + point(start, y),
                size(end - start, thickness),
            ),
            rgb(color),
        ));
    }
    if arms.up || arms.down {
        let start = if arms.up { px(0.) } else { y };
        let end = if arms.down { height } else { y + thickness };
        window.paint_quad(fill(
            Bounds::new(
                bounds.origin + point(x, start),
                size(thickness, end - start),
            ),
            rgb(color),
        ));
    }
}
