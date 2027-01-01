use crate::support;

use std::sync::atomic::Ordering::SeqCst;

use purrdr_desktop_core::{
    Action, AddingHost, Blocked, ChatKey, ChatStatus, Hindrance, HostStatus, HostTrouble, NotSent,
    OutgoingStatus, RequestAct, RequestNotice, RowContent, StopTold, Stopping, TerminalSize,
    TerminalStatus, Typed, Verdict, ViewAct, Viewer,
};
use purrdr_desktop_testing::{
    FakeChat, FakeHost, FakeMessage, FakeReply, Herdr, Reply, approval, questions,
};
use serde_json::json;
use support::Running;
use support::writing::{open, opened, outgoing, send, talking, two_chats, write};

const SIZE: TerminalSize = TerminalSize {
    columns: 80,
    rows: 24,
};

fn working_chats() -> [FakeChat; 2] {
    two_chats().map(|chat| chat.status("working"))
}

fn at_work() -> Running {
    let mut running = talking();
    running.computer.host.shows(working_chats());
    running.settle();
    running
}

fn asked() -> Running {
    let mut running = at_work();
    asks(&mut running);
    running
}

fn asks(running: &mut Running) {
    let request = approval("a", "t1", "command", "ls");
    running.computer.host.agent_requests().opens(request);
    running.settle();
    running.wait(1);
}

fn answer(running: &mut Running) {
    let card = running.state().request().expect("有請求");
    let allow = RequestAct::Answer(Verdict::AllowOnce);
    running.apply(Action::OnRequest(card.key, allow));
}

fn see_terminal(running: &mut Running) {
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminal(SIZE)));
}

fn stop(running: &mut Running) {
    running.apply(Action::Stop(opened(running)));
}

fn said(running: &Running) -> Vec<String> {
    let rows = running.state().conversation().rows.iter();
    rows.filter_map(|row| match &row.content {
        RowContent::User(said) => Some(said.text.clone()),
        _ => None,
    })
    .collect()
}

fn holds_answers(running: &Running) -> FakeHost {
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    host.agent_requests().replies(FakeReply::Silence);
    host
}

#[test]
fn removing_a_host_hangs_up_even_while_it_still_owes_an_answer() {
    let mut running = asked();
    let host = holds_answers(&running);
    answer(&mut running);
    running.remove_first();
    assert_eq!(host.lines(), 0, "核准");

    let mut running = at_work();
    let host = holds_answers(&running);
    stop(&mut running);
    assert_eq!(host.agent().stops(), 1);
    running.remove_first();
    assert_eq!(host.lines(), 0, "停止");

    let mut running = at_work();
    let host = holds_answers(&running);
    send(&mut running, "On its way");
    running.remove_first();
    assert_eq!(host.lines(), 0, "訊息");
}

#[test]
fn nothing_goes_out_when_the_host_is_removed_right_after() {
    let mut running = asked();
    let host = running.computer.host.clone();
    let chat = opened(&running);
    let card = running.state().request().expect("有請求");
    let allow = RequestAct::Answer(Verdict::AllowOnce);
    running.desktop.apply(Action::OnRequest(card.key, allow));
    running
        .desktop
        .apply(Action::RemoveHost(chat.host().clone()));
    running.settle();
    assert!(running.names().is_empty());
    assert!(host.agent_requests().answers().is_empty());

    let mut running = at_work();
    let host = running.computer.host.clone();
    let chat = opened(&running);
    write(&mut running, "Never mind");
    running.desktop.apply(Action::Send(chat.clone()));
    running.desktop.apply(Action::Stop(chat.clone()));
    running
        .desktop
        .apply(Action::RemoveHost(chat.host().clone()));
    running.settle();
    assert!(running.names().is_empty());
    assert_eq!(host.agent().times_asked(), 0);
    assert_eq!(host.agent().stops(), 0);
}

