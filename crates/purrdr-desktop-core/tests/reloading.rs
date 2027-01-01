use crate::support;

use purrdr_desktop_core::{
    Action, Host, HostStatus, HostTrouble, Reloading, RowContent, Typed, ViewAct, Viewer,
};
use purrdr_desktop_testing::{FakeChat, FakeHost, FakeMessage};
use support::Running;

const REFUNDS: &str = "Refund retries";
const NOTES: &str = "Release notes";
const OFFLINE: HostStatus = HostStatus::Troubled(HostTrouble::Offline);
const LONGER_THAN_THE_HOST_MAY_TAKE: u64 = 25;

fn chats() -> [FakeChat; 2] {
    [
        FakeChat::new("t1", REFUNDS).said("Retries work now.", "2026-12-24T09:00:00Z"),
        FakeChat::new("t2", NOTES).said("Notes are ready.", "2026-12-24T09:30:00Z"),
    ]
}

fn with_chats() -> Running {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a1", "Retries work now.")]);
    host.writes("t2", [FakeMessage::agent("n1", "Notes are ready.")]);
    host.shows(chats());
    running.settle();
    running
}

fn reading() -> Running {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key(REFUNDS)));
    running
}

fn reload(running: &mut Running) {
    running.apply(Action::Reload(Viewer::Main));
}

fn said(running: &Running, viewer: &Viewer) -> Vec<String> {
    let view = running.state().view(viewer).expect("視窗");
    let rows = view.conversation.rows.iter();
    rows.filter_map(|row| match &row.content {
        RowContent::Prose(text) => Some(text.to_string()),
        _ => None,
    })
    .collect()
}

fn host(running: &Running, nth: usize) -> &Host {
    &running.state().hosts[nth]
}

fn told_nothing(running: &Running) -> bool {
    let state = running.state();
    state.chats_not_reloaded().is_empty() && state.conversation().not_reloaded.is_none()
}

fn with_two_hosts() -> (Running, FakeHost) {
    let mut running = reading();
    let office = running.computer.another_host();
    running.add(&office, "Office PC");
    office.shows([FakeChat::new("t9", "Weekly report")]);
    running.settle();
    (running, office)
}

#[test]
fn the_list_and_the_conversation_are_read_again_without_dialing() {
    let mut running = reading();
    let studio = running.computer.host.clone();
    let (dials, listed, read) = (studio.dials(), studio.times_listed(), studio.times_read());
    reload(&mut running);
    assert!(studio.times_listed() > listed);
    assert!(studio.times_read() > read);
    assert_eq!(studio.dials(), dials);
    assert_eq!(said(&running, &Viewer::Main), ["Retries work now."]);
    assert_eq!(host(&running, 0).reloading, None);
    assert_eq!(running.state().conversation().reloading(), None);
    assert!(told_nothing(&running));
}

#[test]
fn what_is_shown_stays_until_the_new_is_read() {
    let mut running = reading();
    let studio = running.computer.host.clone();
    running.apply(Action::Write(running.key(REFUNDS), Typed::new("Half a")));
    studio.holds("agents.list");
    studio.holds("conversation.open");
    reload(&mut running);
    assert!(!running.state().is_reloading());
    let reloading = |running: &Running| running.state().conversation().reloading();
    assert_eq!(reloading(&running), Some(Reloading::JustBegan));
    running.wait(1);
    assert!(running.state().is_reloading());
    assert_eq!(reloading(&running), Some(Reloading::TakesLong));
    assert_eq!(said(&running, &Viewer::Main), ["Retries work now."]);
    assert_eq!(running.chat_names(), [NOTES, REFUNDS]);

    studio.answers_again("conversation.open");
    running.settle();
    assert_eq!(reloading(&running), None);
    assert!(running.state().is_reloading());
    studio.answers_again("agents.list");
    running.settle();
    assert!(!running.state().is_reloading());
    assert_eq!(*running.state().composer().draft, *"Half a");
}

