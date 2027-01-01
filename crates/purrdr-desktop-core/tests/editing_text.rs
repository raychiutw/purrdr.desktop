use purrdr_desktop_core::{
    Action, EditorAct, EditorAnswer, EditorQuestion, FilesAct, FilesTrouble, LineEnding,
    TextEditor, Typed,
};
use support::Running;
use support::files::{LEDGER, there};

use crate::support;

fn editing(contents: &str) -> Running {
    let mut running = Running::with_files(&["notes.md"]);
    running
        .managed_files()
        .has_file(&there("notes.md"), contents);
    running.on_files(FilesAct::Reload);
    running.on_files(FilesAct::Open(there("notes.md")));
    running
}

fn editor(running: &Running) -> &TextEditor {
    let [editor] = running.state().editors.as_slice() else {
        panic!("應該只有一個編輯視窗");
    };
    editor
}

fn act(running: &mut Running, act: EditorAct) {
    let id = editor(running).id;
    running.apply(Action::OnEditor(id, act));
}

fn write(running: &mut Running, text: &str) {
    act(running, EditorAct::Write(Typed::new(text)));
}

fn on_host(running: &Running) -> String {
    running
        .managed_files()
        .contents(&there("notes.md"))
        .expect("檔案")
}

#[test]
fn text_is_edited_and_saved_with_its_own_line_endings() {
    let mut running = editing("one\r\ntwo\r\n");
    let shown = editor(&running);
    assert!(shown.is_read && !shown.is_changed);
    assert_eq!(&*shown.text, "one\ntwo\n");
    assert_eq!(shown.ending, LineEnding::Crlf);
    assert_eq!(
        (shown.name.as_str(), shown.folder.as_str()),
        ("notes.md", "~/ledger")
    );

    write(&mut running, "one\n中文\ntwo\n");
    assert!(editor(&running).is_changed);
    assert_eq!(running.state().unsaved_editors(), 1);
    assert_eq!(on_host(&running), "one\r\ntwo\r\n");
    act(&mut running, EditorAct::Save);
    assert_eq!(on_host(&running), "one\r\n中文\r\ntwo\r\n");
    assert!(!editor(&running).is_changed);

    write(&mut running, "x\n");
    write(&mut running, "one\n中文\ntwo\n");
    assert!(!editor(&running).is_changed);
}

#[test]
fn opening_the_same_file_again_brings_its_window_back() {
    let mut running = editing("hello");
    let asked = editor(&running).times_asked;
    running.on_files(FilesAct::Open(there("notes.md")));
    assert_eq!(editor(&running).times_asked, asked + 1);
}

#[test]
fn a_file_that_is_not_text_is_not_edited() {
    let mut running = Running::with_files(&["data.txt"]);
    running
        .managed_files()
        .has_file(&there("data.txt"), [0xff, 0xfe, 0x00]);
    running.on_files(FilesAct::Open(there("data.txt")));
    let shown = editor(&running);
    assert_eq!(shown.trouble, Some(FilesTrouble::NotText));
    assert!(!shown.can_edit());
    act(&mut running, EditorAct::Close);
    assert!(running.state().editors.is_empty());
}

#[test]
fn a_large_text_can_only_be_downloaded() {
    let mut running = Running::with_files(&["large.log"]);
    running
        .managed_files()
        .has_file(&there("large.log"), "a".repeat((1 << 20) + 1));
    running.on_files(FilesAct::Reload);
    running.on_files(FilesAct::Open(there("large.log")));
    let shown = editor(&running);
    assert!(!shown.is_read);
    assert!(matches!(
        shown.trouble,
        Some(FilesTrouble::TextTooLarge { .. } | FilesTrouble::TooLarge { .. })
    ));
    assert!(running.desktop.take_files_to_open().is_empty());
}

#[test]
fn a_text_the_host_cannot_open_tells_its_size_only_when_the_host_does() {
    let mut running = Running::with_files(&["large.log", "older.log"]);
    let files = running.managed_files();
    files.is_too_large(&there("large.log"), 3_145_728);
    files.refuses(&there("older.log"), "files_too_large");
    for (name, size) in [("large.log", Some(3_145_728)), ("older.log", None)] {
        running.on_files(FilesAct::Open(there(name)));
        let shown = running.state().editors.last().expect("編輯視窗");
        assert_eq!(shown.trouble, Some(FilesTrouble::TextTooLarge { size }));
    }
}

#[test]
fn what_grew_too_long_to_save_tells_its_size() {
    let mut running = editing("short");
    write(&mut running, &"a".repeat((1 << 20) + 5));
    act(&mut running, EditorAct::Save);
    let size = Some((1 << 20) + 5);
    let too_large = Some(FilesTrouble::TextTooLarge { size });
    assert_eq!(editor(&running).not_saved, too_large);
    assert_eq!(on_host(&running), "short");
}

