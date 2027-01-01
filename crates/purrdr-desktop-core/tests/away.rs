use crate::support;

use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use purrdr_desktop_core::{
    Action, Away, Columns, ConversationPhase, Place, RowContent, ViewAct, Viewer,
};
use purrdr_desktop_testing::{FakeChat, FakeMessage, Timers};
use serde_json::json;
use support::Running;

const REFUNDS: &str = "Refund retries";
const NOTES: &str = "Release notes";

fn at(minutes: i64) -> String {
    (Timestamp::now() + SignedDuration::from_mins(minutes)).to_string()
}

fn user(id: &str, text: &str, minutes: i64) -> FakeMessage {
    FakeMessage::user(id, text).at(&at(minutes))
}

fn agent(id: &str, text: &str, minutes: i64) -> FakeMessage {
    FakeMessage::agent(id, text).at(&at(minutes))
}

fn chats(status: &'static str, last: Option<&str>) -> [FakeChat; 2] {
    let refunds = FakeChat::new("t1", REFUNDS).status(status);
    let refunds = match last {
        Some(said) => refunds.said(said, &at(30)),
        None => refunds,
    };
    [refunds, FakeChat::new("t2", NOTES)]
}

fn left_a_chat() -> Running {
    let mut running = Running::with_a_host();
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    let host = running.computer.host.clone();
    host.writes("t1", [user("u1", "Speed up the home page", -5)]);
    host.shows(chats("working", None));
    running.settle();
    open(&mut running, REFUNDS);
    open(&mut running, NOTES);
    running
}

fn open(running: &mut Running, name: &str) {
    running.apply(Action::OpenChat(running.key(name)));
}

fn pass(running: &Running, minutes: u64) {
    let time = Duration::from_secs(minutes * 60);
    running.computer.sleeps(time, Timers::Stop);
}

fn two_turns() -> Vec<FakeMessage> {
    vec![
        agent("a1", "I measured it first.", 2),
        FakeMessage::new("a2", "assistant")
            .at(&at(8))
            .calls("c1", "Read", "home.rs"),
        FakeMessage::new("r1", "user")
            .at(&at(9))
            .returned("c1", "fn home() {}"),
        user("u2", "Keep the images", 12),
        agent("a3", "The images are smaller.", 14),
        agent("a4", "All tests pass.", 29),
    ]
}

fn shown(running: &Running) -> Vec<String> {
    let rows = running.state().conversation().rows.iter();
    let shown = rows.map(|row| match &row.content {
        RowContent::User(said) => said.text.clone(),
        RowContent::Prose(text) => text.clone(),
        RowContent::Away(Away::Reading) => "reading".into(),
        RowContent::Away(Away::Done { turns, minutes, .. }) => format!("{turns} in {minutes}"),
        RowContent::Steps(steps) => format!("{} steps", steps.all.len()),
        RowContent::Time(_) => "time".into(),
        _ => "other".into(),
    });
    shown.collect()
}

#[test]
fn coming_back_after_a_while_tells_what_was_done_and_for_how_long() {
    let mut running = left_a_chat();
    pass(&running, 40);
    running.computer.host.writes("t1", two_turns());
    open(&mut running, REFUNDS);
    let all = [
        "time",
        "Speed up the home page",
        "2 in 17",
        "I measured it first.",
        "1 steps",
        "Keep the images",
        "The images are smaller.",
        "time",
        "All tests pass.",
    ];
    assert_eq!(shown(&running), all);

    running.apply(Action::InView(Viewer::Main, ViewAct::ToggleAway));
    assert_eq!(
        shown(&running),
        [
            "time",
            "Speed up the home page",
            "2 in 17",
            "All tests pass."
        ]
    );
    running.apply(Action::InView(Viewer::Main, ViewAct::ToggleAway));
    assert_eq!(shown(&running), all);
}

#[test]
fn a_reply_that_is_only_a_diagram_or_a_formula_is_told() {
    for said in ["```mermaid\ngraph TD; A-->B\n```", "$$x^2$$"] {
        let mut running = left_a_chat();
        pass(&running, 40);
        let host = running.computer.host.clone();
        host.writes("t1", [user("u2", "Draw it", 5), agent("a1", said, 9)]);
        open(&mut running, REFUNDS);
        assert!(shown(&running).contains(&"1 in 4".to_owned()), "{said}");
    }
}

#[test]
fn a_short_absence_is_not_told() {
    let mut running = left_a_chat();
    pass(&running, 14);
    let host = running.computer.host.clone();
    host.writes("t1", [agent("a1", "Done.", 5)]);
    open(&mut running, REFUNDS);
    assert_eq!(shown(&running), ["time", "Speed up the home page", "Done."]);
}

#[test]
fn an_absence_without_a_reply_is_not_told() {
    let mut running = left_a_chat();
    pass(&running, 40);
    let host = running.computer.host.clone();
    host.writes("t1", [user("u2", "Are you there?", 5)]);
    open(&mut running, REFUNDS);
    assert_eq!(
        shown(&running),
        ["time", "Speed up the home page", "Are you there?"]
    );
}