#[test]
fn asking_again_meanwhile_reads_nothing_twice() {
    let mut running = reading();
    let studio = running.computer.host.clone();
    studio.holds("agents.list");
    studio.holds("conversation.open");
    reload(&mut running);
    let before = running.computer.asked();
    reload(&mut running);
    assert_eq!(running.computer.asked(), before);
}

#[test]
fn a_conversation_that_could_not_be_read_keeps_the_old_and_tells_since_when() {
    let mut running = reading();
    let studio = running.computer.host.clone();
    studio.holds("conversation.open");
    reload(&mut running);
    running.wait(LONGER_THAN_THE_HOST_MAY_TAKE);
    let conversation = running.state().conversation();
    assert_eq!(conversation.reloading(), None);
    let told = conversation.not_reloaded.expect("沒有更新");
    assert!(told.read_at.is_some());
    assert_eq!(said(&running, &Viewer::Main), ["Retries work now."]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert!(running.state().chats_not_reloaded().is_empty());

    let asked = running.computer.asked();
    running.apply(Action::InView(Viewer::Main, ViewAct::ReloadConversation));
    running.settle();
    let now = running.computer.asked();
    assert_eq!(now["conversation.open"], asked["conversation.open"] + 1);
    assert_eq!(now["agents.list"], asked["agents.list"]);
    studio.answers_again("conversation.open");
    running.settle();
    assert!(told_nothing(&running));
}

#[test]
fn hosts_that_did_not_answer_are_told_while_the_others_are_up_to_date() {
    let (mut running, office) = with_two_hosts();
    let studio = running.computer.host.clone();
    office.holds("agents.list");
    studio.shows([FakeChat::new("t1", "Refunds, renamed")]);
    reload(&mut running);
    running.wait(1);
    assert_eq!(host(&running, 0).reloading, None);
    assert_eq!(host(&running, 1).reloading, Some(Reloading::TakesLong));
    assert!(running.chat_names().contains(&"Refunds, renamed"));
    running.wait(LONGER_THAN_THE_HOST_MAY_TAKE);
    let names = |running: &Running| -> Vec<String> {
        let hosts = running.state().chats_not_reloaded().into_iter();
        hosts.map(|host| host.name.clone()).collect()
    };
    assert_eq!(names(&running), ["Office PC"]);
    assert_eq!(host(&running, 1).status, HostStatus::Connected);
    assert!(running.chat_names().contains(&"Weekly report"));
    assert!(!running.state().is_reloading());

    office.answers_again("agents.list");
    reload(&mut running);
    assert_eq!(names(&running), Vec::<String>::new());
}

#[test]
fn a_host_out_of_reach_is_tried_again_and_keeps_its_usual_line() {
    let (mut running, office) = with_two_hosts();
    office.goes_offline();
    running.finish_retries();
    assert_eq!(host(&running, 1).status, OFFLINE);
    let dials = office.dials();
    reload(&mut running);
    assert!(office.dials() > dials);
    assert_eq!(host(&running, 1).status, OFFLINE);
    assert!(running.state().chats_not_reloaded().is_empty());
    let failed = running.state().hosts_not_reloaded();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].name, "Office PC");

    office.comes_back();
    running.apply(Action::ReloadHosts);
    assert_eq!(host(&running, 1).status, HostStatus::Connected);
    assert!(running.state().hosts_not_reloaded().is_empty());
}

#[test]
fn a_conversation_of_a_host_out_of_reach_comes_back_with_it() {
    let mut running = reading();
    let studio = running.computer.host.clone();
    studio.goes_offline();
    running.finish_retries();
    assert_eq!(running.status(), OFFLINE);
    studio.comes_back();
    studio.writes("t1", [FakeMessage::agent("a2", "All tests pass.")]);
    reload(&mut running);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(
        said(&running, &Viewer::Main),
        ["Retries work now.", "All tests pass."]
    );
    assert_eq!(running.state().conversation().reloading(), None);
}

#[test]
fn while_the_terminal_is_shown_only_the_list_is_read_again() {
    let mut running = reading();
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    let studio = running.computer.host.clone();
    let (listed, read) = (studio.times_listed(), studio.times_read());
    reload(&mut running);
    assert!(studio.times_listed() > listed);
    assert_eq!(studio.times_read(), read);
}

