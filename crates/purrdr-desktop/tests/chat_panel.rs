mod support;

use gpui_kit::{Modifiers, MouseButton, TestAppContext, point, px};
use purrdr_desktop::System;
use purrdr_desktop_testing::{FakeChat, FakeMessage};
use support::{Screen, add_host};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const OTHER: &str = "Release notes, Idle, Studio Mac";
const COMPOSER: &str = "Message Claude Code";
const PANEL: &str = "chat-panel";
const TOGGLE: &str = "toggle-chat-panel";

fn talking(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1180.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Why do refunds fail?")]);
    host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, CHAT);
    screen
}

fn press_at(screen: &mut Screen, x: f32, y: f32) {
    let main = screen.main;
    let at = point(px(x), px(y));
    let mut window = gpui_kit::VisualTestContext::from_window(main, screen.cx);
    window.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    window.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    screen.settle();
}

#[gpui_kit::test]
fn the_button_the_menu_and_the_shortcut_open_and_close_the_panel(cx: &mut TestAppContext) {
    let mut screen = talking(System::Mac, cx);
    let main = screen.main;
    assert!(!screen.has(main, PANEL));
    screen.click(main, TOGGLE);
    assert!(screen.has(main, PANEL));
    assert!(screen.shows(main, "Hide Chat Panel"));
    screen.choose("Hide Chat Panel");
    assert!(!screen.has(main, PANEL));
    screen.choose("Show Chat Panel");
    assert!(screen.has(main, PANEL));
    screen.press("alt-cmd-i");
    assert!(!screen.has(main, PANEL));
    assert!(!screen.saved().state().panel_is_open());
}

#[gpui_kit::test]
fn other_systems_use_their_own_shortcut(cx: &mut TestAppContext) {
    let mut screen = talking(System::Windows, cx);
    let main = screen.main;
    screen.press("ctrl-shift-i");
    assert!(screen.has(main, PANEL));
    screen.press("ctrl-shift-i");
    assert!(!screen.has(main, PANEL));
}

#[gpui_kit::test]
fn the_panel_takes_the_right_side_and_leaves_the_conversation(cx: &mut TestAppContext) {
    let mut screen = talking(System::Mac, cx);
    let main = screen.main;
    let before = screen.find(main, "messages").bounds();
    screen.click(main, TOGGLE);
    let panel = screen.find(main, PANEL).bounds();
    let messages = screen.find(main, "messages").bounds();
    assert_eq!(panel.right(), px(1180.));
    assert_eq!(panel.size.width, px(300.));
    assert!(messages.right() <= panel.left());
    assert!(before.right() > panel.left());
    let title = screen.find(main, "chat-title").bounds();
    assert!(title.right() <= panel.left());
    let toggle = screen.find(main, TOGGLE).bounds();
    assert!(toggle.left() >= panel.left() && toggle.right() <= panel.right());
}

#[gpui_kit::test]
fn a_window_too_narrow_is_covered_until_escape(cx: &mut TestAppContext) {
    let mut screen = talking(System::Mac, cx);
    let main = screen.main;
    screen.resize(900.);
    let before = screen.find(main, "messages").bounds();
    screen.click(main, TOGGLE);
    let panel = screen.find(main, PANEL).bounds();
    assert_eq!(panel.right(), px(900.));
    assert_eq!(screen.find(main, "messages").bounds(), before);
    screen.press("escape");
    assert!(!screen.has(main, PANEL));
    screen.cx.simulate_input(main, "Hello");
    screen.settle();
    let written = screen.look_up(COMPOSER);
    assert_eq!(written.value(), Some("Hello"));
}

