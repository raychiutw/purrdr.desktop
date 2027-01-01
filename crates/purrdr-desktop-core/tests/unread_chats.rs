use crate::support;

use purrdr_desktop_core::{Action, Columns, HostStatus, Step};
use purrdr_desktop_testing::{FakeChat, FakeMessage};
use support::Running;

const REFUNDS: &str = "Refund retries";
const NOTES: &str = "Release notes";

fn at(time: &str) -> String {
    format!("2099-01-01T{time}:00.000Z")
}

fn refunds() -> FakeChat {
    FakeChat::new("t1", REFUNDS)
}

fn notes() -> FakeChat {
    FakeChat::new("t2", NOTES)
}

fn shows<const COUNT: usize>(running: &mut Running, chats: [FakeChat; COUNT]) {
    running.computer.host.shows(chats);
    running.settle();
}

fn replies(running: &mut Running, text: &str, time: &str) {
    shows(running, [refunds().status("working"), notes()]);
    let replied = refunds().status("done").said(text, &at(time));
    shows(running, [replied, notes()]);
}

fn open(running: &mut Running, name: &str) {
    running.apply(Action::OpenChat(running.key(name)));
}

fn unread(running: &Running) -> Vec<&str> {
    let state = running.state();
    let shown = state.pinned_chats().into_iter().chain(state.listed_chats());
    let unread = shown.filter(|chat| state.is_unread(&chat.key));
    unread.map(|chat| chat.name.as_str()).collect()
}

fn looking() -> Running {
    let mut running = Running::with_a_host();
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    shows(&mut running, [refunds(), notes()]);
    running
}

#[test]
fn a_reply_after_the_chat_was_last_open_is_unread_until_it_is_opened() {
    let mut running = looking();
    assert!(unread(&running).is_empty());
    replies(&mut running, "Working on it.", "01:00");
    assert_eq!(unread(&running), [REFUNDS]);
    open(&mut running, REFUNDS);
    assert!(unread(&running).is_empty());
    open(&mut running, NOTES);
    assert!(unread(&running).is_empty());

    replies(&mut running, "Done.", "02:00");
    assert_eq!(unread(&running), [REFUNDS]);
    open(&mut running, REFUNDS);
    assert!(unread(&running).is_empty());
}

#[test]
fn what_you_send_yourself_is_not_unread() {
    let mut running = looking();
    let sent = refunds()
        .status("working")
        .i_said("Try once more", &at("01:00"));
    shows(&mut running, [sent, notes()]);
    assert!(unread(&running).is_empty());
}

#[test]
fn what_a_host_already_had_when_first_seen_is_only_where_it_starts() {
    let mut running = Running::with_a_host();
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    let office = running.computer.another_host();
    let old = |tab, name| FakeChat::new(tab, name).said("Done.", "2026-01-01T01:00:00.000Z");
    office.shows([old("t1", REFUNDS), old("t2", NOTES).status("done")]);
    running.add(&office, "Office PC");
    assert!(unread(&running).is_empty());

    let new = FakeChat::new("t3", "Invoices").said("Hello.", &at("01:00"));
    office.shows([old("t1", REFUNDS), old("t2", NOTES), new]);
    running.settle();
    assert_eq!(unread(&running), ["Invoices"]);
}

#[test]
fn the_chat_you_are_looking_at_is_never_unread() {
    let mut running = looking();
    open(&mut running, REFUNDS);
    replies(&mut running, "Working on it.", "01:00");
    assert!(unread(&running).is_empty());

    running.apply(Action::LookAtMainWindow(None));
    assert!(unread(&running).is_empty());
    replies(&mut running, "Done.", "02:00");
    assert_eq!(unread(&running), [REFUNDS]);
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    assert!(unread(&running).is_empty());
}

#[test]
fn a_chat_behind_the_list_of_a_narrow_window_can_be_unread() {
    let mut running = looking();
    open(&mut running, REFUNDS);
    running.apply(Action::LookAtMainWindow(Some(Columns::One)));
    running.apply(Action::ShowSidebar(Columns::One));
    replies(&mut running, "Done.", "01:00");
    assert_eq!(unread(&running), [REFUNDS]);
}

#[test]
fn what_you_read_in_the_conversation_is_not_unread_when_the_list_hears_of_it_later() {
    let mut running = looking();
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Go on").at(&at("00:00"))]);
    open(&mut running, REFUNDS);
    host.writes("t1", [FakeMessage::agent("a1", "Done.").at(&at("01:00"))]);
    running.settle();
    open(&mut running, NOTES);
    replies(&mut running, "Done.", "01:00");
    assert!(unread(&running).is_empty());
}

