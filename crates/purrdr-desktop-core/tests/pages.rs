use crate::support;

use purrdr_desktop_core::{
    Action, AgentPage, Columns, ConversationPhase, OutputPage, OutputShown, OutputState, Page,
    PageAct, RowContent, RowId, ViewAct, Viewer, WorkState, WorkflowPage, WorkflowShown,
};
use purrdr_desktop_testing::{FakeChat, FakeFile, FakeMessage};
use serde_json::{Value, json};
use support::Running;
use support::writing::{open, talking};

const TESTS: &str = "Write the refund tests";
const RELEASE: &str = "Check the release";
const LONG: &str = "tool-results/long.txt";

fn handed_off(call: &str, title: &str) -> FakeMessage {
    FakeMessage::new(&format!("m-{call}"), "assistant")
        .at("2026-07-27T06:30:00Z")
        .part(json!({
            "type": "delegation", "kind": "subagent", "callId": call, "title": title,
            "agentType": "general-purpose", "isBackground": true,
        }))
        .part(json!({
            "type": "toolResult", "callId": call, "text": "", "isError": false,
            "delegation": {"outcome": "async_launched", "agentId": format!("task-{call}")},
        }))
}

fn ended(call: &str) -> FakeMessage {
    FakeMessage::new(&format!("e-{call}"), "user")
        .part(json!({"type": "taskNotification", "callId": call, "status": "completed"}))
}

fn started_workflow(call: &str, run: &str) -> FakeMessage {
    FakeMessage::new(&format!("m-{call}"), "assistant")
        .at("2026-07-27T06:30:00Z")
        .part(json!({
            "type": "delegation", "kind": "workflow", "callId": call, "title": RELEASE,
            "isBackground": true,
        }))
        .part(json!({
            "type": "toolResult", "callId": call, "text": "", "isError": false,
            "delegation": {"outcome": "workflow_launched", "runId": run},
        }))
}

fn workflow(is_running: bool, state: &str) -> Value {
    json!({
        "name": "release-check", "is_running": is_running, "logs": ["Started"],
        "agent_count": 1,
        "phases": [{"title": "Check", "agents": [
            {"label": "Permissions\u{1b}[31m", "state": state, "result_preview": "No problems"},
        ]}],
    })
}

fn truncated(call: &str, source: Option<&str>) -> FakeMessage {
    let mut result = json!({
        "type": "toolResult", "callId": call, "text": "first lines", "isError": false,
        "truncated": true,
    });
    if let Some(source) = source {
        result["source"] = json!(source);
    }
    FakeMessage::new(&format!("m-{call}"), "assistant")
        .calls(call, "Bash", "swift test")
        .part(result)
}

fn with(messages: impl IntoIterator<Item = FakeMessage>) -> Running {
    let mut running = talking();
    running.computer.host.writes("t1", messages);
    running.settle();
    running
}

fn act(running: &mut Running, act: ViewAct) {
    running.apply(Action::InView(Viewer::Main, act));
    running.settle();
}

fn open_work(running: &mut Running, call: &str) {
    act(running, ViewAct::OpenWork(call.into()));
}

fn in_page(running: &mut Running, page_act: PageAct) {
    act(running, ViewAct::InPage(page_act));
}

fn page(running: &Running) -> Option<&Page> {
    running.state().view(&Viewer::Main).expect("主視窗").page()
}

fn agent(running: &Running) -> &AgentPage {
    match page(running) {
        Some(Page::Agent(agent)) => agent,
        page => panic!("不是子 Agent 的頁面:{page:?}"),
    }
}

fn shown_workflow(running: &Running) -> &WorkflowPage {
    match page(running) {
        Some(Page::Workflow(workflow)) => workflow,
        page => panic!("不是 Workflow 的頁面:{page:?}"),
    }
}

