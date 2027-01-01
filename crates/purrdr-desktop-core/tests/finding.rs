use crate::support;

use jiff::{SignedDuration, Timestamp};
use purrdr_desktop_core::{
    Action, ConversationSearch, FindingProgress, HitPlace, RowContent, Typed, ViewAct, Viewer,
    matches_in,
};
use purrdr_desktop_testing::{FakeMessage, Timers};
use serde_json::json;
use support::Running;
use support::writing::{open, two_chats};

fn talking(messages: Vec<FakeMessage>) -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.writes("t1", messages);
    host.writes("t2", [FakeMessage::agent("n1", "Notes")]);
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    running
}

fn act(running: &mut Running, act: ViewAct) {
    running.apply(Action::InView(Viewer::Main, act));
}

fn find(running: &mut Running, text: &str) {
    act(running, ViewAct::Find);
    act(running, ViewAct::FindText(Typed::new(text)));
}

fn finding(running: &Running) -> &ConversationSearch {
    running.state().conversation().finding().expect("搜尋")
}

fn at(running: &Running) -> (Option<usize>, usize) {
    (finding(running).number(), finding(running).count())
}

fn message(running: &Running) -> &str {
    let row = &finding(running).current().expect("目前這筆").row;
    row.as_str().split('#').next().expect("訊息")
}

fn dated(count: usize, wanted: &[usize]) -> Vec<FakeMessage> {
    let start: Timestamp = "2026-12-01T00:00:00Z".parse().expect("時間");
    (0..count)
        .map(|number| {
            let word = match wanted.contains(&number) {
                true => "invoice",
                false => "line",
            };
            let at = start + SignedDuration::from_mins(i64::try_from(number).expect("分鐘"));
            FakeMessage::agent(&format!("m{number}"), &format!("The {word} {number}"))
                .at(&at.to_string())
        })
        .collect()
}

#[test]
fn it_starts_at_the_newest_and_goes_around() {
    let mut running = talking(vec![
        FakeMessage::user("u1", "Where is the Invoice? INVOICE!"),
        FakeMessage::agent("a1", "The **inv**oice is here."),
        FakeMessage::agent("a2", "```\nprint(invoice)\n```"),
        FakeMessage::agent("a3", "| invoice | total |\n|---|---|\n| 1 | 2 |"),
    ]);
    act(&mut running, ViewAct::Find);
    assert_eq!(at(&running), (None, 0));
    find(&mut running, " invoice ");
    assert_eq!(at(&running), (Some(5), 5));
    assert_eq!(message(&running), "a3");
    act(&mut running, ViewAct::FindNext);
    assert_eq!(at(&running), (Some(1), 5));
    assert_eq!(message(&running), "u1");
    act(&mut running, ViewAct::FindPrevious);
    act(&mut running, ViewAct::FindPrevious);
    act(&mut running, ViewAct::FindPrevious);
    assert_eq!(message(&running), "a1");
    act(&mut running, ViewAct::LeaveFinding);
    assert!(running.state().conversation().finding().is_none());
}

#[test]
fn the_same_text_again_stays_where_it_was() {
    let mut running = talking(dated(5, &[0, 2, 4]));
    find(&mut running, "invoice");
    act(&mut running, ViewAct::FindNext);
    assert_eq!(at(&running), (Some(1), 3));
    find(&mut running, "invoice");
    assert_eq!(at(&running), (Some(1), 3));
}

#[test]
fn nothing_found_says_the_whole_chat_was_looked_through() {
    let mut running = talking(dated(5, &[]));
    find(&mut running, "invoice");
    assert_eq!(at(&running), (None, 0));
    assert_eq!(finding(&running).progress(), FindingProgress::Finished);
}

