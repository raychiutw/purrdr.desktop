use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::System;
use purrdr_desktop_core::Viewer;
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, FakeMessage, command};
use serde_json::json;
use support::{Screen, add_host, in_chinese, type_text};

const FIELD: &str = "Message Claude Code";
const REFUNDS: &str = "Refund retries, Idle, Studio Mac";
const REPORT: &str = "/refund-report <month>, Summarize refunds, Project";
const STYLE: &str = "/review-style, Check writing style, Personal";

fn talking_when(
    prepare: impl FnOnce(&FakeHost),
    cx: &mut TestAppContext,
) -> (Screen<'_>, FakeHost) {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    let host = screen.computer.host.clone();
    let mut report = command("refund-report", "project", "Summarize refunds");
    report["argument_hint"] = "<month>".into();
    host.has_commands([
        report,
        command("review-style", "user", "Check writing style"),
    ]);
    host.writes("t1", [FakeMessage::agent("m1", "Hello")]);
    prepare(&host);
    add_host(&mut screen, "Studio Mac");
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, REFUNDS);
    let input = screen
        .cx
        .update(|cx| purrdr_desktop::composer_input(&Viewer::Main, cx));
    let id = ("input", input.expect("有輸入框").entity_id());
    screen.click(main, id);
    (screen, host)
}

fn talking(cx: &mut TestAppContext) -> (Screen<'_>, FakeHost) {
    talking_when(|_| {}, cx)
}