fn output(running: &Running) -> &OutputPage {
    match page(running) {
        Some(Page::Output(output)) => output,
        page => panic!("不是輸出的頁面:{page:?}"),
    }
}

fn said(running: &Running) -> Vec<&str> {
    let rows = agent(running).conversation.rows.iter();
    let said = rows.filter_map(|row| match &row.content {
        RowContent::Prose(text) => Some(&**text),
        _ => None,
    });
    said.collect()
}

fn steps(running: &Running) -> RowId {
    let conversation = running.state().conversation();
    let rows = conversation.rows.iter().rev();
    let mut results = rows.filter_map(|row| match &row.content {
        RowContent::Steps(steps) => steps.all.last().map(|step| step.id().clone()),
        _ => None,
    });
    results.next().expect("步驟")
}

fn open_output(running: &mut Running) {
    let step = steps(running);
    act(running, ViewAct::OpenOutput(step));
}

fn with_an_agent() -> Running {
    let running = with([handed_off("c1", TESTS)]);
    let host = running.computer.host.clone();
    host.writes_agent("t1", "c1", [FakeMessage::agent("s1", "Reading the code")]);
    running
}

fn with_output(text: &str) -> Running {
    let running = with([truncated("b1", Some(LONG))]);
    running.computer.host.pages().keeps_output(LONG, text);
    running
}

fn with_workflow(is_running: bool, state: &str) -> Running {
    let running = with([started_workflow("w1", "run1")]);
    let pages = running.computer.host.pages();
    pages.workflow_is("run1", workflow(is_running, state));
    running
}

#[test]
fn an_agents_own_conversation_is_read_and_followed() {
    let mut running = with_an_agent();
    open_work(&mut running, "c1");
    assert_eq!(said(&running), ["Reading the code"]);
    let work = &agent(&running).work;
    assert_eq!(work.name.as_deref(), Some(TESTS));
    assert_eq!(work.state, WorkState::Running);
    assert_eq!(
        work.since,
        Some("2026-07-27T06:30:00Z".parse().expect("時間"))
    );

    let host = running.computer.host.clone();
    host.writes_agent("t1", "c1", [FakeMessage::agent("s2", "Two tests added")]);
    running.settle();
    assert_eq!(said(&running), ["Reading the code", "Two tests added"]);

    host.writes("t1", [ended("c1")]);
    running.settle();
    assert_eq!(agent(&running).work.state, WorkState::Completed);
}

#[test]
fn going_back_leaves_the_chat_as_it_was() {
    let mut running = with_an_agent();
    let before = running.state().conversation().clone();
    open_work(&mut running, "c1");
    in_page(&mut running, PageAct::Leave);
    assert!(page(&running).is_none());
    assert!(*running.state().conversation() == before);
}

#[test]
fn an_agent_can_be_opened_from_another_agents_page() {
    let mut running = with_an_agent();
    let host = running.computer.host.clone();
    host.writes_agent("t1", "c1", [handed_off("c9", "Look at the logs")]);
    open_work(&mut running, "c1");
    in_page(&mut running, PageAct::OpenWork("c9".into()));
    let work = &agent(&running).work;
    assert_eq!(work.name.as_deref(), Some("Look at the logs"));
    in_page(&mut running, PageAct::Leave);
    assert_eq!(said(&running), ["Reading the code"]);
    host.writes_agent("t1", "c1", [FakeMessage::agent("s3", "Logs checked")]);
    running.settle();
    assert_eq!(said(&running), ["Reading the code", "Logs checked"]);
}

#[test]
fn an_agent_that_said_nothing_is_waited_for() {
    let mut running = with([handed_off("c1", TESTS)]);
    open_work(&mut running, "c1");
    let phase = |running: &Running| agent(running).conversation.phase;
    assert_eq!(phase(&running), ConversationPhase::NothingYet);
    let host = running.computer.host.clone();
    host.writes_agent("t1", "c1", [FakeMessage::agent("s1", "Started")]);
    running.wait(60);
    assert_eq!(said(&running), ["Started"]);
}

