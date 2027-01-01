use crate::support;

use purrdr_desktop_core::{
    Action, ChatNote, HostNotes, NoteAct, NoteNumber, NoteTrouble, ToAttach, ViewAct, Viewer,
};
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, FakeMessage};
use support::Running;
use support::writing::{open, opened, send, talking, two_chats, write};

const DATES: &str = "CSV dates use a fixed format.";
const WHY: &str = "Spreadsheets guess.";

fn note(running: &Running) -> Option<&ChatNote> {
    let view = running.state().view(&Viewer::Main);
    view.and_then(|view| view.note.as_ref())
}

fn shown(running: &Running) -> &ChatNote {
    note(running).expect("註記")
}

fn act(running: &mut Running, act: NoteAct) {
    let number = note(running).map(|note| note.number).unwrap_or_default();
    act_on(running, number, act);
}

fn act_on(running: &mut Running, number: NoteNumber, act: NoteAct) {
    let chat = opened(running);
    running.apply(Action::OnNote(chat, number, act));
}

fn noted() -> (Running, FakeHost) {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.notes().says("t1", DATES, Some(WHY));
    running.wait(10);
    assert_eq!(shown(&running).text, DATES);
    (running, host)
}

fn allowed() -> (Running, FakeHost) {
    let (mut running, host) = noted();
    let chat = opened(&running);
    running.apply(Action::AllowNotes(chat.host().clone()));
    assert!(!shown(&running).needs_consent);
    (running, host)
}

#[test]
fn only_the_chat_with_a_note_shows_it() {
    let (mut running, host) = noted();
    let note = shown(&running);
    assert_eq!(note.explanation, None);
    assert!(note.can_learn_more && note.can_dismiss && note.can_act);
    assert_eq!(note.trouble, None);
    open(&mut running, "Release notes");
    assert_eq!(note_text(&running), None);
    host.notes().says("t2", "Ship on Friday.", None);
    running.wait(10);
    assert_eq!(note_text(&running), Some("Ship on Friday."));
    assert!(!shown(&running).can_learn_more);
    open(&mut running, "Refund retries");
    assert_eq!(note_text(&running), Some(DATES));
}

fn note_text(running: &Running) -> Option<&str> {
    note(running).map(|note| note.text.as_str())
}

#[test]
fn a_host_without_notes_is_never_asked() {
    let computer = Computer::new();
    computer.host.is_version("0.21.0");
    computer.host.notes().says("t1", DATES, None);
    let mut running = Running::with_the_host_of(computer);
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Hi")]);
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    running.wait(30);
    assert_eq!(note(&running), None);
    assert_eq!(times_read(&running), 0);
}

fn times_read(running: &Running) -> usize {
    let asked = running.computer.asked();
    let read = asked.get("you_should_know.read");
    read.copied().unwrap_or_default()
}

#[test]
fn notes_are_read_only_while_a_conversation_is_shown() {
    let (mut running, _host) = noted();
    let before = times_read(&running);
    running.wait(10);
    assert_eq!(times_read(&running), before + 1);
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    let before = times_read(&running);
    running.wait(30);
    assert_eq!(times_read(&running), before);
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowConversation));
    assert_eq!(times_read(&running), before + 1);
}

#[test]
fn nothing_is_written_before_i_agree() {
    let (mut running, host) = noted();
    assert!(shown(&running).needs_consent);
    for handling in [NoteAct::LearnMore, NoteAct::KnewIt, NoteAct::Dismiss] {
        act(&mut running, handling);
    }
    assert!(host.notes().handled().is_empty());
    let chat = opened(&running);
    running.apply(Action::AllowNotes(chat.host().clone()));
    act(&mut running, NoteAct::LearnMore);
    assert_eq!(host.notes().handled(), ["learn_more"]);
    assert_eq!(shown(&running).explanation.as_deref(), Some(WHY));
    assert!(!shown(&running).can_learn_more);

    let mut running = running.reopen();
    open(&mut running, "Refund retries");
    assert!(!shown(&running).needs_consent);
    act(&mut running, NoteAct::KnewIt);
    assert_eq!(host.notes().handled(), ["learn_more", "knew_it"]);
    assert_eq!(note(&running), None);
}

#[test]
fn a_note_can_be_closed() {
    let (mut running, host) = allowed();
    act(&mut running, NoteAct::Dismiss);
    assert_eq!(host.notes().handled(), ["dismiss"]);
    assert_eq!(note(&running), None);
}

