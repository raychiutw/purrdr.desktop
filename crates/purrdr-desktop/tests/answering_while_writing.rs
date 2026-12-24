mod support;

use std::time::Duration;

use gpui_kit::test::{TestInput, TestWindowExt as _};
use gpui_kit::{
    App, Bounds, ElementInputHandler, Pixels, ScrollDelta, TestAppContext, point, px, size,
};
use purrdr_desktop::composer_input;
use purrdr_desktop_testing::{FakeChat, FakeMessage, approval, questions};
use serde_json::{Value, json};
use support::{Screen, add_host, type_text};

const FIELD: &str = "Message Claude Code";
const REFUNDS: &str = "Refund retries, Working, Studio Mac · payments";
const ALLOW: &str = "Allow Once";
const DENY: &str = "Deny";
const DENY_WITH_NOTE: &str = "Deny with Note…";

fn talking(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("m1", "Looking into it.")]);
    host.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    screen.settle();
    click(&mut screen, REFUNDS);
    screen
}

fn click(screen: &mut Screen, label: &str) {
    let main = screen.main;
    screen.click_label(main, label);
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn arrives(screen: &mut Screen, request: Value) {
    screen.computer.host.agent_requests().opens(request);
    screen.settle();
    screen.computer.wait(Duration::from_secs(1));
    screen.settle();
}

fn answers(screen: &Screen) -> usize {
    screen.computer.host.agent_requests().answers().len()
}

fn draft(screen: &mut Screen) -> String {
    let field = screen.look_up(FIELD);
    field.value().unwrap_or_default().to_owned()
}

fn has_keyboard(screen: &mut Screen) -> bool {
    screen.look_up(FIELD).focused() == Some(true)
}

fn with_ime<R>(screen: &mut Screen, action: impl FnOnce(&mut TestInput, &mut App) -> R) -> R {
    let main = screen.main;
    screen.step(main, |window, cx| {
        let input = composer_input(cx).expect("有輸入框");
        let handler = ElementInputHandler::new(window.bounds(), input);
        action(&mut TestInput::new(handler, window), cx)
    })
}

fn is_composing(screen: &mut Screen) -> bool {
    with_ime(screen, |ime, cx| ime.marked_text_range(cx).is_some())
}

fn shrink_to(screen: &mut Screen, width: f32, height: f32) {
    let main = screen.main;
    screen
        .cx
        .simulate_window_resize(main, size(px(width), px(height)));
    screen.settle();
}

fn place(screen: &mut Screen, label: &str) -> Bounds<Pixels> {
    screen.look_up(label).bounds()
}

fn write_ten_lines(screen: &mut Screen) -> String {
    for line in 0..10 {
        type_text(screen, &format!("line {line}"));
        screen.press("shift-enter");
    }
    type_text(screen, "end");
    draft(screen)
}

#[gpui_kit::test]
fn a_request_leaves_what_i_am_composing_alone(cx: &mut TestAppContext) {
    let mut screen = talking(cx);
    type_text(&mut screen, "ok ");
    with_ime(&mut screen, |ime, cx| {
        ime.compose_text(None, "ㄋㄧˇ", None, cx)
    });
    arrives(&mut screen, approval("a", "t1", "command", "cargo test"));
    assert!(shows(&mut screen, ALLOW));
    assert!(is_composing(&mut screen));
    assert!(has_keyboard(&mut screen));
    assert_eq!(draft(&mut screen), "ok ㄋㄧˇ");
    screen.press("enter");
    assert_eq!(screen.computer.host.agent().times_asked(), 0);
    with_ime(&mut screen, |ime, cx| ime.commit_text("你", cx));
    assert_eq!(draft(&mut screen), "ok 你");
    assert_eq!(answers(&screen), 0);
}

#[gpui_kit::test]
fn enter_in_the_field_sends_the_message_and_never_answers(cx: &mut TestAppContext) {
    let mut screen = talking(cx);
    type_text(&mut screen, "wait");
    arrives(&mut screen, approval("a", "t1", "command", "cargo test"));
    let agent = screen.computer.host.clone();
    agent.agent().refuses("herdr_error", Some("agent_blocked"));
    screen.press("enter");
    screen.press("enter");
    assert_eq!(agent.agent().times_asked(), 1);
    assert_eq!(answers(&screen), 0);
    assert!(shows(&mut screen, "Send Again"));
    assert!(shows(&mut screen, ALLOW));
    assert!(!shows(&mut screen, "Deny and Send"));

    click(&mut screen, DENY);
    let told = agent.agent_requests().answers();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["decision"], "deny");
    assert_eq!(told[0].get("message"), None);
    assert_eq!(agent.agent().times_asked(), 1);
    agent.agent().accepts();
    click(&mut screen, "Send Again");
    assert_eq!(agent.agent().prompts(), ["wait"]);
}

