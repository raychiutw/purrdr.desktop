use crate::support;

use gpui_kit::{AnyWindowHandle, TestAppContext, px};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice, SettingsPage};
use purrdr_desktop_testing::Computer;
use support::{Notices, Screen};

const VERSION: &str = concat!("Version ", env!("CARGO_PKG_VERSION"));
const PRIVACY: &str = "https://raychiutw.github.io/purrdr/privacy/";
const SUPPORT: &str = "https://raychiutw.github.io/purrdr/support/";
const CANNOT_OPEN: &str = "Couldn’t Open the Web Page";

fn open_about(screen: &mut Screen) -> AnyWindowHandle {
    screen.choose("About Purrdr");
    screen.other_window().expect("「關於」已開啟")
}

fn on_a_mac_after(last_time: Action, cx: &mut TestAppContext) -> Screen<'_> {
    let computer = Computer::new();
    computer.open("en-US").apply(last_time);
    Screen::open_with(computer, System::Mac, Notices::default(), cx)
}

fn copied(screen: &mut Screen) -> Option<String> {
    let item = screen.cx.update(|cx| cx.read_from_clipboard());
    item.and_then(|item| item.text())
}

#[gpui_kit::test]
fn on_a_mac_about_is_one_small_window_of_its_own(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let about = open_about(&mut screen);
    assert!(screen.shows(about, VERSION));
    assert!(!screen.has(about, "category-general"));
    let main = screen.main;
    screen.come_back(main);
    screen.choose("About Purrdr");
    assert_eq!(screen.cx.windows().len(), 2);
    assert_eq!(screen.cx.update(|cx| cx.active_window()), Some(about));
}

#[gpui_kit::test]
fn on_a_mac_settings_no_longer_have_about(cx: &mut TestAppContext) {
    let mut screen = on_a_mac_after(Action::ShowSettingsPage(SettingsPage::About), cx);
    screen.choose("Settings…");
    let settings = screen.other_window().expect("設定視窗已開啟");
    assert!(!screen.has(settings, "category-about"));
    assert!(screen.has(settings, "language"));
}

#[gpui_kit::test]
fn elsewhere_about_stays_in_settings_and_comes_last(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Windows, cx);
    let main = screen.main;
    screen.resize(1080.);
    screen.click(main, "menu");
    screen.press("up");
    let about = screen.look_up("About Purrdr").bounds();
    assert!(about.bottom() <= px(600.), "{about:?}");
    screen.click_label(main, "About Purrdr");
    let settings = screen.other_window().expect("設定視窗已開啟");
    assert!(screen.shows(settings, VERSION));
    let last = screen.find(settings, "category-about").bounds();
    let before = screen.find(settings, "category-usage").bounds();
    assert!(last.top() > before.top());
    let privacy = screen.find(settings, "privacy-policy");
    assert_eq!(privacy.label(), Some("Privacy Policy, Opens in Browser"));
    screen.click(settings, "privacy-policy");
    assert_eq!(screen.browser.opened(), [PRIVACY]);
}

#[gpui_kit::test]
fn the_version_can_be_copied(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let about = open_about(&mut screen);
    screen.click_label(about, "Copy Version");
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(copied(&mut screen).as_deref(), Some(version));
    assert_eq!(screen.find(about, "copy-version").label(), Some("Copied"));
}

#[gpui_kit::test]
fn privacy_and_support_open_the_same_pages_as_the_phone(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let about = open_about(&mut screen);
    screen.click(about, "privacy-policy");
    screen.choose("Contact Support…");
    assert_eq!(screen.browser.opened(), [PRIVACY, SUPPORT]);
    let main = screen.main;
    assert!(!screen.is_asked(main, CANNOT_OPEN));
}

#[gpui_kit::test]
fn the_address_is_shown_when_no_browser_opens(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let main = screen.main;
    screen.browser.is_missing();
    screen.choose("Contact Support…");
    assert!(screen.is_asked(main, CANNOT_OPEN));
    let told = format!("Open this address in a browser: {SUPPORT}");
    assert!(screen.is_asked(main, &told));
    screen.answer(main, true);
    assert_eq!(copied(&mut screen).as_deref(), Some(SUPPORT));
}

#[gpui_kit::test]
fn the_address_is_shown_where_i_asked_for_the_page(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.browser.is_missing();
    let about = open_about(&mut screen);
    screen.click(about, "privacy-policy");
    assert!(screen.is_asked(about, CANNOT_OPEN));
}

#[gpui_kit::test]
fn the_address_is_shown_when_every_window_is_closed(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.browser.is_missing();
    let main = screen.main;
    screen.step(main, |window, _| window.remove_window());
    screen.choose("Contact Support…");
    let main = screen.cx.windows()[0];
    assert!(screen.is_asked(main, CANNOT_OPEN));
}

#[gpui_kit::test]
fn about_is_in_chinese_too(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let mut screen = on_a_mac_after(Action::ChooseLanguage(chinese), cx);
    screen.choose("關於 Purrdr");
    let about = screen.other_window().expect("「關於」已開啟");
    assert!(screen.shows(about, concat!("版本 ", env!("CARGO_PKG_VERSION"))));
    let privacy = screen.find(about, "privacy-policy");
    assert_eq!(privacy.label(), Some("隱私權政策⋯"));
}

fn copies_in_chinese(
    system: System,
    opens: &str,
    copy: &str,
    copied: &str,
    cx: &mut TestAppContext,
) {
    let computer = Computer::new();
    let mut desktop = computer.open("en-US");
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    desktop.apply(Action::ChooseLanguage(chinese));
    desktop.apply(Action::ShowSettingsPage(SettingsPage::About));
    drop(desktop);
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    match system {
        System::Mac => screen.choose(opens),
        System::Windows | System::Linux => screen.press(opens),
    }
    let about = screen.other_window().expect("「關於」已開啟");
    screen.click_label(about, copy);
    assert_eq!(screen.find(about, "copy-version").label(), Some(copied));
}

#[gpui_kit::test]
fn a_mac_has_its_own_word_for_copying(cx: &mut TestAppContext) {
    copies_in_chinese(System::Mac, "關於 Purrdr", "拷貝版本", "已拷貝", cx);
}

#[gpui_kit::test]
fn windows_has_its_own_word_for_copying(cx: &mut TestAppContext) {
    copies_in_chinese(System::Windows, "ctrl-,", "複製版本", "已複製", cx);
}

#[gpui_kit::test]
fn linux_has_its_own_word_for_copying(cx: &mut TestAppContext) {
    copies_in_chinese(System::Linux, "ctrl-,", "複製版本", "已複製", cx);
}
