mod support;

use purrdr_desktop_core::{Action, Barrier, Blocked, ConversationPhase, HostStatus};
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage, REQUEST_FEATURES, approval};
use support::Running;

const TOO_OLD: &str = "0.14.0";
const NEW_ENOUGH: &str = "0.30.0";
const CHAT: &str = "refunds";

fn with_version(version: &'static str) -> Running {
    let computer = Computer::new();
    computer.host.is_version(version);
    let mut running = Running::with_the_host_of(computer);
    let host = &running.computer.host;
    host.shows([FakeChat::new("t1", CHAT).status("working")]);
    running.settle();
    running
}

fn restarts_as(running: &mut Running, version: &'static str) {
    let host = running.computer.host.clone();
    host.goes_offline();
    running.settle();
    assert_eq!(running.status(), HostStatus::Reconnecting);
    host.is_version(version);
    host.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
}

fn blocked(running: &Running) -> [Option<Blocked>; 2] {
    let chat = running.key(CHAT);
    let state = running.state();
    [state.tabs_blocked(&chat), state.workspace_blocked(&chat)]
}

#[test]
fn a_host_that_was_updated_can_do_the_new_things_at_once() {
    let mut running = with_version(TOO_OLD);
    assert_eq!(blocked(&running), [Some(Blocked::HostTooOld); 2]);
    restarts_as(&mut running, NEW_ENOUGH);
    assert_eq!(blocked(&running), [None; 2]);
}

#[test]
fn a_host_that_went_back_to_an_older_version_says_what_it_cannot_do() {
    let mut running = with_version(NEW_ENOUGH);
    assert_eq!(blocked(&running), [None; 2]);
    restarts_as(&mut running, TOO_OLD);
    assert_eq!(blocked(&running), [Some(Blocked::HostTooOld); 2]);
}

#[test]
fn a_new_chat_can_be_started_once_the_host_was_updated() {
    let mut running = with_version(TOO_OLD);
    running.apply(Action::NewChat);
    let barrier = |running: &Running| running.state().new_chat().expect("新增聊天").barrier;
    assert_eq!(barrier(&running), Some(Barrier::HostTooOld));
    restarts_as(&mut running, NEW_ENOUGH);
    assert_eq!(barrier(&running), None);
}

#[test]
fn requests_can_be_answered_once_the_host_was_updated() {
    let mut running = with_version(NEW_ENOUGH);
    let host = running.computer.host.clone();
    host.agent_requests().can_only(&[]);
    restarts_as(&mut running, NEW_ENOUGH);
    running.apply(Action::OpenChat(running.key(CHAT)));
    host.agent_requests()
        .opens(approval("a", "t1", "command", "cargo test"));
    running.settle();
    assert!(running.state().request().is_none());
    host.agent_requests().can_only(&REQUEST_FEATURES);
    restarts_as(&mut running, NEW_ENOUGH);
    assert!(running.state().request().is_some());
}

#[test]
fn a_conversation_is_read_once_the_host_was_updated() {
    let mut running = with_version(TOO_OLD);
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Hi")]);
    host.cannot_read_conversations();
    restarts_as(&mut running, TOO_OLD);
    running.apply(Action::OpenChat(running.key(CHAT)));
    running.wait(60);
    let phase = |running: &Running| running.state().conversation().phase.clone();
    assert_ne!(phase(&running), ConversationPhase::Open);
    host.reads_conversations();
    restarts_as(&mut running, NEW_ENOUGH);
    assert_eq!(phase(&running), ConversationPhase::Open);
}

#[test]
fn a_device_that_became_read_only_can_only_watch() {
    let mut running = with_version(NEW_ENOUGH);
    running.computer.host.terminal().is_read_only();
    restarts_as(&mut running, NEW_ENOUGH);
    assert_eq!(blocked(&running), [Some(Blocked::ReadOnly); 2]);
    assert!(running.state().hosts[0].read_only);
}
