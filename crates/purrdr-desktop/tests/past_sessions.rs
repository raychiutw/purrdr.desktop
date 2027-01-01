use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::System;
use purrdr_desktop_testing::{FakeChat, FakeHost, FakeSession, claude_offers, herdr_error};
use support::{Screen, add_host, type_text};

const LEDGER: &str = "Unify dates in exports, Codex · ~/ledger, 2025/12/18";
const REFUNDS: &str = "Move refund details, Claude Code · ~/payments, 2025/12/20";
const TAB: &str = "Old Session";

fn with_sessions<'a>(
    system: System,
    prepare: impl FnOnce(&FakeHost),
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let mut screen = Screen::open_as(system, cx);
    let host = screen.computer.host.clone();
    host.offers_for("claude", claude_offers());
    host.has_sessions([
        FakeSession::new("s1", "Move refund details").modified("2025-12-20T08:00:00Z"),
        FakeSession::new("s2", "Unify dates in exports")
            .agent("codex")
            .folder("/home/ada/ledger")
            .modified("2025-12-18T08:00:00Z"),
    ]);
    prepare(&host);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    screen.press(match system {
        System::Mac => "cmd-n",
        _ => "ctrl-n",
    });
    let main = screen.main;
    screen.click_label(main, TAB);
    screen.settle();
    screen
}

fn choosing(cx: &mut TestAppContext) -> Screen<'_> {
    with_sessions(System::CURRENT, |_| {}, cx)
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn can_resume(screen: &mut Screen) -> bool {
    let main = screen.main;
    screen.find(main, "start-chat").disabled() != Some(true)
}

#[gpui_kit::test]
fn old_sessions_are_listed_and_one_is_resumed(cx: &mut TestAppContext) {
    let mut screen = choosing(cx);
    let main = screen.main;
    assert_eq!(screen.look_up(REFUNDS).selected(), Some(true));
    assert!(shows(
        &mut screen,
        "Lists only recent Claude Code and Codex sessions, up to 50."
    ));
    assert!(screen.has(main, "new-chat-model"));
    assert!(!screen.has(main, "new-chat-agent"));
    screen.click_label(main, LEDGER);
    assert!(!screen.has(main, "new-chat-model"));
    screen.click(main, "start-chat");
    screen.settle();
    assert!(shows(&mut screen, "Message Codex"));
    let started = screen.computer.host.asked_to("agent.start");
    assert_eq!(started[0]["resume_session"], "s2");
}

#[gpui_kit::test]
fn everything_is_done_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = choosing(cx);
    let main = screen.main;
    let search = screen.find(main, "search-sessions");
    assert!(search.label().is_some());
    screen.click(main, "search-sessions");
    type_text(&mut screen, "e");
    screen.press("enter");
    assert_eq!(screen.find(main, "sessions").focused(), Some(true));
    screen.press("down");
    assert_eq!(screen.look_up(LEDGER).selected(), Some(true));
    screen.press("enter");
    screen.settle();
    assert!(shows(&mut screen, "Message Codex"));
}

#[gpui_kit::test]
fn a_search_that_finds_nothing_says_what_was_searched(cx: &mut TestAppContext) {
    let mut screen = choosing(cx);
    let main = screen.main;
    screen.click(main, "search-sessions");
    type_text(&mut screen, "invoice");
    assert!(shows(&mut screen, "No Results for “invoice”"));
    assert!(!shows(&mut screen, REFUNDS));
    assert!(!can_resume(&mut screen));
}

#[gpui_kit::test]
fn sessions_that_may_be_open_are_pointed_out_until_the_host_can_tell(cx: &mut TestAppContext) {
    let mut screen = with_sessions(System::CURRENT, |host| host.cannot_tell_what_runs(true), cx);
    let warning = "Can’t Tell Which Sessions Are Open";
    assert!(shows(&mut screen, warning));
    assert!(can_resume(&mut screen));
    screen.computer.host.cannot_tell_what_runs(false);
    let main = screen.main;
    screen.click(main, "read-sessions-again");
    screen.settle();
    assert!(!shows(&mut screen, warning));
    assert!(shows(&mut screen, REFUNDS));
}

#[gpui_kit::test]
fn a_list_that_cannot_be_read_is_read_again(cx: &mut TestAppContext) {
    let refuse = |host: &FakeHost| {
        host.refuses_to("sessions.list", Some(herdr_error("internal")));
    };
    let mut screen = with_sessions(System::Linux, refuse, cx);
    assert!(shows(&mut screen, "Can’t Load Old Sessions"));
    screen.computer.host.refuses_to("sessions.list", None);
    let main = screen.main;
    screen.click(main, "read-sessions-again");
    screen.settle();
    assert!(shows(&mut screen, REFUNDS));
}

#[gpui_kit::test]
fn a_host_that_is_too_old_says_how_to_update(cx: &mut TestAppContext) {
    let mut screen = with_sessions(System::CURRENT, |host| host.lacks("sessions_list_all"), cx);
    let told = "Update the Host Service to Resume Old Sessions";
    assert!(shows(&mut screen, told));
    let main = screen.main;
    assert!(screen.has(main, "update-to-resume"));
    assert!(shows(&mut screen, "Run this on Studio Mac:"));
    assert!(!can_resume(&mut screen));
}

#[gpui_kit::test]
fn a_computer_that_can_only_watch_says_why(cx: &mut TestAppContext) {
    let mut screen = with_sessions(System::CURRENT, |host| host.terminal().is_read_only(), cx);
    assert!(shows(
        &mut screen,
        "This Computer Can Only Watch Studio Mac"
    ));
    assert!(!can_resume(&mut screen));
}

#[gpui_kit::test]
fn a_host_without_old_sessions_says_so(cx: &mut TestAppContext) {
    let mut screen = with_sessions(System::CURRENT, |host| host.has_sessions([]), cx);
    assert!(shows(&mut screen, "No Old Sessions on This Host"));
}
