use crate::support;

use std::time::Duration;

use gpui_kit::{
    ClipboardItem, Modifiers, MouseButton, Pixels, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext, point, px,
};
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, FakeMessage};
use support::{Screen, add_host, type_text};

const TERMINAL: &str = "terminal";
const REFUNDS: &str = "Refund retries, Idle, Studio Mac";
const NOTES: &str = "Release notes, Idle, Studio Mac";
const STEPS: &str = "Read, 1 step";
const STEP: &str = "Read: retry.rs";
const TOGGLE: &str = keys("ctrl-cmd-t", "ctrl-shift-t");
const COPY: &str = keys("cmd-c", "ctrl-shift-c");
const COPY_OUTSIDE: &str = keys("cmd-c", "ctrl-c");
const SEARCH: &str = keys("alt-cmd-f", "ctrl-shift-f");

const fn keys(macos: &'static str, others: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        macos
    } else {
        others
    }
}

fn numbered(numbers: std::ops::Range<usize>) -> impl Iterator<Item = FakeMessage> {
    numbers.map(|number| FakeMessage::agent(&format!("m{number}"), &format!("Line {number}")))
}

fn line(number: usize) -> String {
    format!("Claude Code: Line {number}")
}

fn reading(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    let steps = FakeMessage::new("s1", "assistant").calls("c1", "Read", "retry.rs");
    let messages = numbered(0..45).chain([steps]).chain(numbered(45..60));
    host.writes("t1", messages);
    host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes").workspace("docs"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, REFUNDS);
    screen
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn top(screen: &mut Screen, number: usize) -> Pixels {
    screen.look_up(&line(number)).bounds().top()
}

fn pages(host: &FakeHost) -> Vec<String> {
    let scrolled = host.terminal().scrolled();
    let words = scrolled.iter().map(|asked| asked.split(' ').take(2));
    words
        .map(|words| words.collect::<Vec<_>>().join(" "))
        .collect()
}

fn scroll_up(screen: &mut Screen) {
    let event = ScrollEvent {
        position: point(px(400.), px(300.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(500.))),
        ..Default::default()
    };
    let mut pointer = VisualTestContext::from_window(screen.main, screen.cx);
    pointer.simulate_event(event);
    screen.settle();
}

#[gpui_kit::test]
fn the_conversation_is_as_i_left_it_after_a_look_at_the_terminal(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    let main = screen.main;
    scroll_up(&mut screen);
    screen.click_label(main, STEPS);
    assert!(shows(&mut screen, STEP));
    let before = top(&mut screen, 44);
    let host = screen.computer.host.clone();
    assert_eq!(host.times_read(), 1);

    screen.press(TOGGLE);
    assert!(host.terminal().is_open());
    assert!(!shows(&mut screen, &line(44)));
    host.writes("t1", numbered(60..63));
    screen.settle();
    screen.press(TOGGLE);
    assert!(!host.terminal().is_open());
    assert_eq!(top(&mut screen, 44), before);
    assert!(shows(&mut screen, STEP));
    assert_eq!(host.times_read(), 1);
    screen.press("end");
    assert!(shows(&mut screen, &line(62)));
}

#[gpui_kit::test]
fn closing_from_the_terminal_keeps_the_place_in_the_conversation(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    scroll_up(&mut screen);
    let before = top(&mut screen, 44);
    screen.press(TOGGLE);
    let main = screen.main;
    screen.step(main, |window, _| window.remove_window());
    assert!(!screen.computer.host.terminal().is_open());
    let Screen { cx, computer, .. } = screen;
    let computer: Computer = computer;
    let mut screen = Screen::open_on(computer, cx);
    screen.resize(1080.);
    screen.settle();
    screen.computer.wait(Duration::from_secs(4));
    screen.settle();
    assert_eq!(top(&mut screen, 44), before);
}

#[gpui_kit::test]
fn keys_reach_only_what_is_in_view(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    scroll_up(&mut screen);
    let before = top(&mut screen, 44);

    screen.press(TOGGLE);
    screen.press("pageup pagedown end");
    assert_eq!(pages(&host), ["page_key up", "page_key down"]);
    assert_eq!(host.terminal().take_typed(), "\x1b[F");
    screen.press(TOGGLE);
    assert_eq!(top(&mut screen, 44), before);

    screen.press(TOGGLE);
    screen.press(SEARCH);
    screen.press("pageup pagedown pageup");
    assert_eq!(pages(&host), ["page_key up", "page_key down"]);
    screen.click(main, TERMINAL);
    screen.press(TOGGLE);
    assert_eq!(top(&mut screen, 44), before);
    screen.press("pageup");
    assert_eq!(pages(&host), ["page_key up", "page_key down"]);
    assert!(!shows(&mut screen, &line(59)) && !shows(&mut screen, &line(44)));
    screen.press("end");
    assert!(shows(&mut screen, &line(59)));
}

#[gpui_kit::test]
fn a_narrow_window_does_not_scroll_the_conversation_behind_the_list(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    let main = screen.main;
    screen.resize(500.);
    scroll_up(&mut screen);
    let before = top(&mut screen, 44);
    screen.click(main, "toggle-sidebar");
    screen.press("pageup");
    screen.click_label(main, REFUNDS);
    assert_eq!(top(&mut screen, 44), before);
}

#[gpui_kit::test]
fn copying_in_the_terminal_leaves_the_hidden_selection_alone(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    let main = screen.main;
    let words = screen.look_up(&line(58)).bounds();
    let from = point(words.left() + px(13.), words.center().y);
    let to = point(words.right() - px(13.), words.center().y);
    let none = Modifiers::default();
    let mut pointer = VisualTestContext::from_window(main, screen.cx);
    pointer.simulate_mouse_down(from, MouseButton::Left, none);
    pointer.simulate_mouse_move(to, MouseButton::Left, none);
    pointer.simulate_mouse_up(to, MouseButton::Left, none);
    screen.settle();
    let clipboard = |screen: &Screen| {
        let item = screen.cx.read_from_clipboard();
        item.and_then(|item| item.text())
    };
    screen.press(COPY_OUTSIDE);
    assert_eq!(clipboard(&screen).as_deref(), Some("Line 58"));

    let mine = ClipboardItem::new_string("mine".into());
    screen.cx.update(|cx| cx.write_to_clipboard(mine));
    screen.press(TOGGLE);
    screen.press(COPY);
    assert_eq!(clipboard(&screen).as_deref(), Some("mine"));
    screen.press(SEARCH);
    screen.press(COPY_OUTSIDE);
    assert_eq!(clipboard(&screen).as_deref(), Some("mine"));
}

#[gpui_kit::test]
fn the_keyboard_follows_what_is_in_view(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    screen.press(TOGGLE);
    type_text(&mut screen, "a");
    assert_eq!(host.terminal().take_typed(), "a");
    screen.press(TOGGLE);
    type_text(&mut screen, "b");
    screen.press("down");
    assert_eq!(host.terminal().typed(), "");
    assert!(!host.terminal().is_open());
    assert_eq!(screen.look_up(REFUNDS).selected(), Some(true));

    screen.click(main, "show-terminal");
    screen.click(main, "show-conversation");
    screen.press("down");
    assert_eq!(screen.look_up(REFUNDS).selected(), Some(true));

    screen.click(main, "show-terminal");
    screen.click_label(main, NOTES);
    assert!(!host.terminal().is_open());
    type_text(&mut screen, "c");
    assert_eq!(host.terminal().typed(), "");
}

#[gpui_kit::test]
fn a_lost_connection_is_said_once(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    let main = screen.main;
    screen.press(TOGGLE);
    screen.computer.host.goes_offline();
    screen.computer.finish_retries();
    screen.settle();
    let terminal = "The connection was lost. Reconnecting… What you type now isn’t sent.";
    assert!(shows(&mut screen, terminal));
    assert!(!screen.has(main, "conversation-banner"));
    screen.press(TOGGLE);
    assert!(!shows(&mut screen, terminal));
    let banner = screen.find(main, "conversation-banner");
    let told = banner.label().unwrap_or_default();
    assert!(told.starts_with("Offline Copy. Read "), "{told}");
}
