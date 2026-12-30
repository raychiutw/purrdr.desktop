mod support;

use std::time::Duration;

use purrdr_desktop_core::{
    Action, Columns, Language, LanguageChoice, NotificationKind, NotificationPermission,
};
use purrdr_desktop_testing::{FakeChat, Timers, approval};
use support::Running;

const STILL_WAITING: NotificationKind = NotificationKind::StillWaiting;
const MINUTE: u64 = 60;
const NIGHT: Duration = Duration::from_secs(8 * 60 * MINUTE);
const NEEDS_YOU: (&str, &str) = (
    "Refund retries",
    "Studio Mac · payments\nClaude Code needs you.",
);
const REMINDER: (&str, &str) = (
    "Refund retries",
    "Studio Mac · payments\nClaude Code is still waiting for you.",
);

fn at_work() -> Running {
    let mut running = Running::with_a_host();
    running.computer.host.shows([
        FakeChat::new("t1", "Refund retries").status("working"),
        FakeChat::new("t2", "Release notes").status("working"),
    ]);
    running.settle();
    running.apply(Action::TurnNotifications(true));
    choose(&mut running, STILL_WAITING, true);
    running
}

fn choose(running: &mut Running, kind: NotificationKind, is_chosen: bool) {
    let host = running.state().hosts[0].id.clone();
    running.apply(Action::TurnNotificationKind(host, kind, is_chosen));
}

fn asks(running: &mut Running, id: &str) {
    let request = approval(id, "t1", "command", "ls");
    running.computer.host.agent_requests().opens(request);
    running.settle();
}

fn closes(running: &mut Running, id: &str) {
    let requests = running.computer.host.agent_requests();
    requests.closes(id, "answered_on_terminal");
    running.settle();
}

fn told(running: &Running) -> Vec<(&str, &str)> {
    let told = running.state().notifications().iter();
    told.map(|told| (told.title.as_str(), told.body.as_str()))
        .collect()
}

fn reconnects(running: &mut Running) {
    running.computer.host.comes_back();
    running.finish_retries();
    running.wait(10);
}

#[test]
fn being_reminded_is_off_until_i_choose_it_for_that_host() {
    let running = Running::with_a_host();
    let host = &running.state().hosts[0];
    assert!(!host.notifications.chooses(STILL_WAITING));
    let mut running = at_work();
    choose(&mut running, STILL_WAITING, false);
    asks(&mut running, "a");
    running.wait(20 * MINUTE);
    assert_eq!(told(&running), [NEEDS_YOU]);
    choose(&mut running, STILL_WAITING, true);
    running.settle();
    assert_eq!(told(&running), [NEEDS_YOU]);
    let running = running.reopen();
    let host = &running.state().hosts[0];
    assert!(host.notifications.chooses(STILL_WAITING));
}

#[test]
fn an_agent_waiting_for_fifteen_minutes_is_told_once_more() {
    let mut running = at_work();
    asks(&mut running, "a");
    running.wait(14 * MINUTE + 50);
    assert_eq!(told(&running), [NEEDS_YOU]);
    running.wait(20);
    assert_eq!(told(&running), [REMINDER]);
    let reminder = running.state().notifications()[0].clone();
    assert!(!reminder.has_sound);
    running.wait(60 * MINUTE);
    assert_eq!(running.state().notifications(), [reminder]);
}

#[test]
fn a_reminder_comes_without_being_told_the_first_time() {
    let mut running = at_work();
    choose(&mut running, NotificationKind::NeedsYou, false);
    asks(&mut running, "a");
    assert_eq!(told(&running), []);
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [REMINDER]);
    choose(&mut running, STILL_WAITING, false);
    assert_eq!(told(&running), []);
}

#[test]
fn an_answered_agent_is_not_told_and_a_new_wait_counts_from_the_start() {
    let mut running = at_work();
    asks(&mut running, "a");
    running.wait(10 * MINUTE);
    closes(&mut running, "a");
    running.wait(10 * MINUTE);
    assert_eq!(told(&running), []);
    asks(&mut running, "b");
    running.wait(10 * MINUTE);
    assert_eq!(told(&running), [NEEDS_YOU]);
    running.wait(6 * MINUTE);
    assert_eq!(told(&running), [REMINDER]);
    closes(&mut running, "b");
    assert_eq!(told(&running), []);
}

#[test]
fn nothing_is_told_while_the_host_is_offline() {
    let mut running = at_work();
    asks(&mut running, "a");
    running.computer.host.goes_offline();
    running.settle();
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [NEEDS_YOU]);
    reconnects(&mut running);
    assert_eq!(told(&running), [REMINDER]);
}