#[test]
fn a_closed_page_is_no_longer_followed() {
    let mut running = with_workflow(true, "running");
    open_work(&mut running, "w1");
    in_page(&mut running, PageAct::Leave);
    let times = |running: &Running| running.computer.asked()["transcript.workflow_run"];
    running.wait(4);
    let before = times(&running);
    running.wait(30);
    assert_eq!(times(&running), before);
}

#[test]
fn a_workflow_shows_its_stages_until_it_ends() {
    let mut running = with_workflow(true, "running");
    open_work(&mut running, "w1");
    let WorkflowShown::Known(known) = &shown_workflow(&running).shown else {
        panic!("看不到階段");
    };
    assert!(known.is_running);
    assert_eq!(known.phases[0].title, "Check");
    assert_eq!(known.phases[0].agents[0].label, "Permissions");

    let host = running.computer.host.clone();
    host.pages()
        .workflow_is("run1", workflow(false, "completed"));
    running.wait(4);
    let WorkflowShown::Known(known) = &shown_workflow(&running).shown else {
        panic!("看不到階段");
    };
    assert!(!known.is_running);
    let times = |running: &Running| running.computer.asked()["transcript.workflow_run"];
    let before = times(&running);
    running.wait(30);
    assert_eq!(times(&running), before);
}

#[test]
fn a_workflow_the_host_cannot_read_is_shown_as_it_is() {
    let mut running = with([started_workflow("w1", "run1")]);
    let pages = running.computer.host.pages();
    pages.workflow_is_unreadable("run1", "raw\u{7} record");
    open_work(&mut running, "w1");
    let raw = WorkflowShown::Raw("raw record".into());
    assert!(shown_workflow(&running).shown == raw);
}

#[test]
fn a_workflow_without_a_record_yet_is_waited_for() {
    let mut running = with([started_workflow("w1", "run1")]);
    open_work(&mut running, "w1");
    assert_eq!(shown_workflow(&running).shown, WorkflowShown::NothingYet);
    let host = running.computer.host.clone();
    host.pages().workflow_is("run1", workflow(true, "running"));
    running.wait(60);
    assert!(matches!(
        shown_workflow(&running).shown,
        WorkflowShown::Known(_)
    ));
}

#[test]
fn the_whole_output_is_read_only_when_asked_for() {
    let mut running = with_output("one\ntwo\nthree\n");
    assert_eq!(running.computer.host.pages().pages_asked(), 0);
    open_output(&mut running);
    let page = output(&running);
    assert_eq!(page.name, "Bash");
    let read = OutputShown::Read {
        text: "one\ntwo\nthree\n".into(),
        lines: Some(3),
        is_cut: false,
    };
    assert!(page.shown == read);
    assert_eq!(running.computer.host.pages().pages_asked(), 1);
}

#[test]
fn only_the_end_of_a_long_output_is_kept() {
    let mut running = with_output(&"a line\n".repeat(5_000));
    open_output(&mut running);
    let OutputShown::Read {
        text,
        lines,
        is_cut,
    } = &output(&running).shown
    else {
        panic!("沒有讀到輸出");
    };
    assert_eq!(text.chars().count(), 20_000);
    assert_eq!(*lines, Some(5_000));
    assert!(is_cut);
}

#[test]
fn the_end_of_an_output_longer_than_one_read_is_found_inside_wide_text() {
    let mut running = with_output(&format!("a{}完", "退款".repeat(70_000)));
    open_output(&mut running);
    let OutputShown::Read {
        text,
        lines,
        is_cut,
    } = &output(&running).shown
    else {
        panic!("沒有讀到輸出");
    };
    assert_eq!(text.chars().count(), 20_000);
    assert!(text.ends_with("退款完"));
    assert_eq!(*lines, None);
    assert!(is_cut);
    assert!(running.computer.host.pages().pages_asked() <= 5);
}

