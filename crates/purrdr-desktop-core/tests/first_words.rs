use crate::support;

use purrdr_desktop_core::{ConversationPhase, OutgoingStatus, RowContent};
use purrdr_desktop_testing::{FakeChat, FakeMessage};
use support::Running;
use support::writing::{open, outgoing, send, talking, two_chats};

const QUIET_FOR_A_WHILE: u64 = 40;

fn before_the_first_words() -> Running {
    let mut running = Running::with_a_host();
    running.computer.host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    running.wait(QUIET_FOR_A_WHILE);
    assert_eq!(phase(&running), ConversationPhase::NothingYet);
    running
}

fn phase(running: &Running) -> ConversationPhase {
    running.state().conversation().phase
}

fn said(running: &Running) -> Vec<String> {
    let rows = running.state().conversation().rows.iter();
    rows.filter_map(|row| match &row.content {
        RowContent::User(said) => Some(said.text.to_string()),
        RowContent::Prose(text) => Some(text.to_string()),
        _ => None,
    })
    .collect()
}

fn with_status(status: &'static str) -> [FakeChat; 2] {
    let [refunds, notes] = two_chats();
    [refunds.status(status), notes]
}

fn settle_without_loading(running: &mut Running) {
    running.computer.settle();
    while running.take_in_one() == 1 {
        assert_ne!(phase(running), ConversationPhase::Loading);
        running.computer.settle();
    }
}

#[test]
fn the_first_words_i_send_show_up_soon() {
    let mut running = before_the_first_words();
    let host = running.computer.host.clone();
    let read = host.times_read();
    send(&mut running, "Hello");
    assert_eq!(host.times_read(), read + 1);
    assert_eq!(phase(&running), ConversationPhase::NothingYet);
    assert_eq!(outgoing(&running), [("Hello", OutgoingStatus::Delivered)]);

    host.writes("t1", [FakeMessage::user("u1", "Hello")]);
    settle_without_loading(&mut running);
    running.wait(1);
    assert_eq!(said(&running), ["Hello"]);
    assert_eq!(outgoing(&running), []);
}

#[test]
fn the_first_words_sent_from_elsewhere_show_up_soon() {
    let mut running = before_the_first_words();
    let host = running.computer.host.clone();
    let read = host.times_read();
    host.writes("t1", [FakeMessage::user("u1", "From my phone")]);
    host.shows(with_status("working"));
    settle_without_loading(&mut running);
    assert_eq!(host.times_read(), read + 1);
    assert_eq!(said(&running), ["From my phone"]);
}

#[test]
fn a_list_that_changes_nothing_here_does_not_read_again() {
    let mut running = before_the_first_words();
    let host = running.computer.host.clone();
    let read = host.times_read();
    let [mut refunds, notes] = two_chats();
    refunds.name = "Refunds".into();
    host.shows([refunds, notes.status("working")]);
    running.settle();
    assert!(running.chat_names().contains(&"Refunds"));
    assert_eq!(host.times_read(), read);
}

#[test]
fn a_message_that_is_not_delivered_does_not_read_again() {
    let mut running = before_the_first_words();
    let host = running.computer.host.clone();
    let read = host.times_read();
    host.agent().refuses("pane_changed", None);
    send(&mut running, "Hello");
    assert_ne!(outgoing(&running), [("Hello", OutgoingStatus::Delivered)]);
    assert_eq!(host.times_read(), read);
}

#[test]
fn a_message_delivered_in_another_chat_does_not_read_again() {
    let mut running = before_the_first_words();
    let host = running.computer.host.clone();
    open(&mut running, "Release notes");
    host.agent().holds_answers();
    send(&mut running, "Elsewhere");
    open(&mut running, "Refund retries");
    running.wait(8);
    assert_eq!(phase(&running), ConversationPhase::NothingYet);
    let read = host.times_read();
    host.agent().answers_at_once();
    running.settle();
    assert_eq!(host.times_read(), read);
    assert_eq!(host.agent().prompts(), ["Elsewhere"]);
}

#[test]
fn a_conversation_already_open_is_not_read_again() {
    let mut running = talking();
    let host = running.computer.host.clone();
    let read = host.times_read();
    send(&mut running, "Hello");
    host.shows(with_status("working"));
    running.settle();
    assert_eq!(phase(&running), ConversationPhase::Open);
    assert_eq!(host.times_read(), read);
}
