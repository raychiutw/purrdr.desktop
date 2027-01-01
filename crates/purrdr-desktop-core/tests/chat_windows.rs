use crate::support;

use purrdr_desktop_core::{
    Action, Area, Blocked, Caret, ChatKey, ChatView, Columns, RequestAct, RowContent, TerminalSize,
    TerminalStatus, ToAttach, Typed, Verdict, ViewAct, Viewer, WindowEnd, WindowPlacement,
};
use purrdr_desktop_testing::{FakeChat, FakeMessage, approval, claude_controls};
use support::Running;

const REFUNDS: &str = "Refund retries";
const NOTES: &str = "Release notes";
const SIZE: TerminalSize = TerminalSize {
    columns: 80,
    rows: 24,
};

fn with_chats() -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.writes("t1", [FakeMessage::agent("a1", "Retries work now.")]);
    host.writes("t2", [FakeMessage::agent("n1", "Notes are ready.")]);
    shows(&mut running, "working");
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    running
}

fn shows(running: &mut Running, notes: &'static str) {
    running.computer.host.shows([
        FakeChat::new("t1", REFUNDS).status("working"),
        FakeChat::new("t2", NOTES).status(notes),
    ]);
    running.settle();
}

fn open_window(running: &mut Running, name: &str) -> Viewer {
    let chat = running.key(name);
    running.apply(Action::OpenChatWindow(chat.clone()));
    Viewer::Window(chat)
}

fn with_a_window() -> (Running, Viewer) {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key(REFUNDS)));
    let window = open_window(&mut running, NOTES);
    (running, window)
}

fn view<'a>(running: &'a Running, viewer: &Viewer) -> &'a ChatView {
    running.state().view(viewer).expect("視窗")
}

fn said(running: &Running, viewer: &Viewer) -> Vec<String> {
    let rows = view(running, viewer).conversation.rows.iter();
    rows.filter_map(|row| match &row.content {
        RowContent::User(said) => Some(said.text.clone()),
        RowContent::Prose(text) => Some(text.to_string()),
        _ => None,
    })
    .collect()
}

fn write(running: &mut Running, name: &str, text: &str) {
    let chat = running.key(name);
    running.apply(Action::Write(chat, Typed::new(text)));
}

fn draft<'a>(running: &'a Running, viewer: &Viewer) -> &'a str {
    &view(running, viewer).composer.draft
}

fn outgoing(running: &Running, viewer: &Viewer) -> usize {
    view(running, viewer).composer.outgoing.len()
}

fn chat_of(viewer: &Viewer) -> ChatKey {
    match viewer {
        Viewer::Window(chat) => chat.clone(),
        Viewer::Main | Viewer::Shell(_) => panic!("應該是聊天視窗"),
    }
}

fn look_at(running: &mut Running, viewer: &Viewer) {
    running.apply(Action::LookAtMainWindow(None));
    running.apply(Action::LookAtChatWindow(Some(chat_of(viewer))));
}

fn is_unread(running: &Running, name: &str) -> bool {
    running.state().is_unread(&running.key(name))
}

fn placement() -> WindowPlacement {
    WindowPlacement {
        display: None,
        area: Area::new(700., 80., 480., 520.),
        maximized: false,
    }
}

#[test]
fn a_window_reads_its_own_chat_beside_the_main_window() {
    let (mut running, window) = with_a_window();
    assert_eq!(said(&running, &Viewer::Main), ["Retries work now."]);
    assert_eq!(said(&running, &window), ["Notes are ready."]);
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a2", "Tests pass.")]);
    host.writes("t2", [FakeMessage::agent("n2", "Published.")]);
    running.settle();
    assert_eq!(
        said(&running, &Viewer::Main),
        ["Retries work now.", "Tests pass."]
    );
    assert_eq!(said(&running, &window), ["Notes are ready.", "Published."]);
}

#[test]
fn a_chat_has_only_one_window() {
    let (mut running, _) = with_a_window();
    open_window(&mut running, NOTES);
    assert_eq!(running.state().windows().len(), 1);
}

