use crate::support;

use std::sync::atomic::Ordering;

use purrdr_desktop_core::{
    Action, Columns, Content, HostStatus, Language, LanguageChoice, NotificationKind,
    NotificationTag, RequestAct, Verdict,
};
use purrdr_desktop_testing::{FakeChat, FakeReply, approval, questions};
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

#[test]
fn an_agent_is_not_told_as_waiting_while_its_host_is_out_of_reach() {
    let mut running = at_work();
    let host = running.computer.host.clone();
    refunds_are(&mut running, "blocked");
    host.goes_offline();
    running.finish_retries();
    running.wait(10);
    assert_eq!(told(&running), []);
    host.comes_back();
    running.finish_retries();
    running.wait(10);
    assert_eq!(told(&running), [REFUNDS]);
}

#[test]
fn a_request_that_comes_late_is_the_same_wait() {
    let mut running = at_work();
    refunds_are(&mut running, "blocked");
    running.wait(10);
    let first = running.state().notifications().to_vec();
    assert_eq!(told(&running), [REFUNDS]);
    asks(&mut running, "a", "t1");
    assert_eq!(running.state().notifications(), first);
    asks(&mut running, "b", "t1");
    assert_ne!(running.state().notifications(), first);
}

#[test]
fn what_came_up_while_disconnected_is_told_after_reconnecting() {
    let mut running = at_work();
    let host = running.computer.host.clone();
    asks(&mut running, "a", "t1");
    let first = running.state().notifications().to_vec();
    host.goes_offline();
    running.finish_retries();
    host.agent_requests()
        .opens(approval("b", "t2", "command", "ls"));
    host.comes_back();
    running.finish_retries();
    running.wait(10);
    assert_eq!(told(&running), [REFUNDS, NOTES]);
    assert_eq!(running.state().notifications()[0], first[0]);
}

#[test]
fn each_host_starts_with_what_it_first_shows() {
    let mut running = at_work();
    let office = running.computer.another_host();
    office.shows([
        FakeChat::new("t1", "Invoices").status("working"),
        FakeChat::new("t2", "Website").status("working"),
    ]);
    office
        .agent_requests()
        .opens(approval("a", "t1", "command", "ls"));
    running.add(&office, "Office PC");
    running.wait(10);
    assert_eq!(told(&running), []);
    office
        .agent_requests()
        .opens(approval("b", "t2", "command", "ls"));
    running.settle();
    let website = ("Website", "Office PC · payments\nClaude Code needs you.");
    assert_eq!(told(&running), [website]);
}

#[test]
fn a_host_being_removed_tells_nothing_more() {
    let mut running = at_work();
    let id = running.state().hosts[0].id.clone();
    refunds_are(&mut running, "blocked");
    running.apply(Action::RemoveHost(id));
    running.wait(10);
    assert_eq!(running.state().hosts, []);
    assert_eq!(told(&running), []);
}

fn closes(running: &mut Running, id: &str, outcome: &str) {
    running.computer.host.agent_requests().closes(id, outcome);
    running.settle();
}

#[test]
fn a_closed_request_takes_its_notification_back() {
    let mut running = at_work();
    for outcome in ["answered", "answered_on_terminal", "timed_out", "gone"] {
        asks(&mut running, outcome, "t1");
        assert_eq!(told(&running), [REFUNDS], "{outcome}");
        closes(&mut running, outcome, outcome);
        assert_eq!(told(&running), [], "{outcome}");
    }
}

#[test]
fn opening_a_chat_takes_its_notification_back() {
    let mut running = at_work();
    asks(&mut running, "a", "t1");
    asks(&mut running, "b", "t2");
    running.apply(Action::OpenChat(running.key("Refund retries")));
    assert_eq!(told(&running), [NOTES]);
    running.wait(10);
    assert_eq!(told(&running), [NOTES]);
}

#[test]
fn coming_back_to_the_open_chat_takes_its_notification_back() {
    let mut running = at_work();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    asks(&mut running, "a", "t1");
    assert_eq!(told(&running), [REFUNDS]);
    looks(&mut running, Some(Columns::Two));
    assert_eq!(told(&running), []);
    looks(&mut running, None);
    running.wait(10);
    assert_eq!(told(&running), []);
}

