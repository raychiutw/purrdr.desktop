use crate::support;

use purrdr_desktop_core::{
    Action, AlsoStopped, Asked, Blocked, ChatSort, ChatStatus, Columns, Content, ConversationPhase,
    Hindrance, HostStatus, HostTrouble, Language, LookElsewhere, NotSent, NotificationKind,
    NotificationTag, OutgoingStatus, PanelSection, RequestAct, RequestNotice, RowContent,
    SourceTrouble, StopTold, Stopping, TerminalEnd, TerminalFit, TerminalSize, TerminalStatus,
    Typed, Verdict, ViewAct, Viewer,
};
use purrdr_desktop_testing::{
    FakeChat, FakeMessage, FakeOtherChat, FakeReply, FakeSource, Herdr, approval, asked_elsewhere,
    questions,
};
use serde_json::{Value, json};
use support::Running;
use support::writing::{id, open, opened, outgoing, send, send_again};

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
    host.shows([FakeChat::new("t1", "Refund retries").workspace("ledger")]);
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
        running.apply(Action::SortChats(ChatSort::Name));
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
    running.settle();
    running.wait(60);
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
fn chats_stay_when_the_host_has_not_heard_from_their_source_yet() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        running.apply(Action::SortChats(ChatSort::Name));
        running.computer.host.has_sources([]);
        running.settle();
        let names = ["Ledger totals", "Payment notes", "Refund retries"];
        assert_eq!(running.chat_names(), names);
        assert_eq!(status(&running, "Ledger totals"), ChatStatus::Unknown);
        assert_eq!(status(&running, "Refund retries"), ChatStatus::Idle);
        let host = &running.computer.host;
        host.has_sources([FakeSource::new(source.0, source.1)]);
        running.settle();
        assert_eq!(running.chat_names(), names);
        assert_eq!(status(&running, "Ledger totals"), ChatStatus::Working);
    }
}

