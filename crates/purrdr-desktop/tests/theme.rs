use crate::support;

use std::rc::Rc;

use gpui_kit::component::ActiveTheme;
use gpui_kit::{Hsla, Rgba, TestAppContext};
use purrdr_desktop::{
    DisplayNeeds, MENU_DETAIL, Opening, REQUEST_BOX, System, start_as, tell_display_needs,
};
use purrdr_desktop_core::{Action, AppearanceChoice, Color, Desktop, Palette, PaletteMode, Token};
use support::{Notices, Startup, TrayArea};

fn start_with(appearance: AppearanceChoice, cx: &mut TestAppContext) {
    start_on(System::CURRENT, appearance, cx);
}

fn start_on(system: System, appearance: AppearanceChoice, cx: &mut TestAppContext) {
    let mut desktop = Desktop::open(
        None,
        vec![],
        purrdr_desktop_testing::Computer::new().services(),
    );
    desktop.apply(Action::ChooseAppearance(appearance));
    let (notices, tray) = (Rc::new(Notices::default()), Rc::new(TrayArea::default()));
    let startup = Rc::new(Startup::default());
    cx.update(|cx| start_as(system, Opening::ByHand, desktop, notices, tray, startup, cx));
    cx.run_until_parked();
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
    let wash = palette.color(Token::PressedWash);
    let washed_twice = Color {
        opacity: 1. - (1. - wash.opacity).powi(2),
        ..wash
    };
    let washed = [wash, washed_twice].map(|wash| over(wash, palette.color(palette.plain_button())));
    assert!(colors.len() > 100);
    for (name, value) in colors {
        let shown: Hsla = serde_json::from_value(value.clone()).expect("顏色");
        assert!(
            shown.a == 0.
                || Token::ALL
                    .iter()
                    .map(|token| palette.color(*token))
                    .chain(washed)
                    .any(|color| same_paint(shown, color)),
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

fn seen(color: Color) -> Hsla {
    Rgba {
        r: f32::from(color.red) / 255.,
        g: f32::from(color.green) / 255.,
        b: f32::from(color.blue) / 255.,
        a: color.opacity,
    }
    .into()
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
            let ratio = contrast(seen(below), seen(palette.color(MENU_DETAIL)));
            assert!(ratio >= 4.5, "{mode:?} {name}的對比只有 {ratio:.2}");
        }
    }
}

#[gpui_kit::test]
fn a_plain_button_stands_out_from_the_page_and_from_a_button_that_is_off(cx: &mut TestAppContext) {
    let light = (
        AppearanceChoice::Light,
        PaletteMode::Light,
        [0xE3, 0xE3, 0xE8],
    );
    let dark = (
        AppearanceChoice::Dark,
        PaletteMode::Dark,
        [0x2C, 0x2C, 0x2E],
    );
    for system in System::ALL {
        for (appearance, mode, [red, green, blue]) in [light, dark] {
            start_on(system, appearance, cx);
            let colors = cx.update(|cx| cx.theme().colors);
            let drawn = Color {
                red,
                green,
                blue,
                opacity: 1.,
            };
            let shown = colors.button_secondary;
            assert!(
                same_paint(shown, drawn) && shown.a == 1.,
                "{system:?} {mode:?} 的一般按鈕是 {:?}",
                Rgba::from(shown)
            );
            if mode == PaletteMode::Dark {
                let off = seen(Palette::new(mode).color(Token::DisabledFill));
                assert!(contrast(shown, off) > 1.1, "{system:?} 停用");
            }
        }
    }
}

#[test]
fn what_an_agent_asks_for_is_in_a_box_drawn_like_the_page() {
    for (mode, part) in [(PaletteMode::Light, 0xFF), (PaletteMode::Dark, 0)] {
        let shown = Palette::new(mode).color(REQUEST_BOX);
        let drawn = Color {
            red: part,
            green: part,
            blue: part,
            opacity: 1.,
        };
        assert_eq!(shown, drawn, "{mode:?}");
    }
}

#[gpui_kit::test]
fn a_plain_button_on_a_card_changes_when_pointed_at_and_when_pressed(cx: &mut TestAppContext) {
    for more_contrast in [false, true] {
        let needs = DisplayNeeds {
            more_contrast,
            less_transparency: false,
        };
        cx.update(|cx| tell_display_needs(move || needs, cx));
        for system in System::ALL {
            for appearance in [AppearanceChoice::Light, AppearanceChoice::Dark] {
                start_on(system, appearance, cx);
                let colors = cx.update(|cx| cx.theme().colors);
                for card in [colors.background, colors.group_box] {
                    let rest = card.blend(colors.button_secondary);
                    let hovered = card.blend(colors.button_secondary_hover);
                    let pressed = card.blend(colors.button_secondary_active);
                    let on = format!("{system:?} {appearance:?} 增加對比 {more_contrast}");
                    assert!(contrast(rest, hovered) > 1.1, "{on} 滑過");
                    assert!(contrast(hovered, pressed) > 1.1, "{on} 按下");
                    let words = colors.button_secondary_foreground;
                    assert!(contrast(words, pressed) >= 4.5, "{on} 的字");
                }
            }
        }
    }
}

#[gpui_kit::test]
fn what_is_behind_a_dialog_gets_darker(cx: &mut TestAppContext) {
    for system in System::ALL {
        for (appearance, part) in [(AppearanceChoice::Light, 0xC7), (AppearanceChoice::Dark, 0)] {
            start_on(system, appearance, cx);
            let colors = cx.update(|cx| cx.theme().colors);
            let drawn = Color {
                red: part,
                green: part,
                blue: part,
                opacity: 1.,
            };
            let shown = colors.background.blend(colors.overlay);
            assert!(
                same_paint(shown, drawn),
                "{system:?} {appearance:?} 是 {:?}",
                Rgba::from(shown)
            );
        }
    }
}

#[gpui_kit::test]
fn a_button_that_destroys_is_as_easy_to_see_as_the_others(cx: &mut TestAppContext) {
    for more_contrast in [false, true] {
        let needs = DisplayNeeds {
            more_contrast,
            less_transparency: false,
        };
        cx.update(|cx| tell_display_needs(move || needs, cx));
        for system in System::ALL {
            for (appearance, is_dark) in [
                (AppearanceChoice::Light, false),
                (AppearanceChoice::Dark, true),
            ] {
                start_on(system, appearance, cx);
                let colors = cx.update(|cx| cx.theme().colors);
                let palette = Palette::new(PaletteMode::new(is_dark, more_contrast));
                let on = format!("{system:?} {appearance:?} 增加對比 {more_contrast}");
                let words = colors.button_danger_foreground;
                assert!(
                    same_paint(words, palette.color(Token::Destructive)),
                    "{on} 的字"
                );
                assert_eq!(colors.button_danger, colors.button_secondary, "{on} 的底");
                let dialog = seen(palette.color(Token::SurfaceCard));
                let rest = dialog.blend(colors.button_danger);
                let hovered = dialog.blend(colors.button_danger_hover);
                let pressed = dialog.blend(colors.button_danger_active);
                assert!(contrast(dialog, rest) > 1.15, "{on} 和對話框");
                assert!(contrast(dialog, pressed) > 1.06, "{on} 按下時和對話框");
                assert!(contrast(rest, hovered) > 1.05, "{on} 滑過");
                assert!(contrast(hovered, pressed) > 1.05, "{on} 按下");
                for below in [rest, hovered, pressed] {
                    let ratio = contrast(words, below);
                    assert!(ratio >= 4.5, "{on} 的字只有 {ratio:.2}");
                }
            }
        }
    }
}