#[gpui_kit::test]
fn the_smallest_window_has_room_for_the_buttons_and_the_field(cx: &mut TestAppContext) {
    let mut screen = talking(cx);
    let written = write_ten_lines(&mut screen);
    let long: String = (0..60).map(|line| format!("echo {line}\n")).collect();
    let mut request = approval("a", "t1", "command", &long);
    request["permission"]["options"] = json!([
        {"index": 0, "suggestion_json": "{}", "label": "Yes", "semantic": "allow"},
        {"index": 1, "suggestion_json": "{}", "label": "Always allow echo",
         "semantic": "allow", "persistent": true},
        {"index": 2, "suggestion_json": "{}", "label": "No", "semantic": "deny",
         "accepts_text": true},
    ]);
    arrives(&mut screen, request);
    shrink_to(&mut screen, 480., 420.);
    let field = place(&mut screen, FIELD);
    assert!(field.bottom() <= px(420.), "{field:?}");
    for label in [ALLOW, DENY, DENY_WITH_NOTE] {
        let button = place(&mut screen, label);
        assert!(button.bottom() <= field.top(), "{label}: {button:?}");
        assert!(button.top() > px(50.), "{label}: {button:?}");
        assert!(button.right() <= px(480.), "{label}: {button:?}");
    }
    assert_eq!(draft(&mut screen), written);
    let main = screen.main;
    screen.step(main, |window, cx| {
        let down = ScrollDelta::Pixels(point(px(0.), px(-900.)));
        window.scroll("request-title", down, cx);
    });
    let lasting = "Always allow echo. This choice is remembered.";
    let button = place(&mut screen, lasting);
    assert!(button.bottom() <= field.top(), "{button:?}");
    click(&mut screen, lasting);
    assert_eq!(answers(&screen), 1);
}

#[gpui_kit::test]
fn the_smallest_window_has_room_to_deny_what_is_not_all_shown(cx: &mut TestAppContext) {
    let mut screen = talking(cx);
    write_ten_lines(&mut screen);
    let cut = format!("{}…", "x".repeat(2000));
    arrives(&mut screen, approval("a", "t1", "command", &cut));
    shrink_to(&mut screen, 480., 420.);
    assert!(!shows(&mut screen, "Scroll to see all of it."));
    let field = place(&mut screen, FIELD);
    let button = place(&mut screen, DENY);
    assert!(button.bottom() <= field.top(), "{button:?}");
    click(&mut screen, DENY_WITH_NOTE);
    let button = place(&mut screen, "Deny and Send");
    assert!(button.bottom() <= field.top(), "{button:?}");
}

#[gpui_kit::test]
fn the_smallest_window_has_room_to_answer_a_question(cx: &mut TestAppContext) {
    let mut screen = talking(cx);
    write_ten_lines(&mut screen);
    let options: Vec<_> = (0..9)
        .map(|number| json!({"label": format!("Choice {number}"), "description": "One of many"}))
        .collect();
    let question = json!([{"question": "Which one?", "multi_select": false, "options": options}]);
    arrives(&mut screen, questions("q", "t1", question));
    shrink_to(&mut screen, 480., 420.);
    let field = place(&mut screen, FIELD);
    assert!(field.bottom() <= px(420.), "{field:?}");
    for label in ["Your own answer", "Send Answers"] {
        let part = place(&mut screen, label);
        assert!(part.bottom() <= field.top(), "{label}: {part:?}");
        assert!(part.top() > px(50.), "{label}: {part:?}");
    }
}