#[test]
fn a_host_that_only_marks_notes_as_known_offers_only_that() {
    let computer = Computer::new();
    computer.host.notes().can_only_mark_as_known();
    computer.host.notes().says("t1", DATES, Some(WHY));
    let mut running = Running::with_the_host_of(computer);
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Hi")]);
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    let note = shown(&running);
    assert!(!note.can_learn_more && !note.can_dismiss && note.can_act);
    let chat = opened(&running);
    running.apply(Action::AllowNotes(chat.host().clone()));
    act(&mut running, NoteAct::Dismiss);
    assert!(host.notes().handled().is_empty());
    act(&mut running, NoteAct::KnewIt);
    assert_eq!(host.notes().handled(), ["knew_it"]);
}

#[test]
fn discussing_a_note_adds_to_the_draft_without_sending() {
    let (mut running, host) = noted();
    act(&mut running, NoteAct::Discuss);
    let about = format!("About this note: {DATES}");
    assert_eq!(*running.state().composer().draft, *about);
    write(&mut running, "Please update the docs first.");
    act(&mut running, NoteAct::Discuss);
    let both = format!("Please update the docs first.\n\n{about}");
    assert_eq!(*running.state().composer().draft, *both);
    assert!(host.agent().prompts().is_empty());
    assert!(host.notes().handled().is_empty());
    assert_eq!(note_text(&running), Some(DATES));
}

#[test]
fn a_note_handled_elsewhere_follows() {
    let (mut running, host) = noted();
    host.notes().says("t1", "Refunds retry twice.", None);
    running.wait(10);
    assert_eq!(note_text(&running), Some("Refunds retry twice."));
    assert_eq!(shown(&running).trouble, None);
    host.notes().says_nothing("t1");
    running.wait(10);
    assert_eq!(note(&running), None);
}

#[test]
fn a_note_that_was_not_updated_says_why() {
    for (code, trouble) in [
        ("you_should_know_note_changed", NoteTrouble::Changed),
        ("you_should_know_conflict", NoteTrouble::UpdatedMeanwhile),
        ("internal_error", NoteTrouble::NotUpdated),
    ] {
        let (mut running, host) = allowed();
        host.notes().refuses(Some(code));
        act(&mut running, NoteAct::KnewIt);
        assert_eq!(shown(&running).trouble, Some(trouble), "{code}");
        assert!(shown(&running).can_act);
        host.notes().refuses(None);
        act(&mut running, NoteAct::KnewIt);
        assert_eq!(note(&running), None);
    }
}

#[test]
fn a_note_that_changed_meanwhile_shows_the_latest_one() {
    let (mut running, host) = allowed();
    host.notes().says("t1", "Refunds retry twice.", None);
    host.notes().refuses(Some("you_should_know_note_changed"));
    act(&mut running, NoteAct::KnewIt);
    let note = shown(&running);
    assert_eq!(note.text, "Refunds retry twice.");
    assert_eq!(note.trouble, Some(NoteTrouble::Changed));
}

#[test]
fn a_note_i_have_not_seen_is_never_marked() {
    let (mut running, host) = allowed();
    let seen = shown(&running).number;
    host.notes().says("t1", "Refunds retry twice.", None);
    running.wait(10);
    for handling in [NoteAct::KnewIt, NoteAct::Dismiss, NoteAct::Discuss] {
        act_on(&mut running, seen, handling);
    }
    assert!(host.notes().handled().is_empty());
    assert_eq!(*running.state().composer().draft, *"");
    assert_eq!(shown(&running).trouble, Some(NoteTrouble::Changed));
    act(&mut running, NoteAct::KnewIt);
    assert_eq!(host.notes().handled(), ["knew_it"]);
}

#[test]
fn a_note_waits_for_the_latest_one_before_it_can_be_marked_again() {
    let (mut running, host) = allowed();
    let number = shown(&running).number;
    host.holds("you_should_know.read");
    act(&mut running, NoteAct::KnewIt);
    act_on(&mut running, number, NoteAct::KnewIt);
    assert_eq!(running.computer.asked()["you_should_know.knew_it"], 1);
    assert!(!shown(&running).can_act);
    host.answers_again("you_should_know.read");
    running.settle();
    assert_eq!(note(&running), None);
}

#[test]
fn an_unknown_result_stays_told_while_another_chat_is_open() {
    let (mut running, host) = allowed();
    host.notes().refuses(Some("request_interrupted"));
    act(&mut running, NoteAct::KnewIt);
    assert!(!shown(&running).can_act);
    open(&mut running, "Release notes");
    running.wait(30);
    open(&mut running, "Refund retries");
    assert_eq!(shown(&running).trouble, Some(NoteTrouble::Unsure));
    assert!(shown(&running).can_act);
    running.wait(20);
    assert_eq!(shown(&running).trouble, None);
}

#[test]
fn an_unknown_result_is_told_and_never_sent_again() {
    let (mut running, host) = allowed();
    host.notes().refuses(Some("request_interrupted"));
    act(&mut running, NoteAct::KnewIt);
    assert_eq!(shown(&running).trouble, Some(NoteTrouble::Unsure));
    running.wait(9);
    assert_eq!(running.computer.asked()["you_should_know.knew_it"], 1);
    host.notes().says_nothing("t1");
    running.wait(2);
    assert_eq!(note(&running), None);
    assert_eq!(running.computer.asked()["you_should_know.knew_it"], 1);
}