#[test]
fn turning_notifications_off_takes_them_all_back() {
    let mut running = at_work();
    asks(&mut running, "a", "t1");
    asks(&mut running, "b", "t2");
    running.apply(Action::TurnNotifications(false));
    assert_eq!(told(&running), []);
    running.apply(Action::TurnNotifications(true));
    running.wait(10);
    assert_eq!(told(&running), []);
}

#[test]
fn removing_a_host_takes_back_only_its_notifications() {
    let mut running = at_work();
    let studio = running.state().hosts[0].id.clone();
    let office = running.computer.another_host();
    office.shows([FakeChat::new("t1", "Invoices").status("working")]);
    running.add(&office, "Office PC");
    asks(&mut running, "a", "t1");
    office
        .agent_requests()
        .opens(approval("a", "t1", "command", "ls"));
    running.settle();
    let invoices = ("Invoices", "Office PC · payments\nClaude Code needs you.");
    assert_eq!(told(&running), [REFUNDS, invoices]);
    running.desktop.apply(Action::RemoveHost(studio));
    assert_eq!(told(&running), [invoices]);
    running.settle();
    assert_eq!(running.names(), ["Office PC"]);
    assert_eq!(told(&running), [invoices]);
}

#[test]
fn a_notification_stays_while_another_request_waits() {
    let mut running = at_work();
    asks(&mut running, "a", "t1");
    asks(&mut running, "b", "t1");
    closes(&mut running, "b", "answered");
    assert_eq!(told(&running), [REFUNDS]);
    closes(&mut running, "a", "answered");
    assert_eq!(told(&running), []);
}

#[test]
fn a_request_i_already_answered_does_not_keep_the_notification() {
    let mut running = at_work();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    looks(&mut running, Some(Columns::Two));
    asks(&mut running, "a", "t1");
    running.wait(1);
    let request = running.state().request().expect("有請求").key;
    let requests = running.computer.host.agent_requests();
    requests.replies(FakeReply::Refused("request_interrupted"));
    running.apply(Action::OnRequest(
        request,
        RequestAct::Answer(Verdict::AllowOnce),
    ));
    assert!(running.state().request().is_none());
    looks(&mut running, None);
    asks(&mut running, "b", "t1");
    assert_eq!(told(&running), [REFUNDS]);
    closes(&mut running, "b", "answered");
    assert_eq!(told(&running), []);
}

#[test]
fn what_was_answered_while_disconnected_is_taken_back_and_the_rest_is_not_told_again() {
    let mut running = at_work();
    let host = running.computer.host.clone();
    asks(&mut running, "a", "t1");
    asks(&mut running, "b", "t2");
    let notes = running.state().notifications()[1].clone();
    host.goes_offline();
    running.finish_retries();
    assert_eq!(told(&running), [REFUNDS, NOTES]);
    host.agent_requests().forgets("a");
    host.comes_back();
    running.finish_retries();
    running.wait(10);
    assert_eq!(running.state().notifications(), [notes]);
}

#[test]
fn a_seen_request_is_not_told_again_after_reconnecting() {
    let mut running = at_work();
    let host = running.computer.host.clone();
    asks(&mut running, "a", "t1");
    running.apply(Action::OpenChat(running.key("Refund retries")));
    running.apply(Action::OpenChat(running.key("Release notes")));
    host.goes_offline();
    running.finish_retries();
    host.comes_back();
    running.finish_retries();
    running.wait(10);
    assert_eq!(told(&running), []);
}

#[test]
fn a_wait_without_a_reason_is_taken_back_when_it_ends() {
    let mut running = at_work();
    refunds_are(&mut running, "blocked");
    running.wait(10);
    assert_eq!(told(&running), [REFUNDS]);
    refunds_are(&mut running, "working");
    assert_eq!(told(&running), []);
}

#[test]
fn taking_a_notification_back_answers_nothing() {
    let mut running = at_work();
    asks(&mut running, "a", "t1");
    asks(&mut running, "b", "t2");
    running.apply(Action::OpenChat(running.key("Refund retries")));
    running.apply(Action::TurnNotifications(false));
    running.wait(10);
    assert_eq!(told(&running), []);
    let requests = running.computer.host.agent_requests();
    assert_eq!(requests.answers(), [json!(null); 0]);
    running.apply(Action::OpenChat(running.key("Release notes")));
    assert!(running.state().request().is_some());
}

