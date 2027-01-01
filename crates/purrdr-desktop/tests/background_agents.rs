use crate::support;

use gpui_kit::TestAppContext;
use jiff::{SignedDuration, Timestamp};
use purrdr_desktop::System;
use purrdr_desktop_testing::{FakeChat, FakeFile, FakeMessage};
use serde_json::json;
use support::{Screen, add_host};

const CHAT: &str = "Refund retries, Working, Studio Mac";
const TESTS: &str = "Write the refund tests";
const DOCS: &str = "Update the docs";

fn ago(minutes: i64) -> String {
    let passed = SignedDuration::from_secs(minutes * 60 + 5);
    (Timestamp::now() - passed).to_string()
}

fn handed_off(call: &str, task: &str, title: &str, minutes: i64) -> FakeMessage {
    FakeMessage::new(&format!("m-{call}"), "assistant")
        .at(&ago(minutes))
        .part(json!({
            "type": "delegation", "kind": "subagent", "callId": call, "title": title,
            "isBackground": true,
        }))
        .part(json!({
            "type": "toolResult", "callId": call, "text": "", "isError": false,
            "delegation": {"outcome": "async_launched", "agentId": task},
        }))
}

fn at_work(system: System, stops_one: bool, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1180.);
    let host = screen.computer.host.clone();
    if stops_one {
        host.agent()
            .has_in_background(&[(Some("a1"), TESTS), (Some("a2"), DOCS)]);
    }
    add_host(&mut screen, "Studio Mac");
    host.writes(
        "t1",
        [
            FakeMessage::user("u1", "Why do refunds fail?").at(&ago(12)),
            handed_off("c1", "a1", TESTS, 4),
            handed_off("c2", "a2", DOCS, 1),
        ],
    );
    host.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, CHAT);
    screen.click(main, "toggle-chat-panel");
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
fn the_panel_lists_what_runs_in_the_background(cx: &mut TestAppContext) {
    let mut screen = at_work(System::Mac, true, cx);
    reads(
        &mut screen,
        &[
            "Background Agents",
            "2 running",
            "Write the refund tests, Running · 4 min",
            "Update the docs, Running · 1 min",
            "Stop Write the refund tests",
        ],
    );
    let main = screen.main;
    assert!(!screen.has(main, "stop-all-agents"));
}

#[gpui_kit::test]
fn working_tells_how_long_and_with_how_many(cx: &mut TestAppContext) {
    let mut screen = at_work(System::Mac, true, cx);
    let main = screen.main;
    let since = screen.find(main, "working-for");
    let since = since.label().expect("多久").to_owned();
    assert!(since.starts_with("12m "), "{since}");
    reads(&mut screen, &["Working", "2 background agents"]);
}

