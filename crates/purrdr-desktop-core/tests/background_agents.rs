use crate::support;

use jiff::Timestamp;
use purrdr_desktop_core::{
    Action, AgentRun, AgentStopTold, BackgroundAgent, BackgroundWork, Blocked, WorkToStop,
    WorkflowPhaseNow,
};
use purrdr_desktop_testing::{FakeChat, FakeMessage};
use serde_json::{Value, json};
use support::Running;
use support::writing::{open, opened, send, talking};

const TESTS: &str = "Write the refund tests";
const DOCS: &str = "Update the docs";

fn handed_off(call: &str, task: &str, title: &str, at: &str) -> FakeMessage {
    FakeMessage::new(&format!("m-{call}"), "assistant")
        .at(at)
        .part(json!({
            "type": "delegation", "kind": "subagent", "callId": call, "title": title,
            "agentType": "general-purpose", "isBackground": true,
        }))
        .part(json!({
            "type": "toolResult", "callId": call, "text": "", "isError": false,
            "delegation": {"outcome": "async_launched", "agentId": task},
        }))
}

fn ended(call: &str) -> FakeMessage {
    FakeMessage::new(&format!("e-{call}"), "user")
        .part(json!({"type": "taskNotification", "callId": call, "status": "completed"}))
}

fn shows(running: &mut Running, status: &'static str) {
    running.computer.host.shows([
        FakeChat::new("t1", "Refund retries").status(status),
        FakeChat::new("t2", "Release notes"),
    ]);
    running.settle();
}

fn with_two_agents() -> Running {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.agent()
        .has_in_background(&[(Some("a1"), TESTS), (Some("a2"), DOCS)]);
    host.writes(
        "t1",
        [
            handed_off("c1", "a1", TESTS, "2026-07-27T06:30:00Z"),
            handed_off("c2", "a2", DOCS, "2026-07-27T06:31:00Z"),
        ],
    );
    reconnect(&mut running);
    shows(&mut running, "working");
    running
}

fn reconnect(running: &mut Running) {
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.comes_back();
    running.finish_retries();
    running.settle();
}

fn work(running: &Running) -> &BackgroundWork {
    running.state().background()
}

fn names(running: &Running) -> Vec<&str> {
    let agents = work(running).agents.iter();
    agents.map(|agent| &*agent.name).collect()
}

fn agent<'a>(running: &'a Running, name: &str) -> &'a BackgroundAgent {
    let mut agents = work(running).agents.iter();
    agents
        .find(|agent| agent.name == name)
        .expect("背景子 Agent")
}

fn told(running: &Running) -> Option<AgentStopTold> {
    work(running).stop.as_ref().and_then(|stop| stop.told)
}

fn stop(running: &mut Running, name: &str) {
    let task = agent(running, name).task.clone().expect("能單獨停");
    let chat = opened(running);
    running.apply(Action::StopAgent(chat, task));
}

fn stop_all(running: &mut Running) {
    let chat = opened(running);
    running.apply(Action::StopAgents(chat));
}

fn time(at: &str) -> Timestamp {
    at.parse().expect("時間")
}

#[test]
fn every_background_agent_is_listed_with_when_it_began() {
    let running = with_two_agents();
    assert_eq!(names(&running), [TESTS, DOCS]);
    assert_eq!(work(&running).running(), 2);
    assert!(work(&running).can_stop_one);
    assert!(!work(&running).can_stop_all);
    let tests = agent(&running, TESTS);
    assert_eq!(tests.since, Some(time("2026-07-27T06:30:00Z")));
    assert_eq!(tests.run, AgentRun::Running);
    assert_eq!(tests.call.as_deref(), Some("c1"));
}

#[test]
fn the_list_follows_the_host_while_agents_run() {
    let mut running = with_two_agents();
    let host = running.computer.host.clone();
    host.agent().has_in_background(&[(Some("a2"), DOCS)]);
    running.wait(11);
    assert_eq!(names(&running), [DOCS]);

    host.agent().has_in_background(&[]);
    host.writes("t1", [ended("c2")]);
    running.settle();
    assert!(names(&running).is_empty());
}

#[test]
fn the_host_is_not_asked_again_and_again_when_nothing_runs() {
    let mut running = talking();
    running.computer.host.agent().has_in_background(&[]);
    reconnect(&mut running);
    let times = |running: &Running| running.computer.asked()["agent.background"];
    let before = times(&running);
    running.wait(60);
    assert_eq!(times(&running), before);
}