#[test]
fn chats_of_every_source_are_sorted_together() {
    let mut running = beside_herdr(SOURCES[0]);
    let waits = FakeChat::new("t1", "Refund retries").status("blocked");
    running.computer.host.shows([waits]);
    running.settle();
    running.wait(5);
    let by_need = ["Refund retries", "Ledger totals", "Payment notes"];
    assert_eq!(running.chat_names(), by_need);
    running.apply(Action::SortChats(ChatSort::Name));
    let by_name = ["Ledger totals", "Payment notes", "Refund retries"];
    assert_eq!(running.chat_names(), by_name);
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
fn a_chat_elsewhere_is_used_as_before_while_herdr_is_stopped() {
    let can = ["read", "send", "answer", "terminal"];
    let mut running = waiting(SOURCES[0], &can, to_run("ls"));
    let host = running.computer.host.clone();
    host.herdr(Herdr::NotRunning);
    running.settle();
    answer(&mut running, RequestAct::Answer(Verdict::Choose(4)));
    assert_eq!(answers(&running).len(), 1);
    send(&mut running, "Check March too");
    assert_eq!(host.agent().times_asked(), 1);
    see_terminal(&mut running);
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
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
    let chat = chat.said("Adding them up", EARLIER);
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

fn in_line(can: &[&'static str]) -> Running {
    let mut running = at_work(can);
    running.computer.host.goes_offline();
    running.finish_retries();
    send(&mut running, "Check March too");
    let queued = [("Check March too", OutgoingStatus::Queued)];
    assert_eq!(outgoing(&running), queued);
    running
}

#[test]
fn what_i_send_offline_goes_out_even_after_reopening() {
    let running = in_line(&["read", "send"]);
    let host = running.computer.host.clone();
    let mut running = running.reopen();
    assert!(host.agent().prompts().is_empty());
    host.comes_back();
    running.finish_retries();
    assert_eq!(host.agent().prompts(), ["Check March too"]);
}

#[test]
fn what_waited_in_line_goes_out_in_order_when_nothing_was_said_since() {
    for source in SOURCES {
        let mut running = can_do(source, &["read", "send"]);
        let host = running.computer.host.clone();
        host.goes_offline();
        running.finish_retries();
        send(&mut running, "Check March too");
        send(&mut running, "Then April");
        host.comes_back();
        running.finish_retries();
        assert_eq!(host.agent().prompts(), ["Check March too", "Then April"]);
    }
}

fn may_have_changed(running: &Running) -> bool {
    let why = OutgoingStatus::NotSent(NotSent::MayHaveChanged);
    outgoing(running) == [("Check March too", why)]
}

#[test]
fn nothing_goes_by_itself_when_the_chat_may_have_changed() {
    let talk = || {
        let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
        chat.can(&["read", "send"])
    };
    for (case, now) in [
        ("新的一句", talk().said("Starting over", LATER)),
        ("同樣的話，時間不同", talk().said("Adding them up", LATER)),
        ("沒有最後一句", talk()),
        ("沒有時間", talk().said_sometime("Adding them up")),
    ] {
        for reopens in [false, true] {
            let mut running = in_line(&["read", "send"]);
            let host = running.computer.host.clone();
            if reopens {
                running = running.reopen();
            }
            host.shows_elsewhere([now.clone()]);
            host.comes_back();
            running.finish_retries();
            if reopens {
                open(&mut running, "Ledger totals");
            }
            assert!(may_have_changed(&running), "{case}");
            assert!(host.agent().prompts().is_empty(), "{case}");
            send_again(&mut running, "Check March too");
            assert_eq!(host.agent().prompts(), ["Check March too"], "{case}");
        }
    }
}

#[test]
fn a_time_that_was_never_told_is_not_taken_for_the_same() {
    let mut running = at_work(&["read", "send"]);
    let host = running.computer.host.clone();
    let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
    let chat = chat.can(&["read", "send"]);
    host.shows_elsewhere([chat.said_sometime("Adding them up")]);
    running.wait(40);
    host.goes_offline();
    running.finish_retries();
    send(&mut running, "Check March too");
    host.comes_back();
    running.finish_retries();
    assert!(may_have_changed(&running));
    assert!(host.agent().prompts().is_empty());
}

#[test]
fn what_i_write_after_reopening_offline_goes_out_when_nothing_was_said_since() {
    let talk = |text: &str, at: &str| {
        let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
        chat.can(&["read", "send"]).said(text, at)
    };
    for (now, goes) in [
        (talk("Adding them up", EARLIER), true),
        (talk("Starting over", LATER), false),
    ] {
        let mut running = beside_herdr(SOURCES[0]);
        let host = running.computer.host.clone();
        host.writes("nestor:a1", numbered(0..2));
        host.shows_elsewhere([talk("Adding them up", EARLIER)]);
        running.settle();
        open(&mut running, "Ledger totals");
        running.wait(5);
        host.goes_offline();
        running.finish_retries();
        let mut running = running.reopen();
        running.settle();
        open(&mut running, "Ledger totals");
        send(&mut running, "Check March too");
        let queued = [("Check March too", OutgoingStatus::Queued)];
        assert_eq!(outgoing(&running), queued);
        host.shows_elsewhere([now]);
        host.comes_back();
        running.finish_retries();
        assert_eq!(host.agent().prompts().is_empty(), !goes);
        assert_eq!(may_have_changed(&running), !goes);
    }
}

#[test]
fn what_waited_says_when_the_host_became_too_old() {
    let mut running = in_line(&["read", "send"]);
    let host = running.computer.host.clone();
    host.is_too_old_for_sources();
    host.comes_back();
    running.finish_retries();
    let why = OutgoingStatus::NotSent(NotSent::HostTooOld);
    assert_eq!(outgoing(&running), [("Check March too", why)]);
    assert!(host.agent().prompts().is_empty());
}

#[test]
fn a_source_that_never_comes_back_does_not_keep_a_message_waiting() {
    let mut running = in_line(&["read", "send"]);
    let host = running.computer.host.clone();
    host.has_sources([]);
    host.comes_back();
    running.wait(35);
    let queued = [("Check March too", OutgoingStatus::Queued)];
    assert_eq!(outgoing(&running), queued);
    running.wait(10 * 60);
    let why = OutgoingStatus::NotSent(NotSent::WaitedTooLong);
    assert_eq!(outgoing(&running), [("Check March too", why)]);
}

#[test]
fn a_message_does_not_wait_forever_on_a_host_without_any_working_tool() {
    let in_line_without_herdr = || {
        let mut running = at_work(&["read", "send"]);
        let host = running.computer.host.clone();
        host.herdr(Herdr::NotInstalled);
        running.settle();
        host.goes_offline();
        running.finish_retries();
        send(&mut running, "Check March too");
        let queued = [("Check March too", OutgoingStatus::Queued)];
        assert_eq!(outgoing(&running), queued);
        (running, host)
    };
    let (mut running, host) = in_line_without_herdr();
    host.source_is("nestor", "not_running");
    host.comes_back();
    running.finish_retries();
    let why = OutgoingStatus::NotSent(NotSent::SourceTrouble);
    assert_eq!(outgoing(&running), [("Check March too", why)]);

    let (mut running, host) = in_line_without_herdr();
    host.has_sources([]);
    host.comes_back();
    running.wait(35 + 10 * 60);
    let why = OutgoingStatus::NotSent(NotSent::WaitedTooLong);
    assert_eq!(outgoing(&running), [("Check March too", why)]);
}

#[test]
fn nothing_goes_while_the_agent_asks_on_a_host_without_herdr() {
    let mut running = in_line(&["read", "send"]);
    let host = running.computer.host.clone();
    host.herdr(Herdr::NotInstalled);
    let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
    let chat = chat.status("blocked").can(&["read", "send"]);
    host.shows_elsewhere([chat.said("Adding them up", EARLIER)]);
    host.comes_back();
    running.finish_retries();
    let why = OutgoingStatus::NotSent(NotSent::AgentAsks);
    assert_eq!(outgoing(&running), [("Check March too", why)]);
    assert!(host.agent().prompts().is_empty());
}

#[test]
fn a_source_that_is_away_after_reopening_is_named_as_the_reason() {
    let running = in_line(&["read", "send"]);
    let host = running.computer.host.clone();
    let mut running = running.reopen();
    host.source_is("nestor", "not_running");
    host.comes_back();
    running.finish_retries();
    open(&mut running, "Ledger totals");
    let why = OutgoingStatus::NotSent(NotSent::SourceTrouble);
    assert_eq!(outgoing(&running), [("Check March too", why)]);
    assert!(host.agent().prompts().is_empty());
}

#[test]
fn what_was_not_sent_by_itself_can_be_put_back_in_the_field() {
    let mut running = in_line(&["read", "send"]);
    let host = running.computer.host.clone();
    let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
    let chat = chat.can(&["read", "send"]);
    host.shows_elsewhere([chat.said("Starting over", LATER)]);
    host.comes_back();
    running.finish_retries();
    assert!(may_have_changed(&running));
    let edit = Action::EditOutgoing(opened(&running), id(&running, "Check March too"));
    running.apply(edit);
    let composer = running.state().composer();
    assert_eq!(&*composer.draft, "Check March too");
    assert!(composer.outgoing.is_empty());
    assert!(host.agent().prompts().is_empty());
}

#[test]
fn what_waited_goes_out_once_the_host_hears_from_the_source() {
    let mut running = in_line(&["read", "send"]);
    let host = running.computer.host.clone();
    host.has_sources([]);
    host.comes_back();
    running.wait(35);
    assert_eq!(running.state().hosts[0].status, HostStatus::Connected);
    let queued = [("Check March too", OutgoingStatus::Queued)];
    assert_eq!(outgoing(&running), queued);
    host.has_sources([FakeSource::new("nestor", "Nestor")]);
    running.wait(20);
    assert_eq!(host.agent().prompts(), ["Check March too"]);
}

#[test]
fn what_waited_in_line_is_not_lost_when_the_source_is_away() {
    let mut running = in_line(&["read", "send"]);
    let host = running.computer.host.clone();
    host.source_is("nestor", "not_running");
    host.comes_back();
    running.finish_retries();
    let why = OutgoingStatus::NotSent(NotSent::SourceTrouble);
    assert_eq!(outgoing(&running), [("Check March too", why)]);
    let mut running = running.reopen();
    running.settle();
    open(&mut running, "Ledger totals");
    assert_eq!(outgoing(&running), [("Check March too", why)]);
    assert!(host.agent().prompts().is_empty());
}

#[test]
fn what_waited_for_the_agent_is_not_shown_to_its_group() {
    let mut running = in_line(&["read", "send", "post_to_group"]);
    let host = running.computer.host.clone();
    let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
    let chat = chat.group("Release crew").can(&["read", "post_to_group"]);
    host.shows_elsewhere([chat]);
    host.comes_back();
    running.finish_retries();
    let why = OutgoingStatus::NotSent(NotSent::ConversationChanged);
    assert_eq!(outgoing(&running), [("Check March too", why)]);
    assert!(host.agent().prompts().is_empty());
}

#[test]
fn what_waited_for_the_group_is_posted_to_it() {
    let running = in_line(&["read", "post_to_group"]);
    let host = running.computer.host.clone();
    let mut running = running.reopen();
    host.comes_back();
    running.finish_retries();
    assert_eq!(host.agent().prompts(), ["Check March too"]);
}

#[test]
fn chats_stay_when_their_tool_is_away_and_the_host_no_longer_knows_them() {
    let mut running = beside_herdr(SOURCES[0]);
    let host = running.computer.host.clone();
    host.source_is("nestor", "not_running");
    host.shows_elsewhere([]);
    running.settle();
    assert_eq!(status(&running, "Ledger totals"), ChatStatus::Unknown);
    let chats = running.chats();
    let ledger = chats.iter().find(|chat| chat.name == "Ledger totals");
    let trouble = ledger.expect("聊天在列表裡").source_trouble();
    assert_eq!(trouble, Some(SourceTrouble::NotRunning));
    host.source_is("nestor", "available");
    running.settle();
    assert_eq!(running.chat_names(), ["Refund retries"]);
}

#[test]
fn a_chat_is_not_waited_for_when_the_host_has_no_tool_left() {
    let mut running = beside_herdr(SOURCES[0]);
    let host = running.computer.host.clone();
    open(&mut running, "Ledger totals");
    host.herdr(Herdr::NotInstalled);
    host.has_sources([]);
    let mut running = running.reopen();
    running.settle();
    assert!(!matches!(running.state().content(), Content::Waiting(_)));
}

#[test]
fn a_host_that_knows_no_other_tools_works_as_before() {
    let running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.is_too_old_for_sources();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    let mut running = running.reopen();
    running.settle();
    assert_eq!(running.chat_names(), ["Refund retries"]);
    assert!(!running.state().names_sources());
    open(&mut running, "Refund retries");
    send(&mut running, "Check March too");
    assert_eq!(host.agent().prompts(), ["Check March too"]);
}

#[test]
fn chats_i_read_stay_after_reopening_while_their_tool_is_away() {
    let mut running = beside_herdr(SOURCES[0]);
    let host = running.computer.host.clone();
    host.writes("t1", numbered(0..2));
    host.writes("nestor:a1", numbered(0..2));
    open(&mut running, "Refund retries");
    open(&mut running, "Ledger totals");
    host.herdr(Herdr::NotRunning);
    let mut running = running.reopen();
    running.settle();
    assert!(running.chat_names().contains(&"Refund retries"));
    host.herdr(Herdr::Running);
    host.source_is("nestor", "not_running");
    host.shows_elsewhere([]);
    let mut running = running.reopen();
    running.settle();
    assert!(running.chat_names().contains(&"Refund retries"));
    assert!(running.chat_names().contains(&"Ledger totals"));
}

#[test]
fn the_panel_holds_only_what_the_chat_can_show() {
    let messages = vec![FakeMessage::agent("m1", "Adding them up")];
    let mut running = reading(SOURCES[0], messages);
    assert!(running.state().panel_sections().is_empty());
    assert!(!running.state().has_panel());
    let todos = [("Check March", "in_progress")];
    running.computer.host.lists_todos("nestor:a1", todos);
    running.settle();
    assert_eq!(running.state().panel_sections(), [PanelSection::Todos]);
    assert!(running.state().has_panel());
}

#[test]
fn a_read_only_device_neither_sends_nor_stops_nor_answers() {
    let running = at_work(&["read", "send", "stop", "answer"]);
    let host = running.computer.host.clone();
    host.terminal().is_read_only();
    host.agent_requests()
        .opens(asked_elsewhere(to_run("ls"), "nestor:a1"));
    let mut running = running.reopen();
    open(&mut running, "Ledger totals");
    running.wait(1);
    let blocked = running.state().composer().blocked;
    assert_eq!(blocked, Some(Blocked::ReadOnly));
    let card = running.state().request().expect("有請求");
    assert_eq!(card.hindrance, Some(Hindrance::ReadOnly));
    send(&mut running, "Check March too");
    stop(&mut running);
    answer(&mut running, RequestAct::Answer(Verdict::Choose(4)));
    let agent = host.agent();
    assert_eq!((agent.times_asked(), agent.stops()), (0, 0));
    assert!(answers(&running).is_empty());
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
fn an_unclear_message_elsewhere_is_the_same_one_after_reopening() {
    let mut running = at_work(&["read", "send"]);
    running.wait(6);
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "Check March too");
    let computer = running.crashes();
    host.agent().answers_at_once();
    let mut running = Running::on(computer);
    running.finish_retries();
    open(&mut running, "Ledger totals");
    let unknown = [("Check March too", OutgoingStatus::Unknown)];
    assert_eq!(outgoing(&running), unknown);
    assert_eq!(&*running.state().composer().draft, "");
    send_again(&mut running, "Check March too");
    assert_eq!(host.agent().prompts(), ["Check March too"]);
    let delivered = [("Check March too", OutgoingStatus::Delivered)];
    assert_eq!(outgoing(&running), delivered);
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
        let told = Stopping::Told(StopTold::StoppedElsewhere(AlsoStopped::CannotTell));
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

fn to_run(command: &str) -> Value {
    let mut request = approval("r", "t1", "command", command);
    request["permission"]["options"] = json!([
        {"index": 4, "suggestion_json": "{}", "label": "Never", "semantic": "deny"},
        {"index": 1, "suggestion_json": "{}", "label": "Just this time", "semantic": "allow",
         "description": "Asks again next time"},
        {"index": 7, "suggestion_json": "{}", "label": "Always", "semantic": "allow",
         "persistent": true},
    ]);
    request
}

fn waiting((id, name): (&str, &str), can: &[&'static str], request: Value) -> Running {
    let mut running = can_do((id, name), can);
    let request = asked_elsewhere(request, &format!("{id}:a1"));
    running.computer.host.agent_requests().opens(request);
    running.settle();
    running.wait(1);
    running
}

fn choices(running: &Running) -> Vec<String> {
    let card = running.state().request().expect("有請求");
    let Asked::Approval(asked) = &card.asked else {
        panic!("應該是核准");
    };
    assert!(!asked.can_allow_once && !asked.can_deny && !asked.can_explain);
    let choices = asked.choices.iter();
    choices
        .map(|choice| choice.label(Language::English).to_owned())
        .collect()
}

fn answer(running: &mut Running, act: RequestAct) {
    let key = running.state().request().expect("有請求").key;
    running.apply(Action::OnRequest(key, act));
}

fn answers(running: &Running) -> Vec<Value> {
    running.computer.host.agent_requests().answers()
}

#[test]
fn an_approval_offers_what_the_host_offers_in_its_order() {
    for source in SOURCES {
        let mut running = waiting(source, &["read", "answer"], to_run("ls"));
        assert_eq!(status(&running, "Ledger totals"), ChatStatus::NeedsYou);
        assert_eq!(choices(&running), ["Never", "Just this time", "Always"]);
        answer(&mut running, RequestAct::Answer(Verdict::AllowOnce));
        answer(&mut running, RequestAct::Answer(Verdict::Deny));
        assert!(answers(&running).is_empty());
        answer(&mut running, RequestAct::Answer(Verdict::Choose(1)));
        let sent = answers(&running);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["option_index"], 1);
        assert!(running.state().request().is_none());
        assert!(running.state().request_notices().is_empty());
    }
}

#[test]
fn what_is_not_shown_in_full_can_only_be_denied() {
    for completeness in ["truncated", "missing"] {
        let mut request = to_run("rm -rf");
        request["permission"]["completeness"] = completeness.into();
        let mut running = waiting(SOURCES[0], &["read", "answer"], request);
        assert_eq!(choices(&running), ["Never"], "{completeness}");
        answer(&mut running, RequestAct::Answer(Verdict::Choose(1)));
        assert!(answers(&running).is_empty(), "{completeness}");
    }
}

#[test]
fn questions_are_answered_with_the_words_of_the_host() {
    for source in SOURCES {
        let asked = json!([{"question": "Which drink?", "multi_select": false, "options": [
            {"label": "Tea"}, {"label": "Coffee"},
        ]}]);
        let request = questions("q", "t1", asked);
        let mut running = waiting(source, &["read", "answer"], request);
        let pick = RequestAct::Pick {
            question: 0,
            option: 1,
        };
        answer(&mut running, pick);
        answer(&mut running, RequestAct::SendAnswers);
        let sent = answers(&running);
        assert_eq!(sent[0]["answers"][0]["selected"], json!(["Coffee"]));
    }
}

#[test]
fn a_chat_that_waits_but_cannot_be_answered_here_says_where_to_go() {
    for source in SOURCES {
        let running = waiting(source, &["read"], to_run("ls"));
        assert_eq!(status(&running, "Ledger totals"), ChatStatus::NeedsYou);
        assert!(running.state().request().is_none());
        let look = running.state().look_elsewhere();
        assert_eq!(look, Some(LookElsewhere::Source));
    }
    let mut running = can_do(SOURCES[0], &["read", "answer"]);
    let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals").status("blocked");
    let host = running.computer.host.clone();
    host.shows_elsewhere([chat.can(&["read", "answer"])]);
    running.settle();
    running.wait(10);
    let look = running.state().look_elsewhere();
    assert_eq!(look, Some(LookElsewhere::Source));
}

#[test]
fn how_an_answer_ended_is_told_apart() {
    for (reply, notice) in [
        (FakeReply::Outcome("accepted"), RequestNotice::HandedOver),
        (
            FakeReply::Outcome("answered_elsewhere"),
            RequestNotice::AnsweredElsewhere,
        ),
        (
            FakeReply::Refused("agent_request_unknown"),
            RequestNotice::Gone,
        ),
        (
            FakeReply::Outcome("unconfirmed"),
            RequestNotice::Unconfirmed,
        ),
    ] {
        let mut running = waiting(SOURCES[0], &["read", "answer"], to_run("ls"));
        running.computer.host.agent_requests().replies(reply);
        answer(&mut running, RequestAct::Answer(Verdict::Choose(1)));
        assert_eq!(running.state().request_notices(), [notice], "{reply:?}");
        assert_eq!(answers(&running).len(), 1, "{reply:?}");
    }
}

#[test]
fn a_request_stays_but_cannot_be_answered_while_the_source_is_away() {
    let mut running = waiting(SOURCES[0], &["read", "answer"], to_run("ls"));
    running.computer.host.source_is("nestor", "not_running");
    running.settle();
    assert_eq!(status(&running, "Ledger totals"), ChatStatus::Unknown);
    let card = running.state().request().expect("有請求");
    let away = Hindrance::Source(SourceTrouble::NotRunning);
    assert_eq!(card.hindrance, Some(away));
    answer(&mut running, RequestAct::Answer(Verdict::Choose(4)));
    assert!(answers(&running).is_empty());
}

const SIZE: TerminalSize = TerminalSize {
    columns: 80,
    rows: 24,
};

fn see_terminal(running: &mut Running) {
    let acts = [
        ViewAct::ShowTerminal,
        ViewAct::SeeTerminal(true),
        ViewAct::FitTerminal(SIZE),
    ];
    for act in acts {
        running.apply(Action::InView(Viewer::Main, act));
    }
}

fn in_terminal(source: (&str, &str)) -> Running {
    let mut running = can_do(source, &["read", "terminal"]);
    see_terminal(&mut running);
    running
}

fn type_in_terminal(running: &mut Running, text: &str) {
    let terminal = running.desktop.terminal_mut(&Viewer::Main);
    terminal.expect("終端機").type_text(text);
    running.settle();
}

fn can_still(running: &mut Running, can: &[&'static str]) {
    let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals").can(can);
    running.computer.host.shows_elsewhere([chat]);
    running.settle();
}

#[test]
fn the_terminal_of_another_tool_is_used_and_let_go() {
    for source in SOURCES {
        let mut running = in_terminal(source);
        let host = running.computer.host.clone();
        let remote = host.terminal();
        assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
        assert_eq!(remote.targets(), [format!("{}:a1", source.0)]);
        assert_eq!(remote.asked_by_user(), [true]);
        type_in_terminal(&mut running, "ls");
        assert_eq!(remote.typed(), "ls");
        running.apply(Action::InView(Viewer::Main, ViewAct::ShowConversation));
        assert!(!remote.is_open());
        see_terminal(&mut running);
        assert!(remote.is_open());
        running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(false)));
        assert!(!remote.is_open());
        see_terminal(&mut running);
        assert!(remote.is_open());
        open(&mut running, "Refund retries");
        assert!(!remote.is_open());
    }
}

#[test]
fn a_terminal_that_ended_says_so_and_offers_no_way_in() {
    let mut running = in_terminal(SOURCES[0]);
    let chat = |running: &Running| running.state().selected_chat().expect("聊天").clone();
    assert!(!chat(&running).has_ended);
    can_still(&mut running, &["read"]);
    assert!(chat(&running).has_ended);
    let exited = Some(TerminalStatus::Ended(TerminalEnd::Exited));
    assert_eq!(running.state().terminal(), exited);
    assert!(!running.computer.host.terminal().is_open());
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowConversation));
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    assert_eq!(running.state().terminal(), None);
    can_still(&mut running, &["read", "terminal"]);
    assert!(!chat(&running).has_ended);
}

#[test]
fn a_chat_that_never_had_a_terminal_has_not_ended() {
    let running = can_do(SOURCES[0], &["read"]);
    assert!(!running.state().selected_chat().expect("聊天").has_ended);
}

#[test]
fn nothing_is_typed_while_the_source_is_away_and_the_size_is_not_taken_back() {
    let mut running = in_terminal(SOURCES[0]);
    let host = running.computer.host.clone();
    host.source_is("nestor", "not_running");
    running.settle();
    let reconnecting = Some(TerminalStatus::Reconnecting);
    assert_eq!(running.state().terminal(), reconnecting);
    type_in_terminal(&mut running, "rm");
    host.source_is("nestor", "available");
    running.settle();
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
    assert_eq!(host.terminal().asked_by_user(), [true, false]);
    assert_eq!(host.terminal().typed(), "");
}

#[test]
fn a_size_changed_on_the_computer_is_told_and_only_taken_when_asked() {
    let mut running = in_terminal(SOURCES[0]);
    let host = running.computer.host.clone();
    let fit = |running: &Running| {
        let view = running.state().view(&Viewer::Main);
        view.expect("畫面").terminal_fit
    };
    host.terminal().shows("one");
    running.settle();
    running.wait(1);
    assert_eq!(fit(&running), Some(TerminalFit::Window));
    host.terminal().shows_at((120, 40), "two");
    running.settle();
    running.wait(1);
    let taken = Some(TerminalFit::Host { can_change: true });
    assert_eq!(fit(&running), taken);
    assert_eq!(host.terminal().sizes(), [(80, 24)]);
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminalHere));
    assert_eq!(host.terminal().sizes(), [(80, 24), (80, 24)]);
    assert_eq!(host.terminal().asked_by_user(), [true, true]);
}