#[test]
fn an_output_that_is_gone_says_so() {
    let mut running = with_output("one");
    running.computer.host.pages().loses_outputs();
    open_output(&mut running);
    assert_eq!(output(&running).shown, OutputShown::Gone);
}

#[test]
fn an_output_not_read_offline_can_be_read_again() {
    let mut running = with_output("one");
    running.computer.host.goes_offline();
    running.settle();
    open_output(&mut running);
    assert_eq!(output(&running).shown, OutputShown::Failed);
    running.computer.host.comes_back();
    running.finish_retries();
    running.settle();
    in_page(&mut running, PageAct::ReadAgain);
    assert!(matches!(output(&running).shown, OutputShown::Read { .. }));
}

#[test]
fn an_older_host_is_said_to_need_an_update() {
    let running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.pages().are_unknown_to_the_host();
    host.writes(
        "t1",
        [started_workflow("w1", "run1"), truncated("b1", None)],
    );
    host.shows([FakeChat::new("t1", "Refund retries")]);
    host.goes_offline();
    let mut running = running;
    running.settle();
    host.comes_back();
    running.finish_retries();
    running.settle();
    open(&mut running, "Refund retries");
    running.settle();
    let view = running.state().view(&Viewer::Main).expect("主視窗");
    assert!(!view.host_reads_outputs);
    open_work(&mut running, "w1");
    assert_eq!(shown_workflow(&running).shown, WorkflowShown::HostTooOld);
}

#[test]
fn an_output_on_an_agents_page_belongs_to_that_agent() {
    let mut running = with([handed_off("c1", TESTS)]);
    let host = running.computer.host.clone();
    host.writes_agent("t1", "c1", [truncated("b2", Some(LONG))]);
    host.pages().keeps_output(LONG, "agent output");
    open_work(&mut running, "c1");
    let step = match &agent(&running).conversation.rows[0].content {
        RowContent::Steps(steps) => steps.all[0].id().clone(),
        _ => panic!("步驟"),
    };
    in_page(&mut running, PageAct::OpenOutput(step));
    assert!(matches!(output(&running).shown, OutputShown::Read { .. }));
    in_page(&mut running, PageAct::Leave);
    assert_eq!(agent(&running).work.call, "c1");
}

#[test]
fn another_chat_or_a_diff_takes_the_place_of_a_page() {
    let mut running = with_an_agent();
    let host = running.computer.host.clone();
    let diff = "@@ -0,0 +1 @@\n+one\n";
    host.changes()
        .are("csv-dates", [FakeFile::new("added", "a", diff)]);
    running.apply(Action::ToggleChatPanel);
    running.settle();
    open_work(&mut running, "c1");
    running.apply(Action::OpenDiff("a".into()));
    running.settle();
    assert!(page(&running).is_none());
    assert!(running.state().open_diff().is_some());

    open_work(&mut running, "c1");
    assert!(running.state().open_diff().is_none());
    running.apply(Action::LeavePage);
    assert!(page(&running).is_none());

    open_work(&mut running, "c1");
    open(&mut running, "Release notes");
    assert!(page(&running).is_none());
    open(&mut running, "Refund retries");
    assert!(page(&running).is_none());
}

#[test]
fn a_reply_behind_a_page_is_not_read_yet() {
    let mut running = with_an_agent();
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    open_work(&mut running, "c1");
    let refunds = || FakeChat::new("t1", "Refund retries");
    let replied = refunds()
        .status("done")
        .said("Done", "2099-01-01T00:00:00.000Z");
    for chat in [refunds().status("working"), replied] {
        let chats = [chat, FakeChat::new("t2", "Release notes")];
        running.computer.host.shows(chats);
        running.settle();
    }
    let chat = running.key("Refund retries");
    assert!(running.state().is_unread(&chat));
    in_page(&mut running, PageAct::Leave);
    assert!(!running.state().is_unread(&chat));
}