#[test]
fn only_the_chosen_agent_is_stopped() {
    let mut running = with_two_agents();
    let host = running.computer.host.clone();
    host.holds("agent.stop");
    stop(&mut running, TESTS);
    assert_eq!(agent(&running, TESTS).run, AgentRun::Stopping);
    assert_eq!(agent(&running, DOCS).run, AgentRun::Running);
    assert!(!work(&running).may_stop());

    host.agent().has_in_background(&[(Some("a2"), DOCS)]);
    host.answers_again("agent.stop");
    running.settle();
    assert_eq!(host.agent().background_stops(), [Some("a1".into())]);
    assert!(matches!(
        agent(&running, TESTS).run,
        AgentRun::Stopped(Some(_))
    ));
    assert_eq!(agent(&running, DOCS).run, AgentRun::Running);
    assert_eq!(work(&running).running(), 1);
    assert_eq!(told(&running), None);
}

#[test]
fn stopped_agents_leave_when_the_next_turn_begins() {
    let mut running = with_two_agents();
    stop(&mut running, TESTS);
    let host = running.computer.host.clone();
    host.agent().has_in_background(&[(Some("a2"), DOCS)]);
    shows(&mut running, "idle");
    assert_eq!(names(&running), [TESTS, DOCS]);
    shows(&mut running, "working");
    assert_eq!(names(&running), [DOCS]);
}

#[test]
fn what_the_host_says_about_stopping_one_is_told_as_it_is() {
    let cases = [
        ("gone", json!({}), AgentStopTold::Gone),
        ("unsupported", json!({}), AgentStopTold::Unsupported),
        ("ambiguous", json!({}), AgentStopTold::CannotTellApart),
        ("input_not_empty", json!({}), AgentStopTold::HasDraft),
        ("blocked", json!({}), AgentStopTold::NeedsAnswer),
        ("unreadable", json!({}), AgentStopTold::NotStopped),
        ("not_stopped", json!({}), AgentStopTold::Unsure),
        (
            "stopped",
            json!({"is_left_on_agent": true}),
            AgentStopTold::TerminalLeftOnIt,
        ),
        (
            "stopped",
            json!({"leaves_shells": true, "background_shells": 2}),
            AgentStopTold::StoppedLeavingCommands(Some(2)),
        ),
    ];
    for (outcome, more, expected) in cases {
        let mut running = with_two_agents();
        let agents = running.computer.host.clone();
        agents.agent().stops_background_with(outcome, more);
        stop(&mut running, TESTS);
        assert_eq!(told(&running), Some(expected), "{outcome}");
        let chat = opened(&running);
        running.apply(Action::DismissAgentStop(chat));
        assert_eq!(told(&running), None, "{outcome}");
    }
}

#[test]
fn an_unknown_outcome_is_never_sent_again() {
    let mut running = with_two_agents();
    let host = running.computer.host.clone();
    host.holds("agent.stop");
    stop(&mut running, TESTS);
    reconnect(&mut running);
    host.answers_again("agent.stop");
    running.settle();
    assert_eq!(told(&running), Some(AgentStopTold::Unsure));
    running.wait(30);
    assert!(host.agent().background_stops().len() <= 1);
    assert_eq!(told(&running), Some(AgentStopTold::Unsure));

    host.agent().has_in_background(&[(Some("a2"), DOCS)]);
    running.wait(11);
    assert_eq!(told(&running), None);
    assert_eq!(names(&running), [DOCS]);
}

#[test]
fn every_agent_is_stopped_when_the_host_cannot_stop_one() {
    let mut running = with_two_agents();
    let host = running.computer.host.clone();
    host.agent().only_stops_every_background_agent();
    running.wait(11);
    assert_eq!(names(&running), [TESTS, DOCS]);
    assert!(!work(&running).can_stop_one);
    assert!(work(&running).can_stop_all);

    stop_all(&mut running);
    assert_eq!(host.agent().background_stops(), [None]);
    assert_eq!(work(&running).running(), 0);
    assert_eq!(names(&running), [TESTS, DOCS]);
}