#[test]
fn a_host_that_keeps_its_own_size_offers_no_change() {
    let running = can_do(SOURCES[0], &["read", "terminal"]);
    running.computer.host.keeps_terminal_sizes();
    let mut running = running.reopen();
    open(&mut running, "Ledger totals");
    see_terminal(&mut running);
    let host = running.computer.host.clone();
    host.terminal().shows_at((120, 40), "one");
    running.settle();
    running.wait(1);
    let view = running.state().view(&Viewer::Main).expect("畫面");
    let kept = Some(TerminalFit::Host { can_change: false });
    assert_eq!(view.terminal_fit, kept);
    let asked = host.terminal().sizes();
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminalHere));
    assert_eq!(host.terminal().sizes(), asked);
}

#[test]
fn a_read_only_device_only_watches_the_terminal() {
    let running = can_do(SOURCES[0], &["read", "terminal"]);
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    open(&mut running, "Ledger totals");
    see_terminal(&mut running);
    assert_eq!(running.state().terminal(), Some(TerminalStatus::ReadOnly));
    type_in_terminal(&mut running, "ls");
    assert_eq!(running.computer.host.terminal().typed(), "");
}

fn told(running: &Running) -> Vec<(&str, &str)> {
    let told = running.state().notifications().iter();
    told.map(|told| (told.title.as_str(), told.body.as_str()))
        .collect()
}