#[test]
fn a_chat_window_has_its_own_page() {
    let mut running = with_an_agent();
    open(&mut running, "Release notes");
    let chat = running.key("Refund retries");
    running.apply(Action::OpenChatWindow(chat.clone()));
    running.settle();
    let window = Viewer::Window(chat.clone());
    let open_work = ViewAct::OpenWork("c1".into());
    running.apply(Action::InView(window.clone(), open_work));
    running.settle();
    let view = running.state().view(&window).expect("聊天視窗");
    assert!(matches!(view.page(), Some(Page::Agent(_))));
    assert!(page(&running).is_none());
    running.apply(Action::CloseChatWindow(chat));
    running.settle();
}

#[test]
fn a_running_workflow_is_listed_but_is_not_an_agent() {
    let running = with([handed_off("c1", TESTS), started_workflow("w1", "run1")]);
    let work = running.state().background();
    let listed: Vec<_> = work
        .agents
        .iter()
        .map(|agent| (&*agent.name, agent.workflow.is_some()))
        .collect();
    assert_eq!(listed, [(TESTS, false), (RELEASE, true)]);
    assert_eq!(work.running(), 1);
}

#[test]
fn a_workflow_opened_offline_says_so_and_is_read_once_back() {
    let mut running = with_workflow(true, "running");
    running.computer.host.goes_offline();
    running.settle();
    open_work(&mut running, "w1");
    assert_eq!(shown_workflow(&running).shown, WorkflowShown::Unreadable);
    in_page(&mut running, PageAct::ReadAgain);
    assert_eq!(shown_workflow(&running).shown, WorkflowShown::Unreadable);

    running.computer.host.comes_back();
    running.finish_retries();
    running.settle();
    assert!(matches!(
        shown_workflow(&running).shown,
        WorkflowShown::Known(_)
    ));
}

fn asks_to_run(call: &str) -> FakeMessage {
    FakeMessage::new(&format!("m-{call}"), "assistant").calls(call, "Bash", "swift test")
}

fn result(call: &str, text: &str, source: Option<&str>) -> FakeMessage {
    let mut result = json!({
        "type": "toolResult", "callId": call, "text": text, "isError": false,
        "truncated": source.is_some(),
    });
    if let Some(source) = source {
        result["source"] = json!(source);
    }
    FakeMessage::new(&format!("r-{call}"), "user").part(result)
}

fn reconnect(running: &mut Running) {
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.comes_back();
    running.finish_retries();
    running.settle();
}

fn while_running(messages: impl IntoIterator<Item = FakeMessage>) -> Running {
    let mut running = with(messages);
    let host = running.computer.host.clone();
    host.pages().tells_running_output();
    host.shows([
        FakeChat::new("t1", "Refund retries").status("working"),
        FakeChat::new("t2", "Release notes"),
    ]);
    reconnect(&mut running);
    running
}

fn so_far(running: &Running) -> (&str, Option<u64>, bool) {
    match &output(running).shown {
        OutputShown::SoFar {
            text,
            lines,
            is_cut,
        } => (text, *lines, *is_cut),
        shown => panic!("不是目前的輸出:{shown:?}"),
    }
}

fn whole(running: &Running) -> (&str, Option<usize>) {
    match &output(running).shown {
        OutputShown::Read { text, lines, .. } => (text, *lines),
        shown => panic!("不是完整的輸出:{shown:?}"),
    }
}

fn running_asked(running: &Running) -> usize {
    running.computer.host.pages().running_asked()
}