#[test]
fn a_wait_that_ended_while_disconnected_is_never_told() {
    let mut running = at_work();
    let host = running.computer.host.clone();
    refunds_are(&mut running, "blocked");
    host.goes_offline();
    running.finish_retries();
    refunds_are(&mut running, "working");
    host.comes_back();
    running.computer.finish_retries();
    while running.take_in_one() > 0 {
        assert_eq!(told(&running), []);
        running.computer.settle();
    }
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_request_after_reconnecting_is_not_the_wait_i_saw_before() {
    let mut running = at_work();
    let host = running.computer.host.clone();
    refunds_are(&mut running, "blocked");
    running.wait(10);
    running.apply(Action::OpenChat(running.key("Refund retries")));
    running.apply(Action::OpenChat(running.key("Release notes")));
    assert_eq!(told(&running), []);
    host.goes_offline();
    running.finish_retries();
    host.agent_requests()
        .opens(approval("a", "t1", "command", "ls"));
    host.comes_back();
    running.finish_retries();
    assert_eq!(told(&running), [REFUNDS]);
}

#[test]
fn an_agent_still_waiting_after_its_request_ran_out_is_told_again() {
    let mut running = at_work();
    refunds_are(&mut running, "blocked");
    asks(&mut running, "a", "t1");
    let first = running.state().notifications()[0].clone();
    closes(&mut running, "a", "timed_out");
    assert_eq!(told(&running), []);
    running.wait(10);
    assert_eq!(told(&running), [REFUNDS]);
    assert_ne!(running.state().notifications()[0], first);
}

fn asks_me(running: &Running) -> bool {
    matches!(running.state().content(), Content::AskAboutNotifications)
}

#[test]
fn the_first_host_brings_the_question_once() {
    let mut running = Running::new();
    assert!(!asks_me(&running));
    running.pair();
    running.computer.host.approve();
    running.settle();
    assert!(!asks_me(&running));
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    assert!(asks_me(&running));
    running.apply(Action::TurnNotifications(false));
    assert!(!asks_me(&running));
    assert!(!running.state().notifies);
    let another = running.computer.another_host();
    running.add(&another, "Office PC");
    assert!(!asks_me(&running));
    assert!(!asks_me(&running.reopen()));
}

fn just_joined() -> Running {
    let mut running = Running::new();
    running.computer.host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes"),
    ]);
    running.pair();
    running.computer.host.approve();
    running.settle();
    running
}

fn joined() -> Running {
    let mut running = just_joined();
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    assert!(asks_me(&running));
    running
}

#[test]
fn an_unanswered_question_is_still_there_next_time() {
    let mut running = joined().reopen();
    assert!(asks_me(&running));
    running.apply(Action::TurnNotifications(true));
    assert!(!asks_me(&running));
    let mut running = running.reopen();
    assert!(!asks_me(&running));
    running.apply(Action::TurnNotifications(false));
    assert!(!asks_me(&running));
}

#[test]
fn opening_a_chat_puts_the_question_away_for_good() {
    let mut running = joined();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    assert_eq!(running.opened(), Some("Refund retries"));
    assert!(!running.state().notifies);
    assert_eq!(running.reopen().opened(), Some("Refund retries"));
}

#[test]
fn a_chat_opened_instead_of_finishing_the_guide_waits_behind_the_question() {
    let mut running = just_joined();
    running.apply(Action::OpenChat(running.key("Release notes")));
    assert!(asks_me(&running));
    running.apply(Action::TurnNotifications(false));
    assert_eq!(running.opened(), Some("Release notes"));
}

#[test]
fn a_narrow_window_shows_the_question_and_then_the_list() {
    let mut running = joined();
    assert!(running.state().panes(Columns::One).content);
    running.apply(Action::TurnNotifications(false));
    assert!(running.state().panes(Columns::One).sidebar);
}

#[test]
fn a_narrow_window_shows_the_open_chat_after_the_question() {
    let mut running = just_joined();
    running.apply(Action::OpenChat(running.key("Release notes")));
    running.apply(Action::TurnNotifications(true));
    assert!(running.state().panes(Columns::One).content);
}

#[test]
fn adding_another_host_first_comes_back_to_the_question() {
    let mut running = joined();
    running.apply(Action::AddHost);
    assert!(!asks_me(&running));
    running.apply(Action::CancelAddingHost);
    assert!(asks_me(&running));
    assert!(running.state().panes(Columns::One).content);
}

