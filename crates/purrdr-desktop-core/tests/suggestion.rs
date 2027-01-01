use crate::support;

use purrdr_desktop_core::{Action, ViewAct, Viewer};
use purrdr_desktop_testing::{Computer, FakeMessage, approval};
use support::Running;
use support::writing::{open, opened, send, two_chats, write};

const NEXT: &str = "Improve the settings page";

fn suggesting(status: &'static str) -> Running {
    let computer = Computer::new();
    let host = computer.host.clone();
    host.agent().suggests(Some(NEXT));
    let mut running = Running::with_the_host_of(computer);
    host.writes("t1", [FakeMessage::agent("a1", "It loads faster now")]);
    host.writes("t2", [FakeMessage::agent("n1", "Notes")]);
    let [refunds, notes] = two_chats();
    host.shows([refunds.status(status), notes]);
    running.settle();
    open(&mut running, "Refund retries");
    running.settle();
    running
}

fn becomes(running: &mut Running, status: &'static str) {
    let [refunds, notes] = two_chats();
    running.computer.host.shows([refunds.status(status), notes]);
    running.settle();
}

fn suggestion(running: &Running) -> Option<&str> {
    running.state().composer().suggestion.as_deref()
}

fn draft(running: &Running) -> &str {
    &running.state().composer().draft
}

fn take(running: &mut Running) {
    let chat = opened(running);
    running.apply(Action::TakeSuggestion(chat));
}

#[test]
fn what_the_agent_suggests_is_put_in_the_draft_and_not_sent() {
    let mut running = suggesting("done");
    assert_eq!(suggestion(&running), Some(NEXT));

    take(&mut running);
    assert_eq!(draft(&running), NEXT);
    assert_eq!(running.state().composer().caret, Some(NEXT.len()));
    assert_eq!(suggestion(&running), None);
    assert!(running.computer.host.agent().prompts().is_empty());

    send(&mut running, "Improve both pages");
    let prompts = running.computer.host.agent().prompts();
    assert_eq!(prompts, ["Improve both pages"]);
}

#[test]
fn a_draft_is_never_replaced_by_a_suggestion() {
    let mut running = suggesting("idle");
    write(&mut running, "My own words");
    assert_eq!(suggestion(&running), None);
    take(&mut running);
    assert_eq!(draft(&running), "My own words");

    write(&mut running, "");
    assert_eq!(suggestion(&running), Some(NEXT));
}

#[test]
fn a_suggestion_shows_only_while_the_agent_waits_for_the_next_message() {
    let mut running = suggesting("done");
    let agent = running.computer.host.clone();
    let agent = agent.agent();
    becomes(&mut running, "working");
    assert_eq!(suggestion(&running), None);

    agent.suggests(Some("Open a pull request"));
    becomes(&mut running, "idle");
    assert_eq!(suggestion(&running), Some("Open a pull request"));

    agent.suggests(None);
    becomes(&mut running, "working");
    becomes(&mut running, "done");
    assert_eq!(suggestion(&running), None);
}

#[test]
fn a_suggestion_waits_while_the_agent_needs_an_answer() {
    let mut running = suggesting("done");
    running
        .computer
        .host
        .agent_requests()
        .opens(approval("r1", "t1", "command", "ls"));
    running.settle();
    assert_eq!(suggestion(&running), None);
}

#[test]
fn a_suggestion_goes_away_once_the_message_is_on_its_way() {
    let mut running = suggesting("done");
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "Something else");
    assert_eq!(suggestion(&running), None);
    host.agent().answers_at_once();
    running.settle();
    assert_eq!(suggestion(&running), None);
}

#[test]
fn a_message_that_was_not_sent_leaves_the_suggestion() {
    let mut running = suggesting("done");
    running.computer.host.agent().refuses("pane_changed", None);
    send(&mut running, "Something else");
    assert_eq!(suggestion(&running), Some(NEXT));
}

#[test]
fn a_suggestion_belongs_to_its_chat_and_to_the_line_it_came_through() {
    let mut running = suggesting("done");
    let host = running.computer.host.clone();
    host.agent().suggests(None);
    open(&mut running, "Release notes");
    running.settle();
    assert_eq!(suggestion(&running), None);

    host.agent().suggests(Some(NEXT));
    open(&mut running, "Refund retries");
    running.settle();
    assert_eq!(suggestion(&running), Some(NEXT));
    host.goes_offline();
    running.settle();
    assert_eq!(suggestion(&running), None);
    host.agent().suggests(None);
    host.comes_back();
    running.finish_retries();
    assert_eq!(suggestion(&running), None);
}

#[test]
fn reloading_the_conversation_reads_the_suggestion_again() {
    let mut running = suggesting("done");
    let agent = running.computer.host.clone();
    agent.agent().suggests(Some("Write the tests"));
    running.apply(Action::InView(Viewer::Main, ViewAct::ReloadConversation));
    running.settle();
    assert_eq!(suggestion(&running), Some("Write the tests"));
}

#[test]
fn control_characters_never_reach_the_draft() {
    let mut running = suggesting("done");
    let host = running.computer.host.clone();
    host.agent().suggests(Some("Run\u{1b}[31m it\u{7} again"));
    becomes(&mut running, "working");
    becomes(&mut running, "done");
    take(&mut running);
    assert_eq!(draft(&running), "Run it again");
}

#[test]
fn a_host_that_cannot_read_suggestions_shows_none() {
    let mut running = support::writing::talking();
    assert_eq!(suggestion(&running), None);
    take(&mut running);
    assert_eq!(draft(&running), "");
    assert_eq!(running.computer.host.agent().screens_read(), 0);
}
