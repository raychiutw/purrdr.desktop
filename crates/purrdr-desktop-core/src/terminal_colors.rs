use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

use crate::terminal_look::{Scheme, TerminalColors};

pub(crate) fn cell_colors(cell: &Cell, colors: TerminalColors) -> (u32, Option<u32>) {
    let scheme = colors.scheme();
    let mut foreground = resolve(cell.fg, scheme);
    if cell.flags.contains(Flags::DIM) {
        foreground = dim(foreground);
    }
    let background = resolve(cell.bg, scheme);
    if cell.flags.contains(Flags::INVERSE) {
        return (background, Some(foreground));
    }
    let shown = (background != scheme.background).then_some(background);
    (foreground, shown)
}

fn resolve(color: Color, scheme: &Scheme) -> u32 {
    match color {
        Color::Spec(Rgb { r, g, b }) => u32::from_be_bytes([0, r, g, b]),
        Color::Indexed(index) => indexed(index.into(), scheme),
        Color::Named(name) => named(name, scheme),
    }
}

fn named(name: NamedColor, scheme: &Scheme) -> u32 {
    match name {
        NamedColor::Background => scheme.background,
        NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor => {
            scheme.foreground
        }
        NamedColor::DimForeground => dim(scheme.foreground),
        name if (name as usize) < scheme.ansi.len() => scheme.ansi[name as usize],
        name => dim(scheme.ansi[name as usize - NamedColor::DimBlack as usize]),
    }
}

fn indexed(index: u32, scheme: &Scheme) -> u32 {
    let level = |step: u32| if step == 0 { 0 } else { 55 + 40 * step };
    match index {
        0..16 => scheme.ansi[index as usize],
        16..232 => {
            let index = index - 16;
            level(index / 36) << 16 | level(index / 6 % 6) << 8 | level(index % 6)
        }
        _ => (8 + 10 * (index - 232)) * 0x01_0101,
    }
}

fn dim(color: u32) -> u32 {
    let channel = |shift: u32| (color >> shift & 0xff) * 2 / 3;
    channel(16) << 16 | channel(8) << 8 | channel(0)
}