#[test]
fn both_windows_share_the_draft_and_send_it_once() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key(REFUNDS)));
    let window = open_window(&mut running, REFUNDS);
    write(&mut running, REFUNDS, "Also update the docs");
    assert_eq!(draft(&running, &Viewer::Main), "Also update the docs");
    assert_eq!(draft(&running, &window), "Also update the docs");
    running.apply(Action::Send(chat_of(&window)));
    running.apply(Action::Send(chat_of(&window)));
    for viewer in [&Viewer::Main, &window] {
        assert_eq!(draft(&running, viewer), "");
        assert_eq!(outgoing(&running, viewer), 1);
    }
    let host = running.computer.host.clone();
    assert_eq!(host.agent().prompts(), ["Also update the docs"]);
    host.writes("t1", [FakeMessage::user("u1", "Also update the docs")]);
    running.settle();
    for viewer in [&Viewer::Main, &window] {
        assert_eq!(outgoing(&running, viewer), 0);
        assert_eq!(
            said(&running, viewer),
            ["Retries work now.", "Also update the docs"]
        );
    }
}

#[test]
fn a_message_sent_twice_stays_until_both_are_written() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key(REFUNDS)));
    let window = open_window(&mut running, REFUNDS);
    for _ in 0..2 {
        write(&mut running, REFUNDS, "Go on");
        running.apply(Action::Send(chat_of(&window)));
    }
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Go on")]);
    running.settle();
    assert_eq!(outgoing(&running, &window), 1);
    running.apply(Action::OpenChat(running.key(NOTES)));
    assert_eq!(outgoing(&running, &window), 1);
    host.writes("t1", [FakeMessage::user("u2", "Go on")]);
    running.settle();
    assert_eq!(outgoing(&running, &window), 0);
}

#[test]
fn closing_a_window_lets_its_conversation_go() {
    let (mut running, window) = with_a_window();
    let host = running.computer.host.clone();
    assert_eq!(host.open_conversations(), 2);
    write(&mut running, NOTES, "Not yet");
    running.apply(Action::CloseChatWindow(chat_of(&window)));
    assert_eq!(host.open_conversations(), 1);
    assert!(running.state().view(&window).is_none());
    running.apply(Action::OpenChat(running.key(NOTES)));
    assert_eq!(draft(&running, &Viewer::Main), "Not yet");
}

#[test]
fn a_window_has_its_own_terminal() {
    let (mut running, window) = with_a_window();
    for act in [
        ViewAct::ShowTerminal,
        ViewAct::FitTerminal(SIZE),
        ViewAct::SeeTerminal(true),
    ] {
        running.apply(Action::InView(window.clone(), act));
    }
    let host = running.computer.host.clone();
    let terminal = host.terminal();
    assert_eq!(view(&running, &window).terminal, Some(TerminalStatus::Open));
    assert_eq!(running.state().terminal(), None);
    assert_eq!(terminal.targets(), ["t2-pane"]);
    let typing = running.desktop.terminal_mut(&window).expect("終端機");
    typing.type_text("ls");
    running.settle();
    assert_eq!(terminal.typed(), "ls");
    running.apply(Action::CloseChatWindow(chat_of(&window)));
    assert!(!terminal.is_open());
}

#[test]
fn a_request_is_answered_from_the_window_of_its_chat() {
    let (mut running, window) = with_a_window();
    let host = running.computer.host.clone();
    let requests = host.agent_requests();
    requests.opens(approval("a", "t2", "command", "npm publish"));
    running.settle();
    assert!(running.state().request().is_none());
    running.wait(1);
    let card = view(&running, &window).request.as_ref().expect("請求");
    let key = card.key;
    running.apply(Action::OnRequest(
        key,
        RequestAct::Answer(Verdict::AllowOnce),
    ));
    assert_eq!(requests.answers().len(), 1);
}

#[test]
fn a_chat_in_the_window_in_front_is_read_and_not_told() {
    let (mut running, window) = with_a_window();
    running.apply(Action::TurnNotifications(true));
    look_at(&mut running, &window);
    let request = approval("a", "t2", "command", "npm publish");
    running.computer.host.agent_requests().opens(request);
    running.settle();
    assert!(running.state().notifications().is_empty());
    let replied = FakeChat::new("t2", NOTES).status("done");
    running
        .computer
        .host
        .shows([replied.said("Published.", "2099-01-01T01:00:00.000Z")]);
    running.settle();
    assert!(!is_unread(&running, NOTES));
}

