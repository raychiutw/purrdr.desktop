use crate::support;

use std::time::Duration;

use gpui_kit::{
    Bounds, Modifiers, MouseButton, Pixels, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext, point, px,
};
use jiff::{SignedDuration, Timestamp};
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage, Timers};
use support::{Screen, add_host};

const COPY: &str = if cfg!(target_os = "macos") {
    "cmd-c"
} else {
    "ctrl-c"
};
const CHAT: &str = "Refund retries, Idle, Studio Mac";
const OFFLINE: &str = "Offline Copy. Read ";
const LATEST: &str = "Go to the latest message";

fn reading(messages: Vec<FakeMessage>, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", messages);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, CHAT);
    screen
}

fn numbered(numbers: std::ops::Range<usize>) -> Vec<FakeMessage> {
    numbers
        .map(|number| FakeMessage::agent(&format!("m{number}"), &format!("Line {number}")))
        .collect()
}

fn line(number: usize) -> String {
    format!("Claude Code: Line {number}")
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn bounds(screen: &mut Screen, label: &str) -> Bounds<Pixels> {
    screen.look_up(label).bounds()
}

fn wheel(screen: &mut Screen, distance: f32) {
    let event = ScrollEvent {
        position: point(px(700.), px(300.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(distance))),
        ..Default::default()
    };
    let mut pointer = VisualTestContext::from_window(screen.main, screen.cx);
    pointer.simulate_event(event);
    screen.settle();
}

fn copied(screen: &mut Screen) -> Option<String> {
    let copied = screen.cx.update(|cx| cx.read_from_clipboard())?;
    copied.text()
}

#[gpui_kit::test]
fn what_i_said_is_on_the_right_and_the_agent_on_the_left(cx: &mut TestAppContext) {
    let mut screen = reading(
        vec![
            FakeMessage::user("u1", "Why?"),
            FakeMessage::agent(
                "a1",
                "Because.\n\n```rust\nfn main() {}\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |",
            ),
        ],
        cx,
    );
    let mine = bounds(&mut screen, "You: Why?");
    let agent = bounds(&mut screen, "Claude Code: Because.");
    let code = bounds(&mut screen, "Code: rust");
    let table = bounds(&mut screen, "Table");
    assert!(mine.left() > agent.right());
    assert!(mine.bottom() <= agent.top());
    assert!(agent.bottom() <= code.top());
    assert!(code.bottom() <= table.top());
    assert_eq!(agent.left(), code.left());
    let column = mine.right() - agent.left();
    assert!(column <= px(840.), "{column:?}");
    assert!(code.size.width <= column * 0.77);
}

#[gpui_kit::test]
fn a_very_long_list_is_shown_whole_and_keeps_growing(cx: &mut TestAppContext) {
    let list = |count| "- one more thing to check\n".repeat(count);
    let label = |count| format!("Claude Code: {}", list(count).trim_end());
    let mut screen = reading(vec![FakeMessage::agent("a1", &list(300))], cx);
    let before = bounds(&mut screen, &label(300)).size.height;
    assert!(before > px(300. * 16.), "{before:?}");
    let host = screen.computer.host.clone();
    host.rewrites("t1", [FakeMessage::agent("a1", &list(310))]);
    screen.settle();
    let after = bounds(&mut screen, &label(310)).size.height;
    assert!(after > before + px(10. * 16.), "{after:?}");
}

#[gpui_kit::test]
fn tool_steps_open_and_close(cx: &mut TestAppContext) {
    let mut screen = reading(
        vec![
            FakeMessage::new("a1", "assistant").calls("c1", "Read", "retry.rs"),
            FakeMessage::new("r1", "user").returned("c1", "fn retry() {}"),
            FakeMessage::new("a2", "assistant").calls("c2", "Bash", "cargo test"),
        ],
        cx,
    );
    let main = screen.main;
    let group = "Read, Bash, 2 steps";
    assert!(shows(&mut screen, group));
    assert!(!shows(&mut screen, "Read: retry.rs"));
    screen.click_label(main, group);
    assert!(shows(&mut screen, "Read: retry.rs"));
    assert!(shows(&mut screen, "Bash: cargo test"));
    assert!(shows(&mut screen, "Result: fn retry() {}"));
    screen.click_label(main, group);
    assert!(!shows(&mut screen, "Read: retry.rs"));
}

#[gpui_kit::test]
fn the_latest_message_stays_in_view_until_i_scroll_up(cx: &mut TestAppContext) {
    let mut screen = reading(numbered(0..60), cx);
    let host = screen.computer.host.clone();
    let main = screen.main;
    assert!(shows(&mut screen, &line(59)));
    assert!(!shows(&mut screen, &line(5)));
    assert!(!shows(&mut screen, LATEST));
    host.writes("t1", numbered(60..61));
    screen.settle();
    assert!(shows(&mut screen, &line(60)));

    wheel(&mut screen, 400.);
    let before = bounds(&mut screen, &line(48));
    host.writes("t1", numbered(61..70));
    screen.settle();
    assert_eq!(bounds(&mut screen, &line(48)), before);
    assert!(!shows(&mut screen, &line(69)));

    screen.click_label(main, LATEST);
    assert!(shows(&mut screen, &line(69)));
    host.writes("t1", numbered(70..71));
    screen.settle();
    assert!(shows(&mut screen, &line(70)));
}

#[gpui_kit::test]
fn earlier_messages_come_in_without_moving_what_i_read(cx: &mut TestAppContext) {
    let mut screen = reading(numbered(0..450), cx);
    assert!(shows(&mut screen, &line(449)));
    let mut seen = 445;
    while !shows(&mut screen, &line(0)) {
        let before = bounds(&mut screen, &line(seen));
        wheel(&mut screen, 240.);
        let after = bounds(&mut screen, &line(seen));
        if !shows(&mut screen, &line(0)) {
            assert_eq!(after.top() - before.top(), px(240.), "{seen}");
        }
        while seen > 0 && bounds(&mut screen, &line(seen)).top() > px(120.) {
            seen -= 1;
        }
    }
}

#[gpui_kit::test]
fn code_and_whole_messages_can_be_copied(cx: &mut TestAppContext) {
    let text = "Run this:\n\n```sh\nmake\tall\n```";
    let mut screen = reading(vec![FakeMessage::agent("a1", text)], cx);
    let main = screen.main;
    screen.click_label(main, "Copy code");
    assert_eq!(copied(&mut screen).as_deref(), Some("make\tall"));
    screen.click_label(main, "Copy message");
    assert_eq!(copied(&mut screen).as_deref(), Some(text));
}

#[gpui_kit::test]
fn the_copy_button_shows_itself_when_the_keyboard_reaches_it(cx: &mut TestAppContext) {
    let button = "Copy message";
    let mut screen = reading(vec![FakeMessage::agent("a1", "Hello")], cx);
    assert!(!screen.look_up(button).visible());
    for _ in 0..40 {
        if screen.look_up(button).focused() == Some(true) {
            break;
        }
        screen.press("tab");
    }
    assert_eq!(screen.look_up(button).focused(), Some(true));
    assert!(screen.look_up(button).visible());
    screen.press("tab");
    assert!(!screen.look_up(button).visible());
}

#[gpui_kit::test]
fn a_copy_button_goes_back_to_copying_after_a_moment(cx: &mut TestAppContext) {
    let mut screen = reading(vec![FakeMessage::agent("a1", "Hello")], cx);
    let main = screen.main;
    screen.click_label(main, "Copy message");
    assert!(shows(&mut screen, "Copied"));
    screen.cx.executor().advance_clock(Duration::from_secs(1));
    screen.click_label(main, "Copied");
    screen
        .cx
        .executor()
        .advance_clock(Duration::from_millis(1500));
    assert!(shows(&mut screen, "Copied"));
    screen.cx.executor().advance_clock(Duration::from_secs(1));
    assert!(shows(&mut screen, "Copy message"));
    assert!(!shows(&mut screen, "Copied"));
}

#[gpui_kit::test]
fn text_can_be_selected_across_messages(cx: &mut TestAppContext) {
    let mut screen = reading(
        vec![
            FakeMessage::user("u1", "First words"),
            FakeMessage::agent("a1", "Second words\n\n```\nthird words\n```"),
        ],
        cx,
    );
    let from = bounds(&mut screen, "You: First words");
    let to = bounds(&mut screen, "Code");
    let start = point(from.left() + px(13.), from.top() + px(16.));
    let end = point(to.right() - px(20.), to.bottom() - px(14.));
    let main = screen.main;
    let none = Modifiers::default();
    screen.step(main, |window, _| window.activate_window());
    let mut pointer = VisualTestContext::from_window(main, screen.cx);
    pointer.simulate_mouse_down(start, MouseButton::Left, none);
    pointer.simulate_mouse_move(end, MouseButton::Left, none);
    pointer.simulate_mouse_up(end, MouseButton::Left, none);
    screen.settle();
    screen.press(COPY);
    let copied = copied(&mut screen).unwrap_or_default();
    for words in ["First words", "Second words", "third words"] {
        assert!(copied.contains(words), "{copied}");
    }
}

#[gpui_kit::test]
fn the_keyboard_scrolls_the_messages(cx: &mut TestAppContext) {
    let mut screen = reading(numbered(0..60), cx);
    let before = bounds(&mut screen, &line(51)).top();
    screen.press("pageup");
    assert!(bounds(&mut screen, &line(51)).top() > before + px(200.));
    assert!(shows(&mut screen, LATEST));
    screen.press("pagedown");
    assert_eq!(bounds(&mut screen, &line(51)).top(), before);
    screen.press("pageup pageup end");
    assert!(shows(&mut screen, &line(59)));
    assert!(!shows(&mut screen, LATEST));
}

#[gpui_kit::test]
fn links_open_only_in_the_browser_and_only_when_safe(cx: &mut TestAppContext) {
    let text = "[docs](https://example.com/a)\n\n[local](file:///etc/hosts)";
    let mut screen = reading(vec![FakeMessage::agent("a1", text)], cx);
    let label = "Claude Code: [docs](https://example.com/a)\n\n[local](file:///etc/hosts)";
    let shown = bounds(&mut screen, label);
    let mut pointer = VisualTestContext::from_window(screen.main, screen.cx);
    let link = |bottom| point(shown.left() + px(18.), bottom);
    pointer.simulate_click(link(shown.bottom() - px(16.)), Modifiers::default());
    assert_eq!(pointer.opened_url(), None);
    pointer.simulate_click(link(shown.top() + px(16.)), Modifiers::default());
    assert_eq!(
        pointer.opened_url().as_deref(),
        Some("https://example.com/a")
    );
}

fn reads(screen: &mut Screen, start: &str) -> bool {
    let read = screen.read_by_screen_reader(screen.main);
    read.iter().any(|text| text.starts_with(start))
}

#[gpui_kit::test]
fn an_old_host_and_a_lost_connection_say_what_to_do(cx: &mut TestAppContext) {
    let mut screen = reading(numbered(0..3), cx);
    let host = screen.computer.host.clone();
    host.goes_offline();
    screen.computer.finish_retries();
    screen.settle();
    assert!(shows(&mut screen, &line(2)));
    assert!(reads(&mut screen, OFFLINE));
    host.comes_back();
    host.writes("t1", numbered(3..4));
    screen.computer.finish_retries();
    screen.settle();
    assert!(shows(&mut screen, &line(3)));
    assert!(!reads(&mut screen, OFFLINE));
}

#[gpui_kit::test]
fn a_host_that_cannot_show_conversations_says_how_to_update(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    screen.computer.host.cannot_read_conversations();
    add_host(&mut screen, "Studio Mac");
    screen
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, CHAT);
    assert!(shows(
        &mut screen,
        "Update Purrdr on this host to read chats"
    ));
    assert!(shows(&mut screen, "purrdr update"));
}