fn a_chat_is(running: &mut Running, source: &str, status: &'static str) {
    let chat = FakeOtherChat::new(source, "a1", "Ledger totals")
        .status(status)
        .folder("/Users/me/payments");
    running.computer.host.shows_elsewhere([chat]);
    running.settle();
    running.wait(10);
}

fn told_about(source: (&str, &str)) -> Running {
    let mut running = beside_herdr(source);
    running.apply(Action::TurnNotifications(true));
    let host = running.state().hosts[0].id.clone();
    let done = Action::TurnNotificationKind(host, NotificationKind::Done, true);
    running.apply(done);
    running
}

const NEEDS_YOU: (&str, &str) = (
    "Ledger totals",
    "Studio Mac · payments\nClaude Code needs you.",
);

#[test]
fn waiting_and_finishing_are_told_like_in_herdr() {
    for source in SOURCES {
        let mut running = told_about(source);
        a_chat_is(&mut running, source.0, "blocked");
        assert_eq!(told(&running), [NEEDS_YOU]);
        a_chat_is(&mut running, source.0, "working");
        assert_eq!(told(&running), []);
        a_chat_is(&mut running, source.0, "done");
        let done = "Studio Mac · payments\nClaude Code is done.";
        assert_eq!(told(&running), [("Ledger totals", done)]);
    }
}

