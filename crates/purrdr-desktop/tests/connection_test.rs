use crate::support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Certificate, Computer};
use support::{ADD_HOST, Notices, SELECT_ALL, Screen, open_tall_hosts, type_text};

const STUDIO: &str = "studio.example";

fn over_https(cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer
        .host
        .answers_at(&format!("https://{STUDIO}"), Certificate::Trusted);
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    screen.click(main, "enter-address");
    type_text(&mut screen, STUDIO);
    screen.press("enter");
    type_text(&mut screen, "K7QM-2XPA");
    screen.press("enter");
    screen.computer.host.approve();
    screen.computer.wait(Duration::from_secs(3));
    screen.settle();
    screen.press(SELECT_ALL);
    type_text(&mut screen, "Studio Mac");
    screen.click(main, "show-chats");
    screen.click(main, "not-now");
    let settings = open_tall_hosts(&mut screen);
    screen.click_label(settings, "Studio Mac");
    (screen, settings)
}

fn is_silent(screen: &Screen, is_silent: bool) {
    let address = format!("https://{STUDIO}");
    screen.computer.host.is_silent_at(&address, is_silent);
}

fn is_reachable(screen: &Screen, is_reachable: bool) {
    let address = format!("https://{STUDIO}");
    screen.computer.host.is_reachable_at(&address, is_reachable);
}

fn assert_told(screen: &mut Screen, settings: AnyWindowHandle, title: &str) {
    assert!(screen.times_read(settings, title) > 0, "{title}");
}

fn copied(screen: &mut Screen) -> String {
    let item = screen.cx.update(|cx| cx.read_from_clipboard());
    item.and_then(|item| item.text()).expect("拷貝的文字")
}

#[gpui_kit::test]
fn everything_that_works_is_listed_and_escape_closes_it(cx: &mut TestAppContext) {
    let (mut screen, settings) = over_https(cx);
    screen.click(settings, "test-connection");
    assert_told(&mut screen, settings, "Everything Works");
    assert!(screen.shows(settings, "HTTPS · studio.example"));
    for part in [
        "This computer",
        "Connection to the host",
        "Purrdr’s link to the host",
        "Purrdr on the host",
        "Your coding agents",
    ] {
        assert!(screen.shows(settings, &format!("{part}, OK")), "{part}");
    }
    screen.press("escape");
    assert!(!screen.has(settings, "link-parts"));
    screen.click(settings, "test-connection");
    screen.click(settings, "finish-test");
    assert!(!screen.has(settings, "link-parts"));
}

#[gpui_kit::test]
fn what_is_wrong_is_told_with_what_to_do_and_tested_again_with_enter(cx: &mut TestAppContext) {
    let (mut screen, settings) = over_https(cx);
    is_reachable(&screen, false);
    screen.click(settings, "test-connection");
    assert_told(&mut screen, settings, "The Host Didn’t Answer");
    assert!(screen.shows(settings, "Purrdr’s link to the host, Problem"));
    assert!(screen.shows(settings, "Purrdr on the host, Not tested"));
    let next =
        "Run this on the host to see where Purrdr is, then enter it in this host’s settings.";
    assert!(screen.shows(settings, next));
    screen.click(settings, "command-to-fix");
    assert_eq!(copied(&mut screen), "purrdr status");
    is_reachable(&screen, true);
    screen.click(settings, "test-again");
    assert_told(&mut screen, settings, "Everything Works");
    is_reachable(&screen, false);
    screen.press("enter");
    assert_told(&mut screen, settings, "The Host Didn’t Answer");
}

#[gpui_kit::test]
fn testing_shows_where_it_is_and_can_be_cancelled(cx: &mut TestAppContext) {
    let (mut screen, settings) = over_https(cx);
    is_silent(&screen, true);
    screen.click(settings, "test-connection");
    assert_told(&mut screen, settings, "Testing HTTPS");
    assert!(screen.shows(settings, "Connection to the host, Testing"));
    assert!(!screen.has(settings, "copy-result"));
    assert!(!screen.has(settings, "test-again"));
    screen.press("enter");
    assert_told(&mut screen, settings, "Testing HTTPS");
    screen.click(settings, "cancel-test");
    assert!(!screen.has(settings, "link-parts"));
    screen.computer.wait(Duration::from_secs(90));
    screen.settle();
    assert!(!screen.has(settings, "link-parts"));
}

#[gpui_kit::test]
fn the_result_is_copied_without_the_address(cx: &mut TestAppContext) {
    let (mut screen, settings) = over_https(cx);
    is_reachable(&screen, false);
    screen.click(settings, "test-connection");
    screen.click(settings, "copy-result");
    assert!(screen.shows(settings, "Copied"));
    let told = copied(&mut screen);
    assert!(told.starts_with("Purrdr connection test · "), "{told}");
    assert!(told.contains("Purrdr’s link to the host: Problem (The Host Didn’t Answer)"));
    assert!(!told.contains("studio"), "{told}");
}

#[gpui_kit::test]
fn closing_the_window_ends_the_test(cx: &mut TestAppContext) {
    let (mut screen, settings) = over_https(cx);
    is_silent(&screen, true);
    screen.click(settings, "test-connection");
    screen.step(settings, |window, _| window.remove_window());
    let settings = open_tall_hosts(&mut screen);
    assert!(!screen.has(settings, "link-parts"));
}

#[gpui_kit::test]
fn a_relay_connection_that_is_offline_is_tested_in_chinese(cx: &mut TestAppContext) {
    let language = LanguageChoice::Fixed(Language::TraditionalChinese);
    let computer = Computer::new();
    let mut desktop = computer.open("en-US");
    desktop.apply(Action::ChooseLanguage(language));
    drop(desktop);
    let mut screen = Screen::open_with(computer, System::Windows, Notices::default(), cx);
    support::add_host(&mut screen, "Studio Mac");
    let settings = support::open_host_page(&mut screen);
    screen.computer.host.goes_offline();
    screen.settle();
    screen.click_label(settings, "測試連線");
    assert_told(&mut screen, settings, "主機沒有上線");
    assert!(screen.shows(settings, "中繼上的主機, 有問題"));
    let next = "確認主機沒有睡眠，而且連得上網路。再到主機上執行：";
    assert!(screen.shows(settings, next));
}