#[test]
fn what_was_under_way_is_unknown_when_the_host_could_not_be_removed() {
    let mut running = at_work();
    let host = holds_answers(&running);
    running.computer.secrets.cannot_delete.store(true, SeqCst);
    send(&mut running, "On its way");
    stop(&mut running);
    asks(&mut running);
    answer(&mut running);
    assert!(running.state().request().expect("有請求").is_sending());

    running.remove_first();
    assert_eq!(running.status(), HostStatus::NotRemoved);
    assert_eq!(
        outgoing(&running),
        [("On its way", OutgoingStatus::Unknown)]
    );
    let composer = running.state().composer();
    assert_eq!(composer.stopping, Stopping::Told(StopTold::Unknown));
    assert_eq!(composer.blocked, Some(Blocked::Offline));
    assert!(running.state().request().is_none());
    let notices = running.state().request_notices();
    assert_eq!(notices, [RequestNotice::Unconfirmed]);
    running.wait(60);
    assert_eq!(host.agent().times_asked(), 1);
    assert_eq!(host.agent().stops(), 1);
    assert_eq!(host.agent_requests().answers().len(), 1);

    running.computer.secrets.cannot_delete.store(false, SeqCst);
    running.remove_first();
    assert!(running.names().is_empty());
}

#[test]
fn what_comes_in_after_the_removal_began_does_not_change_what_is_unknown() {
    let mut running = at_work();
    let host = running.computer.host.clone();
    running.computer.secrets.cannot_delete.store(true, SeqCst);
    host.agent().holds_answers();
    send(&mut running, "On its way");
    stop(&mut running);
    asks(&mut running);
    host.agent_requests()
        .replies(FakeReply::Refused("pane_changed"));
    let chat = opened(&running);
    let card = running.state().request().expect("有請求");
    let allow = RequestAct::Answer(Verdict::AllowOnce);
    running.desktop.apply(Action::OnRequest(card.key, allow));
    host.agent().answers_at_once();
    running.computer.settle();
    assert_eq!(host.agent().prompts(), ["On its way"]);
    assert_eq!(host.agent().stops(), 1);
    assert_eq!(host.agent_requests().answers().len(), 1);

    let id = chat.host().clone();
    running.desktop.apply(Action::RemoveHost(id));
    running.take_in();
    assert_eq!(running.status(), HostStatus::NotRemoved);
    assert_eq!(
        outgoing(&running),
        [("On its way", OutgoingStatus::Unknown)]
    );
    let stopping = running.state().composer().stopping;
    assert_eq!(stopping, Stopping::Told(StopTold::Unknown));
    assert!(running.state().request().is_none());
    let notices = running.state().request_notices();
    assert_eq!(notices, [RequestNotice::Unconfirmed]);
}

#[test]
fn the_next_message_says_why_the_host_can_no_longer_be_reached() {
    for (removed, reason) in [(false, NotSent::HostTooOld), (true, NotSent::Offline)] {
        let mut running = talking();
        let host = running.computer.host.clone();
        host.agent().holds_answers();
        send(&mut running, "First");
        send(&mut running, "Second");
        host.agent().answers();
        running.computer.settle();
        if removed {
            host.removes_every_device();
        } else {
            host.refuses("hello", "protocol_version_unsupported");
            host.goes_offline();
            running.computer.settle();
            host.comes_back();
        }
        running.computer.finish_retries();
        running.take_in();
        let trouble = if removed {
            HostTrouble::Removed
        } else {
            HostTrouble::TooOld
        };
        assert_eq!(running.status(), HostStatus::Troubled(trouble));
        let sent = outgoing(&running);
        assert_eq!(
            sent.last(),
            Some(&("Second", OutgoingStatus::NotSent(reason)))
        );
        assert_eq!(host.agent().prompts(), ["First"]);
    }
}

#[test]
fn a_message_that_waits_for_the_reason_does_not_wait_forever_when_the_host_is_removed() {
    let mut running = talking();
    let host = running.computer.host.clone();
    running.computer.secrets.cannot_delete.store(true, SeqCst);
    host.agent().holds_answers();
    send(&mut running, "First");
    send(&mut running, "Second");
    host.agent().answers();
    running.computer.settle();
    host.removes_every_device();
    running.computer.finish_retries();
    running.take_in_one();
    let id = running.state().hosts[0].id.clone();
    running.desktop.apply(Action::RemoveHost(id));
    running.take_in();
    assert_eq!(running.status(), HostStatus::NotRemoved);
    let offline = OutgoingStatus::NotSent(NotSent::Offline);
    assert_eq!(outgoing(&running).last(), Some(&("Second", offline)));
}

