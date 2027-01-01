use crate::support;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::{Answer, System};
use support::{SELECT_ALL, Screen, there, with_files};

fn editing<'a>(
    system: System,
    contents: &str,
    cx: &'a mut TestAppContext,
) -> (Screen<'a>, AnyWindowHandle) {
    let (mut screen, files) = with_files(system, &["notes.md"], cx);
    let host = screen.computer.host.clone();
    host.managed_files().has_file(&there("notes.md"), contents);
    let known = screen.cx.windows();
    screen.double_click(files, there("notes.md"));
    let editor = screen.opened_since(&known).expect("編輯視窗");
    (screen, editor)
}

fn on_host(screen: &Screen, name: &str) -> Option<String> {
    screen.computer.host.managed_files().contents(&there(name))
}

fn banner(screen: &mut Screen, editor: AnyWindowHandle) -> String {
    let shown = screen.find(editor, "editor-banner");
    shown.label().expect("提示").to_owned()
}

fn is_asked(screen: &mut Screen, editor: AnyWindowHandle, title: &str) -> bool {
    match screen.panels.choice() {
        Some((asked, _)) => asked.title == title,
        None => screen.shows(editor, title),
    }
}

fn save_key(system: System) -> &'static str {
    match system {
        System::Mac => "cmd-s",
        System::Windows | System::Linux => "ctrl-s",
    }
}

fn text_is_edited_and_saved(system: System, cx: &mut TestAppContext) {
    let (mut screen, editor) = editing(system, "one\r\n", cx);
    assert_eq!(screen.title_of(editor).as_deref(), Some("notes.md"));
    screen.write_in(editor, "中文 ");
    let edited = match system {
        System::Mac => "notes.md — Edited",
        System::Windows | System::Linux => "*notes.md",
    };
    assert_eq!(screen.title_of(editor).as_deref(), Some(edited));
    assert_eq!(on_host(&screen, "notes.md").as_deref(), Some("one\r\n"));
    screen.press_in(editor, save_key(system));
    assert_eq!(
        on_host(&screen, "notes.md").as_deref(),
        Some("中文 one\r\n")
    );
    assert_eq!(screen.title_of(editor).as_deref(), Some("notes.md"));
    assert_eq!(banner(&mut screen, editor), "Saved.");
}

#[gpui_kit::test]
fn text_is_edited_and_saved_on_a_mac(cx: &mut TestAppContext) {
    text_is_edited_and_saved(System::Mac, cx);
}

#[gpui_kit::test]
fn text_is_edited_and_saved_on_windows(cx: &mut TestAppContext) {
    text_is_edited_and_saved(System::Windows, cx);
}

fn closing_with_changes_asks(system: System, cx: &mut TestAppContext) {
    let (mut screen, editor) = editing(system, "one\n", cx);
    screen.write_in(editor, "x");
    screen.close(editor);
    assert!(screen.is_open(editor));
    assert!(is_asked(&mut screen, editor, "Save Changes to “notes.md”?"));
    screen.answer_among_three(editor, Answer::No);
    assert!(screen.is_open(editor));
    screen.close(editor);
    screen.answer_among_three(editor, Answer::Yes);
    assert!(!screen.is_open(editor));
    assert_eq!(on_host(&screen, "notes.md").as_deref(), Some("xone\n"));
}

#[gpui_kit::test]
fn closing_with_changes_asks_on_a_mac(cx: &mut TestAppContext) {
    closing_with_changes_asks(System::Mac, cx);
}

#[gpui_kit::test]
fn closing_with_changes_asks_on_windows(cx: &mut TestAppContext) {
    closing_with_changes_asks(System::Windows, cx);
}

#[gpui_kit::test]
fn changes_can_be_thrown_away(cx: &mut TestAppContext) {
    let (mut screen, editor) = editing(System::Mac, "one\n", cx);
    screen.write_in(editor, "x");
    screen.close(editor);
    let (asked, _) = screen.panels.choice().expect("問題");
    assert!(asked.is_other_destructive);
    screen.answer_among_three(editor, Answer::Other);
    assert!(!screen.is_open(editor));
    assert_eq!(on_host(&screen, "notes.md").as_deref(), Some("one\n"));
}