#[test]
fn reloading_never_loses_what_was_typed_meanwhile() {
    let mut running = editing("mine\n");
    running.computer.host.holds("files.text.read");
    act(&mut running, EditorAct::Reload);
    write(&mut running, "typed\n");
    running
        .managed_files()
        .has_file(&there("notes.md"), "theirs\n");
    running.computer.host.answers_again("files.text.read");
    running.settle();
    let shown = editor(&running);
    assert!(shown.is_changed);
    assert_eq!(shown.question, Some(EditorQuestion::DiscardToReload));
    act(&mut running, EditorAct::Answer(EditorAnswer::Cancel));
    act(&mut running, EditorAct::Close);
    act(&mut running, EditorAct::Answer(EditorAnswer::Cancel));
    assert!(editor(&running).is_changed);
}

#[test]
fn nothing_is_saved_after_file_management_is_turned_off() {
    let mut running = editing("mine\n");
    let host = running.host_id();
    write(&mut running, "more\n");
    running.apply(Action::AllowFiles(host.clone(), false));
    act(&mut running, EditorAct::Save);
    assert_eq!(on_host(&running), "mine\n");
    assert_eq!(editor(&running).not_saved, Some(FilesTrouble::TurnedOff));
    running.apply(Action::AllowFiles(host, true));
    act(&mut running, EditorAct::Save);
    assert_eq!(on_host(&running), "more\n");
}

#[test]
fn a_file_changed_on_the_host_is_not_overwritten() {
    let mut running = editing("mine\n");
    write(&mut running, "mine too\n");
    running
        .managed_files()
        .has_file(&there("notes.md"), "theirs\n");
    act(&mut running, EditorAct::Save);
    assert_eq!(on_host(&running), "theirs\n");
    assert_eq!(editor(&running).question, Some(EditorQuestion::HostChanged));
    act(&mut running, EditorAct::Answer(EditorAnswer::Cancel));
    assert!(editor(&running).is_changed);

    act(&mut running, EditorAct::Save);
    act(&mut running, EditorAct::StartSavingAs);
    act(&mut running, EditorAct::SaveAs(Typed::new("mine.md")));
    assert_eq!(on_host(&running), "theirs\n");
    assert_eq!(
        running
            .managed_files()
            .contents(&there("mine.md"))
            .as_deref(),
        Some("mine too\n")
    );
    let shown = editor(&running);
    assert_eq!(shown.name, "mine.md");
    assert!(!shown.is_changed && shown.saving_as.is_none());
    assert_eq!(running.listed(), ["mine.md", "notes.md"]);
}

#[test]
fn a_changed_file_can_be_read_again_instead() {
    let mut running = editing("mine\n");
    write(&mut running, "mine too\n");
    running
        .managed_files()
        .has_file(&there("notes.md"), "theirs\n");
    act(&mut running, EditorAct::Save);
    let revision = editor(&running).revision;
    act(&mut running, EditorAct::Answer(EditorAnswer::Discard));
    let shown = editor(&running);
    assert_eq!(&*shown.text, "theirs\n");
    assert!(shown.revision > revision && !shown.is_changed);
}

#[test]
fn saving_as_never_replaces_a_file() {
    let mut running = editing("mine\n");
    running
        .managed_files()
        .has_file(&there("other.md"), "other");
    act(&mut running, EditorAct::StartSavingAs);
    act(&mut running, EditorAct::SaveAs(Typed::new("other.md")));
    let trouble = |running: &Running| editor(running).saving_as.as_ref().expect("另存").trouble;
    assert_eq!(trouble(&running), Some(FilesTrouble::Exists));
    act(&mut running, EditorAct::SaveAs(Typed::new("a/b")));
    assert_eq!(trouble(&running), Some(FilesTrouble::InvalidName));
    act(&mut running, EditorAct::CancelSavingAs);
    assert!(editor(&running).saving_as.is_none());
    assert_eq!(
        running
            .managed_files()
            .contents(&there("other.md"))
            .as_deref(),
        Some("other")
    );
}

#[test]
fn closing_with_changes_asks_what_to_do_with_them() {
    let mut running = editing("mine\n");
    write(&mut running, "more\n");
    act(&mut running, EditorAct::Close);
    assert_eq!(
        editor(&running).question,
        Some(EditorQuestion::SaveBeforeClosing)
    );
    act(&mut running, EditorAct::Answer(EditorAnswer::Cancel));
    assert_eq!(running.state().editors.len(), 1);
    act(&mut running, EditorAct::Close);
    act(&mut running, EditorAct::Answer(EditorAnswer::Save));
    assert!(running.state().editors.is_empty());
    assert_eq!(on_host(&running), "more\n");

    running.on_files(FilesAct::Open(there("notes.md")));
    write(&mut running, "gone\n");
    act(&mut running, EditorAct::Close);
    act(&mut running, EditorAct::Answer(EditorAnswer::Discard));
    assert!(running.state().editors.is_empty());
    assert_eq!(on_host(&running), "more\n");
}

