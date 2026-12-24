mod support;

use gpui_kit::component::ActiveTheme;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop_core::{AppearanceChoice, Language, LanguageChoice};
use support::Screen;

const SETTINGS: &str = if cfg!(target_os = "macos") {
    "cmd-,"
} else {
    "ctrl-,"
};

fn open_settings(screen: &mut Screen) -> AnyWindowHandle {
    screen.press(SETTINGS);
    screen.other_window().expect("設定視窗已開啟")
}

#[gpui_kit::test]
fn settings_open_in_one_window_of_their_own(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    let settings = open_settings(&mut screen);
    assert!(screen.shows(settings, "Language"));
    assert!(screen.shows(main, "No Hosts Yet"));
    screen.press(SETTINGS);
    assert_eq!(screen.cx.windows().len(), 2);
}

#[gpui_kit::test]
fn a_new_language_shows_everywhere_at_once_and_is_kept(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    let settings = open_settings(&mut screen);
    screen.click(settings, "language-zh-Hant");
    assert!(screen.shows(settings, "語言"));
    assert!(screen.shows(main, "還沒有主機"));
    assert_eq!(
        screen.saved().state().language_choice,
        LanguageChoice::Fixed(Language::TraditionalChinese)
    );
    screen.click(settings, "language-system");
    assert!(screen.shows(main, "No Hosts Yet"));
}

#[gpui_kit::test]
fn a_new_appearance_shows_at_once_and_is_kept(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_settings(&mut screen);
    screen.click(settings, "category-appearance");
    screen.click(settings, "appearance-dark");
    assert!(screen.cx.update(|cx| cx.theme().is_dark()));
    assert_eq!(screen.saved().state().appearance, AppearanceChoice::Dark);
    screen.click(settings, "appearance-light");
    assert!(!screen.cx.update(|cx| cx.theme().is_dark()));
}

#[gpui_kit::test]
fn about_shows_the_version(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_settings(&mut screen);
    screen.click(settings, "category-about");
    assert!(screen.shows(settings, concat!("Version ", env!("CARGO_PKG_VERSION"))));
}
