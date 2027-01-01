use crate::support;

use std::time::Duration;

use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    Bounds, ElementId, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, point, px,
};
use purrdr_desktop::System;
use purrdr_desktop_core::Viewer;
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage};
use support::{Notices, Screen, add_host, in_chinese, strike, tab_until, type_text};

const FIELD: &str = "Message Claude Code";
const REFUNDS: &str = "Refund retries, Idle, Studio Mac";
const NOTES: &str = "Release notes, Idle, Studio Mac";
const SAID: &str = "Claude Code: I changed the format";
const REPLY: &str = "Reply to Whole Message";
const REPLY_TO_PART: &str = "Reply to Selected Text";
const PART: &str = "Reply to Part of Message…";
const QUOTED: &str = "Reply to Claude Code: I changed the format";
const NEXT: &str = "Improve the settings page";
const FIRST_LINE: ElementId = ElementId::Integer(0);

fn talking(screen: &mut Screen) {
    screen.resize(1080.);
    add_host(screen, "Studio Mac");
    let host = screen.computer.host.clone();
    let messages = [
        FakeMessage::user("u1", "Make it faster"),
        FakeMessage::agent("a1", "I changed the format"),
    ];
    host.writes("t1", messages);
    host.writes("t2", [FakeMessage::agent("n1", "Shipped.")]);
    host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, REFUNDS);
}

fn suggesting(cx: &mut TestAppContext) -> Screen<'_> {
    let computer = Computer::new();
    computer.host.agent().suggests(Some(NEXT));
    let mut screen = Screen::open_on(computer, cx);
    talking(&mut screen);
    screen.settle();
    screen
}

fn write_here(screen: &mut Screen) {
    let main = screen.main;
    let input = screen
        .cx
        .update(|cx| purrdr_desktop::composer_input(&Viewer::Main, cx));
    let id = ("input", input.expect("有輸入框").entity_id());
    screen.click(main, id);
}

fn draft(screen: &mut Screen) -> String {
    let field = screen.look_up(FIELD);
    field.value().unwrap_or_default().to_owned()
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn bounds(screen: &mut Screen, label: &str) -> Bounds<Pixels> {
    screen.look_up(label).bounds()
}

fn select_the_last_word(screen: &mut Screen) {
    let said = bounds(screen, SAID);
    let end = point(said.right() - px(16.), said.center().y);
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    let mut pointer = VisualTestContext::from_window(main, screen.cx);
    for _ in 0..2 {
        pointer.simulate_mouse_down(end, MouseButton::Left, Modifiers::default());
        pointer.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    }
    pointer.simulate_mouse_down(end, MouseButton::Left, Modifiers::default());
    let start = point(end.x - px(30.), end.y);
    pointer.simulate_mouse_move(start, MouseButton::Left, Modifiers::default());
    pointer.simulate_mouse_up(start, MouseButton::Left, Modifiers::default());
    screen.settle();
}

fn a_whole_message_is_quoted(mut screen: Screen) {
    talking(&mut screen);
    let main = screen.main;
    screen.right_click_label(main, SAID);
    match screen.system {
        System::Mac => screen.pick(main, REPLY),
        System::Windows | System::Linux => screen.step(main, |window, cx| {
            window.within("popup-menu").click(FIRST_LINE, cx);
        }),
    }
    assert!(shows(&mut screen, QUOTED));
    type_text(&mut screen, "Why?");
    assert_eq!(draft(&mut screen), "Why?");
    let quote = bounds(&mut screen, QUOTED);
    assert!(quote.bottom() <= bounds(&mut screen, FIELD).top());

    screen.click_label(main, NOTES);
    assert!(!shows(&mut screen, QUOTED));
    screen.click_label(main, REFUNDS);
    assert!(shows(&mut screen, QUOTED));

    screen.press("enter");
    let prompts = screen.computer.host.agent().prompts();
    assert_eq!(prompts, ["> I changed the format\n\nWhy?"]);
    assert!(!shows(&mut screen, QUOTED));
}

#[gpui_kit::test]
fn a_whole_message_is_quoted_from_the_menu_on_macos(cx: &mut TestAppContext) {
    a_whole_message_is_quoted(Screen::open_as(System::Mac, cx));
}

#[gpui_kit::test]
fn a_whole_message_is_quoted_from_the_menu_on_windows(cx: &mut TestAppContext) {
    a_whole_message_is_quoted(Screen::open_as(System::Windows, cx));
}

#[gpui_kit::test]
fn only_the_selected_words_are_quoted(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    talking(&mut screen);
    select_the_last_word(&mut screen);
    let main = screen.main;
    screen.right_click_label(main, SAID);
    screen.pick(main, "Copy");
    let copied = screen.cx.read_from_clipboard().and_then(|item| item.text());
    let copied = copied.expect("選取的文字");
    let copied = copied.trim();
    assert!(
        "I changed the format".contains(copied) && copied.len() < 20,
        "{copied}"
    );

    screen.right_click_label(main, SAID);
    screen.pick(main, REPLY_TO_PART);
    assert!(shows(
        &mut screen,
        &format!("Reply to Claude Code: {copied}")
    ));
}

#[gpui_kit::test]
fn the_menu_leaves_out_what_needs_a_selection(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Windows, cx);
    talking(&mut screen);
    let main = screen.main;
    screen.right_click_label(main, SAID);
    let first = screen.step(main, |window, _| {
        window.within("popup-menu").find(FIRST_LINE)
    });
    assert_eq!(first.label(), Some(REPLY));
    assert!(!shows(&mut screen, REPLY_TO_PART));
    screen.pick(main, "Copy Whole Message");
    let copied = screen.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("I changed the format"));
}

