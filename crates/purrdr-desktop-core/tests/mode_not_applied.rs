mod support;

use purrdr_desktop_core::{Action, NewChatAct, PermissionMode, ViewAct, Viewer};
use purrdr_desktop_testing::{FakeChat, claude_offers};
use support::Running;

const NORMAL: Option<&str> = Some("normal");
const PLAN: Option<&str> = Some("plan");

fn started_on(prepare: impl FnOnce(&Running), wanted: Option<PermissionMode>) -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.shows([FakeChat::new("t1", "refunds")]);
    host.offers_for("claude", claude_offers());
    prepare(&running);
    host.goes_offline();
    running.settle();
    running.computer.host.comes_back();
    running.finish_retries();
    running.apply(Action::NewChat);
    running.apply(Action::OnNewChat(NewChatAct::ChooseMode(wanted)));
    running.settle();
    running.apply(Action::OnNewChat(NewChatAct::Start));
    running.settle();
    running.finish_retries();
    assert_eq!(running.opened(), Some("made-1"));
    running
}

fn started(modes: &[Option<&'static str>]) -> Running {
    let modes = modes.to_vec();
    let prepare = |running: &Running| running.computer.host.reads_modes(modes);
    started_on(prepare, Some(PermissionMode::Plan))
}

fn open(running: &mut Running, chat: &str) {
    running.apply(Action::OpenChat(running.key(chat)));
    running.settle();
}

fn reads(running: &Running) -> usize {
    running.computer.host.asked_to("agent.controls").len()
}

#[test]
fn a_mode_that_was_not_applied_is_told() {
    let running = started(&[NORMAL]);
    let told = running.state().mode_not_applied();
    assert_eq!(told, Some(PermissionMode::Manual));
}

#[test]
fn nothing_is_said_about_a_mode_that_was_applied() {
    let running = started(&[PLAN]);
    assert_eq!(running.state().mode_not_applied(), None);
    assert_eq!(reads(&running), 1);
}

#[test]
fn a_mode_that_is_applied_a_moment_later_is_not_told() {
    let running = started(&[NORMAL, PLAN]);
    assert_eq!(running.state().mode_not_applied(), None);
    assert_eq!(reads(&running), 2);
}

#[test]
fn a_mode_that_cannot_be_read_is_not_guessed() {
    let mut running = started(&[None]);
    running.finish_retries();
    running.finish_retries();
    assert_eq!(running.state().mode_not_applied(), None);
    assert_eq!(reads(&running), 3);
}

#[test]
fn an_old_host_is_not_asked_about_the_mode() {
    let is_old = |running: &Running| {
        running.computer.host.reads_modes([NORMAL]);
        running.computer.host.lacks("agent_controls");
    };
    let running = started_on(is_old, Some(PermissionMode::Plan));
    assert_eq!(running.state().mode_not_applied(), None);
    assert_eq!(reads(&running), 0);
}

#[test]
fn the_host_default_is_not_checked() {
    let reads_normal = |running: &Running| running.computer.host.reads_modes([NORMAL]);
    let running = started_on(reads_normal, None);
    assert_eq!(running.state().mode_not_applied(), None);
    assert_eq!(reads(&running), 0);
}

#[test]
fn it_is_not_told_again_after_going_to_another_chat() {
    let mut running = started(&[NORMAL]);
    open(&mut running, "refunds");
    assert_eq!(running.state().mode_not_applied(), None);
    open(&mut running, "made-1");
    running.finish_retries();
    assert_eq!(running.state().mode_not_applied(), None);
}

#[test]
fn it_is_not_told_again_after_going_to_the_terminal() {
    let mut running = started(&[NORMAL]);
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.settle();
    assert_eq!(running.state().mode_not_applied(), None);
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowConversation));
    running.finish_retries();
    assert_eq!(running.state().mode_not_applied(), None);
}