#[test]
fn what_a_running_tool_has_printed_is_followed() {
    let mut running = while_running([asks_to_run("b1")]);
    let host = running.computer.host.clone();
    host.pages().prints("b1", "one\u{1b}[31m\ntwo\n", Some(2));
    let view = running.state().view(&Viewer::Main).expect("主視窗");
    assert!(view.host_tells_running_output);
    assert_eq!(running_asked(&running), 0);
    open_output(&mut running);
    assert_eq!(so_far(&running), ("one\ntwo\n", Some(2), false));
    assert_eq!(output(&running).state, OutputState::Running);

    host.pages().prints("b1", "one\ntwo\nthree\n", Some(3));
    running.wait(4);
    assert_eq!(so_far(&running), ("one\ntwo\nthree\n", Some(3), false));
}

#[test]
fn a_closed_running_output_is_no_longer_read() {
    let mut running = while_running([asks_to_run("b1")]);
    running.computer.host.pages().prints("b1", "one\n", Some(1));
    open_output(&mut running);
    running.wait(4);
    in_page(&mut running, PageAct::Leave);
    running.wait(4);
    let before = running_asked(&running);
    assert!(before > 0);
    running.wait(30);
    assert_eq!(running_asked(&running), before);
}

#[test]
fn a_running_output_gives_way_to_the_whole_one() {
    let mut running = while_running([asks_to_run("b1")]);
    let host = running.computer.host.clone();
    host.pages().prints("b1", "one\n", Some(1));
    open_output(&mut running);
    host.pages().ends("b1", None);
    running.wait(4);
    assert_eq!(so_far(&running).0, "one\n");
    assert_eq!(output(&running).state, OutputState::Ending);

    host.pages().keeps_output(LONG, "one\ntwo\nthree\n");
    host.writes("t1", [result("b1", "one", Some(LONG))]);
    running.settle();
    assert_eq!(whole(&running), ("one\ntwo\nthree\n", Some(3)));
    assert_eq!(output(&running).state, OutputState::Completed);
    let before = running_asked(&running);
    running.wait(30);
    assert_eq!(running_asked(&running), before);
}

#[test]
fn a_short_result_takes_the_place_of_the_running_output() {
    let mut running = while_running([asks_to_run("b1")]);
    let host = running.computer.host.clone();
    host.pages().prints("b1", "one\n", Some(1));
    open_output(&mut running);
    host.pages().ends("b1", None);
    host.writes("t1", [result("b1", "one\ntwo", None)]);
    running.wait(4);
    assert_eq!(whole(&running), ("one\ntwo", Some(2)));
    assert_eq!(output(&running).state, OutputState::Completed);
    assert_eq!(host.pages().pages_asked(), 0);
}

#[test]
fn an_output_the_host_cannot_find_yet_is_shown_once_it_can() {
    let mut running = while_running([asks_to_run("b1")]);
    let host = running.computer.host.clone();
    open_output(&mut running);
    assert_eq!(output(&running).shown, OutputShown::NotYet);
    host.pages().prints("b1", "one\n", Some(1));
    running.wait(4);
    assert_eq!(so_far(&running).0, "one\n");
}

#[test]
fn a_result_is_shown_even_when_the_host_never_found_the_running_output() {
    let mut running = while_running([asks_to_run("b1")]);
    let host = running.computer.host.clone();
    open_output(&mut running);
    host.writes("t1", [result("b1", "one", None)]);
    running.settle();
    assert_eq!(whole(&running), ("one", Some(1)));
    let before = running_asked(&running);
    running.wait(30);
    assert_eq!(running_asked(&running), before);
}