#[test]
fn a_chat_in_a_window_behind_is_told_and_its_notification_leaves_the_main_window_alone() {
    let (mut running, window) = with_a_window();
    running.apply(Action::TurnNotifications(true));
    let request = approval("a", "t2", "command", "npm publish");
    running.computer.host.agent_requests().opens(request);
    running.settle();
    let tag = match running.state().notifications() {
        [told] => told.tag.clone(),
        other => panic!("應該有一則通知:{other:?}"),
    };
    assert!(running.state().window_showing(&chat_of(&window)).is_some());
    running.apply(Action::OpenNotification(tag));
    look_at(&mut running, &window);
    assert_eq!(running.opened(), Some(REFUNDS));
    assert!(running.state().notifications().is_empty());
}

#[test]
fn a_window_says_that_its_tab_closed() {
    let (mut running, window) = with_a_window();
    running.computer.host.shows([FakeChat::new("t1", REFUNDS)]);
    running.settle();
    let shown = running.state().window(&chat_of(&window)).expect("視窗");
    assert_eq!(shown.ended, Some(WindowEnd::TabClosed));
    assert_eq!(shown.host_name, "Studio Mac");
}

#[test]
fn a_window_says_that_its_host_was_removed() {
    let (mut running, window) = with_a_window();
    running.remove_first();
    running.settle();
    let shown = running.state().window(&chat_of(&window)).expect("視窗");
    assert_eq!(shown.ended, Some(WindowEnd::HostRemoved));
    assert_eq!(shown.host_name, "Studio Mac");
}

#[test]
fn a_window_that_is_offline_keeps_the_draft_and_reads_on_later() {
    let (mut running, window) = with_a_window();
    write(&mut running, NOTES, "Go on");
    let host = running.computer.host.clone();
    host.goes_offline();
    running.wait(20);
    assert_eq!(draft(&running, &window), "Go on");
    assert_eq!(said(&running, &window), ["Notes are ready."]);
    host.writes("t2", [FakeMessage::agent("n2", "Published.")]);
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(said(&running, &window), ["Notes are ready.", "Published."]);
}

#[test]
fn open_windows_come_back_where_they_were() {
    let (mut running, window) = with_a_window();
    let chat = chat_of(&window);
    running.apply(Action::PlaceChatWindow(chat.clone(), placement()));
    running.desktop.finish_saving();
    let mut running = running.reopen();
    running.settle();
    let windows = running.state().windows();
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].chat, chat);
    assert_eq!(windows[0].placement, Some(placement()));
    assert_eq!(said(&running, &window), ["Notes are ready."]);
}

#[test]
fn a_window_that_was_closed_or_ended_does_not_come_back() {
    let (mut running, window) = with_a_window();
    running.apply(Action::CloseChatWindow(chat_of(&window)));
    open_window(&mut running, REFUNDS);
    running.computer.host.shows([FakeChat::new("t2", NOTES)]);
    running.settle();
    running.desktop.finish_saving();
    let running = running.reopen();
    assert!(running.state().windows().is_empty());
}

#[test]
fn a_chat_window_has_its_own_settings_menu_and_question() {
    let mut running = with_chats();
    let host = running.computer.host.clone();
    host.is_set_to(claude_controls());
    running.apply(Action::OpenChat(running.key(REFUNDS)));
    let notes = open_window(&mut running, NOTES);
    let refunds = open_window(&mut running, REFUNDS);
    for viewer in [&Viewer::Main, &notes, &refunds] {
        assert!(view(&running, viewer).agent_settings.model.is_some());
    }

    let chat = chat_of(&refunds);
    running.apply(Action::LookAtChatWindow(Some(chat.clone())));
    let write = |text: &str| Action::WriteAt(chat.clone(), Typed::new(text), Caret::At(text.len()));
    running.apply(write("/re"));
    let has_menu =
        |running: &Running, viewer: &Viewer| view(running, viewer).composer.slash_menu.is_some();
    assert!(has_menu(&running, &refunds));
    assert!(!has_menu(&running, &Viewer::Main));

    let token = ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat();
    running.apply(write(&token));
    running.apply(Action::Send(chat.clone()));
    assert!(view(&running, &refunds).findings.is_some());
    assert!(view(&running, &Viewer::Main).findings.is_none());
    running.apply(Action::CloseChatWindow(chat));
    assert!(running.state().found_secrets().is_none());
    assert!(running.computer.host.agent().prompts().is_empty());
}