#[test]
fn a_wait_that_ended_while_the_host_was_offline_is_not_told() {
    let mut running = at_work();
    asks(&mut running, "a");
    running.computer.host.goes_offline();
    running.settle();
    running.wait(16 * MINUTE);
    running.computer.host.agent_requests().forgets("a");
    running.computer.host.comes_back();
    running.computer.finish_retries();
    while running.take_in_one() == 1 {
        assert_ne!(told(&running), [REMINDER]);
        running.computer.settle();
    }
    running.wait(10);
    assert_eq!(told(&running), []);
}

#[test]
fn a_new_request_that_came_while_offline_is_another_wait() {
    let mut running = at_work();
    asks(&mut running, "a");
    running.computer.host.goes_offline();
    running.settle();
    running.wait(16 * MINUTE);
    let requests = running.computer.host.clone();
    requests.agent_requests().forgets("a");
    let request = approval("b", "t1", "command", "ls");
    requests.agent_requests().opens(request);
    reconnects(&mut running);
    assert_eq!(told(&running), [NEEDS_YOU]);
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [REMINDER]);
}

#[test]
fn what_already_waited_when_purrdr_opened_is_not_told() {
    let mut running = at_work();
    asks(&mut running, "a");
    let mut running = running.reopen();
    running.wait(40 * MINUTE);
    assert_eq!(told(&running), []);
    closes(&mut running, "a");
    asks(&mut running, "b");
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [REMINDER]);
}

#[test]
fn a_muted_chat_and_the_one_in_front_of_me_are_left_alone() {
    let mut running = at_work();
    let chat = running.key("Refund retries");
    asks(&mut running, "a");
    running.apply(Action::ToggleMute(chat.clone()));
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), []);

    let mut running = at_work();
    let chat = running.key("Refund retries");
    running.apply(Action::OpenChat(chat));
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    asks(&mut running, "a");
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), []);
}

#[test]
fn the_time_my_computer_sleeps_does_not_count() {
    for timers in [Timers::Stop, Timers::GoOn] {
        let mut running = at_work();
        asks(&mut running, "a");
        running.wait(14 * MINUTE + 30);
        running.computer.sleeps(NIGHT, timers);
        running.take_in();
        running.wait(2 * MINUTE);
        assert_eq!(told(&running), [NEEDS_YOU], "{timers:?}");
        running.wait(16 * MINUTE);
        assert_eq!(told(&running), [REMINDER], "{timers:?}");
    }
}

#[test]
fn a_reminder_is_in_my_language_and_never_shows_the_message() {
    let mut running = at_work();
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    running.apply(Action::ChooseLanguage(chinese));
    running.apply(Action::ShowMessageInNotifications(true));
    asks(&mut running, "a");
    running.wait(16 * MINUTE);
    let body = "Studio Mac · payments\nClaude Code 仍在等你。";
    assert_eq!(told(&running), [("Refund retries", body)]);
}

#[test]
fn a_host_that_is_too_old_is_not_reminded_about() {
    let mut running = at_work();
    assert!(!running.state().hosts[0].service_is_too_old);
    running.computer.host.is_version("0.6.0");
    running.computer.host.goes_offline();
    running.settle();
    reconnects(&mut running);
    assert!(running.state().hosts[0].service_is_too_old);
    asks(&mut running, "a");
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [NEEDS_YOU]);
}

const TEST: (&str, &str) = (
    "Test Notification",
    "If you can see this, notifications work.",
);

#[test]
fn a_test_is_told_each_time_i_ask_and_goes_away_when_i_click_it() {
    let mut running = at_work();
    running.apply(Action::SendTestNotification);
    assert_eq!(told(&running), [TEST]);
    let first = running.state().notifications()[0].clone();
    running.wait(10);
    running.apply(Action::SendTestNotification);
    assert_eq!(told(&running), [TEST]);
    let second = running.state().notifications()[0].clone();
    assert_ne!(first.number, second.number);
    assert!(!second.has_sound);
    running.apply(Action::OpenNotification(second.tag));
    assert_eq!(told(&running), []);
}

#[test]
fn a_test_needs_notifications_to_be_on_but_no_host() {
    let mut running = Running::new();
    running.apply(Action::SendTestNotification);
    assert_eq!(told(&running), []);
    running.apply(Action::TurnNotifications(true));
    running.apply(Action::SendTestNotification);
    assert_eq!(told(&running), [TEST]);
    running.apply(Action::TurnNotifications(false));
    assert_eq!(told(&running), []);
}

#[test]
fn a_test_is_not_told_while_the_system_blocks_notifications() {
    let mut running = at_work();
    let learns = Action::LearnNotificationPermission;
    running.apply(learns(NotificationPermission::Blocked));
    running.apply(Action::SendTestNotification);
    assert_eq!(told(&running), []);
    running.apply(learns(NotificationPermission::Unknown));
    running.apply(Action::SendTestNotification);
    assert_eq!(told(&running), [TEST]);
}