#[test]
fn a_muted_chat_of_another_tool_is_not_told() {
    let mut running = told_about(SOURCES[0]);
    let chat = running.key("Ledger totals");
    running.apply(Action::ToggleMute(chat));
    a_chat_is(&mut running, "nestor", "blocked");
    assert_eq!(told(&running), []);
}

#[test]
fn what_a_source_first_shows_is_not_told() {
    let mut running = Running::with_a_host();
    running.apply(Action::TurnNotifications(true));
    let host = running.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    let mut nestor = FakeSource::new("nestor", "Nestor");
    nestor.state = "not_running";
    host.has_sources([nestor]);
    a_chat_is(&mut running, "nestor", "blocked");
    assert_eq!(told(&running), []);
    host.source_is("nestor", "available");
    running.settle();
    running.wait(10);
    assert_eq!(status(&running, "Ledger totals"), ChatStatus::NeedsYou);
    assert_eq!(told(&running), []);
}

#[test]
fn a_source_that_comes_back_only_tells_what_is_new() {
    let mut running = told_about(SOURCES[0]);
    let host = running.computer.host.clone();
    a_chat_is(&mut running, "nestor", "blocked");
    assert_eq!(told(&running), [NEEDS_YOU]);
    let away_and_back = |running: &mut Running, status| {
        host.source_is("nestor", "not_running");
        running.settle();
        a_chat_is(running, "nestor", status);
        host.source_is("nestor", "available");
        running.settle();
        running.wait(10);
    };
    away_and_back(&mut running, "blocked");
    assert_eq!(told(&running), []);
    a_chat_is(&mut running, "nestor", "working");
    away_and_back(&mut running, "blocked");
    assert_eq!(told(&running), [NEEDS_YOU]);
}

