use crate::support;

use purrdr_desktop_core::{Action, Columns};
use purrdr_desktop_testing::FakeChat;
use support::Running;

const REFUNDS: &str = "Refund retries";
const NOTES: &str = "Release notes";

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

fn looking() -> Running {
    let mut running = Running::with_a_host();
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    shows(&mut running, [refunds(), notes()]);
    running
}

fn number(running: &Running) -> usize {
    running.state().dock_number()
}

#[test]
fn the_dock_number_counts_a_chat_once_whether_it_needs_you_or_is_unread() {
    let mut running = looking();
    assert_eq!(number(&running), 0);
    shows(&mut running, [refunds().status("blocked"), notes()]);
    assert_eq!(number(&running), 1);
    running.apply(Action::MarkUnread(running.key(REFUNDS)));
    assert_eq!(number(&running), 1);
    running.apply(Action::MarkUnread(running.key(NOTES)));
    assert_eq!(number(&running), 2);
    running.apply(Action::OpenChat(running.key(NOTES)));
    assert_eq!(number(&running), 1);
    shows(&mut running, [refunds().status("working"), notes()]);
    assert_eq!(number(&running), 1);
    running.apply(Action::OpenChat(running.key(REFUNDS)));
    assert_eq!(number(&running), 0);
}

#[test]
fn a_muted_chat_counts_only_while_it_needs_you() {
    let mut running = looking();
    running.apply(Action::ToggleMute(running.key(REFUNDS)));
    running.apply(Action::MarkUnread(running.key(REFUNDS)));
    assert_eq!(number(&running), 0);
    shows(&mut running, [refunds().status("blocked"), notes()]);
    assert_eq!(number(&running), 1);
}

#[test]
fn the_dock_number_is_on_until_it_is_turned_off() {
    let mut running = looking();
    shows(&mut running, [refunds().status("blocked"), notes()]);
    running.apply(Action::ShowDockNumber(false));
    assert_eq!(number(&running), 0);
    let mut running = running.reopen();
    assert_eq!(running.state().settings_trouble, None);
    shows(&mut running, [refunds().status("blocked"), notes()]);
    assert_eq!(number(&running), 0);
    running.apply(Action::ShowDockNumber(true));
    assert_eq!(number(&running), 1);
}