fn tells_when_done(running: &mut Running) {
    let host = running.state().hosts[0].id.clone();
    let done = NotificationKind::Done;
    running.apply(Action::TurnNotificationKind(host, done, true));
}

const REFUNDS_DONE: (&str, &str) = (
    "Refund retries",
    "Studio Mac · payments\nClaude Code is done.",
);

#[test]
fn an_agent_that_finishes_is_told_when_i_choose_so() {
    let mut running = at_work();
    refunds_are(&mut running, "done");
    assert_eq!(told(&running), []);
    refunds_are(&mut running, "working");
    tells_when_done(&mut running);
    assert_eq!(told(&running), []);
    refunds_are(&mut running, "done");
    assert_eq!(told(&running), [REFUNDS_DONE]);
}

#[test]
fn turning_a_host_off_takes_back_and_stops_only_its_notifications() {
    let mut running = at_work();
    let studio = running.state().hosts[0].id.clone();
    let office = running.computer.another_host();
    office.shows([FakeChat::new("t1", "Invoices").status("working")]);
    running.add(&office, "Office PC");
    asks(&mut running, "a", "t1");
    let request = approval("a", "t1", "command", "ls");
    office.agent_requests().opens(request);
    running.settle();
    let invoices = ("Invoices", "Office PC · payments\nClaude Code needs you.");
    assert_eq!(told(&running), [REFUNDS, invoices]);
    running.apply(Action::TurnHostNotifications(studio.clone(), false));
    assert_eq!(told(&running), [invoices]);
    asks(&mut running, "b", "t2");
    assert_eq!(told(&running), [invoices]);
    tells_when_done(&mut running);
    refunds_are(&mut running, "done");
    assert_eq!(told(&running), [invoices]);
    running.apply(Action::TurnHostNotifications(studio, true));
    running.wait(10);
    assert_eq!(told(&running), [invoices]);
    asks(&mut running, "c", "t2");
    assert_eq!(told(&running), [invoices, NOTES]);
}

#[test]
fn turning_a_kind_off_takes_back_and_stops_only_that_kind() {
    let mut running = at_work();
    let studio = running.state().hosts[0].id.clone();
    tells_when_done(&mut running);
    refunds_are(&mut running, "done");
    asks(&mut running, "a", "t2");
    assert_eq!(told(&running), [REFUNDS_DONE, NOTES]);
    let needs_you = NotificationKind::NeedsYou;
    running.apply(Action::TurnNotificationKind(
        studio.clone(),
        needs_you,
        false,
    ));
    assert_eq!(told(&running), [REFUNDS_DONE]);
    asks(&mut running, "b", "t2");
    assert_eq!(told(&running), [REFUNDS_DONE]);
    let done = NotificationKind::Done;
    running.apply(Action::TurnNotificationKind(studio, done, false));
    assert_eq!(told(&running), []);
    refunds_are(&mut running, "working");
    refunds_are(&mut running, "done");
    assert_eq!(told(&running), []);
}

#[test]
fn a_new_chat_does_not_finish_the_work_of_a_closed_one() {
    let mut running = at_work();
    tells_when_done(&mut running);
    let notes = FakeChat::new("t2", "Release notes").status("working");
    running.computer.host.shows([notes]);
    running.settle();
    refunds_are(&mut running, "done");
    assert_eq!(told(&running), []);
}

#[test]
fn what_was_already_done_when_purrdr_opens_is_not_told() {
    let mut running = at_work();
    tells_when_done(&mut running);
    refunds_are(&mut running, "done");
    let mut running = running.reopen();
    running.wait(10);
    assert_eq!(told(&running), []);
    refunds_are(&mut running, "working");
    refunds_are(&mut running, "done");
    assert_eq!(told(&running), [REFUNDS_DONE]);
}

#[test]
fn a_chat_that_finishes_in_front_of_me_is_never_told() {
    let mut running = at_work();
    tells_when_done(&mut running);
    running.apply(Action::OpenChat(running.key("Refund retries")));
    looks(&mut running, Some(Columns::Two));
    refunds_are(&mut running, "done");
    looks(&mut running, None);
    running.wait(10);
    assert_eq!(told(&running), []);
}

#[test]
fn opening_a_finished_chat_takes_its_notification_back() {
    let mut running = at_work();
    tells_when_done(&mut running);
    refunds_are(&mut running, "done");
    assert_eq!(told(&running), [REFUNDS_DONE]);
    running.apply(Action::OpenChat(running.key("Refund retries")));
    running.apply(Action::OpenChat(running.key("Release notes")));
    running.wait(10);
    assert_eq!(told(&running), []);
}