#[test]
fn a_request_asked_again_after_the_source_came_back_is_not_told_twice() {
    let mut running = told_about(SOURCES[0]);
    let host = running.computer.host.clone();
    let ask = |id: &str| {
        let mut request = asked_elsewhere(to_run("ls"), "nestor:a1");
        request["agent_request_id"] = id.into();
        host.agent_requests().opens(request);
    };
    ask("r1");
    a_chat_is(&mut running, "nestor", "blocked");
    assert_eq!(told(&running), [NEEDS_YOU]);
    host.source_is("nestor", "not_running");
    running.settle();
    host.agent_requests().closes("r1", "gone");
    running.settle();
    assert_eq!(told(&running), []);
    ask("r2");
    host.source_is("nestor", "available");
    running.settle();
    running.wait(10);
    assert_eq!(status(&running, "Ledger totals"), ChatStatus::NeedsYou);
    assert!(running.state().request().is_none());
    assert_eq!(told(&running), []);
}

#[test]
fn a_notification_opens_the_chat_of_another_tool_or_says_it_is_gone() {
    for source in SOURCES {
        let mut running = told_about(source);
        open(&mut running, "Refund retries");
        a_chat_is(&mut running, source.0, "blocked");
        let tag = running.state().notifications()[0].tag.clone();
        let click = Action::OpenNotification(NotificationTag::new(tag.as_str()));
        running.apply(click.clone());
        assert_eq!(running.opened(), Some("Ledger totals"));
        assert!(!running.state().is_chat_gone());
        open(&mut running, "Refund retries");
        running.computer.host.shows_elsewhere([]);
        running.settle();
        running.apply(click);
        assert_eq!(running.opened(), None);
        assert!(running.state().is_chat_gone());
        open(&mut running, "Refund retries");
        assert!(!running.state().is_chat_gone());
    }
}

fn reading(source: (&str, &str), messages: Vec<FakeMessage>) -> Running {
    let mut running = beside_herdr(source);
    let host = &running.computer.host;
    host.writes(&format!("{}:a1", source.0), messages);
    open(&mut running, "Ledger totals");
    running
}

fn told_apart(running: &Running) -> Vec<String> {
    let rows = running.state().conversation().rows.iter();
    let rows = rows.filter_map(|row| match &row.content {
        RowContent::AgentLetters(letters) => {
            let about = letters.about(Language::English).unwrap_or_default();
            Some(format!("{} | {about}", letters.title(Language::English)))
        }
        RowContent::Quiet => Some("quiet".into()),
        RowContent::User(said) => Some(format!("me: {}", said.text)),
        RowContent::Prose(text) => Some(format!("agent: {text}")),
        RowContent::Steps(steps) => Some(steps.summary(Language::English)),
        _ => None,
    });
    rows.collect()
}

fn got(id: &str, letters: &[(&str, &str, &str)]) -> FakeMessage {
    FakeMessage::letters(id, "received", letters)
}

fn sent(id: &str, letters: &[(&str, &str, &str)]) -> FakeMessage {
    FakeMessage::letters(id, "sent", letters)
}

