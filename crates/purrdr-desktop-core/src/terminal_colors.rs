use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

pub const TERMINAL_FOREGROUND: u32 = 0xeb_ebeb;
pub const TERMINAL_BACKGROUND: u32 = 0x00_0000;

const ANSI: [u32; 16] = [
    0x00_0000, 0x99_0001, 0x00_a603, 0x99_9900, 0x03_00b2, 0xb2_00b2, 0x00_a5b2, 0xbf_bfbf,
    0x8a_898a, 0xe5_0001, 0x00_d800, 0xe5_e500, 0x07_00fe, 0xe5_00e5, 0x00_e5e5, 0xe5_e5e5,
];

pub(crate) fn cell_colors(cell: &Cell) -> (u32, Option<u32>) {
    let mut foreground = resolve(cell.fg);
    if cell.flags.contains(Flags::DIM) {
        foreground = dim(foreground);
    }
    let background = resolve(cell.bg);
    if cell.flags.contains(Flags::INVERSE) {
        return (background, Some(foreground));
    }
    let shown = (background != TERMINAL_BACKGROUND).then_some(background);
    (foreground, shown)
}

fn resolve(color: Color) -> u32 {
    match color {
        Color::Spec(Rgb { r, g, b }) => u32::from_be_bytes([0, r, g, b]),
        Color::Indexed(index) => indexed(index.into()),
        Color::Named(name) => named(name),
    }
}

fn named(name: NamedColor) -> u32 {
    match name {
        NamedColor::Background => TERMINAL_BACKGROUND,
        NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor => {
            TERMINAL_FOREGROUND
        }
        NamedColor::DimForeground => dim(TERMINAL_FOREGROUND),
        name if (name as usize) < ANSI.len() => ANSI[name as usize],
        name => dim(ANSI[name as usize - NamedColor::DimBlack as usize]),
    }
}

fn indexed(index: u32) -> u32 {
    let level = |step: u32| if step == 0 { 0 } else { 55 + 40 * step };
    match index {
        0..16 => ANSI[index as usize],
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
