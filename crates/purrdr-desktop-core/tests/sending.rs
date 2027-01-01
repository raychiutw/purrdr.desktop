use crate::support;

use purrdr_desktop_core::{Action, NotSent, OutgoingStatus, RowContent, ViewAct, Viewer};
use purrdr_desktop_testing::{FakeChat, FakeMessage};
use support::Running;
use support::writing::{open, outgoing, send, send_again, talking, two_chats};

use OutgoingStatus::{Delivered, Sending, Unknown};

fn mine(running: &Running) -> Vec<String> {
    let rows = running.state().conversation().rows.iter();
    rows.filter_map(|row| match &row.content {
        RowContent::User(said) => Some(said.text.clone()),
        _ => None,
    })
    .collect()
}

fn writes(running: &mut Running, id: &str, text: &str) {
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::user(id, text)]);
    running.settle();
}

#[test]
fn a_message_is_sending_then_delivered_then_part_of_the_conversation() {
    let mut running = talking();
    let agent = running.computer.host.clone();
    agent.agent().holds_answers();
    send(&mut running, "Try again\nplease");
    assert_eq!(outgoing(&running), [("Try again\nplease", Sending)]);
    assert_eq!(&*running.state().composer().draft, "");

    agent.agent().answers();
    running.settle();
    assert_eq!(outgoing(&running), [("Try again\nplease", Delivered)]);
    assert_eq!(agent.agent().prompts(), ["Try again\nplease"]);

    writes(&mut running, "u2", "Try again\nplease");
    assert!(outgoing(&running).is_empty());
    assert_eq!(
        mine(&running),
        ["Why do refunds fail?", "Try again\nplease"]
    );
}

#[test]
fn nothing_but_blank_text_is_not_sent() {
    let mut running = talking();
    send(&mut running, " \n ");
    assert!(outgoing(&running).is_empty());
    assert!(running.computer.host.agent().prompts().is_empty());
}

#[test]
fn messages_of_one_chat_go_one_after_another() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "First");
    send(&mut running, "Second");
    assert_eq!(
        outgoing(&running),
        [("First", Sending), ("Second", Sending)]
    );
    assert_eq!(host.agent().prompts(), ["First"]);
    host.agent().answers();
    running.settle();
    assert_eq!(
        outgoing(&running),
        [("First", Delivered), ("Second", Sending)]
    );
    assert_eq!(host.agent().prompts(), ["First", "Second"]);
}

#[test]
fn each_new_message_in_the_conversation_takes_one_delivered_bubble_away() {
    let mut running = talking();
    send(&mut running, "First");
    send(&mut running, "Second");
    writes(&mut running, "u2", "First");
    assert_eq!(outgoing(&running), [("Second", Delivered)]);
    writes(&mut running, "u3", "Second");
    assert!(outgoing(&running).is_empty());
}

#[test]
fn a_message_that_shows_up_before_the_answer_is_remembered_once() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "First");
    writes(&mut running, "u2", "First");
    assert_eq!(outgoing(&running), [("First", Sending)]);
    send(&mut running, "Second");
    host.agent().answers();
    running.settle();
    assert_eq!(outgoing(&running), [("Second", Sending)]);
    host.agent().answers();
    running.settle();
    assert_eq!(outgoing(&running), [("Second", Delivered)]);
    writes(&mut running, "u3", "Second");
    assert!(outgoing(&running).is_empty());
}

#[test]
fn what_the_agent_writes_takes_nothing_away() {
    let mut running = talking();
    send(&mut running, "/model");
    let host = running.computer.host.clone();
    let tool = FakeMessage::new("r1", "user").returned("c1", "done");
    host.writes("t1", [FakeMessage::agent("a1", "Done"), tool]);
    running.settle();
    assert_eq!(outgoing(&running), [("/model", Delivered)]);
}

#[test]
fn a_command_run_directly_takes_its_bubble_away() {
    let mut running = talking();
    send(&mut running, "!pwd");
    let command = FakeMessage::new("u2", "user")
        .part(serde_json::json!({"type": "shellInput", "command": "pwd"}));
    running.computer.host.writes("t1", [command]);
    running.settle();
    assert!(outgoing(&running).is_empty());
}

#[test]
fn earlier_messages_are_not_taken_for_new_ones() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    let old = (0..450).map(|number| FakeMessage::user(&format!("m{number}"), "Old"));
    host.writes("t1", old);
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    send(&mut running, "New");
    let before = running.state().conversation().rows.len();
    running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    assert!(running.state().conversation().rows.len() > before);
    assert_eq!(outgoing(&running), [("New", Delivered)]);
}