#[test]
fn a_finished_chat_that_was_seen_or_works_again_is_no_longer_told() {
    let mut running = at_work();
    tells_when_done(&mut running);
    for next in ["idle", "working"] {
        refunds_are(&mut running, "working");
        refunds_are(&mut running, "done");
        assert_eq!(told(&running), [REFUNDS_DONE]);
        refunds_are(&mut running, next);
        assert_eq!(told(&running), [], "{next}");
    }
}

#[test]
fn a_chat_never_has_both_kinds_at_once() {
    let mut running = at_work();
    tells_when_done(&mut running);
    asks(&mut running, "a", "t1");
    assert_eq!(told(&running), [REFUNDS]);
    refunds_are(&mut running, "done");
    assert_eq!(told(&running), [REFUNDS]);
    closes(&mut running, "a", "answered");
    assert_eq!(told(&running), [REFUNDS_DONE]);
    refunds_are(&mut running, "blocked");
    asks(&mut running, "b", "t1");
    assert_eq!(told(&running), [REFUNDS]);
}

#[test]
fn what_finished_while_disconnected_is_told_after_reconnecting() {
    let mut running = at_work();
    tells_when_done(&mut running);
    let host = running.computer.host.clone();
    refunds_are(&mut running, "done");
    let first = running.state().notifications().to_vec();
    host.goes_offline();
    running.finish_retries();
    assert_eq!(running.state().notifications(), first);
    host.shows([
        FakeChat::new("t1", "Refund retries").status("done"),
        FakeChat::new("t2", "Release notes").status("done"),
    ]);
    host.comes_back();
    running.finish_retries();
    running.wait(10);
    let notes = (
        "Release notes",
        "Studio Mac · payments\nClaude Code is done.",
    );
    assert_eq!(told(&running), [REFUNDS_DONE, notes]);
    assert_eq!(running.state().notifications()[0], first[0]);
}

#[test]
fn choosing_done_on_one_host_leaves_the_others_alone() {
    let mut running = at_work();
    let office = running.computer.another_host();
    let invoices = |status| FakeChat::new("t1", "Invoices").status(status);
    office.shows([invoices("working")]);
    running.add(&office, "Office PC");
    tells_when_done(&mut running);
    office.shows([invoices("done")]);
    refunds_are(&mut running, "done");
    assert_eq!(told(&running), [REFUNDS_DONE]);
    let hosts = &running.state().hosts;
    let chooses = |host: usize, kind| hosts[host].notifications.chooses(kind);
    assert!(chooses(0, NotificationKind::Done));
    assert!(!chooses(1, NotificationKind::Done));
    assert!(hosts[1].notifications.is_on());
    assert!(chooses(1, NotificationKind::NeedsYou));
}

#[test]
fn choices_for_a_host_are_kept_and_go_away_with_it() {
    let mut running = at_work();
    let studio = running.state().hosts[0].id.clone();
    tells_when_done(&mut running);
    let needs_you = NotificationKind::NeedsYou;
    running.apply(Action::TurnNotificationKind(
        studio.clone(),
        needs_you,
        false,
    ));
    running.apply(Action::TurnHostNotifications(studio, false));
    let chosen = running.state().hosts[0].notifications.clone();
    let mut running = running.reopen();
    assert_eq!(running.state().hosts[0].notifications, chosen);
    assert!(!chosen.is_on());
    assert!(!chosen.chooses(needs_you));
    assert!(chosen.chooses(NotificationKind::Done));

    running.remove_first();
    assert!(!running.settings().contains("\"needs_you\""));
    let again = running.computer.another_host();
    running.add(&again, "Studio Mac");
    assert_ne!(running.state().hosts[0].notifications, chosen);
    assert!(running.state().hosts[0].notifications.is_on());
}

#[test]
fn another_agent_taking_over_a_tab_does_not_finish_the_work_before_it() {
    let mut running = at_work();
    tells_when_done(&mut running);
    let mut another = FakeChat::new("t1", "Refund retries").status("done");
    another.pane = "another-pane".into();
    running.computer.host.shows([another]);
    running.settle();
    assert_eq!(told(&running), []);
}