#[gpui_kit::test]
fn what_i_read_stays_in_place_while_the_host_tells_it_anew(cx: &mut TestAppContext) {
    let told = |word: &str| -> Vec<_> {
        (0..450)
            .map(|number| FakeMessage::agent(&format!("m{number}"), &format!("{word} {number}")))
            .collect()
    };
    let label = |word: &str, number: usize| format!("Claude Code: {word} {number}");
    let mut screen = reading(told("Line"), cx);
    while !shows(&mut screen, &label("Line", 100)) {
        wheel(&mut screen, 240.);
    }
    let before = bounds(&mut screen, &label("Line", 100));
    let host = screen.computer.host.clone();
    host.rewrites("t1", told("Told"));
    screen.settle();
    assert!(!shows(&mut screen, &label("Line", 100)));
    assert_eq!(bounds(&mut screen, &label("Told", 100)).top(), before.top());
}

#[gpui_kit::test]
fn closing_and_reopening_goes_back_to_where_i_was(cx: &mut TestAppContext) {
    let mut screen = reading(numbered(0..60), cx);
    wheel(&mut screen, 500.);
    let before = bounds(&mut screen, &line(45));
    let main = screen.main;
    screen.step(main, |window, _| window.remove_window());
    let saved: String = std::fs::read_to_string(screen.computer.settings_file()).expect("設定檔");
    assert!(saved.contains("\"place\"") && !saved.contains("Line "));
    let Screen { cx, computer, .. } = screen;
    let computer: Computer = computer;
    let mut screen = Screen::open_on(computer, cx);
    screen.resize(1080.);
    screen.settle();
    screen.computer.wait(Duration::from_secs(4));
    screen.settle();
    assert_eq!(bounds(&mut screen, &line(45)).top(), before.top());
}