fn draft(screen: &mut Screen) -> String {
    let field = screen.look_up(FIELD);
    field.value().unwrap_or_default().to_owned()
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn has_menu(screen: &mut Screen) -> bool {
    let main = screen.main;
    screen.has(main, "slash-menu")
}

#[gpui_kit::test]
fn a_command_is_chosen_with_the_keyboard_and_not_sent(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    type_text(&mut screen, "Then /re");
    assert_eq!(screen.look_up(REPORT).selected(), Some(true));
    assert_eq!(screen.look_up(STYLE).selected(), Some(false));
    let main = screen.main;
    assert_eq!(screen.times_read(main, REPORT), 1);
    screen.press("down");
    assert_eq!(screen.look_up(STYLE).selected(), Some(true));
    screen.press("up");
    screen.press("enter");
    assert_eq!(draft(&mut screen), "Then /refund-report ");
    assert!(!has_menu(&mut screen));
    assert!(shows(&mut screen, "<month>"));
    assert_eq!(host.agent().times_asked(), 0);
    type_text(&mut screen, "May");
    assert!(!shows(&mut screen, "<month>"));
    screen.press("enter");
    assert_eq!(host.agent().prompts(), ["Then /refund-report May"]);
}

#[gpui_kit::test]
fn tab_and_a_click_choose_too(cx: &mut TestAppContext) {
    let (mut screen, _) = talking(cx);
    type_text(&mut screen, "/refund");
    screen.press("tab");
    assert_eq!(draft(&mut screen), "/refund-report ");
    type_text(&mut screen, "/rev");
    let main = screen.main;
    screen.click_label(main, STYLE);
    assert_eq!(draft(&mut screen), "/refund-report /review-style ");
    type_text(&mut screen, "on");
    assert_eq!(draft(&mut screen), "/refund-report /review-style on");
}

#[gpui_kit::test]
fn escape_closes_the_menu_and_keeps_the_draft(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    type_text(&mut screen, "/re");
    assert!(has_menu(&mut screen));
    screen.press("escape");
    assert!(!has_menu(&mut screen));
    assert_eq!(draft(&mut screen), "/re");
    screen.press("enter");
    assert_eq!(host.agent().prompts(), ["/re"]);
}

#[gpui_kit::test]
fn what_matches_nothing_is_sent_as_it_is(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    type_text(&mut screen, "/refnd");
    assert!(shows(&mut screen, "No Matching Commands"));
    screen.press("enter");
    assert_eq!(host.agent().prompts(), ["/refnd"]);
}

#[gpui_kit::test]
fn an_old_host_says_how_to_update(cx: &mut TestAppContext) {
    let (mut screen, _) = talking_when(|host| host.lacks("slash_list_agents"), cx);
    type_text(&mut screen, "/");
    assert!(shows(
        &mut screen,
        "Update the Host Service to List Commands"
    ));
    assert!(shows(&mut screen, "Run this on Studio Mac:"));
}

#[gpui_kit::test]
fn a_known_command_is_colored_in_the_draft(cx: &mut TestAppContext) {
    let (mut screen, _) = talking(cx);
    type_text(&mut screen, "Use /review-style now ");
    let input = screen
        .cx
        .update(|cx| purrdr_desktop::composer_input(&Viewer::Main, cx));
    let input = input.expect("有輸入框");
    let decorated = screen.cx.update(|cx| input.read(cx).decorations().len());
    assert_eq!(decorated, 1);
}

#[gpui_kit::test]
fn a_host_command_antigravity_keeps_to_itself_points_to_the_terminal(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    let mut chat = FakeChat::new("t1", "Refund retries");
    chat.agent = "agy".into();
    host.shows([chat]);
    screen.settle();
    type_text(&mut screen, "!git status");
    assert!(shows(
        &mut screen,
        "This runs on the host and won’t be sent to Antigravity. To see the result, open the terminal."
    ));
}

#[gpui_kit::test]
fn a_host_command_antigravity_keeps_to_itself_is_told_in_chinese(cx: &mut TestAppContext) {
    let mut screen = in_chinese(Computer::new(), System::CURRENT, cx);
    add_host(&mut screen, "Studio Mac");
    let mut chat = FakeChat::new("t1", "Refund retries");
    chat.agent = "agy".into();
    screen.computer.host.shows([chat]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Refund retries, 閒置, Studio Mac");
    type_text(&mut screen, "!git status");
    assert!(shows(
        &mut screen,
        "這會在主機上執行，不會送給 Antigravity。結果請到終端機看。"
    ));
}

fn writes_to_codex(
    prepare: impl FnOnce(&FakeHost),
    cx: &mut TestAppContext,
) -> (Screen<'_>, FakeHost) {
    let (mut screen, host) = talking_when(prepare, cx);
    let mut chat = FakeChat::new("t1", "Refund retries");
    chat.agent = "codex".into();
    host.shows([chat]);
    screen.settle();
    type_text(&mut screen, "!git status");
    (screen, host)
}

#[gpui_kit::test]
fn a_host_command_of_codex_is_told_apart(cx: &mut TestAppContext) {
    let (mut screen, _) = writes_to_codex(|host| host.pages().tells_running_output(), cx);
    assert!(shows(
        &mut screen,
        "This runs on the host and won’t be sent to Codex."
    ));
}

#[gpui_kit::test]
fn an_older_host_points_to_the_terminal_for_what_codex_ran(cx: &mut TestAppContext) {
    let (mut screen, _) = writes_to_codex(|_| {}, cx);
    assert!(shows(
        &mut screen,
        "This runs on the host and won’t be sent to Codex. To see the result, open the terminal."
    ));
}

#[gpui_kit::test]
fn a_host_command_is_told_apart_and_shows_what_it_printed(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    let told = "This runs on the host and won’t be sent to Claude Code.";
    assert!(!shows(&mut screen, told));
    type_text(&mut screen, "!git status");
    assert!(shows(&mut screen, told));
    screen.press("enter");
    assert_eq!(host.agent().prompts(), ["!git status"]);
    let part = |id: &str, part| FakeMessage::new(id, "user").part(part);
    host.writes(
        "t1",
        [
            part("c1", json!({"type": "shellInput", "command": "git status"})),
            part(
                "c2",
                json!({"type": "shellOutput", "stdout": "clean", "stderr": "", "isTruncated": false}),
            ),
        ],
    );
    screen.settle();
    assert!(shows(&mut screen, "Ran on host: git status"));
    assert!(shows(&mut screen, "Result: clean"));
}

fn ran_as(number: usize, code: Option<i64>) -> [FakeMessage; 2] {
    let mut output = json!({
        "type": "shellOutput", "stdout": "", "stderr": "", "isTruncated": false,
    });
    if let Some(code) = code {
        output["exitCode"] = code.into();
    }
    let input = json!({"type": "shellInput", "command": format!("run {number}")});
    [
        FakeMessage::new(&format!("c{number}"), "user").part(input),
        FakeMessage::new(&format!("e{number}"), "user").part(output),
    ]
}

fn how_it_ended(screen: &mut Screen) -> Vec<String> {
    let main = screen.main;
    let read = screen.read_by_screen_reader(main);
    let ends = |line: &String| {
        [
            "Done",
            "Didn’t succeed",
            "Ended",
            "完成",
            "沒有成功",
            "已結束",
        ]
        .iter()
        .any(|told| line.starts_with(told))
    };
    read.into_iter().filter(ends).collect()
}

fn tells_how_commands_ended(agent: &str, cx: &mut TestAppContext) {
    let codes = [Some(0), Some(64), Some(-9), None];
    let ran = codes.into_iter().enumerate();
    let ran = ran.flat_map(|(number, code)| ran_as(number, code));
    let (mut screen, host) = talking_when(|host| host.writes("t1", ran), cx);
    let mut chat = FakeChat::new("t1", "Refund retries");
    chat.agent = agent.into();
    host.shows([chat]);
    screen.settle();
    let expected = [
        "Done",
        "Didn’t succeed (code 64)",
        "Didn’t succeed (code -9)",
        "Ended",
    ];
    assert_eq!(how_it_ended(&mut screen), expected);
}

#[gpui_kit::test]
fn a_host_command_tells_whether_it_succeeded(cx: &mut TestAppContext) {
    tells_how_commands_ended("claude", cx);
}

#[gpui_kit::test]
fn a_host_command_of_codex_tells_whether_it_succeeded(cx: &mut TestAppContext) {
    tells_how_commands_ended("codex", cx);
}

#[gpui_kit::test]
fn a_host_command_tells_whether_it_succeeded_in_chinese(cx: &mut TestAppContext) {
    let mut screen = in_chinese(Computer::new(), System::CURRENT, cx);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    let codes = [Some(0), Some(64), None];
    let ran = codes.into_iter().enumerate();
    host.writes("t1", ran.flat_map(|(number, code)| ran_as(number, code)));
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Refund retries, 閒置, Studio Mac");
    let expected = ["完成", "沒有成功（代碼 64）", "已結束"];
    assert_eq!(how_it_ended(&mut screen), expected);
}