#[test]
fn a_window_reads_only_its_own_chat_again() {
    let mut running = reading();
    let chat = running.key(NOTES);
    running.apply(Action::OpenChatWindow(chat.clone()));
    let window = Viewer::Window(chat);
    let studio = running.computer.host.clone();
    let (listed, read) = (studio.times_listed(), studio.times_read());
    assert!(running.state().can_reload(&window));
    running.apply(Action::Reload(window.clone()));
    assert_eq!(studio.times_listed(), listed);
    assert_eq!(studio.times_read(), read + 1);
    assert_eq!(said(&running, &window), ["Notes are ready."]);

    running.apply(Action::InView(window.clone(), ViewAct::ShowTerminal));
    assert!(!running.state().can_reload(&window));
    running.apply(Action::Reload(window));
    assert_eq!(studio.times_read(), read + 1);
}

#[test]
fn there_is_nothing_to_reload_without_a_host() {
    let running = Running::new();
    assert!(!running.state().can_reload(&Viewer::Main));
    let running = Running::with_a_host();
    assert!(running.state().can_reload(&Viewer::Main));
}

#[test]
fn nothing_is_sent_a_second_time() {
    let mut running = reading();
    let chat = running.key(REFUNDS);
    running.apply(Action::Write(chat.clone(), Typed::new("Ship it")));
    running.apply(Action::Send(chat));
    let sent = |running: &Running| running.computer.host.agent().times_asked();
    assert_eq!(sent(&running), 1);
    reload(&mut running);
    assert_eq!(sent(&running), 1);
}

#[test]
fn a_reply_missed_during_a_short_break_is_unread_and_comes_first() {
    let mut running = with_chats();
    let studio = running.computer.host.clone();
    assert_eq!(running.chat_names(), [NOTES, REFUNDS]);
    assert!(!running.state().is_unread(&running.key(REFUNDS)));
    studio.goes_offline();
    running.settle();
    let [refunds, notes] = chats();
    let missed = refunds.said("Backoff added too.", "2099-01-01T01:00:00Z");
    studio.shows([missed, notes]);
    studio.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.chat_names(), [REFUNDS, NOTES]);
    assert!(running.state().is_unread(&running.key(REFUNDS)));
    assert!(!running.state().is_unread(&running.key(NOTES)));
}

#[test]
fn a_host_still_connecting_is_not_interrupted() {
    let mut running = reading();
    let studio = running.computer.host.clone();
    studio.falls_silent();
    running.settle();
    reload(&mut running);
    let dials = studio.dials();
    reload(&mut running);
    assert_eq!(studio.dials(), dials);
}

#[test]
fn a_line_that_breaks_meanwhile_is_told_as_offline() {
    let mut running = reading();
    let studio = running.computer.host.clone();
    studio.holds("agents.list");
    studio.holds("conversation.open");
    reload(&mut running);
    studio.goes_offline();
    running.finish_retries();
    assert_eq!(running.status(), OFFLINE);
    assert!(told_nothing(&running));
    assert!(!running.state().is_reloading());
    assert_eq!(said(&running, &Viewer::Main), ["Retries work now."]);
}

#[test]
fn a_late_answer_does_not_replace_the_chat_opened_meanwhile() {
    let mut running = reading();
    let studio = running.computer.host.clone();
    studio.holds("conversation.open");
    reload(&mut running);
    running.apply(Action::OpenChat(running.key(NOTES)));
    studio.answers_again("conversation.open");
    running.settle();
    assert_eq!(said(&running, &Viewer::Main), ["Notes are ready."]);
    running.wait(LONGER_THAN_THE_HOST_MAY_TAKE);
    assert!(told_nothing(&running));
}

#[test]
fn a_computer_that_only_watches_can_reload() {
    let running = with_chats();
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    assert!(running.state().can_reload(&Viewer::Main));
    let listed = running.computer.host.times_listed();
    reload(&mut running);
    assert!(running.computer.host.times_listed() > listed);
}