#[test]
fn a_finished_chat_stays_told_while_its_status_cannot_be_read() {
    let mut running = at_work();
    tells_when_done(&mut running);
    refunds_are(&mut running, "done");
    let first = running.state().notifications().to_vec();
    assert_eq!(told(&running), [REFUNDS_DONE]);
    refunds_are(&mut running, "unknown");
    assert_eq!(running.state().notifications(), first);
    refunds_are(&mut running, "done");
    assert_eq!(running.state().notifications(), first);
}

#[test]
fn choices_for_a_host_stay_when_it_could_not_be_removed() {
    let mut running = at_work();
    tells_when_done(&mut running);
    let chosen = running.state().hosts[0].notifications.clone();
    refunds_are(&mut running, "done");
    let secrets = &running.computer.secrets;
    secrets.cannot_delete.store(true, Ordering::SeqCst);
    running.remove_first();
    assert_eq!(running.status(), HostStatus::NotRemoved);
    assert_eq!(told(&running), []);
    assert_eq!(running.reopen().state().hosts[0].notifications, chosen);
}

fn toggle_mute(running: &mut Running, name: &str) {
    running.apply(Action::ToggleMute(running.key(name)));
}

#[test]
fn muting_a_chat_takes_back_and_stops_only_its_notifications() {
    let mut running = at_work();
    tells_when_done(&mut running);
    asks(&mut running, "a", "t1");
    asks(&mut running, "b", "t2");
    assert_eq!(told(&running), [REFUNDS, NOTES]);
    toggle_mute(&mut running, "Refund retries");
    assert_eq!(told(&running), [NOTES]);
    asks(&mut running, "c", "t1");
    assert_eq!(told(&running), [NOTES]);
    closes(&mut running, "a", "answered");
    closes(&mut running, "c", "answered");
    refunds_are(&mut running, "done");
    assert_eq!(told(&running), [NOTES]);
    assert_eq!(running.chat_names().len(), 2);
}

#[test]
fn unmuting_a_chat_does_not_tell_what_already_waits_or_finished() {
    let mut running = at_work();
    tells_when_done(&mut running);
    toggle_mute(&mut running, "Refund retries");
    toggle_mute(&mut running, "Release notes");
    refunds_are(&mut running, "done");
    asks(&mut running, "a", "t2");
    toggle_mute(&mut running, "Refund retries");
    toggle_mute(&mut running, "Release notes");
    running.wait(10);
    assert_eq!(told(&running), []);
    asks(&mut running, "b", "t2");
    assert_eq!(told(&running), [NOTES]);
}

#[test]
fn unmuting_a_chat_right_after_it_starts_to_wait_does_not_tell_that_wait() {
    let mut running = at_work();
    toggle_mute(&mut running, "Refund retries");
    refunds_are(&mut running, "blocked");
    toggle_mute(&mut running, "Refund retries");
    running.wait(10);
    assert_eq!(told(&running), []);
    refunds_are(&mut running, "working");
    refunds_are(&mut running, "blocked");
    running.wait(10);
    assert_eq!(told(&running), [REFUNDS]);
}

#[test]
fn a_muted_chat_stays_muted_after_reopening_until_its_host_is_removed() {
    let mut running = at_work();
    let chat = running.key("Refund retries");
    let office = running.computer.another_host();
    office.shows([FakeChat::new("t9", "Invoices").status("working")]);
    running.add(&office, "Office PC");
    toggle_mute(&mut running, "Refund retries");
    toggle_mute(&mut running, "Invoices");

    let mut running = running.reopen();
    assert_eq!(running.state().settings_trouble, None);
    assert!(running.state().is_muted(&chat));
    asks(&mut running, "a", "t1");
    asks(&mut running, "b", "t2");
    assert_eq!(told(&running), [NOTES]);

    running.remove_first();
    assert!(!running.state().is_muted(&chat));
    assert!(running.state().is_muted(&running.key("Invoices")));
    let running = running.reopen();
    assert!(!running.state().is_muted(&chat));
    assert!(running.state().is_muted(&running.key("Invoices")));
}

#[test]
fn a_chat_stays_muted_when_its_host_could_not_be_removed() {
    let mut running = at_work();
    let chat = running.key("Refund retries");
    toggle_mute(&mut running, "Refund retries");
    let secrets = &running.computer.secrets;
    secrets.cannot_delete.store(true, Ordering::SeqCst);
    running.remove_first();
    assert_eq!(running.status(), HostStatus::NotRemoved);
    assert!(running.reopen().state().is_muted(&chat));
}

