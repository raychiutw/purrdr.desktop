use purrdr_desktop_core::{Color, Palette, PaletteMode, Token};

fn color(mode: PaletteMode, token: Token) -> Color {
    Palette::new(mode).color(token)
}

fn solid(red: u8, green: u8, blue: u8) -> Color {
    Color {
        red,
        green,
        blue,
        opacity: 1.,
    }
}

#[test]
fn colors_come_from_the_table_exported_by_the_ios_app() {
    use PaletteMode::{Dark, DarkHighContrast, Light, LightHighContrast};
    for (mode, token, expected) in [
        (Light, Token::Accent, solid(0x6D, 0xB1, 0x9A)),
        (Dark, Token::Accent, solid(0x44, 0x81, 0x6C)),
        (Dark, Token::BubbleUser, solid(0x44, 0x81, 0x6C)),
        (Dark, Token::AccentText, solid(0x6D, 0xB1, 0x9A)),
        (LightHighContrast, Token::Accent, solid(0x6D, 0xB1, 0x9A)),
        (DarkHighContrast, Token::Accent, solid(0x17, 0x58, 0x42)),
        (DarkHighContrast, Token::AccentText, solid(0xC6, 0xE1, 0xD8)),
        (Light, Token::AccentText, solid(0x28, 0x70, 0x5A)),
        (
            LightHighContrast,
            Token::AccentText,
            solid(0x17, 0x58, 0x42),
        ),
        (Dark, Token::SurfaceList, solid(0x1C, 0x1C, 0x1E)),
        (
            DarkHighContrast,
            Token::SurfaceList,
            solid(0x24, 0x24, 0x26),
        ),
    ] {
        assert_eq!(color(mode, token), expected, "{mode:?} {token:?}");
    }
}

#[test]
fn a_color_can_point_to_another_one_or_be_see_through() {
    assert_eq!(
        color(PaletteMode::Light, Token::StatusWorking),
        solid(0x28, 0x70, 0x5A)
    );
    assert_eq!(
        color(PaletteMode::Dark, Token::PressedWash),
        Color {
            opacity: 0.08,
            ..solid(0xFF, 0xFF, 0xFF)
        }
    );
}

#[test]
fn every_token_has_a_color_in_every_mode() {
    for mode in PaletteMode::ALL {
        let palette = Palette::new(mode);
        for token in Token::ALL {
            palette.color(*token);
        }
    }
}

fn over(top: Color, below: Color) -> Color {
    let mix = |top_part: u8, below_part: u8| {
        let mixed = f32::from(top_part) * top.opacity + f32::from(below_part) * (1. - top.opacity);
        mixed.round() as u8
    };
    solid(
        mix(top.red, below.red),
        mix(top.green, below.green),
        mix(top.blue, below.blue),
    )
}

#[test]
fn the_search_hint_is_readable_on_its_capsule_in_every_mode() {
    for mode in PaletteMode::ALL {
        let capsule = over(
            color(mode, Token::CapsuleWash),
            color(mode, Token::SurfaceList),
        );
        let ratio = contrast(capsule, color(mode, Token::InkPlaceholder));
        assert!(ratio >= 4.5, "{mode:?} 的對比只有 {ratio:.2}");
    }
}

#[test]
fn words_on_a_changed_line_are_readable_in_every_mode() {
    for mode in PaletteMode::ALL {
        for wash in [Token::DiffAddedWash, Token::DiffRemovedWash] {
            let line = over(color(mode, wash), color(mode, Token::SurfaceChat));
            assert_ne!(line, color(mode, Token::SurfaceChat));
            for ink in [Token::Ink, Token::InkSecondary] {
                let ratio = contrast(line, color(mode, ink));
                assert!(
                    ratio >= 4.5,
                    "{mode:?} {wash:?} {ink:?} 的對比只有 {ratio:.2}"
                );
            }
        }
    }
}

fn contrast(one: Color, other: Color) -> f64 {
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

fn luminance(color: Color) -> f64 {
    let [red, green, blue] = [color.red, color.green, color.blue].map(|part| {
        let part = f64::from(part) / 255.;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

#[test]
fn words_on_green_are_readable_in_every_mode() {
    for mode in PaletteMode::ALL {
        for (fill, ink) in [
            (Token::Accent, Token::OnAccent),
            (Token::BubbleUser, Token::OnBubbleUser),
        ] {
            let ratio = contrast(color(mode, fill), color(mode, ink));
            assert!(ratio >= 4.5, "{mode:?} {fill:?} 的對比只有 {ratio:.2}");
        }
    }
}