#[gpui_kit::test]
fn a_file_changed_on_the_host_is_not_overwritten(cx: &mut TestAppContext) {
    let (mut screen, editor) = editing(System::Mac, "mine\n", cx);
    let host = screen.computer.host.clone();
    screen.write_in(editor, "x");
    host.managed_files()
        .has_file(&there("notes.md"), "theirs\n");
    screen.press_in(editor, "cmd-s");
    let (asked, other) = screen.panels.choice().expect("問題");
    assert!(!asked.is_other_destructive);
    assert_eq!(asked.title, "“notes.md” Was Changed on the Host");
    assert_eq!(
        (asked.yes.as_str(), other.as_str()),
        ("Save As…", "Reload…")
    );
    screen.answer_among_three(editor, Answer::Yes);
    screen.press_in(editor, SELECT_ALL);
    screen.write_in(editor, "mine.md");
    screen.press_in(editor, "enter");
    assert_eq!(on_host(&screen, "notes.md").as_deref(), Some("theirs\n"));
    assert_eq!(on_host(&screen, "mine.md").as_deref(), Some("xmine\n"));
    assert_eq!(screen.title_of(editor).as_deref(), Some("mine.md"));
}

#[gpui_kit::test]
fn a_changed_file_is_read_again_when_asked(cx: &mut TestAppContext) {
    let (mut screen, editor) = editing(System::Mac, "mine\n", cx);
    let host = screen.computer.host.clone();
    screen.write_in(editor, "x");
    host.managed_files()
        .has_file(&there("notes.md"), "theirs\n");
    screen.press_in(editor, "cmd-s");
    screen.answer_among_three(editor, Answer::Other);
    if screen.panels.question().is_some() {
        screen.answer(editor, true);
    }
    assert_eq!(screen.title_of(editor).as_deref(), Some("notes.md"));
    screen.write_in(editor, "y");
    screen.press_in(editor, "cmd-s");
    let kept = on_host(&screen, "notes.md").expect("檔案");
    assert!(kept.contains("theirs") && !kept.contains("mine"), "{kept}");
}

#[gpui_kit::test]
fn a_file_that_is_not_text_can_only_be_downloaded(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["notes.md"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .has_file(&there("notes.md"), [0xff, 0xfe, 0]);
    let known = screen.cx.windows();
    screen.double_click(files, there("notes.md"));
    let editor = screen.opened_since(&known).expect("編輯視窗");
    assert!(screen.shows(editor, "Can’t Edit “notes.md”"));
    screen.click(editor, "download-instead");
    assert!(screen.cx.did_prompt_for_paths());
}

#[gpui_kit::test]
fn a_text_too_large_to_edit_tells_its_size_when_the_host_does(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["large.log", "older.log"], cx);
    let host = screen.computer.host.clone();
    let there_is = host.managed_files();
    there_is.is_too_large(&there("large.log"), 3_145_728);
    there_is.refuses(&there("older.log"), "files_too_large");
    for (name, told) in [
        (
            "large.log",
            "This file is 3.1 MB. Files over 1 MB can only be downloaded.",
        ),
        (
            "older.log",
            "This file is over 1 MB, so you can only download it.",
        ),
    ] {
        let known = screen.cx.windows();
        screen.double_click(files, there(name));
        let editor = screen.opened_since(&known).expect("編輯視窗");
        assert!(screen.shows(editor, told), "{told}");
    }
}

#[gpui_kit::test]
fn quitting_with_changes_asks_first(cx: &mut TestAppContext) {
    let (mut screen, editor) = editing(System::Mac, "one\n", cx);
    let main = screen.main;
    screen.write_in(editor, "x");
    screen.choose("Quit Purrdr");
    let asked = screen.panels.question().expect("問題");
    assert!(asked.title.contains("Unsaved Changes"), "{}", asked.title);
    screen.answer(main, asked.yes == "Go Back");
    assert!(screen.is_open(editor) && screen.is_open(main));
}
