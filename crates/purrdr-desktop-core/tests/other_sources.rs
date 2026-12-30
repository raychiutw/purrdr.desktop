mod support;

use purrdr_desktop_core::{
    Action, Blocked, ChatSort, ChatStatus, ConversationPhase, HostStatus, HostTrouble, NotSent,
    OutgoingStatus, RowContent, SourceTrouble, StopTold, Stopping, Typed, ViewAct, Viewer,
};
use purrdr_desktop_testing::{FakeChat, FakeMessage, FakeOtherChat, FakeSource, Herdr};
use support::Running;
use support::writing::{open, opened, outgoing, send};

const SOURCES: [(&str, &str); 2] = [("nestor", "Nestor"), ("quill", "Quill")];

fn numbered(numbers: std::ops::Range<usize>) -> Vec<FakeMessage> {
    numbers
        .map(|number| FakeMessage::agent(&format!("m{number}"), &format!("Line {number}")))
        .collect()
}

fn lines(numbers: std::ops::Range<usize>) -> Vec<String> {
    numbers.map(|number| format!("Line {number}")).collect()
}

fn said(running: &Running) -> Vec<String> {
    let rows = running.state().conversation().rows.iter();
    rows.filter_map(|row| match &row.content {
        RowContent::Prose(text) => Some(text.to_string()),
        _ => None,
    })
    .collect()
}

fn beside_herdr((id, name): (&str, &str)) -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.shows([FakeChat::new("t1", "Refund retries")]);
    host.has_sources([FakeSource::new(id, name)]);
    host.shows_elsewhere([
        FakeOtherChat::new(id, "a1", "Ledger totals")
            .status("working")
            .folder("/Users/me/payments"),
        FakeOtherChat::new(id, "a2", "Payment notes"),
    ]);
    running.settle();
    running
}

fn status(running: &Running, name: &str) -> ChatStatus {
    let key = running.key(name);
    let chats = running.chats();
    let chat = chats.iter().find(|chat| chat.key == key);
    chat.expect("聊天在列表裡").status
}

#[test]
fn chats_from_every_source_share_one_list() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        assert_eq!(
            running.chat_names(),
            ["Ledger totals", "Payment notes", "Refund retries"]
        );
        let named: Vec<_> = running
            .chats()
            .into_iter()
            .map(|chat| (chat.source_name(), chat.place()))
            .collect();
        assert_eq!(
            named,
            [
                (source.1, Some("payments")),
                (source.1, None),
                ("herdr", Some("ledger"))
            ]
        );
        running.apply(Action::SortChats(ChatSort::Name));
        running.apply(Action::SearchChats(Typed::new("ledger totals")));
        assert_eq!(running.chat_names(), ["Ledger totals"]);
        running.apply(Action::SearchChats(Typed::new("")));
        let notes = running.key("Payment notes");
        running.apply(Action::TogglePin(notes.clone()));
        running.apply(Action::ToggleMute(notes.clone()));
        running.apply(Action::MarkUnread(notes.clone()));
        assert_eq!(running.pinned_names(), ["Payment notes"]);
        let running = running.reopen();
        assert_eq!(running.pinned_names(), ["Payment notes"]);
        assert!(running.state().is_muted(&notes));
        assert!(running.state().is_unread(&notes));
    }
}

#[test]
fn sources_are_named_only_when_the_list_holds_more_than_one() {
    let mut running = beside_herdr(SOURCES[0]);
    assert!(running.state().names_sources());
    running.computer.host.shows([]);
    running.settle();
    assert!(!running.state().names_sources());
    let host = &running.computer.host;
    host.has_sources(SOURCES.map(|(id, name)| FakeSource::new(id, name)));
    host.shows_elsewhere(SOURCES.map(|(id, name)| FakeOtherChat::new(id, "a1", name)));
    running.settle();
    assert!(running.state().names_sources());
    running.computer.host.has_sources([]);
    running
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    assert_eq!(running.chat_names(), ["Refund retries"]);
    assert!(!running.state().names_sources());
}

