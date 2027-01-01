use crate::support;

use gpui_kit::TestAppContext;
use jiff::{SignedDuration, Timestamp};
use purrdr_desktop::System;
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, FakeMessage};
use serde_json::json;
use support::{Screen, add_host, in_chinese};

const CHAT: &str = "Refund retries, Working, Studio Mac";
const TESTS: &str = "Write the refund tests";
const RELEASE: &str = "Review the exports";
const LONG: &str = "tool-results/long.txt";

fn ago(minutes: i64) -> String {
    let passed = SignedDuration::from_secs(minutes * 60 + 5);
    (Timestamp::now() - passed).to_string()
}

fn handed_off() -> FakeMessage {
    FakeMessage::new("m-c1", "assistant")
        .at(&ago(4))
        .part(json!({
            "type": "delegation", "kind": "subagent", "callId": "c1", "title": TESTS,
            "isBackground": true,
        }))
        .part(json!({
            "type": "toolResult", "callId": "c1", "text": "", "isError": false,
            "delegation": {"outcome": "async_launched", "agentId": "a1"},
        }))
}

fn started_workflow() -> FakeMessage {
    FakeMessage::new("m-w1", "assistant")
        .at(&ago(6))
        .part(json!({
            "type": "delegation", "kind": "workflow", "callId": "w1", "title": RELEASE,
            "isBackground": true,
        }))
        .part(json!({
            "type": "toolResult", "callId": "w1", "text": "", "isError": false,
            "delegation": {"outcome": "workflow_launched", "runId": "run1"},
        }))
}

fn long_command() -> FakeMessage {
    FakeMessage::new("m-b1", "assistant")
        .calls("b1", "Bash", "swift test")
        .part(json!({
            "type": "toolResult", "callId": "b1", "text": "Build complete!",
            "isError": false, "truncated": true, "source": LONG,
        }))
}

fn with(system: System, messages: Vec<FakeMessage>, cx: &mut TestAppContext) -> Screen<'_> {
    running(TESTS, system, messages, cx)
}

fn running<'a>(
    name: &str,
    system: System,
    messages: Vec<FakeMessage>,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1180.);
    let host = screen.computer.host.clone();
    host.agent().has_in_background(&[(Some("a1"), name)]);
    host.writes_agent("t1", "c1", [FakeMessage::agent("s1", "Reading the code")]);
    host.pages().keeps_output(LONG, "one\ntwo\nthree\n");
    host.pages().workflow_is(
        "run1",
        json!({
            "name": "exports", "is_running": true, "logs": [], "agent_count": 3,
            "phases": [
                {"title": "Review", "agents": [
                    {"label": "Date formats", "state": "completed"},
                    {"label": "Large exports", "state": "running", "activity": "Read"},
                ]},
                {"title": "Summarize", "agents": []},
            ],
        }),
    );
    add_host(&mut screen, "Studio Mac");
    host.writes("t1", messages);
    host.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, CHAT);
    screen
}

fn reads(screen: &mut Screen, expected: &[&str]) {
    let main = screen.main;
    let read = screen.read_by_screen_reader(main);
    for expected in expected {
        assert!(
            read.contains(&(*expected).to_owned()),
            "{expected}: {read:?}"
        );
    }
}

#[gpui_kit::test]
fn an_agent_opens_from_the_panel_and_goes_back(cx: &mut TestAppContext) {
    let mut screen = with(System::Mac, vec![handed_off()], cx);
    let main = screen.main;
    screen.click(main, "toggle-chat-panel");
    screen.click_label(main, "Open Write the refund tests");
    let title = "Background Agent · Running · 4 min";
    let said = "Claude Code: Reading the code";
    reads(&mut screen, &[TESTS, title, said]);
    assert!(!screen.has(main, "composer"));
    assert!(screen.has(main, "stop-this-agent"));
    screen.click(main, "stop-this-agent");
    assert!(screen.is_asked(main, "Stop “Write the refund tests”?"));
    screen.answer(main, false);
    screen.click(main, "leave-page");
    assert!(!screen.has(main, "page"));
    assert!(screen.has(main, "messages"));
}

#[gpui_kit::test]
fn the_mark_at_the_end_of_the_row_opens_the_agent_too(cx: &mut TestAppContext) {
    let mut screen = with(System::Linux, vec![handed_off()], cx);
    let main = screen.main;
    screen.click(main, "toggle-chat-panel");
    screen.click(main, ("opens-agent", 0_usize));
    assert!(screen.has(main, "page"));
    assert!(screen.has(main, "stop-this-agent"));
}

