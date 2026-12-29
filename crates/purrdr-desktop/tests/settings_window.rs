mod support;

use gpui_kit::component::ActiveTheme;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop_core::{AppearanceChoice, Language, LanguageChoice};
use support::{Screen, strike};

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
    screen.find(settings, "language");
    assert!(screen.shows(main, "Watch Your Agents Work from Your Computer"));
    screen.press(SETTINGS);
    assert_eq!(screen.cx.windows().len(), 2);
}

#[gpui_kit::test]
fn a_new_language_shows_everywhere_at_once_and_is_kept(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    let settings = open_settings(&mut screen);
    screen.click(settings, "language");
    screen.click_label(settings, "繁體中文");
    assert!(screen.shows(settings, "語言: 繁體中文"));
    assert!(screen.shows(main, "從電腦看著 Agent 工作"));
    assert_eq!(
        screen.saved().state().language_choice,
        LanguageChoice::Fixed(Language::TraditionalChinese)
    );
    screen.click(settings, "language");
    screen.click_label(settings, "跟隨系統");
    assert!(screen.shows(settings, "Language: Same as System (English)"));
    assert!(screen.shows(main, "Watch Your Agents Work from Your Computer"));
}

#[gpui_kit::test]
fn a_new_appearance_shows_at_once_and_is_kept(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_settings(&mut screen);
    screen.click(settings, "category-appearance");
    screen.click(settings, "appearance-dark");
    assert!(screen.cx.update(|cx| cx.theme().is_dark()));
    assert_eq!(screen.saved().state().appearance, AppearanceChoice::Dark);
    screen.click(settings, "appearance-light-preview");
    assert!(!screen.cx.update(|cx| cx.theme().is_dark()));
}

#[gpui_kit::test]
fn about_shows_the_version(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_settings(&mut screen);
    screen.click(settings, "category-about");
    assert!(screen.shows(settings, concat!("Version ", env!("CARGO_PKG_VERSION"))));
}

#[gpui_kit::test]
fn settings_open_on_the_last_page(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_settings(&mut screen);
    screen.click(settings, "category-appearance");
    screen.press(if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-shift-w"
    });
    let settings = open_settings(&mut screen);
    screen.find(settings, "appearance-dark");
}

#[gpui_kit::test]
fn checking_for_updates_is_turned_off_with_the_keyboard_and_stays_off(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_settings(&mut screen);
    let name = "Check for updates automatically";
    assert_eq!(screen.times_read(settings, name), 1);
    let told = "Checks GitHub once a day. None of your data is sent.";
    assert_eq!(screen.times_read(settings, told), 1);
    for _ in 0..20 {
        screen.press("tab");
        if screen.find(settings, "check-every-day").focused() == Some(true) {
            break;
        }
    }
    assert!(screen.saved().state().checks_every_day);
    strike(&mut screen, "space");
    assert!(!screen.saved().state().checks_every_day);
    screen.click(settings, "language");
    screen.click_label(settings, "繁體中文");
    assert_eq!(screen.times_read(settings, "自動檢查更新"), 1);
    let told = "每天連到 GitHub 查一次有沒有新版，不會送出你的資料。";
    assert_eq!(screen.times_read(settings, told), 1);
}