#[test]
fn an_older_host_still_shows_what_the_conversation_says() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.writes(
        "t1",
        [handed_off("c1", "a1", TESTS, "2026-07-27T06:30:00Z")],
    );
    running.settle();
    assert_eq!(names(&running), [TESTS]);
    assert!(work(&running).can_stop_all);
    assert_eq!(running.computer.asked().get("agent.background"), None);
    host.writes("t1", [ended("c1")]);
    running.settle();
    assert!(names(&running).is_empty());
}

#[test]
fn what_stopping_every_agent_leaves_behind_is_told() {
    let cases: [(&str, Value, AgentStopTold); 5] = [
        (
            "stopped",
            json!({"background_shells": 1}),
            AgentStopTold::StoppedLeavingCommands(Some(1)),
        ),
        (
            "stopped",
            json!({"background_agents": 1}),
            AgentStopTold::StillRunning,
        ),
        ("accepted", json!({}), AgentStopTold::Requested),
        ("not_stopped", json!({}), AgentStopTold::StillRunning),
        ("unsupported", json!({}), AgentStopTold::Unsupported),
    ];
    for (outcome, more, expected) in cases {
        let mut running = with_two_agents();
        let host = running.computer.host.clone();
        host.agent().only_stops_every_background_agent();
        running.wait(11);
        host.agent().stops_background_with(outcome, more);
        stop_all(&mut running);
        assert_eq!(told(&running), Some(expected), "{outcome}");
    }
}

#[test]
fn a_read_only_computer_sees_the_agents_but_cannot_stop_them() {
    let mut running = with_two_agents();
    let host = running.computer.host.clone();
    host.terminal().is_read_only();
    reconnect(&mut running);
    assert_eq!(names(&running), [TESTS, DOCS]);
    assert_eq!(work(&running).blocked, Some(Blocked::ReadOnly));
    stop(&mut running, TESTS);
    assert_eq!(told(&running), Some(AgentStopTold::ReadOnly));
    assert!(host.agent().background_stops().is_empty());
}

#[test]
fn a_host_that_cannot_stop_says_it_is_too_old() {
    let mut running = talking();
    running.computer.host.agent().is_too_old_to_stop();
    reconnect(&mut running);
    assert!(work(&running).host_is_too_old);
}

#[test]
fn each_chat_has_its_own_agents() {
    let mut running = with_two_agents();
    let host = running.computer.host.clone();
    host.agent().has_in_background(&[]);
    open(&mut running, "Release notes");
    assert!(names(&running).is_empty());
}

#[test]
fn work_counts_from_when_it_was_seen_to_begin() {
    let mut running = talking();
    assert_eq!(running.state().working_since(), None);
    send(&mut running, "Try again");
    shows(&mut running, "working");
    let began = running.state().working_since().expect("開始時間");
    running.wait(5);
    shows(&mut running, "working");
    assert_eq!(running.state().working_since(), Some(began));
    shows(&mut running, "idle");
    assert_eq!(running.state().working_since(), None);
}

#[test]
fn work_that_was_already_going_counts_from_the_last_thing_asked() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.writes(
        "t2",
        [FakeMessage::user("u9", "Shorten them").at("2026-07-27T06:20:00Z")],
    );
    host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes").status("working"),
    ]);
    running.settle();
    open(&mut running, "Release notes");
    assert_eq!(
        running.state().working_since(),
        Some(time("2026-07-27T06:20:00Z"))
    );
}

#[test]
fn work_without_a_known_beginning_has_no_time() {
    let mut running = talking();
    running.computer.host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes").status("working"),
    ]);
    running.settle();
    open(&mut running, "Release notes");
    assert_eq!(running.state().working_since(), None);
}

const RELEASE: &str = "Check the release";
const NIGHTLY: &str = "Check the nightly";

fn started_workflow(call: &str, run: &str, title: &str) -> FakeMessage {
    FakeMessage::new(&format!("m-{call}"), "assistant")
        .at("2026-07-27T06:30:00Z")
        .part(json!({
            "type": "delegation", "kind": "workflow", "callId": call, "title": title,
            "isBackground": true,
        }))
        .part(json!({
            "type": "toolResult", "callId": call, "text": "", "isError": false,
            "delegation": {"outcome": "workflow_launched", "runId": run},
        }))
}