#[gpui_kit::test]
fn a_step_in_the_chat_opens_the_agent_and_escape_comes_back(cx: &mut TestAppContext) {
    let mut screen = with(System::Windows, vec![handed_off()], cx);
    let main = screen.main;
    screen.click_label(main, "Write the refund tests, 1 step");
    screen.click_label(main, "Open Write the refund tests");
    assert!(screen.has(main, "page"));
    screen.press("escape");
    assert!(!screen.has(main, "page"));
    assert!(screen.shows(main, "Write the refund tests, 1 step"));
}

#[gpui_kit::test]
fn a_workflow_shows_each_phase(cx: &mut TestAppContext) {
    let mut screen = with(System::Mac, vec![started_workflow()], cx);
    let main = screen.main;
    screen.click(main, "toggle-chat-panel");
    reads(
        &mut screen,
        &["Review the exports, Workflow · Running · 6 min"],
    );
    screen.click_label(main, "Open Review the exports");
    reads(
        &mut screen,
        &[
            "Workflow · Running · 6 min",
            "1. Review",
            "2 subagents · Running",
            "Date formats, Completed",
            "Large exports, Running, Read",
            "2. Summarize",
            "Waiting",
        ],
    );
    assert!(!screen.has(main, "stop-this-agent"));
}

#[gpui_kit::test]
fn the_whole_output_is_read_and_copied(cx: &mut TestAppContext) {
    let mut screen = with(System::Windows, vec![long_command()], cx);
    let main = screen.main;
    screen.click_label(main, "Bash, 1 step");
    assert_eq!(screen.computer.host.pages().pages_asked(), 0);
    screen.click_label(main, "Read Full Output");
    reads(
        &mut screen,
        &["Bash", "Full Output · 3 lines · Completed", "Copy Output"],
    );
    screen.press("escape");
    assert!(screen.shows(main, "Read Full Output"));
}

#[gpui_kit::test]
fn an_output_no_longer_there_leads_back_to_the_chat(cx: &mut TestAppContext) {
    let mut screen = with(System::Mac, vec![long_command()], cx);
    let main = screen.main;
    screen.computer.host.pages().loses_outputs();
    screen.click_label(main, "Bash, 1 step");
    screen.click_label(main, "Read Full Output");
    assert!(screen.shows(main, "This Output Is No Longer on the Host"));
    screen.click(main, "back-to-chat");
    assert!(!screen.has(main, "page"));
}

#[gpui_kit::test]
fn an_agent_without_a_name_is_called_what_it_is(cx: &mut TestAppContext) {
    let unnamed = |call: &str, in_background: bool| {
        let outcome = match in_background {
            true => json!({"outcome": "async_launched", "agentId": "a1"}),
            false => json!({"outcome": "completed"}),
        };
        FakeMessage::new(&format!("m-{call}"), "assistant")
            .at(&ago(4))
            .part(json!({
                "type": "delegation", "kind": "subagent", "callId": call,
                "isBackground": in_background,
            }))
            .part(json!({
                "type": "toolResult", "callId": call, "text": "", "isError": false,
                "delegation": outcome,
            }))
    };
    let mut screen = running("", System::Mac, vec![unnamed("c1", true)], cx);
    let main = screen.main;
    screen.click(main, "toggle-chat-panel");
    screen.click_label(main, "Open Background Agent");
    screen.click(main, "stop-this-agent");
    assert!(screen.is_asked(main, "Stop “Background Agent”?"));
    screen.answer(main, false);

    let host = screen.computer.host.clone();
    host.rewrites("t1", [unnamed("c2", false)]);
    screen.settle();
    screen.click(main, "leave-page");
    screen.click(main, "toggle-chat-panel");
    screen.click_label(main, "Handed to another agent, 1 step");
    screen.click_label(main, "Open Handed to another agent");
    assert_eq!(screen.find(main, "chat-title").label(), Some("Subagent"));
}

#[gpui_kit::test]
fn an_old_host_is_named_where_the_command_runs(cx: &mut TestAppContext) {
    let mut screen = with(System::Mac, vec![started_workflow()], cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.pages().are_unknown_to_the_host();
    host.goes_offline();
    screen.settle();
    host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    screen.click(main, "toggle-chat-panel");
    screen.click_label(main, &format!("Open {RELEASE}"));
    assert!(screen.has(main, "update-for-page"));
    let read = screen.read_by_screen_reader(main);
    let told = "Run this on Studio Mac:".to_owned();
    assert!(read.contains(&told), "{read:?}");
}

fn asks_to_run() -> FakeMessage {
    FakeMessage::new("m-b1", "assistant").calls("b1", "Bash", "swift test")
}

fn open_when<'a>(
    prepare: impl FnOnce(&FakeHost),
    messages: Vec<FakeMessage>,
    chat: &str,
    mut screen: Screen<'a>,
) -> Screen<'a> {
    screen.resize(1180.);
    let host = screen.computer.host.clone();
    prepare(&host);
    add_host(&mut screen, "Studio Mac");
    host.writes("t1", messages);
    host.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, chat);
    screen
}