#[test]
fn a_computer_that_can_only_watch_only_reads() {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    computer.host.notes().says("t1", DATES, Some(WHY));
    let mut running = Running::with_the_host_of(computer);
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Hi")]);
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    assert!(shown(&running).is_read_only);
    let chat = opened(&running);
    running.apply(Action::AllowNotes(chat.host().clone()));
    act(&mut running, NoteAct::KnewIt);
    act(&mut running, NoteAct::Discuss);
    assert!(host.notes().handled().is_empty());
    assert!(running.state().composer().draft.is_empty());
}

#[test]
fn a_note_waits_while_the_host_is_away() {
    let (mut running, host) = allowed();
    host.goes_offline();
    running.settle();
    assert!(!shown(&running).can_act);
    act(&mut running, NoteAct::KnewIt);
    host.notes().says("t1", "Refunds retry twice.", None);
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(note_text(&running), Some("Refunds retry twice."));
    assert!(host.notes().handled().is_empty());
}

#[test]
fn changes_to_notes_can_be_undone() {
    let (mut running, host) = noted();
    let of_host = |running: &Running| running.state().hosts[0].notes;
    assert_eq!(of_host(&running), None);
    let id = opened(&running).host().clone();
    running.apply(Action::UndoNotes(id.clone()));
    assert_eq!(host.notes().times_undone(), 0);

    running.apply(Action::AllowNotes(id.clone()));
    assert_eq!(
        of_host(&running),
        Some(HostNotes::Changed { can_undo: true })
    );
    host.notes().refuses(Some("internal_error"));
    running.apply(Action::UndoNotes(id.clone()));
    let not_undone = Some(HostNotes::NotUndone { can_undo: true });
    assert_eq!(of_host(&running), not_undone);
    host.notes().refuses(Some("request_interrupted"));
    running.apply(Action::UndoNotes(id.clone()));
    let may_be_undone = Some(HostNotes::MayBeUndone { can_undo: true });
    assert_eq!(of_host(&running), may_be_undone);
    host.notes().refuses(None);
    running.apply(Action::UndoNotes(id));
    assert_eq!(host.notes().times_undone(), 1);
    assert_eq!(of_host(&running), None);
    assert!(shown(&running).needs_consent);
}

#[test]
fn what_a_note_says_never_leaves_memory() {
    let (running, _host) = allowed();
    let written = format!("{:?} {}", running.state(), running.settings());
    assert!(!written.contains("CSV") && !written.contains(WHY));
}

#[test]
fn a_note_is_not_added_to_a_message_being_uploaded() {
    let (mut running, host) = noted();
    let pasted = ToAttach::Pasted {
        name: "Pasted image.png".into(),
        content: vec![7; 1024 * 1024],
    };
    running.apply(Action::Attach(opened(&running), pasted));
    host.takes_only_chunks(1);
    send(&mut running, "Look");
    assert!(running.state().composer().attaching.is_uploading);
    act(&mut running, NoteAct::Discuss);
    assert_eq!(&*running.state().composer().draft, "Look");
}

#[test]
fn each_host_is_agreed_to_on_its_own_and_anew_after_being_removed() {
    let (mut running, _host) = allowed();
    let other = running.computer.another_host();
    other.writes("o1", [FakeMessage::user("u1", "Hi")]);
    other.shows([FakeChat::new("o1", "Elsewhere")]);
    other.notes().says("o1", DATES, Some(WHY));
    running.add(&other, "Office PC");
    open(&mut running, "Elsewhere");
    assert!(shown(&running).needs_consent);

    running.remove_first();
    running.finish_retries();
    running.pair();
    running.computer.host.approve();
    running.settle();
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    open(&mut running, "Refund retries");
    assert!(shown(&running).needs_consent);
}

#[test]
fn a_line_lost_while_updating_leaves_it_unsure_and_never_sends_again() {
    let (mut running, host) = allowed();
    host.holds("you_should_know.dismiss");
    act(&mut running, NoteAct::Dismiss);
    assert!(!shown(&running).can_act);
    host.goes_offline();
    running.wait(30);
    assert_eq!(shown(&running).trouble, Some(NoteTrouble::Unsure));
    assert!(!shown(&running).can_act);
    host.answers_again("you_should_know.dismiss");
    host.comes_back();
    running.finish_retries();
    running.wait(30);
    assert_eq!(running.computer.asked()["you_should_know.dismiss"], 1);
    assert_eq!(shown(&running).trouble, None);
    assert!(shown(&running).can_act);
}
