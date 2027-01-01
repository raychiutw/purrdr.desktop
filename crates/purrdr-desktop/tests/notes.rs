use crate::support;

use std::time::Duration;

use gpui_kit::{TestAppContext, px, size};
use purrdr_desktop::System;
use purrdr_desktop_core::Viewer;
use purrdr_desktop_testing::{FakeChat, FakeHost, FakeMessage, approval};
use support::{Screen, add_host, open_host_page, type_text};

const DATES: &str = "CSV dates use a fixed format.";
const WHY: &str = "Spreadsheets guess.";

fn is_tall(screen: &mut Screen, height: f32) {
    let main = screen.main;
    screen
        .cx
        .simulate_window_resize(main, size(px(1080.), px(height)));
    screen.settle();
}

fn noted(system: System, cx: &mut TestAppContext) -> (Screen<'_>, FakeHost) {
    let mut screen = Screen::open_as(system, cx);
    is_tall(&mut screen, 800.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("m1", "Exported.")]);
    host.notes().says("t1", DATES, Some(WHY));
    host.shows([
        FakeChat::new("t1", "Export"),
        FakeChat::new("t2", "Release notes"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Export, Idle, Studio Mac");
    assert!(screen.shows(main, DATES));
    (screen, host)
}

fn agrees_first(system: System, cx: &mut TestAppContext) {
    let (mut screen, host) = noted(system, cx);
    let main = screen.main;
    screen.click_label(main, "Learn More");
    assert!(screen.is_asked(main, "Update Notes on This Host?"));
    let told = "To mark notes, Purrdr updates Claude Code’s notes on this host. You can undo Purrdr’s changes in Settings.";
    assert!(screen.is_asked(main, told));
    screen.answer(main, false);
    assert!(host.notes().handled().is_empty());
    screen.click_label(main, "Learn More");
    screen.answer(main, true);
    screen.settle();
    assert_eq!(host.notes().handled(), ["learn_more"]);
    assert!(screen.shows(main, WHY));
    assert!(!screen.has(main, "learn-more"));
    screen.click_label(main, "Got It");
    screen.settle();
    assert_eq!(host.notes().handled(), ["learn_more", "knew_it"]);
    assert!(!screen.has(main, "note"));
}

#[gpui_kit::test]
fn the_first_change_asks_once_on_a_mac(cx: &mut TestAppContext) {
    agrees_first(System::Mac, cx);
}

#[gpui_kit::test]
fn the_first_change_asks_once_on_windows(cx: &mut TestAppContext) {
    agrees_first(System::Windows, cx);
}

#[gpui_kit::test]
fn discussing_a_note_writes_it_in_the_message_box(cx: &mut TestAppContext) {
    let (mut screen, host) = noted(System::Mac, cx);
    let main = screen.main;
    let input = screen
        .cx
        .update(|cx| purrdr_desktop::composer_input(&Viewer::Main, cx));
    screen.click(main, ("input", input.expect("有輸入框").entity_id()));
    type_text(&mut screen, "Docs first.");
    screen.click_label(main, "Discuss in Chat");
    screen.settle();
    type_text(&mut screen, "!");
    let field = screen.look_up("Message Claude Code");
    let both = format!("Docs first.\n\nAbout this note: {DATES}!");
    assert_eq!(field.value(), Some(both.as_str()));
    assert!(host.agent().prompts().is_empty());
}

#[gpui_kit::test]
fn a_note_is_one_line_when_there_is_no_room(cx: &mut TestAppContext) {
    let (mut screen, _host) = noted(System::Mac, cx);
    let main = screen.main;
    is_tall(&mut screen, 600.);
    assert!(!screen.has(main, "learn-more"));
    screen.click_label(main, &format!("Show the whole note: {DATES}"));
    assert!(screen.has(main, "learn-more"));
}

#[gpui_kit::test]
fn a_computer_that_can_only_watch_sees_the_note_without_buttons(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    is_tall(&mut screen, 800.);
    screen.computer.host.terminal().is_read_only();
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.notes().says("t1", DATES, Some(WHY));
    host.shows([FakeChat::new("t1", "Export")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Export, Idle, Studio Mac");
    assert!(screen.shows(main, DATES));
    for button in ["learn-more", "knew-it", "discuss-note", "dismiss-note"] {
        assert!(!screen.has(main, button), "{button}");
    }
}

#[gpui_kit::test]
fn what_went_wrong_is_told_on_the_note(cx: &mut TestAppContext) {
    let (mut screen, host) = noted(System::Mac, cx);
    let main = screen.main;
    screen.click_label(main, "Learn More");
    host.notes().refuses(Some("you_should_know_conflict"));
    screen.answer(main, true);
    screen.settle();
    let told =
        "Claude Code was updating the notes at the same time. Nothing was changed; try again.";
    assert!(screen.shows(main, told));
    host.notes().refuses(Some("request_interrupted"));
    screen.click_label(main, "I Knew That");
    screen.settle();
    let unsure = "The host didn’t reply, so Purrdr can’t tell whether the note was updated. Purrdr won’t send it again. The real status shows after it reconnects.";
    assert!(screen.shows(main, unsure));
    host.notes().says_nothing("t1");
    screen.computer.wait(Duration::from_secs(10));
    screen.settle();
    assert!(!screen.has(main, "note"));
}

#[gpui_kit::test]
fn changes_to_notes_are_undone_on_the_page_of_the_host(cx: &mut TestAppContext) {
    let (mut screen, host) = noted(System::Mac, cx);
    let main = screen.main;
    screen.click(main, "dismiss-note");
    screen.answer(main, true);
    screen.settle();
    assert_eq!(host.notes().handled(), ["dismiss"]);
    let settings = open_host_page(&mut screen);
    screen.click(settings, "undo-notes");
    assert!(screen.is_asked(settings, "Undo Purrdr’s Changes to Notes?"));
    screen.answer(settings, true);
    screen.settle();
    assert_eq!(host.notes().times_undone(), 1);
    assert!(!screen.has(settings, "undo-notes"));
}

#[gpui_kit::test]
fn a_note_is_one_line_while_a_request_waits(cx: &mut TestAppContext) {
    let (mut screen, host) = noted(System::Mac, cx);
    let main = screen.main;
    assert!(screen.has(main, "learn-more"));
    host.agent_requests()
        .opens(approval("a", "t1", "command", "ls"));
    screen.settle();
    screen.computer.wait(Duration::from_secs(5));
    screen.settle();
    assert!(!screen.has(main, "learn-more"));
    assert!(screen.shows(main, &format!("Show the whole note: {DATES}")));
}
