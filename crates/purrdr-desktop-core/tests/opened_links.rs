use crate::support;

use purrdr_desktop_core::{Action, AddingHost, HostStatus, LinkNotice, SettingsPage, Typed};
use purrdr_desktop_testing::{Certificate, Computer, FailureReason, FakeChat, Reply};
use support::Running;

const HOME: &str = "https://192.0.2.20:47821";
const AWAY: &str = "https://studio.example";
const CODE: &str = "K7QM-2XPA";

fn open(running: &mut Running, link: &str) {
    running.apply(Action::OpenLink(Typed::new(link)));
}

fn answer(running: &mut Running, agrees: bool) {
    let notice = running.state().link_notice.expect("有提示");
    running.apply(Action::AnswerLinkNotice(notice, agrees));
}

fn notice(running: &Running) -> Option<LinkNotice> {
    running.state().link_notice
}

fn joins_by_link(running: &Running) -> bool {
    matches!(running.adding(), Some(AddingHost::JoinByLink(_)))
}

fn chat_link(host: &str, tab: &str) -> String {
    format!("purrdr://chat?host={host}&tab={tab}")
}

fn with_a_chat() -> Running {
    let computer = Computer::new();
    computer.host.identifies_as("Studio-1");
    computer.host.shows([FakeChat::new("t1", "Refund retries")]);
    Running::with_the_host_of(computer)
}

#[test]
fn a_pairing_link_only_fills_in_what_to_join() {
    let computer = Computer::new();
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    computer.host.answers_at(AWAY, Certificate::Trusted);
    let mut running = Running::on(computer);
    let link = running.computer.host.link();
    open(&mut running, &link);
    let Some(AddingHost::JoinByLink(host)) = running.adding().cloned() else {
        panic!("應該顯示連結的內容");
    };
    assert_eq!(host.addresses, ["192.0.2.20:47821", "studio.example"]);
    assert_eq!(host.code, CODE);
    assert!(host.may_use_relay);
    running.wait(60);
    assert!(joins_by_link(&running));
    assert!(running.computer.host.asked_over_https().is_empty());
    assert_eq!(running.computer.host.code(), None);

    running.apply(Action::JoinByLink);
    running.computer.host.approve();
    running.wait(3);
    assert!(matches!(running.adding(), Some(AddingHost::Added(_))));
}

#[test]
fn a_link_that_reaches_the_host_in_one_way_says_which() {
    let mut running = Running::new();
    let link = running.computer.host.link();
    open(&mut running, &link);
    let Some(AddingHost::JoinByLink(host)) = running.adding().cloned() else {
        panic!("應該顯示連結的內容");
    };
    assert!(host.addresses.is_empty());
    assert!(host.may_use_relay);

    let computer = Computer::new();
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    let mut running = Running::on(computer);
    let link = running.computer.host.link_without_a_relay();
    open(&mut running, &link);
    let Some(AddingHost::JoinByLink(host)) = running.adding() else {
        panic!("應該顯示連結的內容");
    };
    assert!(!host.may_use_relay);
}

#[test]
fn what_a_link_says_is_never_written_out() {
    let mut running = Running::new();
    let link = Typed::new(running.computer.host.link());
    let action = Action::OpenLink(link);
    assert!(!format!("{action:?}").contains(CODE));
    running.apply(action);
    assert!(joins_by_link(&running));
    assert!(!format!("{:?}", running.adding()).contains(CODE));
    assert!(!running.settings().contains(CODE));
}

#[test]
fn cancelling_leaves_everything_as_it_was() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    let code = host.code();
    open(&mut running, &host.link());
    running.apply(Action::CancelAddingHost);
    assert_eq!(running.adding(), None);
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(host.code(), code);
    assert_eq!(host.devices(), 1);
}

#[test]
fn an_expired_link_is_explained_and_a_new_one_can_be_pasted() {
    let mut running = Running::new();
    let refusal = Reply::Refuse(FailureReason::InvalidPairingCode);
    running.computer.host.replies(refusal);
    let link = running.computer.host.link();
    open(&mut running, &link);
    assert_eq!(notice(&running), None);
    running.apply(Action::JoinByLink);
    running.wait(3);
    assert_eq!(notice(&running), Some(LinkNotice::PairingLinkExpired));
    let paste = AddingHost::PasteLink { problem: None };
    assert_eq!(running.adding(), Some(&paste));
    answer(&mut running, true);
    assert_eq!(notice(&running), None);
    assert_eq!(running.adding(), Some(&paste));
}

#[test]
fn a_new_link_replaces_what_is_being_added_only_when_agreed() {
    let mut running = Running::new();
    running.pair();
    let code = running.shown_code().map(str::to_owned);
    assert!(code.is_some());
    let other = running.computer.host.link_to_another_host();
    open(&mut running, &other);
    assert_eq!(notice(&running), Some(LinkNotice::AlreadyAddingAnother));
    assert_eq!(running.shown_code().map(str::to_owned), code);
    answer(&mut running, false);
    assert_eq!(notice(&running), None);
    assert_eq!(running.shown_code().map(str::to_owned), code);

    open(&mut running, &other);
    answer(&mut running, true);
    assert!(joins_by_link(&running));
    running.computer.host.approve();
    running.settle();
    assert!(running.names().is_empty());
}