#[test]
fn a_chat_in_another_source_is_read_like_any_other() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        let id = format!("{}:a1", source.0);
        running.computer.host.writes(&id, numbered(0..250));
        open(&mut running, "Ledger totals");
        assert_eq!(said(&running), lines(50..250));
        running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
        assert_eq!(said(&running), lines(0..250));
        running.computer.host.writes(&id, numbered(250..252));
        running.settle();
        assert_eq!(said(&running), lines(0..252));
        running.computer.host.goes_offline();
        running.finish_retries();
        assert_eq!(status(&running, "Ledger totals"), ChatStatus::Unknown);
        running.computer.host.writes(&id, numbered(252..255));
        running.computer.host.comes_back();
        running.finish_retries();
        assert_eq!(said(&running), lines(0..255));
        assert_eq!(status(&running, "Ledger totals"), ChatStatus::Working);
    }
}

#[test]
fn a_source_that_stops_working_keeps_its_chats_and_says_why() {
    for (state, trouble) in [
        ("not_running", SourceTrouble::NotRunning),
        ("reconnect_required", SourceTrouble::ReconnectRequired),
        ("unsupported_version", SourceTrouble::UnsupportedVersion),
        ("unknown", SourceTrouble::Unknown),
        ("something_new", SourceTrouble::Unknown),
    ] {
        let mut running = beside_herdr(SOURCES[0]);
        running.computer.host.writes("nestor:a1", numbered(0..3));
        open(&mut running, "Ledger totals");
        running.computer.host.source_is("nestor", state);
        running.settle();
        assert_eq!(running.chat_names().len(), 3, "{state}");
        assert_eq!(status(&running, "Ledger totals"), ChatStatus::Unknown);
        assert_eq!(status(&running, "Refund retries"), ChatStatus::Idle);
        assert_eq!(said(&running), lines(0..3), "{state}");
        let blocked = running.state().composer().blocked;
        assert_eq!(blocked, Some(Blocked::Source(trouble)), "{state}");
        let chat = running.state().selected_chat().expect("聊天");
        assert_eq!(chat.source_trouble(), Some(trouble));
        assert_eq!(running.status(), HostStatus::Connected);

        running.computer.host.writes("nestor:a1", numbered(3..5));
        running.computer.host.source_is("nestor", "available");
        running.settle();
        assert_eq!(status(&running, "Ledger totals"), ChatStatus::Working);
        assert_eq!(said(&running), lines(0..5), "{state}");
        assert_eq!(running.state().composer().blocked, None);
    }
}

#[test]
fn a_chat_first_opened_while_its_source_is_away_appears_once_it_is_back() {
    let mut running = beside_herdr(SOURCES[0]);
    let host = running.computer.host.clone();
    host.writes("nestor:a1", numbered(0..2));
    host.source_is("nestor", "not_running");
    running.settle();
    open(&mut running, "Ledger totals");
    let phase = |running: &Running| running.state().conversation().phase;
    assert_eq!(phase(&running), ConversationPhase::Unreadable);
    host.source_is("nestor", "available");
    running.settle();
    assert_eq!(phase(&running), ConversationPhase::Open);
    assert_eq!(said(&running), lines(0..2));
}

#[test]
fn a_chat_that_cannot_be_read_here_says_so() {
    let mut running = beside_herdr(SOURCES[0]);
    let chat = FakeOtherChat::new("nestor", "a3", "Sealed").can(&[]);
    running.computer.host.shows_elsewhere([chat]);
    running.settle();
    open(&mut running, "Sealed");
    let phase = running.state().conversation().phase;
    assert_eq!(phase, ConversationPhase::NotOffered);
}

#[test]
fn herdr_being_away_leaves_the_other_chats_working() {
    let mut running = beside_herdr(SOURCES[0]);
    running.computer.host.herdr(Herdr::NotRunning);
    running.settle();
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(status(&running, "Ledger totals"), ChatStatus::Working);
    assert_eq!(status(&running, "Refund retries"), ChatStatus::Unknown);
    let stopped = HostStatus::Troubled(HostTrouble::HerdrStopped);
    let host = running.state().hosts[0].clone();
    assert_eq!(host.herdr_status(), stopped);
    assert!(!host.no_tool_works());

    running.computer.host.source_is("nestor", "not_running");
    running.settle();
    assert_eq!(running.status(), stopped);
    assert!(running.state().hosts[0].no_tool_works());
}