#[test]
fn a_save_whose_answer_was_lost_is_checked_and_not_sent_again() {
    let mut running = editing("mine\n");
    write(&mut running, "more\n");
    running.computer.host.holds("files.text.write");
    act(&mut running, EditorAct::Save);
    assert!(editor(&running).is_saving);
    let asked = running.computer.asked()["files.text.write"];
    running
        .managed_files()
        .has_file(&there("notes.md"), "more\n");
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.answers_again("files.text.write");
    running.computer.host.comes_back();
    running.finish_retries();
    let shown = editor(&running);
    assert!(!shown.is_changed && !shown.is_saving);
    assert_eq!(running.computer.asked()["files.text.write"], asked);
}

#[test]
fn the_host_is_checked_again_when_nobody_knows_what_was_saved() {
    let mut running = editing("mine\n");
    write(&mut running, "more\n");
    running.computer.host.holds("files.text.write");
    act(&mut running, EditorAct::Save);
    let asked = running.computer.asked()["files.text.write"];
    running
        .managed_files()
        .refuses(&there("notes.md"), "access_denied");
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.answers_again("files.text.write");
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(editor(&running).not_saved, Some(FilesTrouble::Unsure));

    running.managed_files().accepts(&there("notes.md"));
    running
        .managed_files()
        .has_file(&there("notes.md"), "more\n");
    act(&mut running, EditorAct::Check);
    let shown = editor(&running);
    assert!(!shown.is_changed && !shown.is_saving);
    assert_eq!(shown.not_saved, None);
    assert_eq!(running.computer.asked()["files.text.write"], asked);
}

#[test]
fn unsaved_text_outlives_a_lost_connection_and_a_removed_host() {
    let mut running = editing("mine\n");
    write(&mut running, "more\n");
    running.computer.host.goes_offline();
    running.settle();
    act(&mut running, EditorAct::Save);
    assert_eq!(editor(&running).not_saved, Some(FilesTrouble::Offline));
    assert!(editor(&running).is_changed);
    let host = running.host_id();
    running.apply(Action::RemoveHost(host));
    assert!(editor(&running).is_changed);
}

#[test]
fn a_read_only_pairing_can_read_but_not_write() {
    let running = editing("mine\n");
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    running.on_files(FilesAct::Go(LEDGER.into()));
    running.on_files(FilesAct::Open(there("notes.md")));
    let shown = editor(&running);
    assert!(shown.is_read && shown.is_read_only && !shown.can_edit());
    write(&mut running, "more\n");
    act(&mut running, EditorAct::Save);
    assert!(!editor(&running).is_changed);
    assert_eq!(on_host(&running), "mine\n");
}

#[test]
fn removing_the_host_ends_a_save_and_says_so() {
    let mut running = editing("mine\n");
    write(&mut running, "more\n");
    running.computer.host.holds("files.text.write");
    act(&mut running, EditorAct::Save);
    assert!(editor(&running).is_saving);
    let host = running.host_id();
    running.apply(Action::RemoveHost(host));
    running.settle();
    let shown = editor(&running);
    assert!(!shown.is_saving && shown.is_changed);
    assert_eq!(shown.not_saved, Some(FilesTrouble::Unsure));
    act(&mut running, EditorAct::Check);
    assert!(!editor(&running).is_saving);
    act(&mut running, EditorAct::Close);
    act(&mut running, EditorAct::Answer(EditorAnswer::Save));
    let shown = editor(&running);
    assert!(!shown.is_saving && shown.not_saved.is_some());
}

fn save_while_reading(reads_first: bool) -> Running {
    let mut running = editing("mine\n");
    running.computer.host.holds("files.text.write");
    running.computer.host.holds("files.text.read");
    if reads_first {
        act(&mut running, EditorAct::Reload);
    }
    write(&mut running, "more\n");
    act(&mut running, EditorAct::Save);
    if !reads_first {
        act(&mut running, EditorAct::Reload);
        act(&mut running, EditorAct::Answer(EditorAnswer::Discard));
    }
    running
}

#[test]
fn an_earlier_reading_never_decides_what_was_saved() {
    for reads_first in [false, true] {
        let mut running = save_while_reading(reads_first);
        running.computer.host.goes_offline();
        running.settle();
        running
            .managed_files()
            .has_file(&there("notes.md"), "more\n");
        running.computer.host.answers_again("files.text.write");
        running.computer.host.answers_again("files.text.read");
        running.computer.host.comes_back();
        running.finish_retries();
        let shown = editor(&running);
        assert!(!shown.is_saving && !shown.is_changed, "{reads_first}");
        assert_eq!(shown.not_saved, None, "{reads_first}");
    }
}