#[test]
fn opening_the_same_link_again_does_not_ask() {
    let mut running = Running::new();
    let link = running.computer.host.link();
    open(&mut running, &link);
    open(&mut running, &link);
    assert_eq!(notice(&running), None);
    let other = running.computer.host.link_to_another_host();
    open(&mut running, &other);
    assert_eq!(notice(&running), Some(LinkNotice::AlreadyAddingAnother));
    running.apply(Action::JoinByLink);
    let under_way = running.adding().cloned();
    open(&mut running, &link);
    assert_eq!(notice(&running), None);
    assert_eq!(running.adding(), under_way.as_ref());
}

#[test]
fn a_link_takes_the_place_of_the_empty_page_that_asks_for_one() {
    let mut running = Running::new();
    running.apply(Action::AddHost);
    let link = running.computer.host.link();
    open(&mut running, &link);
    assert_eq!(notice(&running), None);
    assert!(joins_by_link(&running));
}

#[test]
fn a_chat_link_only_opens_the_chat() {
    let mut running = with_a_chat();
    let id = running.state().hosts[0].id.as_str().to_owned();
    for host in ["studio-1", &id] {
        running.apply(Action::NewChat);
        assert_eq!(running.opened(), None);
        open(&mut running, &chat_link(host, "t1"));
        assert_eq!(running.opened(), Some("Refund retries"));
        assert_eq!(notice(&running), None);
    }
}

#[test]
fn a_chat_link_waits_until_the_host_tells_its_chats() {
    let running = with_a_chat();
    let id = running.state().hosts[0].id.as_str().to_owned();
    running.computer.host.goes_offline();
    let mut running = running.reopen();
    open(&mut running, &chat_link(&id, "t1"));
    assert_eq!(notice(&running), None);
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.opened(), Some("Refund retries"));

    running.computer.host.shows([]);
    running.settle();
    assert_eq!(notice(&running), None);

    running.computer.host.goes_offline();
    let mut running = running.reopen();
    open(&mut running, &chat_link(&id, "t1"));
    assert_eq!(notice(&running), None);
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(notice(&running), Some(LinkNotice::ChatNotFound));
}

#[test]
fn a_chat_that_is_closed_or_on_an_unknown_host_is_explained() {
    let mut running = with_a_chat();
    for (host, tab) in [("studio-1", "t9"), ("elsewhere", "t1")] {
        open(&mut running, &chat_link(host, tab));
        assert_eq!(notice(&running), Some(LinkNotice::ChatNotFound));
        answer(&mut running, true);
        assert_eq!(notice(&running), None);
    }
}

#[test]
fn a_host_link_only_opens_its_page() {
    let mut running = with_a_chat();
    let id = running.state().hosts[0].id.clone();
    for host in [id.as_str(), "STUDIO-1"] {
        running.apply(Action::LeaveHostPage);
        running.apply(Action::ShowSettingsPage(SettingsPage::General));
        let link = Typed::new(format!("purrdr://settings/host/{host}"));
        assert_eq!(running.state().linked_host(&link), Some(&id));
        running.apply(Action::OpenLink(link));
        assert_eq!(running.state().settings_page, SettingsPage::Hosts);
        assert_eq!(running.state().host_page, Some(id.clone()));
        assert_eq!(notice(&running), None);
    }
}

#[test]
fn a_host_that_is_not_added_can_be_added_from_the_explanation() {
    let mut running = Running::new();
    open(&mut running, "purrdr://settings/host/elsewhere");
    assert_eq!(notice(&running), Some(LinkNotice::HostNotAdded));
    answer(&mut running, false);
    assert_eq!(running.adding(), None);
    open(&mut running, "purrdr://settings/host/elsewhere");
    answer(&mut running, true);
    let paste = AddingHost::PasteLink { problem: None };
    assert_eq!(running.adding(), Some(&paste));
}

#[test]
fn a_link_that_makes_no_sense_is_explained_and_changes_nothing() {
    let mut running = with_a_chat();
    let shown = running.state().clone();
    let pairing = running.computer.host.link();
    let cut = &pairing[..pairing.len() / 2];
    for link in [
        "purrdr://",
        "purrdr://nonsense",
        "purrdr://pair",
        "purrdr://pair?code=K7QM-2XPA",
        "purrdr://chat",
        "purrdr://chat?host=studio-1",
        "purrdr://chat?host=studio-1&tab=t1&tab=t2",
        "purrdr://settings/host/",
        "purrdr://settings/host/studio-1/remove",
        "https://example.com/pair?code=1",
        "not a link",
        cut,
    ] {
        open(&mut running, link);
        assert_eq!(notice(&running), Some(LinkNotice::NotUnderstood), "{link}");
        answer(&mut running, true);
        assert_eq!(running.state(), &shown, "{link}");
    }
}

#[test]
fn an_answer_to_an_earlier_notice_does_not_answer_the_next_one() {
    let mut running = Running::new();
    open(&mut running, "purrdr://nonsense");
    open(&mut running, "purrdr://settings/host/elsewhere");
    running.apply(Action::AnswerLinkNotice(LinkNotice::NotUnderstood, true));
    assert_eq!(notice(&running), Some(LinkNotice::HostNotAdded));
    assert_eq!(running.adding(), None);
}