#[test]
fn a_word_in_a_folded_step_unfolds_it() {
    let mut running = talking(vec![
        FakeMessage::new("a1", "assistant").calls("c1", "Read", "retry.rs"),
        FakeMessage::new("r1", "user").returned("c1", "fn refund() {}"),
        FakeMessage::agent("a2", "Fixed."),
    ]);
    let unfolded = |running: &Running| {
        let rows = &running.state().conversation().rows;
        matches!(&rows[0].content, RowContent::Steps(steps) if steps.unfolded)
    };
    assert!(!unfolded(&running));
    find(&mut running, "refund()");
    assert_eq!(
        finding(&running).current().map(|hit| hit.place),
        Some(HitPlace::Result)
    );
    assert!(unfolded(&running));
    let steps = running.state().conversation().rows[0].id.clone();
    act(&mut running, ViewAct::ToggleSteps(steps));
    assert!(!unfolded(&running));
    act(&mut running, ViewAct::FindNext);
    assert_eq!(at(&running), (Some(1), 1));
    assert!(unfolded(&running));
}

#[test]
fn what_agents_tell_each_other_is_found_and_unfolded() {
    let tested = ("Test Bot", "Tests passed", "All 216.");
    let checked = ("Review Bot", "Refund check", "Partial refunds are fine.");
    let mut running = talking(vec![
        FakeMessage::letters("a1", "received", &[tested, checked]),
        FakeMessage::agent("a2", "Thanks."),
    ]);
    let unfolded = |running: &Running| {
        let rows = &running.state().conversation().rows;
        matches!(&rows[0].content, RowContent::AgentLetters(letters) if letters.unfolded)
    };
    assert!(!unfolded(&running));
    find(&mut running, "refund");
    assert_eq!(at(&running), (Some(2), 2));
    assert!(unfolded(&running));
    let row = &finding(&running).current().expect("目前這筆").row;
    assert_eq!(running.state().conversation().position(row), Some(0));
}

#[test]
fn a_file_named_in_a_result_is_found() {
    let made = json!({"type": "agentFile", "origin": "edited", "path": "/work/refund.rs"});
    let mut running = talking(vec![
        FakeMessage::new("a1", "assistant").calls("c1", "Edit", "it"),
        FakeMessage::new("r1", "user")
            .returned("c1", "Done")
            .part(made),
    ]);
    find(&mut running, "refund.rs");
    assert_eq!(at(&running), (Some(1), 1));
}

#[test]
fn a_word_in_what_was_folded_while_away_is_shown() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    let now = Timestamp::now();
    let at = |minutes| (now + SignedDuration::from_mins(minutes)).to_string();
    host.writes("t1", [FakeMessage::user("u1", "Go").at(&at(-5))]);
    host.writes("t2", [FakeMessage::agent("n1", "Notes")]);
    host.shows(two_chats());
    running.settle();
    let columns = Some(purrdr_desktop_core::Columns::Two);
    running.apply(Action::LookAtMainWindow(columns));
    open(&mut running, "Refund retries");
    open(&mut running, "Release notes");
    running
        .computer
        .sleeps(std::time::Duration::from_secs(1800), Timers::Stop);
    host.writes(
        "t1",
        [
            FakeMessage::agent("a1", "I measured the invoice.").at(&at(2)),
            FakeMessage::user("u2", "Keep going").at(&at(12)),
            FakeMessage::agent("a2", "Done.").at(&at(20)),
        ],
    );
    running.settle();
    open(&mut running, "Refund retries");
    act(&mut running, ViewAct::ToggleAway);
    let is_shown = |running: &Running| {
        let rows = &running.state().conversation().rows;
        rows.iter().any(|row| row.id.as_str().starts_with("a1#0"))
    };
    assert!(!is_shown(&running));
    find(&mut running, "invoice");
    assert_eq!(message(&running), "a1");
    assert!(is_shown(&running));
}

#[test]
fn earlier_messages_are_looked_through_until_the_start() {
    let mut running = talking(dated(650, &[10, 300, 640]));
    running
        .desktop
        .apply(Action::InView(Viewer::Main, ViewAct::Find));
    running.desktop.apply(Action::InView(
        Viewer::Main,
        ViewAct::FindText(Typed::new("invoice")),
    ));
    assert_eq!(at(&running), (Some(1), 1));
    assert_eq!(finding(&running).progress(), FindingProgress::Looking);
    assert!(running.state().conversation().loading_older);
    running.settle();
    assert_eq!(finding(&running).progress(), FindingProgress::Finished);
    assert_eq!(at(&running), (Some(3), 3));
    assert_eq!(message(&running), "m640");
}