const CHECKED: (&str, &str, &str) = ("Review Bot", "Check finished", "All tests pass.");
const TESTED: (&str, &str, &str) = ("Test Bot", "Tests passed", "All 216.");

#[test]
fn what_agents_tell_each_other_is_a_card_and_not_what_i_said() {
    for source in SOURCES {
        let running = reading(
            source,
            vec![
                FakeMessage::user("u", "Subject: Check finished"),
                sent("s", &[CHECKED]),
                got("a", &[CHECKED]),
                got("b", &[("", "", "\nPartial refunds are fine.\nMore")]),
                sent("c", &[("", "Check it", "")]),
            ],
        );
        assert_eq!(
            told_apart(&running),
            [
                "me: Subject: Check finished",
                "To Review Bot | Check finished",
                "Review Bot, Another Agent | 2 messages",
                "To Another Agent | Check it",
            ]
        );
    }
}

#[test]
fn a_letter_without_a_subject_shows_its_first_line() {
    let letter = ("Review Bot", "", "\nPartial refunds are fine.\nMore");
    let running = reading(SOURCES[0], vec![got("a", &[letter])]);
    let shown = ["Review Bot | Partial refunds are fine."];
    assert_eq!(told_apart(&running), shown);
}

#[test]
fn letters_in_a_row_share_a_card_that_names_each_agent_once() {
    let from = |name| (name, "Done", "Done.");
    let running = reading(
        SOURCES[0],
        vec![
            got("a", &[TESTED, TESTED]),
            got("b", &[TESTED]),
            FakeMessage::agent("x", "Thanks"),
            got("c", &[from("A"), from("B"), from("C"), from("D")]),
            got("d", &[from("E"), from("A")]),
        ],
    );
    let shown = [
        "Test Bot | 3 messages",
        "agent: Thanks",
        "A, B, and 3 others | 6 messages",
    ];
    assert_eq!(told_apart(&running), shown);
}

#[test]
fn a_card_opens_in_place_and_stays_open_when_more_arrives() {
    let mut running = reading(SOURCES[0], vec![got("a", &[CHECKED])]);
    let unfolded = |running: &Running| {
        let row = running.state().conversation().rows.last().cloned();
        match &row.expect("一列").content {
            RowContent::AgentLetters(letters) => (letters.unfolded, letters.all.len()),
            _ => panic!("應該是 Agent 訊息"),
        }
    };
    assert_eq!(unfolded(&running), (false, 1));
    let row = running.state().conversation().rows.last().cloned();
    let toggle = ViewAct::ToggleSteps(row.expect("一列").id.clone());
    running.apply(Action::InView(Viewer::Main, toggle.clone()));
    assert_eq!(unfolded(&running), (true, 1));
    running
        .computer
        .host
        .writes("nestor:a1", [got("b", &[TESTED])]);
    running.settle();
    assert_eq!(unfolded(&running), (true, 2));
    running.apply(Action::InView(Viewer::Main, toggle));
    assert_eq!(unfolded(&running), (false, 2));
}

#[test]
fn nothing_to_report_shows_only_when_nothing_was_done_that_turn() {
    let me = || FakeMessage::user("u", "Go");
    let quiet = FakeMessage::quiet;
    let work = || FakeMessage::new("t", "assistant").calls("c", "Bash", "ls");
    let thinks = || {
        let part = json!({"type": "thinking", "text": "Hmm"});
        FakeMessage::new("h", "assistant").part(part)
    };
    for (messages, shown) in [
        (vec![got("a", &[CHECKED]), quiet("q")], 1),
        (vec![me(), thinks(), quiet("q")], 1),
        (vec![quiet("q")], 1),
        (vec![got("a", &[CHECKED]), work(), quiet("q")], 0),
        (vec![me(), FakeMessage::agent("r", "OK"), quiet("q")], 0),
        (vec![me(), sent("s", &[CHECKED]), quiet("q")], 0),
        (vec![me(), quiet("q"), work()], 0),
        (
            vec![me(), work(), quiet("q"), got("a", &[CHECKED]), quiet("p")],
            1,
        ),
    ] {
        let running = reading(SOURCES[0], messages);
        let rows = told_apart(&running);
        let count = rows.iter().filter(|row| *row == "quiet").count();
        assert_eq!(count, shown, "{rows:?}");
    }
}

const EARLIER: &str = "2099-01-01T01:00:00.000Z";
const LATER: &str = "2099-01-01T02:00:00.000Z";

fn ledger(source: (&str, &str)) -> FakeOtherChat {
    FakeOtherChat::new(source.0, "a1", "Ledger totals")
}

fn payments(source: (&str, &str)) -> FakeOtherChat {
    FakeOtherChat::new(source.0, "a2", "Payment notes")
}

fn shows<const COUNT: usize>(running: &mut Running, chats: [FakeOtherChat; COUNT]) {
    running.computer.host.shows_elsewhere(chats);
    running.settle();
}

fn last_message(running: &Running, name: &str) -> Option<String> {
    let key = running.key(name);
    let chats = running.chats();
    let chat = chats.iter().find(|chat| chat.key == key);
    chat?.last_message().map(str::to_owned)
}

#[test]
fn the_last_message_elsewhere_is_shown_searched_and_sorted_by() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        let old = ledger(source).said("March is off by two.", EARLIER);
        let new = payments(source).said("Sent the summary.", LATER);
        shows(&mut running, [old, new]);
        running.wait(30);
        assert_eq!(
            last_message(&running, "Ledger totals").as_deref(),
            Some("March is off by two.")
        );
        running.apply(Action::SortChats(ChatSort::RecentActivity));
        let by_time = ["Payment notes", "Ledger totals", "Refund retries"];
        assert_eq!(running.chat_names(), by_time);
        running.apply(Action::SearchChats(Typed::new("off by two")));
        assert_eq!(running.chat_names(), ["Ledger totals"]);
    }
}

