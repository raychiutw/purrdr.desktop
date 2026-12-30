mod support;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Bounds, ElementId, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, point, px,
};
use purrdr_desktop::System;
use purrdr_desktop_core::Viewer;
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage};
use support::{Screen, add_host, strike, type_text};

const FIELD: &str = "Message Claude Code";
const REFUNDS: &str = "Refund retries, Idle, Studio Mac";
const NOTES: &str = "Release notes, Idle, Studio Mac";
const SAID: &str = "Claude Code: I changed the format";
const REPLY: &str = "Reply to Whole Message";
const REPLY_TO_PART: &str = "Reply to Selected Text";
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