fn prints_two_lines(host: &FakeHost) {
    host.pages().tells_running_output();
    host.pages().prints("b1", "one\ntwo\n", Some(2));
}

fn with_a_workflow(host: &FakeHost) {
    host.pages().stops_workflows();
    host.pages().workflow_can_be_stopped("run1", true);
    host.pages().workflow_is(
        "run1",
        json!({
            "name": "exports", "is_running": true, "logs": [], "agent_count": 0,
            "phases": [], "current_phase": 2, "phase_count": 3,
        }),
    );
}

#[gpui_kit::test]
fn a_running_step_opens_what_it_has_printed_so_far(cx: &mut TestAppContext) {
    let screen = Screen::open_as(System::Mac, cx);
    let mut screen = open_when(prints_two_lines, vec![asks_to_run()], CHAT, screen);
    let main = screen.main;
    let host = screen.computer.host.clone();
    screen.click_label(main, "Bash, 1 step");
    assert_eq!(host.pages().running_asked(), 0);
    screen.click_label(main, "Read Current Output");
    reads(
        &mut screen,
        &[
            "Bash",
            "Current Output · Running",
            "Running · 2 lines so far",
            "Copy Output",
        ],
    );
    screen.press("escape");
    assert!(screen.shows(main, "Read Current Output"));

    host.pages().prints("b1", "one\n", Some(1));
    screen.click_label(main, "Read Current Output");
    reads(&mut screen, &["Running · 1 line so far"]);
    host.pages().ends("b1", None);
    let done = json!({
        "type": "toolResult", "callId": "b1", "text": "one\ntwo\nthree", "isError": false,
    });
    host.writes("t1", [FakeMessage::new("r-b1", "user").part(done)]);
    screen.settle();
    reads(&mut screen, &["Full Output · 3 lines · Completed"]);
    assert!(!screen.shows(main, "Running · 1 line so far"));
}

#[gpui_kit::test]
fn an_output_the_host_cannot_read_yet_says_so(cx: &mut TestAppContext) {
    let screen = Screen::open_as(System::Linux, cx);
    let prepare = |host: &FakeHost| host.pages().tells_running_output();
    let mut screen = open_when(prepare, vec![asks_to_run()], CHAT, screen);
    let main = screen.main;
    screen.click_label(main, "Bash, 1 step");
    screen.click_label(main, "Read Current Output");
    assert!(screen.shows(main, "The Host Can’t Read This Output While It Runs"));
    assert!(screen.shows(main, "The result appears here when it finishes."));
}

#[gpui_kit::test]
fn a_step_that_may_not_run_any_more_has_no_running_output(cx: &mut TestAppContext) {
    let screen = Screen::open_as(System::Mac, cx);
    let mut screen = open_when(prints_two_lines, vec![asks_to_run()], CHAT, screen);
    let main = screen.main;
    screen.click_label(main, "Bash, 1 step");
    assert!(screen.shows(main, "Read Current Output"));
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    assert!(!screen.shows(main, "Read Current Output"));
}

#[gpui_kit::test]
fn an_older_host_offers_no_running_output(cx: &mut TestAppContext) {
    let mut screen = with(System::Mac, vec![asks_to_run()], cx);
    let main = screen.main;
    screen.click_label(main, "Bash, 1 step");
    assert!(!screen.shows(main, "Read Current Output"));
    assert!(!screen.shows(main, "Read Full Output"));
}

#[gpui_kit::test]
fn a_workflow_is_stopped_alone_after_asking(cx: &mut TestAppContext) {
    let screen = Screen::open_as(System::Mac, cx);
    let mut screen = open_when(with_a_workflow, vec![started_workflow()], CHAT, screen);
    let main = screen.main;
    let host = screen.computer.host.clone();
    screen.click(main, "toggle-chat-panel");
    reads(
        &mut screen,
        &[
            "1 running",
            "Review the exports, Workflow · Phase 2 of 3",
            "Stop Review the exports",
        ],
    );
    assert!(!screen.has(main, "stop-all-agents"));
    screen.click_label(main, "Open Review the exports");
    reads(&mut screen, &["Workflow · Running · 6 min"]);
    let stop = screen.find(main, "stop-this-agent");
    assert_eq!(stop.label(), Some("Stop…"));
    screen.click(main, "stop-this-agent");
    assert!(screen.is_asked(main, "Stop “Review the exports”?"));
    let told = "Only this Workflow stops. This turn, other Workflows, and background agents continue, and files it already changed stay as they are.";
    assert!(screen.is_asked(main, told));
    screen.answer(main, false);
    assert!(host.agent().workflow_stops().is_empty());
    screen.click(main, "stop-this-agent");
    screen.answer(main, true);
    assert_eq!(host.agent().workflow_stops(), ["run1"]);
    assert!(host.agent().background_stops().is_empty());
    let read = screen.read_by_screen_reader(main);
    let stopped = |line: &String| line.starts_with("Review the exports, Stopped · ");
    assert!(read.iter().any(stopped), "{read:?}");
    assert!(!screen.has(main, "stop-this-agent"));
}