#[test]
fn nothing_that_belongs_to_a_tab_is_offered_elsewhere() {
    let mut running = beside_herdr(SOURCES[0]);
    open(&mut running, "Ledger totals");
    let chat = opened(&running);
    let state = running.state();
    assert_eq!(state.tabs_blocked(&chat), Some(Blocked::NotOffered));
    assert_eq!(state.workspace_blocked(&chat), Some(Blocked::NotOffered));
    assert_eq!(state.workspace_name(&chat), None);
    running.apply(Action::ShowLayout(chat.clone()));
    assert_eq!(running.opened(), Some("Ledger totals"));
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    assert_eq!(running.state().terminal(), None);
}

#[test]
fn a_chat_that_is_gone_closes_but_one_whose_source_is_missing_does_not() {
    let mut running = beside_herdr(SOURCES[0]);
    let chat = running.key("Ledger totals");
    running.apply(Action::OpenChatWindow(chat.clone()));
    running.computer.host.has_sources([]);
    running.settle();
    let ended = |running: &Running| running.state().window(&chat).expect("視窗").ended;
    assert_eq!(ended(&running), None);
    running
        .computer
        .host
        .has_sources([FakeSource::new("nestor", "Nestor")]);
    running.computer.host.shows_elsewhere([]);
    running.settle();
    assert!(ended(&running).is_some());
}

