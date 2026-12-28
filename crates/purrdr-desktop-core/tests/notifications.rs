mod support;

use purrdr_desktop_core::{Action, Columns, Language, LanguageChoice, NotificationTag};
use purrdr_desktop_testing::{FakeChat, approval, questions};
use serde_json::json;
use support::Running;

fn at_work() -> Running {
    let mut running = Running::with_a_host();
    running.computer.host.shows([
        FakeChat::new("t1", "Refund retries").status("working"),
        FakeChat::new("t2", "Release notes").status("working"),
    ]);
    running.settle();
    running.apply(Action::TurnNotifications(true));
    running
}

fn asks(running: &mut Running, id: &str, tab: &str) {
    let request = approval(id, tab, "command", "ls");
    running.computer.host.agent_requests().opens(request);
    running.settle();
}

fn told(running: &Running) -> Vec<(&str, &str)> {
    let told = running.state().notifications().iter();
    told.map(|told| (told.title.as_str(), told.body.as_str()))
        .collect()
}

const REFUNDS: (&str, &str) = (
    "Refund retries",
    "Studio Mac · payments\nClaude Code needs you.",
);
const NOTES: (&str, &str) = (
    "Release notes",
    "Studio Mac · payments\nClaude Code needs you.",
);

#[test]
fn an_agent_waiting_for_approval_is_told() {
    let mut running = at_work();
    assert_eq!(told(&running), []);
    asks(&mut running, "a", "t1");
    assert_eq!(told(&running), [REFUNDS]);
}

#[test]
fn nothing_is_told_until_notifications_are_turned_on() {
    let mut running = at_work();
    running.apply(Action::TurnNotifications(false));
    asks(&mut running, "a", "t1");
    assert_eq!(told(&running), []);
    running.apply(Action::TurnNotifications(true));
    assert_eq!(told(&running), []);
    asks(&mut running, "b", "t2");
    assert_eq!(told(&running), [NOTES]);
}

#[test]
fn a_question_is_told_like_an_approval() {
    let mut running = at_work();
    let request = questions(
        "a",
        "t1",
        json!([
            {"question": "Which one?", "multi_select": false, "options": [{"label": "Tea"}]},
        ]),
    );
    running.computer.host.agent_requests().opens(request);
    running.settle();
    assert_eq!(told(&running), [REFUNDS]);
}

#[test]
fn what_was_already_waiting_when_purrdr_opens_is_not_told() {
    let mut running = at_work();
    asks(&mut running, "a", "t1");
    let mut running = running.reopen();
    assert!(running.state().notifies);
    running.wait(10);
    assert_eq!(told(&running), []);
    asks(&mut running, "b", "t2");
    assert_eq!(told(&running), [NOTES]);
}

fn looks(running: &mut Running, columns: Option<Columns>) {
    running.apply(Action::LookAtMainWindow(columns));
}

#[test]
fn the_chat_i_am_looking_at_is_not_told() {
    let mut running = at_work();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    looks(&mut running, Some(Columns::Two));
    asks(&mut running, "a", "t1");
    assert_eq!(told(&running), []);
    asks(&mut running, "b", "t2");
    assert_eq!(told(&running), [NOTES]);
}

#[test]
fn an_open_chat_is_told_when_the_main_window_is_not_in_front() {
    let mut running = at_work();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    looks(&mut running, Some(Columns::Two));
    looks(&mut running, None);
    asks(&mut running, "a", "t1");
    assert_eq!(told(&running), [REFUNDS]);
}

#[test]
fn a_chat_behind_the_list_or_the_guide_is_told() {
    let mut running = at_work();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    looks(&mut running, Some(Columns::One));
    running.apply(Action::ShowSidebar(Columns::One));
    asks(&mut running, "a", "t1");
    assert_eq!(told(&running), [REFUNDS]);

    let mut running = at_work();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    looks(&mut running, Some(Columns::Two));
    running.apply(Action::AddHost);
    asks(&mut running, "a", "t1");
    assert_eq!(told(&running), [REFUNDS]);
}

fn refunds_are(running: &mut Running, status: &'static str) {
    running.computer.host.shows([
        FakeChat::new("t1", "Refund retries").status(status),
        FakeChat::new("t2", "Release notes").status("working"),
    ]);
    running.settle();
}

#[test]
fn an_agent_that_waits_without_saying_for_what_is_told() {
    let mut running = at_work();
    refunds_are(&mut running, "blocked");
    running.wait(10);
    assert_eq!(told(&running), [REFUNDS]);

    let mut running = running.reopen();
    running.wait(10);
    assert_eq!(told(&running), []);
    refunds_are(&mut running, "working");
    refunds_are(&mut running, "blocked");
    running.wait(10);
    assert_eq!(told(&running), [REFUNDS]);
}

#[test]
fn one_request_is_told_once() {
    let mut running = at_work();
    refunds_are(&mut running, "blocked");
    asks(&mut running, "a", "t1");
    let first = running.state().notifications().to_vec();
    assert_eq!(told(&running), [REFUNDS]);
    running.wait(60);
    asks(&mut running, "a", "t1");
    assert_eq!(running.state().notifications(), first);
}

fn click(running: &mut Running, tag: &NotificationTag) {
    let tag = NotificationTag::new(tag.as_str());
    running.apply(Action::OpenNotification(tag));
}

fn tag(running: &Running) -> NotificationTag {
    running.state().notifications()[0].tag.clone()
}

#[test]
fn a_notification_opens_its_chat_even_after_reopening() {
    let mut running = at_work();
    running.apply(Action::OpenChat(running.key("Release notes")));
    asks(&mut running, "a", "t1");
    let refunds = tag(&running);
    click(&mut running, &refunds);
    assert_eq!(running.opened(), Some("Refund retries"));

    running.apply(Action::OpenChat(running.key("Release notes")));
    let mut running = running.reopen();
    click(&mut running, &refunds);
    assert_eq!(running.opened(), Some("Refund retries"));
}

#[test]
fn a_notification_about_something_gone_changes_nothing() {
    let mut running = at_work();
    running.apply(Action::OpenChat(running.key("Release notes")));
    asks(&mut running, "a", "t1");
    let refunds = tag(&running);
    let notes = FakeChat::new("t2", "Release notes").status("working");
    running.computer.host.shows([notes]);
    running.settle();
    for gone in [refunds.as_str(), "", "/", "nobody/t2"] {
        click(&mut running, &NotificationTag::new(gone));
        assert_eq!(running.opened(), Some("Release notes"), "{gone}");
    }
}

#[test]
fn a_notification_is_in_my_language() {
    let mut running = at_work();
    running.apply(Action::ChooseLanguage(LanguageChoice::Fixed(
        Language::TraditionalChinese,
    )));
    asks(&mut running, "a", "t1");
    let shown = (
        "Refund retries",
        "Studio Mac · payments\nClaude Code 需要你。",
    );
    assert_eq!(told(&running), [shown]);
}

#[test]
fn each_new_request_is_told_and_a_chat_has_one_notification() {
    let mut running = at_work();
    asks(&mut running, "a", "t1");
    let first = running.state().notifications()[0].clone();
    asks(&mut running, "b", "t1");
    let [second] = running.state().notifications() else {
        panic!("一個聊天一則");
    };
    assert_eq!(second.tag, first.tag);
    assert!(second.number > first.number);
}