#[gpui_kit::test]
fn pressing_outside_closes_only_a_panel_that_covers(cx: &mut TestAppContext) {
    let mut screen = talking(System::Mac, cx);
    let main = screen.main;
    screen.click(main, TOGGLE);
    press_at(&mut screen, 500., 300.);
    assert!(screen.has(main, PANEL));
    screen.press("escape");
    assert!(screen.has(main, PANEL));

    screen.resize(900.);
    assert!(screen.has(main, PANEL));
    press_at(&mut screen, 800., 400.);
    assert!(screen.has(main, PANEL));
    press_at(&mut screen, 400., 300.);
    assert!(!screen.has(main, PANEL));

    screen.click(main, TOGGLE);
    assert!(screen.has(main, PANEL));
    screen.click(main, TOGGLE);
    assert!(!screen.has(main, PANEL));

    screen.click(main, TOGGLE);
    screen.click_label(main, OTHER);
    assert!(!screen.has(main, PANEL));
    assert!(screen.find(main, "chat-title").label() == Some("Release notes"));
}

#[gpui_kit::test]
fn pressing_the_sidebar_closes_a_covering_panel_on_windows(cx: &mut TestAppContext) {
    let mut screen = talking(System::Windows, cx);
    let main = screen.main;
    screen.resize(900.);
    screen.click(main, TOGGLE);
    press_at(&mut screen, 200., 10.);
    assert!(screen.has(main, PANEL));
    screen.click_label(main, OTHER);
    assert!(!screen.has(main, PANEL));
    assert_eq!(
        screen.find(main, "chat-title").label(),
        Some("Release notes")
    );
}

#[gpui_kit::test]
fn a_list_in_one_column_has_no_panel(cx: &mut TestAppContext) {
    let mut screen = talking(System::Mac, cx);
    let main = screen.main;
    screen.click(main, TOGGLE);
    screen.resize(560.);
    assert!(screen.has(main, PANEL));
    screen.press("escape");
    screen.click(main, "toggle-sidebar");
    assert!(!screen.has(main, TOGGLE));
    assert!(!screen.has(main, PANEL));
}

#[gpui_kit::test]
fn the_keyboard_goes_from_the_conversation_to_the_panel_and_back(cx: &mut TestAppContext) {
    let mut screen = talking(System::Mac, cx);
    let main = screen.main;
    screen.click(main, TOGGLE);
    let in_panel = |screen: &mut Screen| screen.find(main, PANEL).focused() == Some(true);
    let mut steps = 0;
    while !in_panel(&mut screen) {
        screen.press("tab");
        steps += 1;
        assert!(steps < 40, "Tab 到不了面板");
    }
    for _ in 0..steps {
        screen.press("shift-tab");
    }
    assert!(!in_panel(&mut screen));
}

#[gpui_kit::test]
fn the_todos_show_what_is_done(cx: &mut TestAppContext) {
    let mut screen = talking(System::Mac, cx);
    let main = screen.main;
    screen.click(main, TOGGLE);
    assert!(!screen.has(main, "todos"));
    let host = screen.computer.host.clone();
    host.lists_todos(
        "t1",
        [
            ("Find where dates are written", "completed"),
            ("Run all tests", "in_progress"),
            ("Update the docs", "pending"),
        ],
    );
    screen.settle();
    assert!(screen.has(main, "todos"));
    assert!(screen.shows(main, "1 of 3 done"));
    for told in [
        "Find where dates are written, Completed",
        "Run all tests, In progress",
        "Update the docs, Not done",
    ] {
        assert!(screen.shows(main, told), "{told}");
    }
    screen.click_label(main, OTHER);
    assert!(!screen.has(main, "todos"));
}

#[gpui_kit::test]
fn a_panel_that_begins_to_cover_takes_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = talking(System::Mac, cx);
    let main = screen.main;
    screen.click(main, TOGGLE);
    screen.cx.simulate_input(main, "Hello");
    screen.settle();
    screen.resize(900.);
    assert!(screen.has(main, PANEL));
    screen.press("escape");
    assert!(!screen.has(main, PANEL));
    let written = screen.look_up(COMPOSER);
    assert_eq!(written.value(), Some("Hello"));
}