#[gpui_kit::test]
fn what_happened_while_i_was_away_can_be_folded_with_the_keyboard(cx: &mut TestAppContext) {
    const AWAY: &str = "While you were away · 2 turns · worked 3 min";
    const LAST: &str = "Claude Code: All tests pass.";
    let at = |minutes| (Timestamp::now() + SignedDuration::from_mins(minutes)).to_string();
    let first = FakeMessage::user("u1", "Speed it up").at(&at(-5));
    let mut screen = reading(vec![first], cx);
    let main = screen.main;
    screen.leave(main);
    let host = screen.computer.host.clone();
    host.writes(
        "t1",
        [
            FakeMessage::agent("a1", "Measured it.").at(&at(2)),
            FakeMessage::agent("a2", "Fixed it.").at(&at(4)),
            FakeMessage::user("u2", "Test it").at(&at(5)),
            FakeMessage::agent("a3", "All tests pass.").at(&at(6)),
        ],
    );
    let hour = Duration::from_secs(3600);
    screen.computer.sleeps(hour, Timers::Stop);
    screen.settle();
    screen.come_back(main);
    let line = screen.look_up(AWAY);
    assert_eq!(line.expanded(), Some(true));
    assert!(shows(&mut screen, "Claude Code: Measured it."));
    for _ in 0..30 {
        screen.press("tab");
        if screen.look_up(AWAY).focused() == Some(true) {
            break;
        }
    }
    support::strike(&mut screen, "enter");
    assert_eq!(screen.look_up(AWAY).expanded(), Some(false));
    assert!(!shows(&mut screen, "Claude Code: Measured it."));
    assert!(shows(&mut screen, LAST));
    screen.click_label(main, AWAY);
    assert!(shows(&mut screen, "Claude Code: Measured it."));
    assert!(shows(&mut screen, LAST));
}

#[gpui_kit::test]
fn what_i_said_takes_the_width_it_needs_up_to_a_limit(cx: &mut TestAppContext) {
    let long = "word ".repeat(200);
    let long = long.trim_end();
    let mut screen = reading(
        vec![
            FakeMessage::user("u1", "Hi"),
            FakeMessage::user("u2", "Do the first one"),
            FakeMessage::user("u3", long),
            FakeMessage::agent("a1", "| A | B |\n|---|---|\n| 1 | 2 |"),
        ],
        cx,
    );
    screen.resize_to(1080., 1400.);
    let word = bounds(&mut screen, "You: Hi");
    let short = bounds(&mut screen, "You: Do the first one");
    assert_eq!(short.size.height, word.size.height);
    let long = bounds(&mut screen, &format!("You: {long}"));
    let widest = bounds(&mut screen, "Table").size.width;
    assert!((long.size.width - widest).abs() <= px(1.), "{long:?}");
    assert_eq!(long.right(), short.right());
}