fn workflow(is_running: bool, phase: Option<(u64, Option<u64>)>) -> Value {
    let mut run = json!({
        "is_running": is_running, "logs": [], "agent_count": 0, "phases": [],
    });
    if let Some((number, of)) = phase {
        run["current_phase"] = number.into();
        run["phase_count"] = of.into();
    }
    run
}

fn with_two_workflows() -> Running {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.pages().stops_workflows();
    for run in ["run1", "run2"] {
        host.pages()
            .workflow_is(run, workflow(true, Some((2, Some(3)))));
        host.pages().workflow_can_be_stopped(run, true);
    }
    host.writes(
        "t1",
        [
            started_workflow("w1", "run1", RELEASE),
            started_workflow("w2", "run2", NIGHTLY),
        ],
    );
    reconnect(&mut running);
    shows(&mut running, "working");
    running
}

fn stop_workflow(running: &mut Running, name: &str) {
    let run = agent(running, name).workflow.clone().expect("Workflow");
    let chat = opened(running);
    running.apply(Action::StopWorkflow(chat, run.id));
    running.settle();
}

fn can_stop(running: &Running, name: &str) -> bool {
    matches!(
        work(running).stops(agent(running, name)),
        Some(WorkToStop::Workflow(_))
    )
}

fn phase(running: &Running, name: &str) -> Option<WorkflowPhaseNow> {
    agent(running, name)
        .workflow
        .as_ref()
        .expect("Workflow")
        .phase
}

#[test]
fn a_running_workflow_tells_its_phase_and_whether_it_can_be_stopped() {
    let mut running = with_two_workflows();
    let host = running.computer.host.clone();
    let second = WorkflowPhaseNow {
        number: 2,
        of: Some(3),
    };
    assert_eq!(phase(&running, RELEASE), Some(second));
    assert!(can_stop(&running, RELEASE));
    assert_eq!(work(&running).running(), 0);
    assert_eq!(work(&running).under_way(), 2);

    host.pages()
        .workflow_is("run1", workflow(true, Some((3, None))));
    host.pages().workflow_is("run2", workflow(true, None));
    host.pages().workflow_can_be_stopped("run2", false);
    running.wait(5);
    let third = WorkflowPhaseNow {
        number: 3,
        of: None,
    };
    assert_eq!(phase(&running, RELEASE), Some(third));
    assert_eq!(phase(&running, NIGHTLY), None);
    assert!(!can_stop(&running, NIGHTLY));
}

#[test]
fn only_the_chosen_workflow_is_stopped() {
    let mut running = with_two_workflows();
    let host = running.computer.host.clone();
    stop_workflow(&mut running, RELEASE);
    assert_eq!(host.agent().workflow_stops(), ["run1"]);
    assert!(host.agent().background_stops().is_empty());
    assert!(matches!(
        agent(&running, RELEASE).run,
        AgentRun::Stopped(Some(_))
    ));
    assert_eq!(agent(&running, NIGHTLY).run, AgentRun::Running);
    assert_eq!(names(&running).len(), 2);
    assert_eq!(told(&running), None);
}

#[test]
fn a_workflow_that_did_not_simply_stop_says_what_happened() {
    for (outcome, expected) in [
        ("gone", AgentStopTold::Gone),
        ("unreadable", AgentStopTold::NotStopped),
        ("not_stopped", AgentStopTold::Unsure),
        ("ambiguous", AgentStopTold::CannotTellApart),
        ("input_not_empty", AgentStopTold::HasDraft),
        ("blocked", AgentStopTold::NeedsAnswer),
        ("unsupported", AgentStopTold::Unsupported),
    ] {
        let mut running = with_two_workflows();
        let host = running.computer.host.clone();
        host.agent().stops_background_with(outcome, json!({}));
        stop_workflow(&mut running, RELEASE);
        assert_eq!(told(&running), Some(expected), "{outcome}");
        assert_eq!(agent(&running, RELEASE).run, AgentRun::Running);
        let stop = work(&running).stop.clone().expect("結果");
        assert_eq!(stop.name.as_deref(), Some(RELEASE));
        assert!(matches!(stop.which, Some(WorkToStop::Workflow(_))));
        running.wait(60);
        assert_eq!(host.agent().workflow_stops().len(), 1, "{outcome}");
    }
}