#[gpui_kit::test]
fn a_workflow_that_did_not_stop_is_told_as_a_workflow(cx: &mut TestAppContext) {
    let screen = Screen::open_as(System::Windows, cx);
    let mut screen = open_when(with_a_workflow, vec![started_workflow()], CHAT, screen);
    let main = screen.main;
    let host = screen.computer.host.clone();
    screen.click(main, "toggle-chat-panel");
    for (outcome, told) in [
        (
            "gone",
            "“Review the exports” Has Already Finished. Nothing was stopped.",
        ),
        (
            "not_stopped",
            "Couldn’t Confirm It Stopped. It may still be running. The real status shows after the next update.",
        ),
        (
            "ambiguous",
            "Can’t Tell Which One Is “Review the exports”. Another Workflow has the same name. Nothing was stopped.",
        ),
        (
            "input_not_empty",
            "The Workflow Didn’t Stop. There’s unsent text in the terminal. Send or clear it, then try again.",
        ),
        (
            "unsupported",
            "Can’t Stop It from Here. The host can’t stop this Workflow. Stop it in the terminal.",
        ),
    ] {
        host.agent().stops_background_with(outcome, json!({}));
        screen.click_label(main, "Stop Review the exports");
        screen.answer(main, true);
        reads(&mut screen, &[told]);
        screen.click(main, "dismiss-agent-stop");
    }
    assert_eq!(host.agent().workflow_stops().len(), 5);
}

#[gpui_kit::test]
fn the_chat_menu_stops_a_workflow_too(cx: &mut TestAppContext) {
    let screen = Screen::open_as(System::Mac, cx);
    let mut screen = open_when(with_a_workflow, vec![started_workflow()], CHAT, screen);
    let main = screen.main;
    screen.settle();
    assert!(screen.has(main, "messages"));
    screen.choose("Stop “Review the exports”…");
    screen.answer(main, true);
    let host = screen.computer.host.clone();
    assert_eq!(host.agent().workflow_stops(), ["run1"]);
}

#[gpui_kit::test]
fn what_still_runs_is_told_in_chinese(cx: &mut TestAppContext) {
    let screen = in_chinese(Computer::new(), System::Mac, cx);
    let prepare = |host: &FakeHost| {
        prints_two_lines(host);
        with_a_workflow(host);
    };
    let messages = vec![asks_to_run(), started_workflow()];
    let chat = "Refund retries, 工作中, Studio Mac";
    let mut screen = open_when(prepare, messages, chat, screen);
    let main = screen.main;
    screen.click(main, "toggle-chat-panel");
    reads(
        &mut screen,
        &["1 個執行中", "Review the exports, Workflow · 第 2 / 3 階段"],
    );
    screen.click_label(main, "查看「Review the exports」");
    screen.click(main, "stop-this-agent");
    assert!(screen.is_asked(main, "要停止「Review the exports」嗎？"));
    let told = "只會停止這個 Workflow。這一輪、其他 Workflow 和背景子 Agent 會繼續，它已經改過的檔案會留著。";
    assert!(screen.is_asked(main, told));
    screen.answer(main, false);
    screen.press("escape");
    let steps = screen.read_by_screen_reader(main);
    let bash = steps.iter().find(|line| line.starts_with("Bash, "));
    screen.click_label(main, &bash.expect("步驟").clone());
    screen.click_label(main, "讀取目前的輸出");
    reads(&mut screen, &["目前的輸出 · 執行中", "執行中 · 已有 2 行"]);
}

#[gpui_kit::test]
fn an_output_the_host_only_keeps_the_end_of_says_so(cx: &mut TestAppContext) {
    let prepare = |host: &FakeHost| {
        host.pages().tells_running_output();
        host.pages()
            .prints_only_the_end_of("b1", "the end\n", 90_000);
    };
    let screen = Screen::open_as(System::Mac, cx);
    let mut screen = open_when(prepare, vec![asks_to_run()], CHAT, screen);
    let main = screen.main;
    screen.click_label(main, "Bash, 1 step");
    screen.click_label(main, "Read Current Output");
    reads(&mut screen, &["Only the End of the Output Is Shown"]);
    assert!(!screen.shows(main, "Output Truncated at 20,000 Characters"));
}
