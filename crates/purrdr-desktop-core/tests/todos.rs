use crate::support;

use purrdr_desktop_core::TodoStatus::{Completed, InProgress, Pending};
use purrdr_desktop_core::{Action, TodoStatus, Viewer};
use purrdr_desktop_testing::FakeMessage;
use support::Running;
use support::writing::{open, talking};

fn todos(running: &Running) -> Vec<(&str, TodoStatus)> {
    let todos = running.state().todos().iter();
    todos.map(|todo| (&*todo.text, todo.status)).collect()
}

#[test]
fn the_list_of_the_open_chat_is_shown_and_followed() {
    let mut running = talking();
    assert!(todos(&running).is_empty());
    let host = running.computer.host.clone();
    host.lists_todos(
        "t1",
        [
            ("Find where dates are written", "completed"),
            ("Run all tests", "in_progress"),
            ("Update the docs", "pending"),
        ],
    );
    running.settle();
    assert_eq!(
        todos(&running),
        [
            ("Find where dates are written", Completed),
            ("Run all tests", InProgress),
            ("Update the docs", Pending),
        ]
    );

    host.lists_todos("t1", [("Run all tests", "completed")]);
    running.settle();
    assert_eq!(todos(&running), [("Run all tests", Completed)]);
    host.lists_todos("t1", []);
    running.settle();
    assert!(todos(&running).is_empty());
}

#[test]
fn a_list_that_is_already_there_is_read_with_the_conversation() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.lists_todos("t2", [("Write the notes", "in_progress")]);
    running.settle();
    assert!(todos(&running).is_empty());
    open(&mut running, "Release notes");
    running.settle();
    assert_eq!(todos(&running), [("Write the notes", InProgress)]);
    open(&mut running, "Refund retries");
    assert!(todos(&running).is_empty());
    running.settle();
    assert!(todos(&running).is_empty());
}

#[test]
fn a_host_that_sees_no_list_leaves_it_out() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.lists_todos("t1", [("Run all tests", "pending")]);
    running.settle();
    assert_eq!(todos(&running), [("Run all tests", Pending)]);
    host.goes_offline();
    running.settle();
    host.sees_no_todos_yet("t1");
    host.comes_back();
    running.finish_retries();
    assert!(todos(&running).is_empty());
}

#[test]
fn new_messages_and_reading_again_keep_the_list() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.lists_todos("t1", [("Run all tests", "pending")]);
    running.settle();
    host.writes("t1", [FakeMessage::agent("a1", "Looking")]);
    running.settle();
    assert_eq!(todos(&running), [("Run all tests", Pending)]);
    running.apply(Action::Reload(Viewer::Main));
    running.settle();
    assert_eq!(todos(&running), [("Run all tests", Pending)]);
}

#[test]
fn what_the_agent_wrote_is_cleaned_and_kept_on_one_line() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.lists_todos(
        "t1",
        [
            ("Run\u{1b}[31m all\ntests\u{202e}", "later"),
            (" ", "pending"),
        ],
    );
    running.settle();
    let todos = running.state().todos();
    assert_eq!(todos.len(), 1);
    assert_eq!(todos[0].text, "Run all tests");
}