#[gpui_kit::test]
fn one_agent_is_stopped_after_asking(cx: &mut TestAppContext) {
    let mut screen = at_work(System::Mac, true, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    screen.click_label(main, "Stop Write the refund tests");
    let asked = screen.panels.question().expect("先問");
    assert!(asked.is_destructive);
    assert_eq!(asked.yes, "Stop");
    assert!(screen.is_asked(main, "Stop “Write the refund tests”?"));
    let told = "Only this background agent stops. The chat and other work continue, and files it already changed stay as they are.";
    assert!(screen.is_asked(main, told));
    screen.answer(main, false);
    assert!(host.agent().background_stops().is_empty());

    host.agent().has_in_background(&[(Some("a2"), DOCS)]);
    screen.click_label(main, "Stop Write the refund tests");
    screen.answer(main, true);
    assert_eq!(host.agent().background_stops(), [Some("a1".into())]);
    let read = screen.read_by_screen_reader(main);
    let stopped = |line: &String| line.starts_with("Write the refund tests, Stopped · ");
    assert!(read.iter().any(stopped), "{read:?}");
    reads(&mut screen, &["1 running", "1 background agent"]);
}

#[gpui_kit::test]
fn an_agent_that_does_not_stop_is_told_and_tried_again_only_when_asked(cx: &mut TestAppContext) {
    let mut screen = at_work(System::Windows, true, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.agent()
        .stops_background_with("input_not_empty", json!({}));
    screen.click_label(main, "Stop Write the refund tests");
    screen.answer(main, true);
    let told = "The Background Agent Didn’t Stop. There’s unsent text in the terminal. Send or clear it, then try again.";
    reads(&mut screen, &[told]);
    assert_eq!(host.agent().background_stops().len(), 1);
    screen.click(main, "stop-agent-again");
    assert_eq!(host.agent().background_stops().len(), 2);
    screen.click(main, "dismiss-agent-stop");
    assert!(!screen.shows(main, told));
}

#[gpui_kit::test]
fn every_agent_is_stopped_together_when_the_host_cannot_stop_one(cx: &mut TestAppContext) {
    let mut screen = at_work(System::Mac, false, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    assert!(!screen.shows(main, "Stop Write the refund tests"));
    host.agent()
        .stops_background_with("stopped", json!({"background_shells": 1}));
    screen.click(main, "stop-all-agents");
    assert!(screen.is_asked(main, "Stop 2 Background Agents?"));
    screen.answer(main, true);
    assert_eq!(host.agent().background_stops(), [None]);
    reads(
        &mut screen,
        &["1 Background Command Is Still Running. Purrdr can’t stop it. Stop it on Studio Mac."],
    );
}

#[gpui_kit::test]
fn the_chat_menu_stops_one_too(cx: &mut TestAppContext) {
    let mut screen = at_work(System::Mac, true, cx);
    let main = screen.main;
    screen.choose("Stop “Update the docs”…");
    assert!(screen.is_asked(main, "Stop “Update the docs”?"));
    screen.answer(main, true);
    let host = screen.computer.host.clone();
    assert_eq!(host.agent().background_stops(), [Some("a2".into())]);
}

#[gpui_kit::test]
fn a_computer_that_only_watches_sees_why_it_cannot_stop(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.resize(1180.);
    let host = screen.computer.host.clone();
    host.terminal().is_read_only();
    host.agent().has_in_background(&[(Some("a1"), TESTS)]);
    add_host(&mut screen, "Studio Mac");
    host.writes("t1", [handed_off("c1", "a1", TESTS, 4)]);
    host.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, CHAT);
    screen.click(main, "toggle-chat-panel");
    reads(
        &mut screen,
        &["This computer can only watch Studio Mac, so it can’t stop work."],
    );
    let stop = screen.look_up("Stop Write the refund tests");
    assert_eq!(stop.disabled(), Some(true));
}

#[gpui_kit::test]
fn an_old_host_is_asked_to_update(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.resize(1180.);
    let host = screen.computer.host.clone();
    host.agent().is_too_old_to_stop();
    add_host(&mut screen, "Studio Mac");
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Refund retries, Idle, Studio Mac");
    screen.click(main, "toggle-chat-panel");
    reads(
        &mut screen,
        &["Update the Host Service to See Background Agents"],
    );
}

#[gpui_kit::test]
fn what_came_of_stopping_is_told_without_the_panel(cx: &mut TestAppContext) {
    let mut screen = at_work(System::Mac, true, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.agent().stops_background_with("not_stopped", json!({}));
    screen.click(main, "toggle-chat-panel");
    screen.choose("Stop “Update the docs”…");
    screen.answer(main, true);
    let told = "Couldn’t Confirm It Stopped. It may still be running. The real status shows after the next update.";
    let times = |screen: &mut Screen| {
        let read = screen.read_by_screen_reader(main);
        read.iter().filter(|line| *line == told).count()
    };
    assert_eq!(times(&mut screen), 1);
    screen.click(main, "toggle-chat-panel");
    assert_eq!(times(&mut screen), 1);
    screen.click(main, "dismiss-agent-stop");
    assert_eq!(times(&mut screen), 0);
}

#[gpui_kit::test]
fn a_stop_that_failed_is_told_beside_a_diff_and_the_terminal(cx: &mut TestAppContext) {
    const TOLD: &str = "The Background Agent Didn’t Stop. There’s unsent text in the terminal. Send or clear it, then try again.";
    let mut screen = at_work(System::Mac, true, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    let file = FakeFile::new("untracked", "a", "@@ -0,0 +1 @@\n+one\n");
    host.changes().are("main", [file]);
    screen.click(main, "reload-changes");
    host.agent()
        .stops_background_with("input_not_empty", json!({}));
    screen.click_label(main, "Stop Write the refund tests");
    screen.answer(main, true);
    reads(&mut screen, &[TOLD]);
    screen.click(main, "changed-a");
    assert!(screen.has(main, "diff"));
    reads(&mut screen, &[TOLD]);
    screen.choose("Show Terminal");
    assert!(!screen.has(main, "diff"));
    reads(&mut screen, &[TOLD]);
    screen.click(main, "dismiss-agent-stop");
    assert!(!screen.shows(main, TOLD));
}

#[gpui_kit::test]
fn an_agent_being_stopped_keeps_its_button_dimmed(cx: &mut TestAppContext) {
    let mut screen = at_work(System::Mac, true, cx);
    let main = screen.main;
    screen.computer.host.holds("agent.stop");
    screen.click_label(main, "Stop Write the refund tests");
    screen.answer(main, true);
    reads(&mut screen, &["Write the refund tests, Stopping…"]);
    let stop = screen.look_up("Stop Write the refund tests");
    assert_eq!(stop.disabled(), Some(true));
}

#[gpui_kit::test]
fn an_agent_that_can_be_opened_is_marked(cx: &mut TestAppContext) {
    let mut screen = at_work(System::Mac, true, cx);
    let main = screen.main;
    let row = screen.find(main, ("background-agent", 0_usize)).bounds();
    let mark = screen.find(main, ("opens-agent", 0_usize)).bounds();
    let stop = screen.look_up("Stop Write the refund tests").bounds();
    assert!(stop.right() <= mark.left() && mark.right() <= row.right());
}

#[gpui_kit::test]
fn a_stop_that_came_too_late_names_the_agent(cx: &mut TestAppContext) {
    let mut screen = at_work(System::Mac, true, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    for (outcome, told) in [
        (
            "gone",
            "“Update the docs” Has Already Finished. Nothing was stopped.",
        ),
        (
            "ambiguous",
            "Can’t Tell Which One Is “Update the docs”. Another one has the same name. Nothing was stopped.",
        ),
    ] {
        host.agent().stops_background_with(outcome, json!({}));
        screen.click_label(main, "Stop Update the docs");
        screen.answer(main, true);
        reads(&mut screen, &[told]);
        screen.click(main, "dismiss-agent-stop");
    }
}

#[gpui_kit::test]
fn an_old_host_is_named_where_the_command_runs(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.resize(1180.);
    let host = screen.computer.host.clone();
    host.agent().is_too_old_to_stop();
    add_host(&mut screen, "Studio Mac");
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Refund retries, Idle, Studio Mac");
    screen.click(main, "toggle-chat-panel");
    let told = "Update the Host Service to See Background Agents. Run this on Studio Mac:";
    reads(&mut screen, &[told]);
}