#[test]
fn sending_answering_stopping_and_the_terminal_agree_on_what_is_in_the_way() {
    for (herdr, offline, blocked, hindrance) in [
        (Herdr::NotRunning, false, Blocked::Herdr, Hindrance::Herdr),
        (Herdr::NotInstalled, false, Blocked::Herdr, Hindrance::Herdr),
        (Herdr::Running, true, Blocked::Offline, Hindrance::Offline),
    ] {
        let mut running = asked();
        let host = running.computer.host.clone();
        host.herdr(herdr);
        if offline {
            host.goes_offline();
        }
        running.wait(2);
        assert_eq!(running.state().composer().blocked, Some(blocked));
        let card = running.state().request().expect("有請求");
        assert_eq!(card.hindrance, Some(hindrance));
        send(&mut running, "Not now");
        stop(&mut running);
        answer(&mut running);
        see_terminal(&mut running);
        assert_eq!(running.state().terminal(), Some(TerminalStatus::Connecting));
        assert_eq!(host.agent().times_asked(), 0);
        assert_eq!(host.agent().stops(), 0);
        assert!(host.agent_requests().answers().is_empty());
        assert!(host.terminal().sizes().is_empty());

        host.comes_back();
        host.herdr(Herdr::Running);
        running.finish_retries();
        running.finish_retries();
        assert_eq!(running.state().composer().blocked, None);
        assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
    }
}

#[test]
fn a_host_that_is_gone_leaves_nothing_behind_and_takes_nothing_more() {
    let mut running = asked();
    let host = running.computer.host.clone();
    let chat = opened(&running);
    running.apply(Action::TogglePin(chat.clone()));
    write(&mut running, "Half a thought");
    running.remove_first();
    assert!(!running.settings().contains(chat.host().as_str()));

    running.apply(Action::Write(chat.clone(), Typed::new("Too late")));
    running.apply(Action::TogglePin(chat.clone()));
    running.apply(Action::Send(chat.clone()));
    running.apply(Action::OpenChat(chat.clone()));
    assert!(!running.settings().contains(chat.host().as_str()));

    let link = host.link();
    running.pair_with(&link);
    host.approve();
    running.settle();
    let name = "Studio Mac".into();
    running.apply(Action::FinishAddingHost { name });
    assert_eq!(running.status(), HostStatus::Connected);
    assert_ne!(running.state().hosts[0].id, *chat.host());
    assert!(running.pinned_names().is_empty());
    assert_eq!(running.opened(), None);
    open(&mut running, "Refund retries");
    assert_eq!(&*running.state().composer().draft, "");
    assert!(outgoing(&running).is_empty());
    assert!(running.state().request_notices().is_empty());
    assert!(host.agent().prompts().is_empty());
}

#[test]
fn news_from_before_the_removal_does_not_bring_anything_back() {
    for cannot_delete in [false, true] {
        let mut running = at_work();
        let host = running.computer.host.clone();
        let deleting = &running.computer.secrets.cannot_delete;
        deleting.store(cannot_delete, SeqCst);
        host.shows([FakeChat::new("t3", "Ghost")]);
        running.computer.settle();
        let id = running.state().hosts[0].id.clone();
        running.desktop.apply(Action::RemoveHost(id));
        running.take_in();
        assert!(!running.chat_names().contains(&"Ghost"));
        if cannot_delete {
            assert_eq!(running.status(), HostStatus::NotRemoved);
            let mut chats = running.chats().into_iter();
            assert!(chats.all(|chat| chat.status == ChatStatus::Unknown));
        } else {
            assert!(running.names().is_empty());
        }
    }
}

#[test]
fn the_old_line_says_nothing_more_once_the_sign_in_is_replaced() {
    let mut running = at_work();
    let host = running.computer.host.clone();
    running.pair();
    host.approve();
    running.computer.settle();
    host.shows([FakeChat::new("t3", "Release train")]);
    running.computer.settle();
    let mut is_replaced = false;
    loop {
        while running.take_in_one() == 1 {
            is_replaced |= matches!(running.adding(), Some(AddingHost::AlreadyHere(_)));
            if is_replaced {
                let removed = HostStatus::Troubled(HostTrouble::Removed);
                assert_ne!(running.status(), removed);
            }
        }
        if running.status() == HostStatus::Connected && is_replaced {
            break;
        }
        running.computer.settle();
    }
    assert_eq!(running.chat_names(), ["Release train"]);
    assert_eq!(host.lines(), 1);
}