#[test]
fn opening_a_window_again_reads_what_was_marked_unread() {
    let (mut running, _) = with_a_window();
    running.apply(Action::MarkUnread(running.key(NOTES)));
    assert!(is_unread(&running, NOTES));
    open_window(&mut running, NOTES);
    assert!(!is_unread(&running, NOTES));
    assert_eq!(running.state().windows().len(), 1);
}

#[test]
fn both_windows_share_attachments() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key(REFUNDS)));
    let window = open_window(&mut running, REFUNDS);
    let attached = |running: &Running, viewer: &Viewer| {
        let items = &view(running, viewer).composer.attaching.items;
        items.iter().map(|item| item.id).collect::<Vec<_>>()
    };
    let pasted = ToAttach::Pasted {
        name: "notes.txt".into(),
        content: b"hello".to_vec(),
    };
    running.apply(Action::Attach(chat_of(&window), pasted));
    let items = attached(&running, &window);
    assert_eq!(items.len(), 1);
    assert_eq!(attached(&running, &Viewer::Main), items);
    running.apply(Action::RemoveAttachment(chat_of(&window), items[0]));
    assert!(attached(&running, &window).is_empty());
    assert!(attached(&running, &Viewer::Main).is_empty());
}

#[test]
fn a_request_answered_in_both_windows_is_answered_once() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key(REFUNDS)));
    let window = open_window(&mut running, REFUNDS);
    let host = running.computer.host.clone();
    let requests = host.agent_requests();
    requests.opens(approval("a", "t1", "command", "npm publish"));
    running.settle();
    running.wait(1);
    let keys = [&Viewer::Main, &window]
        .map(|viewer| view(&running, viewer).request.as_ref().expect("請求").key);
    for key in keys {
        let allow = RequestAct::Answer(Verdict::AllowOnce);
        running.desktop.apply(Action::OnRequest(key, allow));
    }
    running.settle();
    assert_eq!(requests.answers().len(), 1);
}

#[test]
fn a_window_only_watches_when_the_computer_does() {
    let running = with_chats();
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    let window = open_window(&mut running, NOTES);
    let blocked = view(&running, &window).composer.blocked;
    assert_eq!(blocked, Some(Blocked::ReadOnly));
    write(&mut running, NOTES, "Go on");
    running.apply(Action::Send(chat_of(&window)));
    assert!(running.computer.host.agent().prompts().is_empty());
}

#[test]
fn a_reply_in_a_window_behind_is_unread_until_it_is_in_front() {
    let (mut running, window) = with_a_window();
    let replied = FakeChat::new("t2", NOTES).status("done");
    let replied = replied.said("Published.", "2099-01-01T01:00:00.000Z");
    running.computer.host.shows([replied]);
    running.settle();
    assert!(is_unread(&running, NOTES));
    look_at(&mut running, &window);
    assert!(!is_unread(&running, NOTES));
}

#[test]
fn leaving_the_terminal_in_one_window_keeps_the_one_in_the_other() {
    let (mut running, window) = with_a_window();
    for viewer in [&window, &Viewer::Main] {
        for act in [
            ViewAct::ShowTerminal,
            ViewAct::FitTerminal(SIZE),
            ViewAct::SeeTerminal(true),
        ] {
            running.apply(Action::InView(viewer.clone(), act));
        }
    }
    let leave = Action::InView(window.clone(), ViewAct::ShowConversation);
    running.apply(leave);
    assert_eq!(view(&running, &window).terminal, None);
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
    assert!(running.computer.host.terminal().is_open());
}