#[test]
fn looking_back_can_be_stopped_and_taken_up_again() {
    let mut running = talking(dated(650, &[10]));
    for step in [
        ViewAct::Find,
        ViewAct::FindText(Typed::new("invoice")),
        ViewAct::StopFinding,
    ] {
        running.desktop.apply(Action::InView(Viewer::Main, step));
    }
    running.settle();
    assert_eq!(finding(&running).progress(), FindingProgress::Stopped);
    assert_eq!(at(&running), (None, 0));
    let expected: Timestamp = "2026-12-01T04:10:00Z".parse().expect("時間");
    assert_eq!(finding(&running).reached(), Some(expected));
    act(&mut running, ViewAct::GoOnFinding);
    assert_eq!(finding(&running).progress(), FindingProgress::Finished);
    assert_eq!(at(&running), (Some(1), 1));
}

#[test]
fn new_messages_do_not_move_the_one_being_looked_at() {
    let mut running = talking(dated(5, &[1, 3]));
    find(&mut running, "invoice");
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("n1", "Another invoice")]);
    running.settle();
    assert_eq!(at(&running), (Some(2), 3));
    assert_eq!(message(&running), "m3");
}

#[test]
fn matches_ignore_case_and_never_overlap() {
    assert_eq!(matches_in("aaaa", "AA"), [0..2, 2..4]);
    assert_eq!(matches_in("寄發票，發票", "發票"), [3..9, 12..18]);
    let found = matches_in("one\ntwo", "one two").into_iter();
    let found: Vec<_> = found.map(|at| (at.start, at.end)).collect();
    assert_eq!(found, [(0, 7)]);
    assert!(matches_in("anything", "  ").is_empty());
}

#[test]
fn earlier_results_leave_the_one_being_looked_at_in_place() {
    let mut running = talking(dated(650, &[10, 300, 620, 640]));
    let host = running.computer.host.clone();
    host.holds("conversation.older");
    find(&mut running, "invoice");
    act(&mut running, ViewAct::FindPrevious);
    assert_eq!(at(&running), (Some(1), 2));
    assert_eq!(message(&running), "m620");
    host.answers_again("conversation.older");
    running.settle();
    assert_eq!(at(&running), (Some(3), 4));
    assert_eq!(message(&running), "m620");
}

#[test]
fn a_host_lost_halfway_is_searched_on_once_it_is_back() {
    let mut running = talking(dated(650, &[10, 640]));
    let host = running.computer.host.clone();
    host.holds("conversation.older");
    find(&mut running, "invoice");
    host.goes_offline();
    running.wait(60);
    assert_eq!(at(&running), (Some(1), 1));
    assert!(!running.state().conversation().loading_older);
    assert_ne!(finding(&running).progress(), FindingProgress::Finished);
    host.answers_again("conversation.older");
    host.comes_back();
    running.finish_retries();
    act(&mut running, ViewAct::GoOnFinding);
    assert_eq!(finding(&running).progress(), FindingProgress::Finished);
    assert_eq!(at(&running), (Some(2), 2));
}

#[test]
fn another_chat_ends_the_search() {
    let mut running = talking(dated(5, &[1]));
    find(&mut running, "invoice");
    open(&mut running, "Release notes");
    assert!(running.state().conversation().finding().is_none());
    open(&mut running, "Refund retries");
    assert!(running.state().conversation().finding().is_none());
}

#[test]
fn what_was_read_before_is_found_while_the_host_is_away() {
    let mut running = talking(dated(5, &[1]));
    running.wait(5);
    running.computer.host.goes_offline();
    let mut running = running.reopen();
    running.wait(30);
    open(&mut running, "Refund retries");
    running.wait(5);
    find(&mut running, "invoice");
    assert_eq!(at(&running), (Some(1), 1));
}