#[test]
fn the_old_line_says_nothing_more_once_it_is_tried_again() {
    let running = talking();
    let host = running.computer.host.clone();
    host.goes_offline();
    let mut running = running.reopen();
    host.comes_back();
    running.computer.finish_retries();
    assert_eq!(host.lines(), 1);
    let id = running.state().hosts[0].id.clone();
    running.computer.secrets.forget_all();
    running.desktop.apply(Action::TryHostAgain(id));
    assert_eq!(running.status(), HostStatus::Reconnecting);
    running.settle();
    assert_eq!(running.status(), HostStatus::CredentialsMissing);
    assert_eq!(running.chat_names(), ["Refund retries"]);
    assert_eq!(host.lines(), 0);
}

#[test]
fn a_host_added_again_while_the_old_one_is_leaving_starts_over() {
    let mut running = talking();
    let host = running.computer.host.clone();
    write(&mut running, "Half a thought");
    let old = running.state().hosts[0].id.clone();
    host.replies(Reply::Offline);
    running.apply(Action::RemoveHost(old.clone()));
    assert_eq!(running.status(), HostStatus::Removing);
    host.comes_back();
    running.pair();
    host.approve();
    running.settle();
    running.finish_retries();
    assert!(matches!(running.adding(), Some(AddingHost::Added(_))));
    assert_eq!(running.names().len(), 1);
    assert_ne!(running.state().hosts[0].id, old);
    assert_eq!(running.status(), HostStatus::Connected);
    open(&mut running, "Refund retries");
    assert_eq!(&*running.state().composer().draft, "");
}

fn with_an_office() -> (Running, FakeHost, ChatKey) {
    let mut running = asked();
    let office = running.computer.another_host();
    office.writes("t1", [FakeMessage::user("u1", "Is the office open?")]);
    office.shows([FakeChat::new("t1", "Office chat").status("working")]);
    running.add(&office, "Office PC");
    let chat = running.key("Office chat");
    (running, office, chat)
}

#[test]
fn news_from_the_host_that_was_looked_at_does_not_end_up_in_another_ones_chat() {
    let (mut running, office, office_chat) = with_an_office();
    office.goes_offline();
    open(&mut running, "Refund retries");
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u2", "Only on Studio Mac")]);
    running.computer.settle();
    running.desktop.apply(Action::OpenChat(office_chat));
    running.take_in();
    assert_eq!(running.opened(), Some("Office chat"));
    assert_eq!(said(&running), [""; 0]);
    office.comes_back();
    running.finish_retries();
    running.finish_retries();
    assert_eq!(said(&running), ["Is the office open?"]);
}

#[test]
fn a_host_that_is_away_or_leaving_does_not_hold_up_the_others() {
    for is_leaving in [false, true] {
        let (mut running, office, office_chat) = with_an_office();
        office.goes_offline();
        if is_leaving {
            running.apply(Action::RemoveHost(office_chat.host().clone()));
        } else {
            running.finish_retries();
            open(&mut running, "Office chat");
            let blocked = running.state().composer().blocked;
            assert_eq!(blocked, Some(Blocked::Offline));
        }
        open(&mut running, "Refund retries");
        running.wait(1);
        let host = running.computer.host.clone();
        assert_eq!(running.state().composer().blocked, None);
        send(&mut running, "Go on");
        assert_eq!(host.agent().prompts(), ["Go on"]);
        answer(&mut running);
        assert_eq!(host.agent_requests().answers().len(), 1);
        stop(&mut running);
        assert_eq!(host.agent().stops(), 1);
        see_terminal(&mut running);
        assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
        assert_eq!(host.lines(), 1);
    }
}

#[test]
fn removing_a_host_leaves_the_requests_and_drafts_of_the_others() {
    let (mut running, office, office_chat) = with_an_office();
    let both = json!([{"question": "Which?", "multi_select": false, "options": [
        {"label": "Tea"}, {"label": "Coffee"},
    ]}]);
    office.agent_requests().opens(questions("a", "t1", both));
    running.settle();
    open(&mut running, "Office chat");
    assert!(running.state().request().is_some());
    write(&mut running, "For the office");
    open(&mut running, "Refund retries");
    write(&mut running, "For the studio");
    running.apply(Action::RemoveHost(office_chat.host().clone()));
    assert_eq!(running.names(), ["Studio Mac"]);
    assert!(running.state().request().is_some());
    assert_eq!(&*running.state().composer().draft, "For the studio");
}
