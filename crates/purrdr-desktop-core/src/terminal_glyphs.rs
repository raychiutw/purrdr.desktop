use LineWeight::{Double, Heavy, Light};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineWeight {
    Light,
    Heavy,
    Double,
}

pub type Arms = [Option<LineWeight>; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub left: u8,
    pub top: u8,
    pub right: u8,
    pub bottom: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Glyph {
    Lines(Arms),
    Corner { right: bool, down: bool },
    Blocks(Vec<Block>, f32),
}

const FULL: u8 = 8;
const HALF: u8 = 4;

const LINES: &str = "─1100━2200│0011┃0022┌0101┍0201┎0102┏0202┐1001┑2001┒1002┓2002\
└0110┕0210┖0120┗0220┘1010┙2010┚1020┛2020├0111┝0211┞0121┟0112┠0122┡0221┢0212┣0222\
┤1011┥2011┦1021┧1012┨1022┩2021┪2012┫2022┬1101┭2101┮1201┯2201┰1102┱2102┲1202┳2202\
┴1110┵2110┶1210┷2210┸1120┹2120┺1220┻2220┼1111┽2111┾1211┿2211╀1121╁1112╂1122╃2121\
╄1221╅2112╆1212╇2221╈2212╉2122╊1222╋2222═3300║0033╒0301╓0103╔0303╕3001╖1003╗3003\
╘0310╙0130╚0330╛3010╜1030╝3030╞0311╟0133╠0333╡3011╢1033╣3033╤3301╥1103╦3303╧3310\
╨1130╩3330╪3311╫1133╬3333╴1000╵0010╶0100╷0001╸2000╹0020╺0200╻0002╼1200╽0012╾2100╿0021";

const QUADRANTS: [[bool; 4]; 10] = [
    [false, false, true, false],
    [false, false, false, true],
    [true, false, false, false],
    [true, false, true, true],
    [true, false, false, true],
    [true, true, true, false],
    [true, true, false, true],
    [false, true, false, false],
    [false, true, true, false],
    [false, true, true, true],
];

pub fn glyph(letter: char) -> Option<Glyph> {
    let whole = |left, top, right, bottom| {
        let block = Block {
            left,
            top,
            right,
            bottom,
        };
        Some(Glyph::Blocks(vec![block], 1.))
    };
    let corner = |right, down| Some(Glyph::Corner { right, down });
    let shade = |shade| {
        let block = Block {
            left: 0,
            top: 0,
            right: FULL,
            bottom: FULL,
        };
        Some(Glyph::Blocks(vec![block], shade))
    };
    let after = |first: char| letter as u8 - first as u8;
    match letter {
        '╭' => corner(true, true),
        '╮' => corner(false, true),
        '╯' => corner(false, false),
        '╰' => corner(true, false),
        '\u{2500}'..='\u{257f}' => lines(letter).map(Glyph::Lines),
        '▀' => whole(0, 0, FULL, HALF),
        '▁'..='█' => whole(0, FULL - 1 - after('▁'), FULL, FULL),
        '▉'..='▏' => whole(0, 0, FULL - 1 - after('▉'), FULL),
        '▐' => whole(HALF, 0, FULL, FULL),
        '░' => shade(0.25),
        '▒' => shade(0.5),
        '▓' => shade(0.75),
        '▔' => whole(0, 0, FULL, 1),
        '▕' => whole(FULL - 1, 0, FULL, FULL),
        '▖'..='▟' => {
            let filled = QUADRANTS[usize::from(after('▖'))];
            Some(Glyph::Blocks(quadrants(filled), 1.))
        }
        _ => None,
    }
}

fn lines(letter: char) -> Option<Arms> {
    let mut letters = LINES.chars().skip_while(|known| *known != letter).skip(1);
    let mut arm = || match letters.next()? {
        '1' => Some(Some(Light)),
        '2' => Some(Some(Heavy)),
        '3' => Some(Some(Double)),
        _ => Some(None),
    };
    Some([arm()?, arm()?, arm()?, arm()?])
}

fn quadrants(filled: [bool; 4]) -> Vec<Block> {
    let places = [(0, 0), (HALF, 0), (0, HALF), (HALF, HALF)];
    let filled = places.into_iter().zip(filled).filter(|(_, filled)| *filled);
    filled
        .map(|((left, top), _)| Block {
            left,
            top,
            right: left + HALF,
            bottom: top + HALF,
        })
        .collect()
}