#[test]
fn a_workflow_stop_cut_off_is_not_sent_again() {
    let mut running = with_two_workflows();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    stop_workflow(&mut running, RELEASE);
    assert_eq!(agent(&running, RELEASE).run, AgentRun::Stopping);
    assert_eq!(agent(&running, NIGHTLY).run, AgentRun::Running);
    assert!(!work(&running).may_stop());
    reconnect(&mut running);
    host.agent().answers_at_once();
    running.settle();
    assert_eq!(told(&running), Some(AgentStopTold::Unsure));
    running.wait(30);
    assert_eq!(host.agent().workflow_stops().len(), 1);
    assert_eq!(told(&running), Some(AgentStopTold::Unsure));

    host.pages().workflow_is("run1", workflow(false, None));
    running.wait(5);
    assert_eq!(told(&running), None);
    assert_eq!(names(&running), [NIGHTLY]);
}

#[test]
fn a_workflow_that_already_ended_is_not_asked_to_stop() {
    let mut running = with_two_workflows();
    let host = running.computer.host.clone();
    let run = agent(&running, RELEASE).workflow.clone().expect("Workflow");
    host.pages().workflow_is("run1", workflow(false, None));
    running.wait(5);
    assert_eq!(names(&running), [NIGHTLY]);
    let chat = opened(&running);
    running.apply(Action::StopWorkflow(chat, run.id));
    running.settle();
    assert_eq!(told(&running), Some(AgentStopTold::Gone));
    assert!(host.agent().workflow_stops().is_empty());
}

#[test]
fn an_older_host_is_not_asked_about_workflows_behind_the_chat() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.pages()
        .workflow_is("run1", workflow(true, Some((2, Some(3)))));
    host.writes("t1", [started_workflow("w1", "run1", RELEASE)]);
    shows(&mut running, "working");
    running.wait(30);
    assert_eq!(names(&running), [RELEASE]);
    assert_eq!(phase(&running, RELEASE), None);
    assert!(!can_stop(&running, RELEASE));
    let asked = running.computer.asked();
    assert_eq!(asked.get("transcript.workflow_run"), None);
}

#[test]
fn workflows_of_a_chat_no_longer_shown_are_not_read() {
    let mut running = with_two_workflows();
    open(&mut running, "Release notes");
    running.wait(5);
    let times = |running: &Running| {
        let asked = running.computer.asked();
        asked.get("transcript.workflow_run").copied()
    };
    let before = times(&running);
    assert!(before.is_some());
    running.wait(30);
    assert_eq!(times(&running), before);
}

#[test]
fn a_workflow_started_again_is_listed_and_can_be_stopped() {
    let mut running = with_two_workflows();
    let host = running.computer.host.clone();
    host.pages().workflow_is("run1", workflow(false, None));
    running.wait(5);
    assert_eq!(names(&running), [NIGHTLY]);
    host.pages()
        .workflow_is("run1", workflow(true, Some((1, Some(3)))));
    host.writes("t1", [started_workflow("w3", "run1", RELEASE)]);
    running.wait(5);
    assert_eq!(names(&running), [NIGHTLY, RELEASE]);
    let first = WorkflowPhaseNow {
        number: 1,
        of: Some(3),
    };
    assert_eq!(phase(&running, RELEASE), Some(first));
    assert!(can_stop(&running, RELEASE));
}

#[test]
fn a_workflow_started_again_after_i_stopped_it_is_listed_again() {
    let mut running = with_two_workflows();
    let host = running.computer.host.clone();
    stop_workflow(&mut running, RELEASE);
    host.pages().workflow_is("run1", workflow(true, None));
    host.writes("t1", [started_workflow("w3", "run1", RELEASE)]);
    running.wait(5);
    let runs: Vec<_> = work(&running)
        .agents
        .iter()
        .map(|agent| agent.run)
        .collect();
    assert!(matches!(
        runs[..],
        [AgentRun::Stopped(_), AgentRun::Running, AgentRun::Running]
    ));
}

#[test]
fn a_workflow_seen_to_end_before_the_answer_is_still_told_as_stopped() {
    let mut running = with_two_workflows();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    stop_workflow(&mut running, RELEASE);
    host.pages().workflow_is("run1", workflow(false, None));
    running.wait(5);
    host.agent().answers_at_once();
    running.settle();
    assert_eq!(told(&running), None);
    assert!(matches!(
        agent(&running, RELEASE).run,
        AgentRun::Stopped(Some(_))
    ));
}