#[test]
fn a_chat_can_be_marked_unread_until_it_is_opened_again() {
    let mut running = looking();
    open(&mut running, REFUNDS);
    for name in [REFUNDS, NOTES] {
        running.apply(Action::MarkUnread(running.key(name)));
    }
    assert_eq!(unread(&running), [REFUNDS, NOTES]);
    running.apply(Action::LookAtMainWindow(None));
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    assert_eq!(unread(&running), [REFUNDS, NOTES]);

    running.apply(Action::MoveSelection(Step::Next));
    assert_eq!(unread(&running), [REFUNDS]);
    open(&mut running, REFUNDS);
    assert!(unread(&running).is_empty());
}

#[test]
fn a_chat_that_was_closed_cannot_be_marked_unread() {
    let mut running = looking();
    open(&mut running, REFUNDS);
    let closed = running.key(REFUNDS);
    assert!(running.state().can_mark_unread(&closed));
    shows(&mut running, [notes()]);
    assert!(!running.state().can_mark_unread(&closed));
    running.apply(Action::MarkUnread(closed));
    shows(&mut running, [refunds(), notes()]);
    assert!(unread(&running).is_empty());
}

#[test]
fn unread_chats_stay_unread_after_reopening_until_their_host_is_removed() {
    let mut running = looking();
    open(&mut running, REFUNDS);
    replies(&mut running, "Working on it.", "01:00");
    open(&mut running, NOTES);
    running.apply(Action::MarkUnread(running.key(NOTES)));
    let mut running = running.reopen();
    assert_eq!(running.state().settings_trouble, None);
    assert_eq!(unread(&running), [NOTES]);
    replies(&mut running, "Done.", "02:00");
    assert_eq!(unread(&running), [REFUNDS, NOTES]);
    let mut running = running.reopen();
    assert_eq!(unread(&running), [REFUNDS, NOTES]);

    let host = running.state().hosts[0].id.as_str().to_owned();
    assert!(running.settings().contains(&host));
    running.remove_first();
    assert!(!running.settings().contains(&host));
}

#[test]
fn what_was_said_while_the_line_was_down_is_unread_and_in_order_once_it_is_back() {
    let mut running = looking();
    let first = refunds().status("done").said("One.", &at("01:00"));
    let second = notes().status("done").said("Two.", &at("02:00"));
    shows(&mut running, [first, second.clone()]);
    for name in [REFUNDS, NOTES] {
        open(&mut running, name);
    }
    assert_eq!(running.chat_names(), [NOTES, REFUNDS]);
    let host = running.computer.host.clone();
    host.goes_offline();
    running.finish_retries();
    host.shows([
        refunds().status("done").said("Three.", &at("03:00")),
        second,
    ]);
    host.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.chats()[0].last_message(), Some("Three."));
    assert_eq!(running.chat_names(), [REFUNDS, NOTES]);
    assert_eq!(unread(&running), [REFUNDS]);
}

#[test]
fn a_last_message_the_host_tells_late_is_unread_and_in_order_too() {
    let mut running = looking();
    let second = notes().status("done").said("Two.", &at("02:00"));
    let first = refunds().status("done").said("One.", &at("01:00"));
    shows(&mut running, [first.clone(), second.clone()]);
    for name in [REFUNDS, NOTES] {
        open(&mut running, name);
    }
    shows(
        &mut running,
        [first.clone().status("working"), second.clone()],
    );
    shows(&mut running, [first, second.clone()]);
    let late = refunds().status("done").said("Three.", &at("03:00"));
    shows(&mut running, [late, second]);
    assert!(unread(&running).is_empty());
    assert_eq!(running.chat_names(), [NOTES, REFUNDS]);
    running.wait(60);
    assert_eq!(running.chat_names(), [REFUNDS, NOTES]);
    assert_eq!(unread(&running), [REFUNDS]);
}

#[test]
fn a_line_that_only_broke_leaves_everything_read() {
    let mut running = looking();
    let old = refunds().said("Done.", "2026-01-01T01:00:00.000Z");
    shows(&mut running, [old, notes()]);
    running.wait(60);
    assert!(unread(&running).is_empty());
    running.computer.host.goes_offline();
    running.finish_retries();
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
    assert!(unread(&running).is_empty());
}

#[test]
fn what_you_said_elsewhere_while_the_line_was_down_is_not_unread() {
    let mut running = looking();
    let host = running.computer.host.clone();
    host.goes_offline();
    running.finish_retries();
    host.shows([refunds().i_said("Go on", &at("03:00")), notes()]);
    host.comes_back();
    running.finish_retries();
    assert_eq!(running.chats()[0].last_message(), Some("Go on"));
    assert!(unread(&running).is_empty());
}

#[test]
fn a_host_that_is_added_again_does_not_bring_its_unread_chats_back() {
    let mut running = looking();
    running.apply(Action::MarkUnread(running.key(NOTES)));
    assert_eq!(unread(&running), [NOTES]);
    running.remove_first();
    running.settle();
    let host = running.computer.host.clone();
    running.add(&host, "Studio Mac");
    assert_eq!(running.chat_names().len(), 2);
    assert!(unread(&running).is_empty());
}