#[test]
fn a_conversation_sent_all_over_again_is_not_taken_for_new_messages() {
    let mut running = talking();
    send(&mut running, "New");
    let host = running.computer.host.clone();
    let old = || {
        [
            FakeMessage::user("u0", "Before"),
            FakeMessage::user("u1", "Why do refunds fail?"),
        ]
    };
    host.rewrites("t1", old());
    running.settle();
    assert_eq!(mine(&running), ["Before", "Why do refunds fail?"]);
    assert_eq!(outgoing(&running), [("New", Delivered)]);
    host.rewrites(
        "t1",
        old().into_iter().chain([FakeMessage::user("u2", "New")]),
    );
    running.settle();
    assert!(outgoing(&running).is_empty());
}

#[test]
fn renamed_old_messages_are_told_apart_by_their_time() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    let said = |id: &str, minute: u8| {
        FakeMessage::user(id, "Hello").at(&format!("2026-12-24T10:{minute:02}:00Z"))
    };
    host.writes("t1", [said("u1", 10)]);
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    send(&mut running, "Hello");
    host.rewrites("t1", [said("x0", 9), said("x1", 10)]);
    running.settle();
    assert_eq!(outgoing(&running), [("Hello", Delivered)]);
    host.rewrites("t1", [said("y0", 9), said("y1", 10), said("y2", 11)]);
    running.settle();
    assert!(outgoing(&running).is_empty());
}

#[test]
fn a_command_that_is_never_written_down_is_gone_after_looking_elsewhere() {
    let mut running = talking();
    send(&mut running, "/model");
    assert_eq!(outgoing(&running), [("/model", Delivered)]);
    open(&mut running, "Release notes");
    assert!(outgoing(&running).is_empty());
    open(&mut running, "Refund retries");
    assert!(outgoing(&running).is_empty());
}

#[test]
fn a_message_keeps_going_while_another_chat_is_open() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "First");
    send(&mut running, "Second");
    open(&mut running, "Release notes");
    assert!(outgoing(&running).is_empty());
    writes(&mut running, "u2", "First");
    host.agent().answers();
    running.settle();
    assert_eq!(host.agent().prompts(), ["First", "Second"]);
    writes(&mut running, "u3", "Second");
    open(&mut running, "Refund retries");
    assert_eq!(outgoing(&running), [("Second", Sending)]);
    host.agent().answers();
    running.settle();
    assert!(outgoing(&running).is_empty());
}

#[test]
fn the_first_message_of_a_chat_becomes_its_conversation() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.shows([FakeChat::new("t5", "Brand new")]);
    running.settle();
    open(&mut running, "Brand new");
    send(&mut running, "Hello");
    assert_eq!(outgoing(&running), [("Hello", Delivered)]);
    host.writes("t5", [FakeMessage::user("u1", "Hello")]);
    running.finish_retries();
    assert_eq!(mine(&running), ["Hello"]);
    assert!(outgoing(&running).is_empty());
}

#[test]
fn a_lost_connection_does_not_send_the_same_message_twice() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "Only once");
    assert_eq!(host.agent().times_asked(), 1);
    host.goes_offline();
    running.settle();
    assert_eq!(outgoing(&running), [("Only once", Sending)]);
    host.agent().answers_at_once();
    host.comes_back();
    running.wait(30);
    assert_eq!(host.agent().times_asked(), 2);
    assert_eq!(host.agent().prompts(), ["Only once"]);
    assert_eq!(outgoing(&running), [("Only once", Delivered)]);
}

#[test]
fn an_unknown_outcome_is_left_to_the_user_and_sent_again_as_the_same_message() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "Maybe");
    send(&mut running, "Next");
    running.wait(60);
    assert_eq!(
        outgoing(&running),
        [
            ("Maybe", Unknown),
            ("Next", OutgoingStatus::NotSent(NotSent::EarlierNotSent))
        ]
    );
    let asked = host.agent().times_asked();
    running.wait(600);
    assert_eq!(host.agent().times_asked(), asked);
    writes(&mut running, "u2", "Maybe");
    assert_eq!(outgoing(&running)[0], ("Maybe", Unknown));

    host.agent().answers_at_once();
    send_again(&mut running, "Maybe");
    assert_eq!(host.agent().prompts(), ["Maybe"]);
    assert_eq!(outgoing(&running).len(), 1);
    send_again(&mut running, "Next");
    assert_eq!(host.agent().prompts(), ["Maybe", "Next"]);
    assert_eq!(outgoing(&running), [("Next", Delivered)]);
}
