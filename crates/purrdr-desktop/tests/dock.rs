use crate::support;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, px, size};
use purrdr_desktop::System;
use purrdr_desktop_testing::FakeChat;
use support::{Screen, add_host, strike};

const BLOCKED: &str = "The Dock Number Isn’t Showing";

fn open_notifications(screen: &mut Screen) -> AnyWindowHandle {
    screen.press(match screen.system {
        System::Mac => "cmd-,",
        System::Windows | System::Linux => "ctrl-,",
    });
    let settings = screen.other_window().expect("設定視窗已開啟");
    let tall = size(px(720.), px(1000.));
    screen.cx.simulate_window_resize(settings, tall);
    screen.click(settings, "category-notifications");
    settings
}

fn with_one_waiting(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries").status("blocked")]);
    screen.settle();
    screen
}

#[gpui_kit::test]
fn the_dock_icon_shows_how_many_chats_to_handle_and_nothing_at_zero(cx: &mut TestAppContext) {
    let mut screen = with_one_waiting(System::Mac, cx);
    assert!(!screen.saved().state().notifies);
    assert_eq!(screen.dock.number(), Some(1));
    let host = screen.computer.host.clone();
    let waiting = |tab, name| FakeChat::new(tab, name).status("blocked");
    host.shows([
        waiting("t1", "Refund retries"),
        waiting("t2", "Release notes"),
    ]);
    screen.settle();
    assert_eq!(screen.dock.number(), Some(2));
    host.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    screen.settle();
    assert_eq!(screen.dock.number(), None);
}

#[gpui_kit::test]
fn the_dock_number_can_be_turned_off_with_the_keyboard_and_stays_off(cx: &mut TestAppContext) {
    let mut screen = with_one_waiting(System::Mac, cx);
    let settings = open_notifications(&mut screen);
    assert!(screen.shows(settings, "Show number on Dock icon"));
    for _ in 0..20 {
        screen.press("tab");
        if screen.find(settings, "show-dock-number").focused() == Some(true) {
            break;
        }
    }
    strike(&mut screen, "space");
    assert_eq!(screen.dock.number(), None);
    assert!(screen.saved().state().dock_number_hidden);
    screen.click(settings, "show-dock-number");
    assert_eq!(screen.dock.number(), Some(1));
    assert!(!screen.saved().state().dock_number_hidden);
}

fn has_a_dock_number(system: System, cx: &mut TestAppContext) -> bool {
    let mut screen = with_one_waiting(system, cx);
    let settings = open_notifications(&mut screen);
    let has_switch = screen.step(settings, |window, _| {
        window.try_find("show-dock-number").is_some()
    });
    assert_eq!(screen.dock.number().is_some(), has_switch);
    has_switch
}

#[gpui_kit::test]
fn a_mac_has_a_dock_number(cx: &mut TestAppContext) {
    assert!(has_a_dock_number(System::Mac, cx));
}

#[gpui_kit::test]
fn windows_has_no_dock_number(cx: &mut TestAppContext) {
    assert!(!has_a_dock_number(System::Windows, cx));
}

#[gpui_kit::test]
fn linux_has_no_dock_number(cx: &mut TestAppContext) {
    assert!(!has_a_dock_number(System::Linux, cx));
}

#[gpui_kit::test]
fn a_number_the_mac_keeps_off_the_icon_is_explained(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.notices.dock_number_is_blocked(true);
    let settings = open_notifications(&mut screen);
    assert!(screen.shows(settings, BLOCKED));
    screen.click(settings, "open-badge-settings");
    assert_eq!(screen.notices.times_settings_opened(), 1);
    screen.click(settings, "show-dock-number");
    assert!(!screen.shows(settings, BLOCKED));
    screen.click(settings, "show-dock-number");
    assert!(screen.shows(settings, BLOCKED));
    assert_eq!(screen.notices.times_asked(), 0);
}

#[gpui_kit::test]
fn a_mac_looks_its_permission_up_at_the_start_without_asking(cx: &mut TestAppContext) {
    let screen = Screen::open_as(System::Mac, cx);
    assert!(screen.notices.times_looked_up() > 0);
    assert_eq!(screen.notices.times_asked(), 0);
}