#[test]
fn a_request_right_after_unmuting_is_told_when_the_one_before_it_was_answered() {
    let mut running = at_work();
    toggle_mute(&mut running, "Refund retries");
    refunds_are(&mut running, "blocked");
    asks(&mut running, "a", "t1");
    closes(&mut running, "a", "answered");
    toggle_mute(&mut running, "Refund retries");
    assert_eq!(told(&running), []);
    asks(&mut running, "b", "t1");
    assert_eq!(told(&running), [REFUNDS]);
}

#[test]
fn unmuting_a_chat_while_disconnected_tells_only_what_came_up_since() {
    let mut running = at_work();
    let host = running.computer.host.clone();
    toggle_mute(&mut running, "Refund retries");
    toggle_mute(&mut running, "Release notes");
    asks(&mut running, "a", "t1");
    host.goes_offline();
    running.finish_retries();
    host.agent_requests()
        .opens(approval("b", "t2", "command", "ls"));
    toggle_mute(&mut running, "Refund retries");
    toggle_mute(&mut running, "Release notes");
    host.comes_back();
    running.finish_retries();
    running.wait(10);
    assert_eq!(told(&running), [NOTES]);
}

fn sounds(running: &Running) -> Vec<(&str, bool)> {
    let told = running.state().notifications().iter();
    told.map(|told| (told.title.as_str(), told.has_sound))
        .collect()
}

#[test]
fn only_needing_me_has_a_sound() {
    let mut running = at_work();
    asks(&mut running, "a", "t1");
    assert_eq!(sounds(&running), [("Refund retries", true)]);

    let mut running = at_work();
    tells_when_done(&mut running);
    refunds_are(&mut running, "done");
    assert_eq!(sounds(&running), [("Refund retries", false)]);
}

#[test]
fn turning_the_sound_off_keeps_the_notifications() {
    let mut running = at_work();
    running.apply(Action::TurnNotificationSound(false));
    let mut running = running.reopen();
    running.wait(10);
    asks(&mut running, "a", "t1");
    assert_eq!(sounds(&running), [("Refund retries", false)]);
    running.apply(Action::TurnNotificationSound(true));
    assert_eq!(sounds(&running), [("Refund retries", false)]);
    asks(&mut running, "b", "t2");
    assert_eq!(
        sounds(&running),
        [("Refund retries", false), ("Release notes", true)]
    );
}

#[test]
fn chats_that_need_me_at_about_the_same_time_make_one_sound() {
    let mut running = at_work();
    let requests = running.computer.host.agent_requests();
    requests.opens(approval("a", "t1", "command", "ls"));
    requests.opens(approval("b", "t2", "command", "ls"));
    running.settle();
    let mut together = sounds(&running);
    together.sort_by_key(|(_, has_sound)| !has_sound);
    assert!(matches!(together[..], [(_, true), (_, false)]));

    let mut running = at_work();
    asks(&mut running, "a", "t1");
    running.wait(1);
    asks(&mut running, "b", "t2");
    assert_eq!(
        sounds(&running),
        [("Refund retries", true), ("Release notes", false)]
    );
    running.wait(3);
    asks(&mut running, "c", "t1");
    assert_eq!(
        sounds(&running),
        [("Release notes", false), ("Refund retries", true)]
    );
}

#[test]
fn what_is_not_told_does_not_use_up_the_sound() {
    let mut running = at_work();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    looks(&mut running, Some(Columns::Two));
    asks(&mut running, "a", "t1");
    asks(&mut running, "b", "t2");
    assert_eq!(sounds(&running), [("Release notes", true)]);

    let mut running = at_work();
    asks(&mut running, "a", "t1");
    let mut running = running.reopen();
    running.wait(10);
    asks(&mut running, "b", "t2");
    assert_eq!(sounds(&running), [("Release notes", true)]);
}

#[test]
fn a_chat_that_asks_twice_at_once_still_has_its_sound() {
    let mut running = at_work();
    let host = running.computer.host.clone();
    host.goes_offline();
    running.finish_retries();
    for id in ["a", "b"] {
        host.agent_requests()
            .opens(approval(id, "t1", "command", "ls"));
    }
    host.comes_back();
    running.finish_retries();
    running.wait(10);
    assert_eq!(sounds(&running), [("Refund retries", true)]);
}