#[gpui_kit::test]
fn a_message_is_quoted_and_the_quote_removed_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    talking(&mut screen);
    let reaches = |screen: &mut Screen, label: &str| {
        for _ in 0..40 {
            if shows(screen, label) && screen.look_up(label).focused() == Some(true) {
                return;
            }
            screen.press("tab");
        }
        panic!("Tab 到不了 {label}");
    };
    assert!(!screen.look_up(REPLY).visible());
    reaches(&mut screen, REPLY);
    assert!(screen.look_up(REPLY).visible());
    strike(&mut screen, "enter");
    assert!(shows(&mut screen, QUOTED));
    assert_eq!(screen.look_up(FIELD).focused(), Some(true));

    reaches(&mut screen, "Remove Quote");
    strike(&mut screen, "enter");
    assert!(!shows(&mut screen, QUOTED));
}

#[gpui_kit::test]
fn a_suggestion_is_filled_in_with_one_click(cx: &mut TestAppContext) {
    let mut screen = suggesting(cx);
    let main = screen.main;
    let label = format!("Suggestion: {NEXT}, Fill In");
    assert!(bounds(&mut screen, &label).bottom() <= bounds(&mut screen, FIELD).top());
    screen.click_label(main, &label);
    assert_eq!(draft(&mut screen), NEXT);
    assert!(!shows(&mut screen, &label));
    assert!(screen.computer.host.agent().prompts().is_empty());
    type_text(&mut screen, " now");
    assert_eq!(draft(&mut screen), format!("{NEXT} now"));
}

#[gpui_kit::test]
fn tab_fills_in_a_suggestion_and_otherwise_moves_on(cx: &mut TestAppContext) {
    let mut screen = suggesting(cx);
    write_here(&mut screen);
    screen.press("tab");
    assert_eq!(draft(&mut screen), NEXT);
    assert_eq!(screen.look_up(FIELD).focused(), Some(true));
    screen.press("tab");
    assert_eq!(draft(&mut screen), NEXT);
    assert_ne!(screen.look_up(FIELD).focused(), Some(true));
}

#[gpui_kit::test]
fn typing_puts_the_suggestion_away(cx: &mut TestAppContext) {
    let mut screen = suggesting(cx);
    let label = format!("Suggestion: {NEXT}, Fill In");
    assert!(shows(&mut screen, &label));
    write_here(&mut screen);
    type_text(&mut screen, "M");
    assert!(!shows(&mut screen, &label));
    assert_eq!(draft(&mut screen), "M");
}

fn opens_part_of_the_message(screen: &mut Screen, button: &str) {
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    let is_there = tab_until(screen, main, |window| {
        let button = window.try_find_by_label(button);
        button.is_some_and(|button| button.focused() == Some(true))
    });
    assert!(is_there, "Tab 到不了 {button}");
    assert!(screen.look_up(button).visible());
    strike(screen, "enter");
}