#[test]
fn a_reply_elsewhere_is_unread_until_it_is_opened() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
        let is_unread = |running: &Running| {
            let key = running.key("Ledger totals");
            running.state().is_unread(&key)
        };
        let mine = ledger(source).i_said("Check March too", EARLIER);
        shows(&mut running, [mine, payments(source)]);
        assert!(!is_unread(&running));
        let replied = ledger(source).status("done").said("March is fine.", LATER);
        shows(&mut running, [replied, payments(source)]);
        assert!(is_unread(&running));
        open(&mut running, "Ledger totals");
        assert!(!is_unread(&running));
    }
}

#[test]
fn the_last_message_stays_while_its_source_or_host_is_away() {
    let source = SOURCES[0];
    let mut running = beside_herdr(source);
    let host = running.computer.host.clone();
    shows(&mut running, [ledger(source).said("All good.", EARLIER)]);
    let said = |running: &Running| last_message(running, "Ledger totals");
    let good = Some("All good.".to_owned());
    for state in ["not_running", "available"] {
        host.source_is("nestor", state);
        running.settle();
        assert_eq!(said(&running), good, "{state}");
    }
    host.has_sources([]);
    running.settle();
    assert_eq!(said(&running), good);
    host.has_sources([FakeSource::new(source.0, source.1)]);
    running.settle();
    assert_eq!(said(&running), good);
    host.goes_offline();
    running.finish_retries();
    assert_eq!(said(&running), good);
    host.comes_back();
    running.finish_retries();
    assert_eq!(said(&running), good);
}

fn told_when_done(last: FakeOtherChat) -> String {
    let source = SOURCES[0];
    let mut running = beside_herdr(source);
    let working = ledger(source).status("working").said("Looking.", EARLIER);
    shows(&mut running, [working]);
    running.wait(40);
    running.apply(Action::TurnNotifications(true));
    let host = running.state().hosts[0].id.clone();
    let done = Action::TurnNotificationKind(host, NotificationKind::Done, true);
    running.apply(done);
    running.apply(Action::ShowMessageInNotifications(true));
    shows(&mut running, [last.status("done")]);
    running.wait(10);
    let told = running.state().notifications().iter();
    told.map(|told| told.body.as_str()).collect()
}

#[test]
fn a_notification_tells_the_last_message_unless_it_may_hold_a_secret() {
    let said = |text: &str| ledger(SOURCES[0]).said(text, LATER);
    let told = told_when_done(said("March is fine."));
    assert!(told.ends_with("is done: March is fine."), "{told}");
    for kept_back in [
        said("March is fine.").may_contain_secret(true),
        said("password: hunter2-hunter2"),
    ] {
        let told = told_when_done(kept_back);
        assert!(told.ends_with("is done."), "{told}");
    }
}

#[test]
fn a_long_wait_known_before_reopening_is_not_reminded_again() {
    for source in SOURCES {
        let mut running = told_about(source);
        let host = running.state().hosts[0].id.clone();
        let kind = NotificationKind::StillWaiting;
        running.apply(Action::TurnNotificationKind(host, kind, true));
        a_chat_is(&mut running, source.0, "blocked");
        assert_eq!(told(&running), [NEEDS_YOU]);
        (0..120).for_each(|_| running.wait(10));
        let still = "Studio Mac · payments\nClaude Code is still waiting for you.";
        assert_eq!(told(&running), [("Ledger totals", still)]);
        let mut running = running.reopen();
        running.wait(10);
        assert_eq!(status(&running, "Ledger totals"), ChatStatus::NeedsYou);
        (0..120).for_each(|_| running.wait(10));
        assert_eq!(told(&running), []);
        a_chat_is(&mut running, source.0, "working");
        a_chat_is(&mut running, source.0, "blocked");
        assert_eq!(told(&running), [NEEDS_YOU]);
        (0..120).for_each(|_| running.wait(10));
        assert_eq!(told(&running), [("Ledger totals", still)]);
    }
}

#[test]
fn a_long_wait_in_a_source_that_works_later_is_not_reminded_again() {
    let mut running = told_about(SOURCES[0]);
    let host = running.state().hosts[0].id.clone();
    let kind = NotificationKind::StillWaiting;
    running.apply(Action::TurnNotificationKind(host, kind, true));
    a_chat_is(&mut running, "nestor", "blocked");
    assert_eq!(told(&running), [NEEDS_YOU]);
    let host = running.computer.host.clone();
    host.source_is("nestor", "not_running");
    let mut running = running.reopen();
    running.wait(10);
    host.source_is("nestor", "available");
    running.settle();
    running.wait(10);
    assert_eq!(status(&running, "Ledger totals"), ChatStatus::NeedsYou);
    (0..120).for_each(|_| running.wait(10));
    assert_eq!(told(&running), []);
}

#[test]
fn a_source_that_was_away_for_a_moment_does_not_start_a_wait_over() {
    let mut running = told_about(SOURCES[0]);
    let host = running.state().hosts[0].id.clone();
    let kind = NotificationKind::StillWaiting;
    running.apply(Action::TurnNotificationKind(host, kind, true));
    a_chat_is(&mut running, "nestor", "blocked");
    assert_eq!(told(&running), [NEEDS_YOU]);
    let host = running.computer.host.clone();
    let goes_away = |running: &mut Running| {
        host.source_is("nestor", "not_running");
        running.settle();
        running.wait(10);
        host.source_is("nestor", "available");
        running.settle();
        running.wait(10);
    };
    (0..60).for_each(|_| running.wait(10));
    goes_away(&mut running);
    (0..60).for_each(|_| running.wait(10));
    let still = "Studio Mac · payments\nClaude Code is still waiting for you.";
    assert_eq!(told(&running), [("Ledger totals", still)]);
    goes_away(&mut running);
    assert_eq!(told(&running), []);
    (0..120).for_each(|_| running.wait(10));
    assert_eq!(told(&running), []);
    a_chat_is(&mut running, "nestor", "working");
    a_chat_is(&mut running, "nestor", "blocked");
    (0..120).for_each(|_| running.wait(10));
    assert_eq!(told(&running), [("Ledger totals", still)]);
}