#[test]
fn a_command_left_in_the_background_is_followed_to_its_end() {
    for (call, told) in [
        ("b1", "Command running in background with ID: bback"),
        (
            "b1",
            "one\nCommand did not complete within its 120s timeout and was moved to the \
             background (ID: bback). Output is being written to: /tmp/bback.output.",
        ),
        (
            "b1",
            "Command was manually backgrounded by user with ID: bback",
        ),
        ("b1", "Command was moved to the background (ID: bback)."),
        (
            "agy-7:0",
            "Created At: now\nTool is running as a background task with task id: s/task-8\n\
             Log output:\none",
        ),
    ] {
        let mut running = while_running([asks_to_run(call), result(call, told, None)]);
        let host = running.computer.host.clone();
        host.pages().prints(call, "one\n", Some(1));
        open_output(&mut running);
        assert_eq!(so_far(&running).0, "one\n");
        assert!(output(&running).in_background);
        host.pages().ends(call, Some("one\ntwo\n"));
        running.wait(4);
        assert_eq!(whole(&running), ("one\ntwo\n", Some(2)));
        assert_eq!(output(&running).state, OutputState::Ended);
    }
}

#[test]
fn a_command_moved_to_the_background_midway_is_still_followed() {
    let mut running = while_running([asks_to_run("b1")]);
    let host = running.computer.host.clone();
    host.pages().prints("b1", "one\n", Some(1));
    open_output(&mut running);
    let moved = "Command did not complete within its 120s timeout and was moved to the \
                 background (ID: bback). Output is being written to: /tmp/bback.output.";
    host.writes("t1", [result("b1", moved, None)]);
    host.pages().prints("b1", "one\ntwo\n", Some(2));
    running.wait(4);
    assert_eq!(so_far(&running), ("one\ntwo\n", Some(2), false));
    assert_eq!(output(&running).state, OutputState::Running);
}

#[test]
fn a_finished_tool_that_only_mentions_a_background_command_is_over() {
    let about_claude = "Command running in background with ID: bback";
    let about_antigravity = "Tool is running as a background task with task id: s/task-8";
    for (call, tool, told) in [
        ("b1", "Grep", about_claude),
        (
            "b1",
            "Bash",
            "12: Command running in background with ID: bback",
        ),
        ("b1", "Bash", about_antigravity),
        ("agy-3:0", "view_file", about_antigravity),
    ] {
        let asked = FakeMessage::new("m1", "assistant").calls(call, tool, "logs");
        let running = while_running([asked, result(call, told, None)]);
        let steps = running.state().conversation().rows.iter();
        let mut steps = steps.filter_map(|row| match &row.content {
            RowContent::Steps(steps) => Some(steps.all[0].may_print_more()),
            _ => None,
        });
        assert_eq!(steps.next(), Some(false), "{call} {tool}");
    }
}

#[test]
fn a_background_output_no_longer_kept_is_gone() {
    let told = "Command running in background with ID: bback";
    let mut running = while_running([asks_to_run("b1"), result("b1", told, None)]);
    running.computer.host.pages().ends("b1", None);
    open_output(&mut running);
    assert_eq!(output(&running).shown, OutputShown::Gone);
}

#[test]
fn only_the_end_of_a_long_running_output_is_kept() {
    let mut running = while_running([asks_to_run("b1")]);
    let pages = running.computer.host.pages();
    pages.prints("b1", &"a line\n".repeat(5_000), Some(5_000));
    open_output(&mut running);
    let (text, lines, is_cut) = so_far(&running);
    assert_eq!(text.chars().count(), 20_000);
    assert_eq!((lines, is_cut), (Some(5_000), true));

    let pages = running.computer.host.pages();
    pages.prints_only_the_end_of("b1", "the end\n", 90_000);
    running.wait(4);
    assert_eq!(so_far(&running), ("the end\n", Some(90_000), true));
}

#[test]
fn a_running_output_stays_while_offline_and_goes_on_afterwards() {
    let mut running = while_running([asks_to_run("b1")]);
    let host = running.computer.host.clone();
    host.pages().prints("b1", "one\n", Some(1));
    open_output(&mut running);
    host.goes_offline();
    running.settle();
    assert_eq!(so_far(&running).0, "one\n");
    assert!(output(&running).is_behind);
    host.pages().prints("b1", "one\ntwo\n", Some(2));
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(so_far(&running).0, "one\ntwo\n");
    assert!(!output(&running).is_behind);
}