#[test]
fn what_is_said_after_coming_back_does_not_count() {
    let mut running = left_a_chat();
    pass(&running, 40);
    let host = running.computer.host.clone();
    host.writes("t1", [agent("a1", "One.", 5), agent("a2", "Two.", 8)]);
    open(&mut running, REFUNDS);
    host.writes("t1", [user("u2", "Go on", 45), agent("a3", "Three.", 50)]);
    running.settle();
    assert!(shown(&running).contains(&"1 in 3".to_owned()));
    running.apply(Action::InView(Viewer::Main, ViewAct::ToggleAway));
    assert_eq!(
        shown(&running),
        [
            "time",
            "Speed up the home page",
            "1 in 3",
            "Two.",
            "time",
            "Go on",
            "Three."
        ]
    );
}

#[test]
fn leaving_the_window_counts_as_leaving_the_chat_and_survives_reopening() {
    let mut running = left_a_chat();
    open(&mut running, REFUNDS);
    running.apply(Action::LookAtMainWindow(None));
    let host = running.computer.host.clone();
    pass(&running, 40);
    host.writes("t1", [agent("a1", "One.", 5)]);
    let mut running = running.reopen();
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    assert_eq!(
        shown(&running),
        ["time", "Speed up the home page", "1 in 0", "One."]
    );
}

#[test]
fn a_moment_in_another_window_keeps_what_was_told() {
    let mut running = left_a_chat();
    pass(&running, 40);
    let host = running.computer.host.clone();
    host.writes("t1", [agent("a1", "One.", 5)]);
    open(&mut running, REFUNDS);
    running.apply(Action::LookAtMainWindow(None));
    pass(&running, 1);
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    assert!(shown(&running).contains(&"1 in 0".to_owned()));
}

#[test]
fn no_number_is_told_until_everything_is_read() {
    let mut running = left_a_chat();
    pass(&running, 40);
    let host = running.computer.host.clone();
    let start = Timestamp::now();
    let many = (0..450).map(|number| {
        let at = start + SignedDuration::from_secs(60 + number * 4);
        FakeMessage::agent(&format!("m{number}"), "On it.").at(&at.to_string())
    });
    host.writes("t1", many);
    let chat = running.key(REFUNDS);
    running.desktop.apply(Action::OpenChat(chat));
    let mut told = Vec::new();
    for _ in 0..50 {
        running.computer.settle();
        running.take_in_one();
        if running.state().conversation().phase == ConversationPhase::Open {
            let shown = shown(&running);
            let known = ["time", "Speed up the home page", "On it."];
            let mut others = shown.iter().filter(|line| !known.contains(&line.as_str()));
            told.extend(others.next().cloned());
            if shown.contains(&"1 in 30".to_owned()) {
                break;
            }
        }
    }
    told.dedup();
    assert_eq!(told, ["reading", "1 in 30"]);
    assert_eq!(
        shown(&running)[..3],
        ["time", "Speed up the home page", "1 in 30"]
    );
}

#[test]
fn a_chat_that_replied_while_i_was_away_says_so_in_the_list() {
    let mut running = left_a_chat();
    let chat = running.key(REFUNDS);
    let host = running.computer.host.clone();
    pass(&running, 10);
    host.shows(chats("done", Some("All tests pass.")));
    running.settle();
    assert!(running.state().is_unread(&chat));
    assert!(!running.state().replied_while_away(&chat));
    running
        .computer
        .sleeps(Duration::from_secs(10 * 60), Timers::GoOn);
    running.settle();
    assert!(running.state().replied_while_away(&chat));
    open(&mut running, REFUNDS);
    assert!(!running.state().replied_while_away(&chat));
}

#[test]
fn a_chat_marked_unread_by_hand_has_no_new_reply_to_tell_of() {
    let mut running = left_a_chat();
    let chat = running.key(REFUNDS);
    pass(&running, 40);
    running.apply(Action::MarkUnread(chat.clone()));
    assert!(running.state().is_unread(&chat));
    assert!(!running.state().replied_while_away(&chat));
}

#[test]
fn a_command_of_mine_is_not_a_turn() {
    let mut running = left_a_chat();
    pass(&running, 40);
    let host = running.computer.host.clone();
    host.writes(
        "t1",
        [
            agent("a1", "One.", 5),
            FakeMessage::new("c1", "user")
                .at(&at(6))
                .part(json!({"type": "shellInput", "command": "ls"})),
            agent("a2", "Two.", 8),
        ],
    );
    open(&mut running, REFUNDS);
    assert!(shown(&running).contains(&"1 in 3".to_owned()));
}

#[test]
fn leaving_at_the_summary_comes_back_to_what_follows_it() {
    let mut running = left_a_chat();
    pass(&running, 40);
    let host = running.computer.host.clone();
    host.writes("t1", [agent("a1", "One.", 5)]);
    open(&mut running, REFUNDS);
    let rows = running.state().conversation().rows.clone();
    let summary = rows
        .iter()
        .find(|row| matches!(row.content, RowContent::Away(_)));
    let row = summary.expect("摘要").id.clone();
    let place = Place { row, offset: 4. };
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::LeaveAt(running.key(REFUNDS), Some(place)),
    ));
    let place = running.state().conversation().place.clone();
    assert_eq!(place.expect("位置").row, rows[3].id);
}
