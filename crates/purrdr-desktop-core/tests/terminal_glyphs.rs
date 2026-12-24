use purrdr_desktop_core::{Block, Glyph, LineWeight, glyph};

fn arms(letter: char) -> [Option<LineWeight>; 4] {
    match glyph(letter) {
        Some(Glyph::Lines(arms)) => arms,
        _ => panic!("「{letter}」是表格線"),
    }
}

#[test]
fn table_lines_meet_the_lines_next_to_them() {
    use LineWeight::{Double, Heavy, Light};
    let none = None;
    let (light, heavy, double) = (Some(Light), Some(Heavy), Some(Double));
    for (letter, expected) in [
        ('─', [light, light, none, none]),
        ('┃', [none, none, heavy, heavy]),
        ('┌', [none, light, none, light]),
        ('┤', [light, none, light, light]),
        ('┼', [light, light, light, light]),
        ('┢', [none, heavy, light, heavy]),
        ('╄', [light, heavy, heavy, light]),
        ('╋', [heavy, heavy, heavy, heavy]),
        ('╗', [double, none, none, double]),
        ('╫', [light, light, double, double]),
        ('╾', [heavy, light, none, none]),
    ] {
        assert_eq!(arms(letter), expected, "{letter}");
    }
}

#[test]
fn round_corners_are_told_from_square_ones() {
    assert!(matches!(
        glyph('╰'),
        Some(Glyph::Corner {
            right: true,
            down: false
        })
    ));
    assert!(matches!(
        glyph('╮'),
        Some(Glyph::Corner {
            right: false,
            down: true
        })
    ));
}

#[test]
fn blocks_fill_the_right_part_of_the_cell() {
    let filled = |letter| match glyph(letter) {
        Some(Glyph::Blocks(blocks, shade)) => (blocks, shade),
        _ => panic!("「{letter}」是色塊"),
    };
    let block = |left, top, right, bottom| Block {
        left,
        top,
        right,
        bottom,
    };
    assert_eq!(filled('█'), (vec![block(0, 0, 8, 8)], 1.));
    assert_eq!(filled('▀'), (vec![block(0, 0, 8, 4)], 1.));
    assert_eq!(filled('▂'), (vec![block(0, 6, 8, 8)], 1.));
    assert_eq!(filled('▌'), (vec![block(0, 0, 4, 8)], 1.));
    assert_eq!(filled('▐'), (vec![block(4, 0, 8, 8)], 1.));
    assert_eq!(filled('▒'), (vec![block(0, 0, 8, 8)], 0.5));
    assert_eq!(
        filled('▚'),
        (vec![block(0, 0, 4, 4), block(4, 4, 8, 8)], 1.)
    );
}

#[test]
fn other_letters_are_left_to_the_font() {
    for letter in ['a', '中', '┄', '╳', '⠋'] {
        assert!(glyph(letter).is_none(), "{letter}");
    }
}