fn at_work(can: &[&'static str]) -> Running {
    can_do(SOURCES[0], can)
}

fn can_do((id, name): (&str, &str), can: &[&'static str]) -> Running {
    let mut running = beside_herdr((id, name));
    let chat = FakeOtherChat::new(id, "a1", "Ledger totals");
    let chat = chat.status("working").group("Release crew").can(can);
    running.computer.host.shows_elsewhere([chat]);
    running.settle();
    open(&mut running, "Ledger totals");
    running
}

fn stop(running: &mut Running) {
    running.apply(Action::Stop(opened(running)));
}

#[test]
fn a_message_goes_to_the_chat_it_was_written_in() {
    for source in SOURCES {
        let mut running = can_do(source, &["read", "send"]);
        send(&mut running, "Check March too");
        let to = format!("{}:a1", source.0);
        let host = running.computer.host.clone();
        assert_eq!(host.agent().prompted(), [(to, "Check March too".into())]);
        assert_eq!(
            outgoing(&running),
            [("Check March too", OutgoingStatus::Delivered)]
        );
        assert_eq!(
            running.state().selected_chat().expect("聊天").posts_to(),
            None
        );
    }
}

#[test]
fn a_chat_that_takes_no_messages_sends_none() {
    let mut running = at_work(&["read"]);
    let chat = running.state().selected_chat().expect("聊天");
    assert!(!chat.abilities.writes());
    send(&mut running, "Anyone there?");
    assert_eq!(running.computer.host.agent().times_asked(), 0);
}

#[test]
fn posting_to_the_group_names_it() {
    for source in SOURCES {
        let mut running = can_do(source, &["read", "post_to_group"]);
        let chat = running.state().selected_chat().expect("聊天");
        assert_eq!(chat.posts_to(), Some("Release crew"));
        send(&mut running, "Shipping today");
        assert_eq!(running.computer.host.agent().prompts(), ["Shipping today"]);
    }
}

#[test]
fn what_was_not_taken_stays_in_the_field() {
    for (code, why) in [
        ("agent_action_refused", NotSent::Unknown),
        ("agent_source_unavailable", NotSent::SourceTrouble),
        ("agent_action_unsupported", NotSent::Unknown),
    ] {
        let mut running = at_work(&["read", "send"]);
        running.computer.host.agent().refuses(code, None);
        send(&mut running, "Check March too");
        let composer = running.state().composer();
        assert_eq!(&*composer.draft, "Check March too", "{code}");
        assert_eq!(composer.refused, Some(why), "{code}");
        assert!(composer.outgoing.is_empty());

        running.computer.host.agent().accepts();
        let chat = opened(&running);
        running.apply(Action::Send(chat));
        let composer = running.state().composer();
        assert_eq!((&*composer.draft, composer.refused), ("", None));
        assert_eq!(running.computer.host.agent().prompts(), ["Check March too"]);
    }
}

#[test]
fn nothing_is_sent_or_stopped_while_the_source_is_away() {
    let mut running = at_work(&["read", "send", "stop"]);
    running.computer.host.source_is("nestor", "not_running");
    running.settle();
    let chat = running.state().selected_chat().expect("聊天");
    assert!(chat.abilities.writes());
    send(&mut running, "Check March too");
    stop(&mut running);
    let agent = running.computer.host.agent();
    assert_eq!((agent.times_asked(), agent.stops()), (0, 0));
    let composer = running.state().composer();
    assert_eq!(&*composer.draft, "Check March too");
    let away = Blocked::Source(SourceTrouble::NotRunning);
    assert_eq!(composer.blocked, Some(away));
}

#[test]
fn an_unclear_outcome_is_told_and_never_sent_again() {
    let mut running = at_work(&["read", "send", "stop"]);
    let host = running.computer.host.clone();
    host.agent().ends_elsewhere_with("send", "unproven");
    host.agent().ends_elsewhere_with("stop", "unproven");
    send(&mut running, "Check March too");
    stop(&mut running);
    assert_eq!(
        outgoing(&running),
        [("Check March too", OutgoingStatus::Unknown)]
    );
    let told = Stopping::Told(StopTold::Unknown);
    assert_eq!(running.state().composer().stopping, told);
    host.goes_offline();
    running.finish_retries();
    host.comes_back();
    running.finish_retries();
    assert_eq!((host.agent().times_asked(), host.agent().stops()), (1, 1));
}

#[test]
fn a_message_seen_after_reconnecting_is_not_shown_twice() {
    let mut running = at_work(&["read", "send"]);
    let host = running.computer.host.clone();
    host.writes("nestor:a1", numbered(0..2));
    running.settle();
    send(&mut running, "Check March too");
    host.goes_offline();
    running.finish_retries();
    host.writes("nestor:a1", [FakeMessage::user("u1", "Check March too")]);
    host.comes_back();
    running.finish_retries();
    assert_eq!(outgoing(&running), []);
}

#[test]
fn stopping_elsewhere_may_end_background_work_too() {
    for source in SOURCES {
        let mut running = can_do(source, &["read", "stop"]);
        let chat = running.state().selected_chat().expect("聊天");
        assert!(chat.stopping_may_end_more());
        stop(&mut running);
        assert_eq!(running.computer.host.agent().stops(), 1);
        let told = Stopping::Told(StopTold::Stopped { still_running: 0 });
        assert_eq!(running.state().composer().stopping, told);
        open(&mut running, "Refund retries");
        let chat = running.state().selected_chat().expect("聊天");
        assert!(!chat.stopping_may_end_more());
    }
}

#[test]
fn an_agent_that_was_asked_to_stop_but_goes_on_did_not_stop() {
    let mut running = at_work(&["read", "stop"]);
    let host = running.computer.host.clone();
    host.agent().ends_elsewhere_with("stop", "accepted");
    stop(&mut running);
    let stopping = |running: &Running| running.state().composer().stopping;
    assert_eq!(stopping(&running), Stopping::Told(StopTold::Requested));
    running.wait(10);
    assert_eq!(stopping(&running), Stopping::Told(StopTold::NotStopped));
    assert_eq!(running.state().composer().force_quit, None);
}

#[test]
fn a_chat_that_cannot_be_stopped_is_left_alone() {
    let mut running = at_work(&["read", "send"]);
    stop(&mut running);
    assert_eq!(running.computer.host.agent().stops(), 0);
}