#[test]
fn a_running_output_on_an_agents_page_belongs_to_that_agent() {
    let mut running = while_running([handed_off("c1", TESTS)]);
    let host = running.computer.host.clone();
    host.writes_agent("t1", "c1", [asks_to_run("b2")]);
    host.pages().prints("b2", "one\n", Some(1));
    open_work(&mut running, "c1");
    let step = match &agent(&running).conversation.rows[0].content {
        RowContent::Steps(steps) => steps.all[0].id().clone(),
        _ => panic!("步驟"),
    };
    in_page(&mut running, PageAct::OpenOutput(step));
    assert_eq!(so_far(&running).0, "one\n");
}

#[test]
fn an_older_host_is_never_asked_for_a_running_output() {
    let mut running = with([asks_to_run("b1")]);
    let view = running.state().view(&Viewer::Main).expect("主視窗");
    assert!(!view.host_tells_running_output);
    open_output(&mut running);
    running.wait(10);
    assert_eq!(running_asked(&running), 0);
}

#[test]
fn only_what_may_still_print_can_be_opened_early() {
    let finished = asks_to_run("b2").part(json!({
        "type": "toolResult", "callId": "b2", "text": "ok", "isError": false,
    }));
    let running = while_running([asks_to_run("b1"), finished, handed_off("c1", TESTS)]);
    let rows = running.state().conversation().rows.iter();
    let steps = rows.flat_map(|row| match &row.content {
        RowContent::Steps(steps) => steps.all.clone(),
        _ => Vec::new(),
    });
    let may: Vec<_> = steps.map(|step| step.may_print_more()).collect();
    assert_eq!(may, [true, false, false]);
}

#[test]
fn reading_the_whole_output_again_keeps_it_until_the_new_one_arrives() {
    let mut running = with_output("one\n");
    open_output(&mut running);
    let host = running.computer.host.clone();
    host.pages().keeps_output(LONG, "one\ntwo\n");
    host.holds("conversation.tool_output");
    in_page(&mut running, PageAct::ReadAgain);
    assert_eq!(whole(&running), ("one\n", Some(1)));
    host.answers_again("conversation.tool_output");
    running.settle();
    assert_eq!(whole(&running), ("one\ntwo\n", Some(2)));
    assert!(!output(&running).is_behind);
    let before = host.pages().pages_asked();
    running.wait(30);
    assert_eq!(host.pages().pages_asked(), before);
}

#[test]
fn a_whole_output_that_cannot_be_read_again_stays_and_says_so() {
    let mut running = with_output("one\n");
    open_output(&mut running);
    running.computer.host.pages().loses_outputs();
    in_page(&mut running, PageAct::ReadAgain);
    assert_eq!(whole(&running), ("one\n", Some(1)));
    assert!(output(&running).is_behind);
}

#[test]
fn reading_a_whole_output_again_offline_keeps_it_and_reads_it_once_back() {
    let mut running = with_output("one\n");
    open_output(&mut running);
    let host = running.computer.host.clone();
    host.goes_offline();
    running.settle();
    in_page(&mut running, PageAct::ReadAgain);
    assert_eq!(whole(&running), ("one\n", Some(1)));
    assert!(output(&running).is_behind);
    host.pages().keeps_output(LONG, "one\ntwo\n");
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(whole(&running), ("one\ntwo\n", Some(2)));
    assert!(!output(&running).is_behind);
}

#[test]
fn an_output_with_nothing_more_to_read_stays_when_read_again() {
    let mut running = while_running([asks_to_run("b1")]);
    let host = running.computer.host.clone();
    host.pages().prints("b1", "one\n", Some(1));
    open_output(&mut running);
    host.writes("t1", [result("b1", "one\ntwo", None)]);
    running.settle();
    in_page(&mut running, PageAct::ReadAgain);
    assert_eq!(whole(&running), ("one\ntwo", Some(2)));
}