fn part_of_a_message_is_quoted_with_the_keyboard(mut screen: Screen) {
    talking(&mut screen);
    let main = screen.main;
    assert!(!screen.look_up(PART).visible());
    opens_part_of_the_message(&mut screen, PART);
    let whole = screen.look_up("Message Text");
    assert_eq!(whole.focused(), Some(true));
    assert_eq!(whole.value(), Some("I changed the format"));
    assert_eq!(screen.find(main, "quote-part").disabled(), Some(true));
    screen.press("enter");
    assert!(screen.has(main, "quote-part"));
    type_text(&mut screen, "x");
    let whole = screen.look_up("Message Text");
    assert_eq!(whole.value(), Some("I changed the format"));

    for _ in 0..9 {
        screen.press("shift-right");
    }
    assert_ne!(screen.find(main, "quote-part").disabled(), Some(true));
    screen.press("enter");
    assert!(!screen.has(main, "quote-part"));
    assert!(shows(&mut screen, "Reply to Claude Code: I changed"));
    assert_eq!(screen.look_up(FIELD).focused(), Some(true));
    type_text(&mut screen, "Why?");
    screen.press("enter");
    let prompts = screen.computer.host.agent().prompts();
    assert_eq!(prompts, ["> I changed\n\nWhy?"]);
}

#[gpui_kit::test]
fn part_of_a_message_is_quoted_with_the_keyboard_on_macos(cx: &mut TestAppContext) {
    part_of_a_message_is_quoted_with_the_keyboard(Screen::open_as(System::Mac, cx));
}

#[gpui_kit::test]
fn part_of_a_message_is_quoted_with_the_keyboard_on_windows(cx: &mut TestAppContext) {
    part_of_a_message_is_quoted_with_the_keyboard(Screen::open_as(System::Windows, cx));
}

#[gpui_kit::test]
fn part_of_a_message_is_quoted_with_the_keyboard_on_linux(cx: &mut TestAppContext) {
    part_of_a_message_is_quoted_with_the_keyboard(Screen::open_as(System::Linux, cx));
}

#[gpui_kit::test]
fn escape_quotes_nothing_and_goes_back_to_the_message(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    talking(&mut screen);
    let main = screen.main;
    opens_part_of_the_message(&mut screen, PART);
    screen.press("shift-right");
    screen.press("escape");
    assert!(!screen.has(main, "quote-part"));
    assert!(!screen.has(main, "quote"));
    assert_eq!(screen.look_up(PART).focused(), Some(true));
}

#[gpui_kit::test]
fn tab_leaves_the_message_text_for_the_buttons(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    talking(&mut screen);
    let main = screen.main;
    opens_part_of_the_message(&mut screen, PART);
    screen.press("shift-right");
    let is_there = tab_until(&mut screen, main, |window| {
        window.find("quote-part").focused() == Some(true)
    });
    assert!(is_there);
    strike(&mut screen, "enter");
    assert!(shows(&mut screen, "Reply to Claude Code: I"));
}

#[gpui_kit::test]
fn replying_to_part_of_a_message_is_told_in_chinese(cx: &mut TestAppContext) {
    let mut screen = in_chinese(Computer::new(), System::CURRENT, cx);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a1", "發票的格式改好了")]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Refund retries, 閒置, Studio Mac");
    let button = match screen.system {
        System::Mac => "回覆部分文字⋯",
        System::Windows | System::Linux => "回覆部分文字…",
    };
    opens_part_of_the_message(&mut screen, button);
    for told in [
        "回覆部分文字",
        "按住 Shift 再用方向鍵，選取要回覆的文字。",
        "訊息內容",
        "取消",
        "回覆",
    ] {
        assert!(shows(&mut screen, told), "{told}");
    }
    screen.press("shift-right shift-right");
    screen.press("enter");
    assert!(shows(&mut screen, "回覆 Claude Code: 發票"));
}

#[gpui_kit::test]
fn a_computer_that_can_only_watch_has_no_part_to_reply_to(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let mut screen = Screen::open_with(computer, System::CURRENT, Notices::default(), cx);
    talking(&mut screen);
    assert!(shows(&mut screen, SAID));
    assert!(!shows(&mut screen, PART));
}

#[gpui_kit::test]
fn a_part_cannot_be_quoted_once_the_pairing_is_read_only(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    talking(&mut screen);
    let main = screen.main;
    opens_part_of_the_message(&mut screen, PART);
    screen.press("shift-right");
    assert_ne!(screen.find(main, "quote-part").disabled(), Some(true));
    let host = screen.computer.host.clone();
    host.terminal().is_read_only();
    host.goes_offline();
    screen.settle();
    host.comes_back();
    screen.computer.wait(Duration::from_secs(150));
    screen.settle();
    assert_eq!(screen.find(main, "quote-part").disabled(), Some(true));
    assert!(shows(
        &mut screen,
        "You can’t reply in this chat right now."
    ));
    screen.press("enter");
    assert!(screen.has(main, "quote-part"));
}
