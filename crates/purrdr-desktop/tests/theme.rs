mod support;

use std::rc::Rc;

use gpui_kit::component::ActiveTheme;
use gpui_kit::{Hsla, Rgba, TestAppContext};
use purrdr_desktop::{MENU_DETAIL, Opening, System, start_as};
use purrdr_desktop_core::{Action, AppearanceChoice, Color, Desktop, Palette, PaletteMode, Token};
use support::{Notices, Startup, TrayArea};

fn start_with(appearance: AppearanceChoice, cx: &mut TestAppContext) {
    let mut desktop = Desktop::open(
        None,
        vec![],
        purrdr_desktop_testing::Computer::new().services(),
    );
    desktop.apply(Action::ChooseAppearance(appearance));
    let (notices, tray) = (Rc::new(Notices::default()), Rc::new(TrayArea::default()));
    let (system, startup) = (System::CURRENT, Rc::new(Startup::default()));
    cx.update(|cx| start_as(system, Opening::ByHand, desktop, notices, tray, startup, cx));
}

fn same_paint(shown: Hsla, expected: Color) -> bool {
    let shown = Rgba::from(shown);
    [
        (shown.r, expected.red),
        (shown.g, expected.green),
        (shown.b, expected.blue),
    ]
    .iter()
    .all(|(shown, expected)| (shown * 255. - f32::from(*expected)).abs() < 1.)
}

fn check(appearance: AppearanceChoice, mode: PaletteMode, cx: &mut TestAppContext) {
    start_with(appearance, cx);
    let palette = Palette::new(mode);
    let (colors, fill, text) = cx.update(|cx| {
        let theme = cx.theme();
        (
            serde_json::to_value(theme.colors).expect("主題色"),
            theme.button_primary,
            theme.button_primary_foreground,
        )
    });
    assert!(same_paint(fill, palette.color(Token::Accent)));
    assert!(same_paint(text, palette.color(Token::OnAccent)));
    let colors = colors.as_object().expect("主題色是一組名稱與顏色");
    assert!(colors.len() > 100);
    for (name, value) in colors {
        let shown: Hsla = serde_json::from_value(value.clone()).expect("顏色");
        assert!(
            shown.a == 0.
                || Token::ALL
                    .iter()
                    .any(|token| same_paint(shown, palette.color(*token))),
            "{name} 不在色票裡:{shown:?}"
        );
    }
}

#[gpui_kit::test]
fn light_uses_only_the_palette_and_app_green(cx: &mut TestAppContext) {
    check(AppearanceChoice::Light, PaletteMode::Light, cx);
}

#[gpui_kit::test]
fn dark_uses_only_the_palette_and_app_green(cx: &mut TestAppContext) {
    check(AppearanceChoice::Dark, PaletteMode::Dark, cx);
}

fn contrast(one: Hsla, other: Hsla) -> f32 {
    let luminance = |color: Hsla| {
        let Rgba { r, g, b, .. } = color.into();
        let [r, g, b] = [r, g, b].map(|part| {
            if part <= 0.04045 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

#[gpui_kit::test]
fn a_switch_that_is_off_can_be_seen_on_its_card(cx: &mut TestAppContext) {
    for appearance in [AppearanceChoice::Light, AppearanceChoice::Dark] {
        start_with(appearance, cx);
        let colors = cx.update(|cx| cx.theme().colors);
        assert!(contrast(colors.switch, colors.group_box) > 1.5);
        assert!(contrast(colors.switch_thumb, colors.switch) > 1.5);
    }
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

fn contrast(one: Color, other: Color) -> f64 {
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

fn over(top: Color, below: Color) -> Color {
    let mix = |top_part: u8, below_part: u8| {
        let mixed = f32::from(top_part) * top.opacity + f32::from(below_part) * (1. - top.opacity);
        mixed.round() as u8
    };
    Color {
        red: mix(top.red, below.red),
        green: mix(top.green, below.green),
        blue: mix(top.blue, below.blue),
        opacity: 1.,
    }
}

#[test]
fn small_words_in_a_menu_are_readable_also_when_pointed_at() {
    for mode in PaletteMode::ALL {
        let palette = Palette::new(mode);
        let menu = palette.color(Token::SurfaceRaised);
        let pointed_at = over(palette.color(Token::PressedWash), menu);
        for (name, below) in [("平常", menu), ("滑過", pointed_at)] {
            let ratio = contrast(below, palette.color(MENU_DETAIL));
            assert!(ratio >= 4.5, "{mode:?} {name}的對比只有 {ratio:.2}");
        }
    }
}
