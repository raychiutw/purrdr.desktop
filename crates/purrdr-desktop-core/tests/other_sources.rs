mod support;

use purrdr_desktop_core::{
    Action, Blocked, ChatSort, ChatStatus, ConversationPhase, HostStatus, HostTrouble, RowContent,
    SourceTrouble, Typed, ViewAct, Viewer,
};
use purrdr_desktop_testing::{FakeChat, FakeMessage, FakeOtherChat, FakeSource, Herdr};
use support::Running;
use support::writing::{open, opened};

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
