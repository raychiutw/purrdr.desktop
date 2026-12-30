use gpui_kit::{
    App, Bounds, Font, FontStyle, FontWeight, Hsla, PathBuilder, Pixels, Point, SharedString, Size,
    TextAlign, TextRun, Window, fill, font, outline, point, px, rgb, size,
};
use purrdr_desktop_core::{
    Arms, Block, Cursor, CursorShape, Glyph, LineWeight, PaletteMode, PreeditCell, ScreenRun,
    TerminalColors, TerminalTextSize, Token, glyph,
};

use crate::{layout, theme};

const THIN: Pixels = px(1.);
const CARET: Pixels = px(2.);
const CURSOR_OPACITY: f32 = 0.5;
const PREEDIT_OPACITY: f32 = 0.25;

pub struct Frame {
    pub runs: Vec<ScreenRun>,
    pub preedit: Vec<PreeditCell>,
    pub caret: Option<(usize, usize)>,
    pub cursor: Option<Cursor>,
    pub focused: bool,
    pub colors: TerminalColors,
}

pub struct GridFont {
    font: Font,
    letter: Pixels,
    pub cell: Size<Pixels>,
}

impl GridFont {
    pub fn new(family: SharedString, text_size: TerminalTextSize, window: &Window) -> Self {
        let font = font(family);
        let text = window.text_system();
        let id = text.resolve_font(&font);
        let scale = window.scale_factor();
        let snap = |length: Pixels| px((length.as_f32() * scale).ceil().max(1.) / scale);
        let letter = px(f32::from(text_size.points()));
        let width = text.ch_advance(id, letter).unwrap_or(letter * 0.6);
        let height = text.ascent(id, letter) + text.descent(id, letter).abs();
        Self {
            font,
            letter,
            cell: size(snap(width), snap(height * layout::TERMINAL_LINE)),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Grid {
    pub origin: Point<Pixels>,
    pub cell: Size<Pixels>,
}

impl Grid {
    pub fn bounds(self, row: usize, column: usize, width: usize) -> Bounds<Pixels> {
        Bounds::new(
            self.origin
                + point(
                    self.cell.width * column as f32,
                    self.cell.height * row as f32,
                ),
            size(self.cell.width * width as f32, self.cell.height),
        )
    }
}

pub fn palette_mode(colors: TerminalColors) -> PaletteMode {
    if colors.is_dark() {
        PaletteMode::Dark
    } else {
        PaletteMode::Light
    }
}

pub fn paint(frame: &Frame, font: &GridFont, grid: Grid, window: &mut Window, cx: &mut App) {
    let mode = palette_mode(frame.colors);
    let selection = theme::color_in(mode, Token::SelectedFill);
    let on_selection = theme::color_in(mode, Token::OnFill);
    let composing = theme::color_in(mode, Token::StatusNeedsYou);
    for run in &frame.runs {
        let background = run.background.map(|color| Hsla::from(rgb(color)));
        if let Some(color) = run.selected.then_some(selection).or(background) {
            window.paint_quad(fill(grid.bounds(run.row, run.column, run.width), color));
        }
    }
    if let Some(cursor) = &frame.cursor {
        let color = Hsla::from(rgb(frame.colors.foreground()));
        paint_cursor(cursor, frame.focused, color, grid, window);
    }
    for run in &frame.runs {
        let color = if run.selected && mode == PaletteMode::Light {
            on_selection
        } else {
            Hsla::from(rgb(run.foreground))
        };
        paint_run(run, color, font, grid, window, cx);
    }
    for cell in &frame.preedit {
        let bounds = grid.bounds(cell.row, cell.column, cell.width);
        window.paint_quad(fill(bounds, composing.opacity(PREEDIT_OPACITY)));
        paint_text(
            &cell.text,
            (font.font.clone(), font.letter),
            composing,
            bounds,
            None,
            window,
            cx,
        );
        paint_line(bounds, bounds.size.height - THIN, composing, window);
    }
    if let Some((row, column)) = frame.caret {
        let mut bounds = grid.bounds(row, column, 1);
        bounds.size.width = CARET;
        window.paint_quad(fill(bounds, composing));
    }
}

fn paint_cursor(cursor: &Cursor, focused: bool, color: Hsla, grid: Grid, window: &mut Window) {
    let mut bounds = grid.bounds(cursor.row, cursor.column, cursor.width);
    if !focused {
        return window.paint_quad(outline(bounds, color, Default::default()));
    }
    match cursor.shape {
        CursorShape::Block => {
            window.paint_quad(fill(bounds, color.opacity(CURSOR_OPACITY)));
        }
        CursorShape::Bar => {
            bounds.size.width = CARET;
            window.paint_quad(fill(bounds, color));
        }
        CursorShape::Underline => {
            bounds.origin.y += bounds.size.height - CARET;
            bounds.size.height = CARET;
            window.paint_quad(fill(bounds, color));
        }
    }
}

fn paint_run(
    run: &ScreenRun,
    color: Hsla,
    font: &GridFont,
    grid: Grid,
    window: &mut Window,
    cx: &mut App,
) {
    let bounds = grid.bounds(run.row, run.column, run.width);
    let mut letters = run.text.chars();
    let drawn = match (letters.next(), letters.next()) {
        (Some(letter), None) => glyph(letter),
        _ => None,
    };
    match drawn {
        Some(Glyph::Lines(arms)) => paint_arms(arms, color, bounds, window),
        Some(Glyph::Corner { right, down }) => paint_corner(right, down, color, bounds, window),
        Some(Glyph::Blocks(blocks, shade)) => {
            for block in blocks {
                paint_block(block, color.opacity(shade), bounds, window);
            }
        }
        None => {
            let mut face = font.font.clone();
            if run.bold {
                face.weight = FontWeight::BOLD;
            }
            if run.italic {
                face.style = FontStyle::Italic;
            }
            let step = run.text.is_ascii().then_some(font.cell.width);
            paint_text(
                &run.text,
                (face, font.letter),
                color,
                bounds,
                step,
                window,
                cx,
            );
        }
    }
    if run.underline {
        paint_line(bounds, bounds.size.height - THIN, color, window);
    }
    if run.strikeout {
        paint_line(bounds, bounds.size.height * 0.5, color, window);
    }
}

fn paint_text(
    text: &str,
    (font, letter): (Font, Pixels),
    color: Hsla,
    bounds: Bounds<Pixels>,
    step: Option<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    if text.trim().is_empty() {
        return;
    }
    let run = TextRun {
        len: text.len(),
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text = SharedString::from(text.to_owned());
    let line = window.text_system().shape_line(text, letter, &[run], step);
    let margin = match step {
        Some(_) => px(0.),
        None => ((bounds.size.width - line.width()) * 0.5).max(px(0.)),
    };
    let origin = bounds.origin + point(margin, px(0.));
    line.paint(
        origin,
        bounds.size.height,
        TextAlign::Left,
        None,
        window,
        cx,
    )
    .ok();
}

fn paint_line(bounds: Bounds<Pixels>, top: Pixels, color: Hsla, window: &mut Window) {
    let origin = bounds.origin + point(px(0.), top);
    window.paint_quad(fill(
        Bounds::new(origin, size(bounds.size.width, THIN)),
        color,
    ));
}

fn paint_block(block: Block, color: Hsla, bounds: Bounds<Pixels>, window: &mut Window) {
    let scale = window.scale_factor();
    let at = |length: Pixels, eighths: u8| {
        px((length.as_f32() * scale * f32::from(eighths) / 8.).round() / scale)
    };
    let corner = |x, y| bounds.origin + point(at(bounds.size.width, x), at(bounds.size.height, y));
    let filled = Bounds::from_corners(
        corner(block.left, block.top),
        corner(block.right, block.bottom),
    );
    window.paint_quad(fill(filled, color));
}

fn middle(length: Pixels, window: &Window) -> Pixels {
    let scale = window.scale_factor();
    px(((length - THIN).as_f32() * scale * 0.5).floor() / scale)
}

fn paint_corner(right: bool, down: bool, color: Hsla, bounds: Bounds<Pixels>, window: &mut Window) {
    let Size { width, height } = bounds.size;
    let half = THIN * 0.5;
    let center = point(middle(width, window) + half, middle(height, window) + half);
    let radius = width.min(height) * 0.5;
    let (edge_x, turn_x) = if right {
        (width, center.x + radius)
    } else {
        (px(0.), center.x - radius)
    };
    let (edge_y, turn_y) = if down {
        (height, center.y + radius)
    } else {
        (px(0.), center.y - radius)
    };
    let at = |x, y| bounds.origin + point(x, y);
    let mut path = PathBuilder::stroke(THIN);
    path.move_to(at(edge_x, center.y));
    path.line_to(at(turn_x, center.y));
    path.curve_to(at(center.x, turn_y), at(center.x, center.y));
    path.line_to(at(center.x, edge_y));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn paint_arms(arms: Arms, color: Hsla, bounds: Bounds<Pixels>, window: &mut Window) {
    let [left, right, up, down] = arms;
    let Size { width, height } = bounds.size;
    let (x, y) = (middle(width, window), middle(height, window));
    let mut paint = |x: (Pixels, Pixels), y: (Pixels, Pixels)| {
        let corner = |x, y| bounds.origin + point(x, y);
        let filled = Bounds::from_corners(corner(x.0, y.0), corner(x.1, y.1));
        window.paint_quad(fill(filled, color));
    };
    for (arm, forward) in [(left, false), (right, true)] {
        for (across, along) in strands(arm, forward, x, width, [up, down]) {
            paint(along, (y + across.0, y + across.1));
        }
    }
    for (arm, forward) in [(up, false), (down, true)] {
        for (across, along) in strands(arm, forward, y, height, [left, right]) {
            paint((x + across.0, x + across.1), along);
        }
    }
}

type Span = (Pixels, Pixels);

fn strands(
    arm: Option<LineWeight>,
    forward: bool,
    middle: Pixels,
    length: Pixels,
    crossing: [Option<LineWeight>; 2],
) -> Vec<(Span, Span)> {
    use LineWeight::{Double, Heavy, Light};
    let double = crossing.map(|weight| weight == Some(Double));
    let heavy = crossing.contains(&Some(Heavy));
    let across: &[(Span, Option<usize>)] = match arm {
        None => &[],
        Some(Light) => &[((px(0.), THIN), None)],
        Some(Heavy) => &[((px(0.), px(2.)), None)],
        Some(Double) => &[((px(-1.), px(0.)), Some(0)), ((THIN, px(2.)), Some(1))],
    };
    let inner = if forward { THIN } else { px(0.) };
    let outer = if forward { px(-1.) } else { px(2.) };
    let touching = match (forward, heavy) {
        (true, _) => px(0.),
        (false, true) => px(2.),
        (false, false) => THIN,
    };
    let start = |side: Option<usize>| match side {
        Some(side) if double[side] => inner,
        None if double == [true, true] => inner,
        _ if double[0] || double[1] => outer,
        _ => touching,
    };
    let along = |side| {
        let center = middle + start(side);
        if forward {
            (center, length)
        } else {
            (px(0.), center)
        }
    };
    across
        .iter()
        .map(|(across, side)| (*across, along(*side)))
        .collect()
}
