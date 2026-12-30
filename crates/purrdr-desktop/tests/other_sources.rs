mod support;

use gpui_kit::TestAppContext;
use purrdr_desktop_testing::{FakeChat, FakeMessage, FakeOtherChat, FakeSource, Herdr};
use support::{Screen, add_host};

const LEDGER: &str = "Ledger totals, Working, Studio Mac, Nestor";
const REFUNDS: &str = "Refund retries, Idle, Studio Mac, herdr";

fn with_two_sources(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    host.has_sources([FakeSource::new("nestor", "Nestor")]);
    host.shows_elsewhere([FakeOtherChat::new("nestor", "a1", "Ledger totals")
        .status("working")
        .folder("/Users/me/payments")]);
    host.writes("nestor:a1", [FakeMessage::agent("m1", "Adding them up")]);
    screen.settle();
    screen
}

#[gpui_kit::test]
fn the_list_names_the_source_only_when_there_is_more_than_one(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    assert!(screen.shows(main, LEDGER));
    assert!(screen.shows(main, REFUNDS));
    assert!(screen.has(main, "chat-source"));
    screen.computer.host.shows([]);
    screen.settle();
    assert!(screen.shows(main, "Ledger totals, Working, Studio Mac"));
    assert!(!screen.has(main, "chat-source"));
}

#[gpui_kit::test]
fn the_keyboard_opens_a_chat_that_only_shows_what_it_can_do(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    screen.click_label(main, REFUNDS);
    assert!(screen.has(main, "show-terminal"));
    assert!(screen.has(main, "send"));
    screen.press("ctrl-shift-tab");
    assert!(screen.shows(main, "Studio Mac · payments · Claude Code"));
    assert!(screen.shows(main, "Adding them up"));
    assert!(!screen.has(main, "show-terminal"));
    assert!(!screen.has(main, "send"));
    screen.right_click_label(main, LEDGER);
    assert!(screen.shows(main, "Pin"));
    assert!(!screen.shows(main, "Close Tab…"));
}

#[gpui_kit::test]
fn a_source_that_is_away_says_so_in_the_chat(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    screen.click_label(main, LEDGER);
    assert!(!screen.has(main, "conversation-banner"));
    screen.computer.host.source_is("nestor", "not_running");
    screen.settle();
    let away = "Nestor isn’t running. Open it on the host to get new messages.";
    assert!(screen.shows(main, away));
    screen.computer.host.source_is("nestor", "available");
    screen.settle();
    assert!(!screen.has(main, "conversation-banner"));
}

#[gpui_kit::test]
fn only_a_host_without_any_working_tool_is_troubled(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    let help = "Open one of your tools on the host, and your chats will appear here.";
    let warning = format!("No working tool on Studio Mac. {help}");
    screen.computer.host.herdr(Herdr::NotRunning);
    screen.settle();
    assert!(!screen.shows(main, &warning));
    screen.computer.host.source_is("nestor", "not_running");
    screen.settle();
    assert!(screen.shows(main, &warning));
}
