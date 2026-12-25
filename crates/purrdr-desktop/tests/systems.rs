mod support;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Decorations, TestAppContext, Tiling, px};
use purrdr_desktop::System;
use purrdr_desktop_testing::FakeChat;
use support::{Screen, add_host};

const CHAT: &str = "Refund retries, Idle, Studio Mac · payments";

fn first_button(system: System, cx: &mut TestAppContext) -> (&'static str, f32) {
    let mut screen = Screen::open_as(system, cx);
    let main = screen.main;
    screen.resize(1080.);
    screen.click(main, "toggle-sidebar");
    let menu = screen.step(main, |window, _| window.try_find("menu"));
    let toggle = screen.find(main, "toggle-sidebar");
    let (name, first) = menu.map_or(("toggle-sidebar", toggle), |menu| ("menu", menu));
    (name, first.bounds().left().as_f32())
}

fn has_menu_bar(cx: &mut TestAppContext) -> bool {
    let menus = cx.update(|cx| cx.get_menus());
    menus.is_some_and(|menus| !menus.is_empty())
}

#[gpui_kit::test]
fn a_mac_has_a_menu_bar_and_leaves_room_for_the_window_buttons(cx: &mut TestAppContext) {
    assert_eq!(first_button(System::Mac, cx), ("toggle-sidebar", 80.));
    assert!(has_menu_bar(cx));
}

#[gpui_kit::test]
fn windows_has_its_menu_first_in_the_window(cx: &mut TestAppContext) {
    assert_eq!(first_button(System::Windows, cx), ("menu", 8.));
    assert!(!has_menu_bar(cx));
}

#[gpui_kit::test]
fn linux_has_its_menu_first_in_the_window(cx: &mut TestAppContext) {
    assert_eq!(first_button(System::Linux, cx), ("menu", 8.));
    assert!(!has_menu_bar(cx));
}

fn settings_have_a_close_button(system: System, keys: &str, cx: &mut TestAppContext) -> bool {
    let mut screen = Screen::open_as(system, cx);
    screen.press(keys);
    let settings = screen.other_window().expect("設定視窗已開啟");
    let close = screen.step(settings, |window, _| {
        window.try_find("close-settings").is_some()
    });
    if close {
        screen.click(settings, "close-settings");
        assert!(screen.other_window().is_none());
    }
    close
}

#[gpui_kit::test]
fn a_mac_closes_settings_with_its_own_button(cx: &mut TestAppContext) {
    assert!(!settings_have_a_close_button(System::Mac, "cmd-,", cx));
}

#[gpui_kit::test]
fn windows_shows_a_close_button_in_settings(cx: &mut TestAppContext) {
    assert!(settings_have_a_close_button(System::Windows, "ctrl-,", cx));
}

#[gpui_kit::test]
fn linux_leaves_closing_settings_to_a_system_frame(cx: &mut TestAppContext) {
    assert!(!settings_have_a_close_button(System::Linux, "ctrl-,", cx));
}

fn sent_with_alt(system: System, cx: &mut TestAppContext) -> String {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, CHAT);
    screen.click(main, "show-terminal");
    screen.press("alt-7->|");
    host.terminal().take_typed()
}

#[gpui_kit::test]
fn option_types_symbols_on_a_mac(cx: &mut TestAppContext) {
    assert_eq!(sent_with_alt(System::Mac, cx), "|");
}

#[gpui_kit::test]
fn alt_goes_to_the_terminal_on_windows(cx: &mut TestAppContext) {
    assert_eq!(sent_with_alt(System::Windows, cx), "\x1b|");
}

#[gpui_kit::test]
fn alt_goes_to_the_terminal_on_linux(cx: &mut TestAppContext) {
    assert_eq!(sent_with_alt(System::Linux, cx), "\x1b|");
}

#[test]
fn each_system_keeps_its_habits() {
    let ours = Decorations::Client {
        tiling: Tiling::default(),
    };
    for (system, quits, maximizes, closes, closes_in_our_frame, start) in [
        (System::Mac, false, false, false, false, 80.),
        (System::Windows, true, true, true, true, 8.),
        (System::Linux, true, true, false, true, 8.),
    ] {
        let habits = system.habits();
        assert_eq!(habits.quits_with_main_window, quits, "{system:?}");
        assert_eq!(habits.keeps_maximized, maximizes, "{system:?}");
        let closing = [Decorations::Server, ours].map(|frame| habits.draws_close(frame));
        assert_eq!(closing, [closes, closes_in_our_frame], "{system:?}");
        assert_eq!(habits.title_bar_start, px(start), "{system:?}");
    }
}
