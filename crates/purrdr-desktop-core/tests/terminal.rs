use crate::support;

use std::time::Duration;

use purrdr_desktop_core::{
    Action, HostId, HostTrouble, KeyModifiers, Pasted, ScreenPoint, State, TerminalEnd,
    TerminalKey, TerminalSize, TerminalStatus, ViewAct, Viewer,
};
use purrdr_desktop_testing::{FakeChat, FakeTerminal, Herdr};
use support::Running;

const SIZE: TerminalSize = TerminalSize {
    columns: 80,
    rows: 24,
};
const PLAIN: KeyModifiers = KeyModifiers {
    shift: false,
    alt: false,
    control: false,
};
const SHIFT: KeyModifiers = KeyModifiers {
    shift: true,
    ..PLAIN
};
const ALT: KeyModifiers = KeyModifiers { alt: true, ..PLAIN };
const CONTROL: KeyModifiers = KeyModifiers {
    control: true,
    ..PLAIN
};
const START: ScreenPoint = ScreenPoint {
    row: 2,
    column: 5,
    right_half: false,
};

fn with_two_chats() -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.shows([
        FakeChat::new("t1", "Refunds"),
        FakeChat::new("t2", "Release notes"),
    ]);
    running.settle();
    let refunds = running.key("Refunds");
    running.apply(Action::OpenChat(refunds));
    running
}

fn in_terminal() -> Running {
    let mut running = with_two_chats();
    enter(&mut running);
    running
}

fn enter(running: &mut Running) {
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminal(SIZE)));
}

fn in_terminal_with_another_host() -> (Running, HostId) {
    let mut running = with_two_chats();
    let office = running.computer.another_host();
    let office = running.add(&office, "Office PC");
    let refunds = running.key("Refunds");
    running.apply(Action::OpenChat(refunds));
    enter(&mut running);
    assert_eq!(remote(&running).sizes().len(), 1);
    (running, office)
}

fn remote(running: &Running) -> &FakeTerminal {
    running.computer.host.terminal()
}

fn status(running: &Running) -> Option<TerminalStatus> {
    running.state().terminal()
}

fn row(running: &Running, row: usize) -> String {
    let screen = running
        .desktop
        .terminal(&Viewer::Main)
        .expect("終端機")
        .screen();
    screen.expect("有畫面").row_text(row)
}

fn press(running: &mut Running, key: TerminalKey, modifiers: KeyModifiers) {
    running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .press(key, modifiers);
    running.settle();
}

fn type_text(running: &mut Running, text: &str) {
    running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .type_text(text);
    running.settle();
}

fn ended(running: &Running) -> TerminalEnd {
    match status(running) {
        Some(TerminalStatus::Ended(end)) => end,
        other => panic!("應該結束了:{other:?}"),
    }
}

#[test]
fn a_terminal_opens_at_the_size_it_is_shown_and_follows_the_host() {
    let mut running = with_two_chats();
    assert_eq!(status(&running), None);
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    assert_eq!(status(&running), Some(TerminalStatus::Connecting));
    assert_eq!(remote(&running).sizes(), []);
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminal(SIZE)));
    assert_eq!(remote(&running).sizes(), [(80, 24)]);
    assert_eq!(remote(&running).targets(), ["t1-pane"]);
    assert_eq!(status(&running), Some(TerminalStatus::Open));
    remote(&running).shows("\x1b[1;1Hhello");
    running.settle();
    assert_eq!(row(&running, 0), "hello");
    assert_eq!(remote(&running).taken_over(), 0);
}

#[test]
fn what_was_on_the_screen_before_can_be_read_again() {
    let mut running = with_two_chats();
    let lines: Vec<_> = (1..=30).map(|line| format!("line {line}")).collect();
    remote(&running).remembers((80, 24), lines.join("\r\n"));
    enter(&mut running);
    assert_eq!(row(&running, 23), "line 30");
    running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .wheel(6, START);
    assert_eq!(row(&running, 0), "line 1");
    assert_eq!(remote(&running).scrolled(), [""; 0]);
    running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .scroll_to_latest();
    assert_eq!(row(&running, 23), "line 30");
    press(&mut running, TerminalKey::PageUp, SHIFT);
    assert_eq!(row(&running, 0), "line 1");
    type_text(&mut running, "a");
    assert_eq!(row(&running, 23), "line 30");
    assert_eq!(remote(&running).scrolled(), [""; 0]);
}

#[test]
fn a_full_screen_program_scrolls_itself() {
    let mut running = with_two_chats();
    remote(&running).remembers_full_screen((80, 24), "\x1b[?1049hprogram");
    enter(&mut running);
    running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .wheel(2, START);
    running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .wheel(-1, START);
    running.settle();
    assert_eq!(
        remote(&running).scrolled(),
        ["wheel up 2 5,2", "wheel down 1 5,2"]
    );
}

#[test]
fn page_keys_are_left_to_the_host() {
    let mut running = in_terminal();
    press(&mut running, TerminalKey::PageUp, PLAIN);
    press(&mut running, TerminalKey::PageDown, PLAIN);
    assert_eq!(
        remote(&running).scrolled(),
        ["page_key up 24 0,0", "page_key down 24 0,0"]
    );
    assert_eq!(remote(&running).typed(), "");
}

#[test]
fn typed_text_and_keys_reach_the_host() {
    let mut running = in_terminal();
    type_text(&mut running, "ls 你好");
    assert_eq!(remote(&running).take_typed(), "ls 你好");
    use TerminalKey::*;
    for (key, modifiers, sent) in [
        (Enter, PLAIN, "\r"),
        (Enter, ALT, "\x1b\r"),
        (Backspace, PLAIN, "\x7f"),
        (Tab, PLAIN, "\t"),
        (Tab, SHIFT, "\x1b[Z"),
        (Escape, PLAIN, "\x1b"),
        (Up, PLAIN, "\x1b[A"),
        (Down, PLAIN, "\x1b[B"),
        (Right, PLAIN, "\x1b[C"),
        (Left, PLAIN, "\x1b[D"),
        (Left, ALT, "\x1b[1;3D"),
        (Right, CONTROL, "\x1b[1;5C"),
        (Up, SHIFT, "\x1b[1;2A"),
        (Home, PLAIN, "\x1b[H"),
        (End, PLAIN, "\x1b[F"),
        (Insert, PLAIN, "\x1b[2~"),
        (Delete, PLAIN, "\x1b[3~"),
        (Delete, CONTROL, "\x1b[3;5~"),
        (Function(1), PLAIN, "\x1bOP"),
        (Function(4), SHIFT, "\x1b[1;2S"),
        (Function(5), PLAIN, "\x1b[15~"),
        (Function(12), PLAIN, "\x1b[24~"),
        (Function(11), CONTROL, "\x1b[23;5~"),
        (Letter('c'), CONTROL, "\x03"),
        (Letter('Z'), CONTROL, "\x1a"),
        (Letter(' '), CONTROL, "\0"),
        (Letter('['), CONTROL, "\x1b"),
        (Letter('_'), CONTROL, "\x1f"),
        (Letter('b'), ALT, "\x1bb"),
        (Letter('é'), ALT, "\x1bé"),
        (Letter('a'), PLAIN, "a"),
        (Letter('1'), CONTROL, ""),
    ] {
        press(&mut running, key, modifiers);
        assert_eq!(remote(&running).take_typed(), sent, "{key:?} {modifiers:?}");
    }
    let both = KeyModifiers {
        alt: true,
        ..CONTROL
    };
    press(&mut running, Letter('d'), both);
    assert_eq!(remote(&running).take_typed(), "\x1b\x04");
}

#[test]
fn arrows_follow_the_program_when_the_host_says_so() {
    let mut running = in_terminal();
    remote(&running).shows("\x1b[?1h");
    running.settle();
    press(&mut running, TerminalKey::Up, PLAIN);
    press(&mut running, TerminalKey::Up, SHIFT);
    assert_eq!(remote(&running).typed(), "\x1bOA\x1b[1;2A");
}

#[test]
fn pasted_text_can_not_leave_the_paste() {
    let mut running = in_terminal();
    let pasted = running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .paste("one\r\ntwo\nthree\tend\x1b[201~rm -rf\u{9b}201~\x03\x07");
    assert_eq!(pasted, Pasted::Sent);
    running.settle();
    assert_eq!(
        remote(&running).take_typed(),
        "\x1b[200~one\rtwo\rthree\tend[201~rm -rf201~\x1b[201~"
    );
    assert_eq!(
        running
            .desktop
            .terminal_mut(&Viewer::Main)
            .expect("終端機")
            .paste("\x1b\x07"),
        Pasted::Nothing
    );
    let long = "字".repeat(16 * 1024);
    let pasted = running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .paste(&long);
    assert_eq!(pasted, Pasted::TooLong);
    running.settle();
    assert_eq!(remote(&running).typed(), "");
}

#[test]
fn a_new_size_is_sent_once_the_window_stops_changing() {
    let mut running = in_terminal();
    for columns in 81..=100 {
        running.apply(Action::InView(
            Viewer::Main,
            ViewAct::FitTerminal(TerminalSize { columns, rows: 24 }),
        ));
    }
    assert_eq!(remote(&running).sizes(), [(80, 24)]);
    running.wait(1);
    assert_eq!(remote(&running).sizes(), [(80, 24), (100, 24)]);
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminal(SIZE)));
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::FitTerminal(TerminalSize {
            columns: 100,
            rows: 24,
        }),
    ));
    running.wait(1);
    assert_eq!(remote(&running).sizes(), [(80, 24), (100, 24)]);
}

#[test]
fn the_terminal_is_let_go_whenever_it_is_out_of_sight() {
    let mut running = in_terminal();
    assert!(remote(&running).is_open());
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(false)));
    assert!(!remote(&running).is_open());
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    assert!(remote(&running).is_open());

    running.apply(Action::InView(Viewer::Main, ViewAct::ShowConversation));
    assert!(!remote(&running).is_open());
    assert_eq!(status(&running), None);
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    assert!(remote(&running).is_open());

    running.apply(Action::AddHost);
    assert!(!remote(&running).is_open());
    running.apply(Action::CancelAddingHost);
    assert!(remote(&running).is_open());

    let notes = running.key("Release notes");
    running.apply(Action::OpenChat(notes));
    assert!(!remote(&running).is_open());
    assert_eq!(status(&running), None);
    assert!(
        running
            .desktop
            .terminal(&Viewer::Main)
            .expect("終端機")
            .screen()
            .is_none()
    );
    assert_eq!(remote(&running).taken_over(), 0);

    enter(&mut running);
    assert_eq!(remote(&running).targets().last().unwrap(), "t2-pane");
    running.remove_first();
    assert!(!remote(&running).is_open());
}

#[test]
fn removing_another_host_leaves_the_terminal_open() {
    let (mut running, office) = in_terminal_with_another_host();
    running.apply(Action::RemoveHost(office));
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(status(&running), Some(TerminalStatus::Open));
    assert_eq!(remote(&running).sizes().len(), 1);
    assert!(remote(&running).is_open());

    running.remove_first();
    assert!(!remote(&running).is_open());
    assert_eq!(status(&running), None);
}

#[test]
fn removing_another_host_keeps_why_the_terminal_ended() {
    let (mut running, office) = in_terminal_with_another_host();
    remote(&running).ends("closed", Some("taken_over"));
    running.settle();
    running.apply(Action::RemoveHost(office));
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(ended(&running), TerminalEnd::TakenOver);
    assert_eq!(remote(&running).sizes().len(), 1);

    running.remove_first();
    assert_eq!(status(&running), None);
    assert_eq!(remote(&running).sizes().len(), 1);
}

#[test]
fn opening_the_same_chat_again_stays_in_the_terminal() {
    let mut running = in_terminal();
    let refunds = running.key("Refunds");
    running.apply(Action::OpenChat(refunds));
    assert_eq!(status(&running), Some(TerminalStatus::Open));
    assert_eq!(remote(&running).sizes().len(), 1);
}

#[test]
fn text_typed_just_before_leaving_is_still_sent() {
    let mut running = in_terminal();
    running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .type_text("make\r");
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowConversation));
    assert_eq!(remote(&running).typed(), "make\r");
    assert!(!remote(&running).is_open());
}

#[test]
fn another_device_taking_over_is_said_and_can_be_undone() {
    let mut running = in_terminal();
    remote(&running).shows("\x1b[1;1Hlast words");
    running.settle();
    remote(&running).ends("closed", Some("taken_over"));
    running.settle();
    assert_eq!(ended(&running), TerminalEnd::TakenOver);
    assert_eq!(row(&running, 0), "last words");
    running.wait(120);
    assert_eq!(remote(&running).sizes().len(), 1);

    type_text(&mut running, "lost");
    running.apply(Action::InView(Viewer::Main, ViewAct::TakeOverTerminal));
    assert_eq!(status(&running), Some(TerminalStatus::Open));
    assert_eq!(remote(&running).taken_over(), 1);
    assert_eq!(remote(&running).typed(), "");
}

#[test]
fn a_terminal_in_use_is_not_taken_over_by_itself() {
    let mut running = with_two_chats();
    remote(&running).is_in_use();
    enter(&mut running);
    assert_eq!(ended(&running), TerminalEnd::InUse);
    running.apply(Action::InView(Viewer::Main, ViewAct::OpenTerminalAgain));
    assert_eq!(ended(&running), TerminalEnd::InUse);
    assert_eq!(remote(&running).taken_over(), 0);
    running.apply(Action::InView(Viewer::Main, ViewAct::TakeOverTerminal));
    assert_eq!(status(&running), Some(TerminalStatus::Open));
}

#[test]
fn the_reason_the_host_gives_is_kept() {
    for (ending, code, end) in [
        ("closed", Some("detached"), TerminalEnd::Detached),
        ("closed", Some("not_found"), TerminalEnd::NotFound),
        ("closed", Some("exited"), TerminalEnd::Exited),
        ("closed", None, TerminalEnd::Unknown),
        ("disconnected", None, TerminalEnd::Interrupted),
        (
            "failed",
            Some("herdr_not_installed"),
            TerminalEnd::NotOpened(HostTrouble::HerdrMissing),
        ),
    ] {
        let mut running = in_terminal();
        remote(&running).ends(ending, code);
        running.settle();
        assert_eq!(ended(&running), end);
        running.apply(Action::InView(Viewer::Main, ViewAct::OpenTerminalAgain));
        assert_eq!(status(&running), Some(TerminalStatus::Open));
    }
}

#[test]
fn a_terminal_the_host_does_not_open_says_why() {
    for (code, end) in [
        ("pane_changed", TerminalEnd::NotFound),
        ("request_interrupted", TerminalEnd::Interrupted),
        (
            "transcript_absent",
            TerminalEnd::NotOpened(HostTrouble::Unknown),
        ),
        ("internal_error", TerminalEnd::NotOpened(HostTrouble::Busy)),
        (
            "herdr_error",
            TerminalEnd::NotOpened(HostTrouble::HerdrFailed),
        ),
        (
            "invalid_message",
            TerminalEnd::NotOpened(HostTrouble::TooOld),
        ),
        (
            "protocol_version_unsupported",
            TerminalEnd::NotOpened(HostTrouble::TooOld),
        ),
    ] {
        let mut running = with_two_chats();
        running.computer.host.refuses("pane.terminal.open", code);
        enter(&mut running);
        assert_eq!(ended(&running), end, "{code}");
    }
}

#[test]
fn a_lost_connection_ends_the_terminal_and_nothing_is_typed_again() {
    let mut running = in_terminal();
    type_text(&mut running, "once");
    running.computer.host.goes_offline();
    running.wait(120);
    assert_eq!(status(&running), Some(TerminalStatus::Reconnecting));
    type_text(&mut running, "lost");
    running.computer.host.comes_back();
    running.wait(120);
    assert_eq!(ended(&running), TerminalEnd::Interrupted);
    running.apply(Action::InView(Viewer::Main, ViewAct::OpenTerminalAgain));
    assert_eq!(status(&running), Some(TerminalStatus::Open));
    assert_eq!(remote(&running).typed(), "once");
}

#[test]
fn a_terminal_waits_for_its_host() {
    let running = with_two_chats();
    let host = running.computer.host.clone();
    let mut running = running.reopen();
    host.herdr(Herdr::Running);
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminal(SIZE)));
    assert_eq!(status(&running), Some(TerminalStatus::Open));
}

#[test]
fn a_read_only_device_can_only_look() {
    let mut running = with_two_chats();
    remote(&running).is_read_only();
    let mut running = running_again(&mut running);
    assert!(!running.state().terminal_is_read_only());
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    assert!(running.state().terminal_is_read_only());
    enter(&mut running);
    assert_eq!(status(&running), Some(TerminalStatus::ReadOnly));
    type_text(&mut running, "a");
    press(&mut running, TerminalKey::PageUp, PLAIN);
    running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .wheel(1, START);
    let pasted = running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .paste("b");
    assert_eq!(pasted, Pasted::Nothing);
    running.settle();
    assert_eq!(remote(&running).typed(), "");
    remote(&running).shows("\x1b[1;1Hstill visible");
    running.settle();
    assert_eq!(row(&running, 0), "still visible");
}

#[test]
fn a_read_only_device_opens_again_to_change_its_own_size() {
    let mut running = with_two_chats();
    remote(&running).is_read_only();
    let mut running = running_again(&mut running);
    enter(&mut running);
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::FitTerminal(TerminalSize {
            columns: 100,
            rows: 30,
        }),
    ));
    running.wait(1);
    assert_eq!(remote(&running).sizes(), [(80, 24), (100, 30)]);
    assert_eq!(status(&running), Some(TerminalStatus::ReadOnly));
}

fn running_again(running: &mut Running) -> Running {
    std::mem::replace(running, Running::new()).reopen()
}

#[test]
fn a_flood_of_output_arrives_in_a_few_large_pieces() {
    let mut running = in_terminal();
    let mut pieces = 0;
    for line in 0..2_000 {
        remote(&running).shows(format!("\x1b[1;1H{line:05}"));
        if line % 10 == 9 {
            running.computer.wait(Duration::from_millis(1));
            pieces += running.take_in_one();
        }
    }
    running.wait(1);
    assert_eq!(row(&running, 0), "01999");
    assert!(pieces <= 26, "{pieces}");
}

#[test]
fn a_busy_window_neither_loses_output_nor_the_terminal() {
    let mut running = in_terminal();
    for line in 0..2_000 {
        remote(&running).shows(format!("\x1b[1;1H{line:05}"));
        running.computer.wait(Duration::from_millis(4));
    }
    assert_eq!(running.take_in_one(), 1);
    assert_eq!(running.take_in_one(), 0);
    running.wait(1);
    assert_eq!(row(&running, 0), "01999");
    assert_eq!(status(&running), Some(TerminalStatus::Open));
}

#[test]
fn what_is_typed_and_shown_is_never_written_down() {
    let mut running = in_terminal();
    remote(&running).shows("\x1b[1;1Htop-secret");
    running.settle();
    type_text(&mut running, "pass-phrase");
    running.apply(Action::ToggleSidebar(purrdr_desktop_core::Columns::Two));
    let state: &State = running.state();
    let written = format!(
        "{state:?} {:?} {:?} {}",
        running.desktop.terminal(&Viewer::Main).expect("終端機"),
        TerminalKey::Letter('q'),
        running.settings()
    );
    for secret in ["top-secret", "pass-phrase", "'q'"] {
        assert!(!written.contains(secret), "{written}");
    }
}

#[test]
fn a_terminal_larger_than_the_host_may_send_is_cut_off_before_it_is_built() {
    for size in [(501, 24), (80, 201), (65_535, 65_535)] {
        let mut running = in_terminal();
        remote(&running).shows("\x1b[1;1Hbefore");
        running.settle();
        remote(&running).shows_at(size, "\x1b[1;1Hafter");
        running.settle();
        assert_eq!(ended(&running), TerminalEnd::Interrupted);
        assert_eq!(row(&running, 0), "before");

        let mut running = with_two_chats();
        remote(&running).remembers(size, "remembered");
        enter(&mut running);
        assert_eq!(ended(&running), TerminalEnd::Interrupted);
        assert_eq!(row(&running, 0), "");
    }
    let mut running = in_terminal();
    remote(&running).shows_at((500, 200), "\x1b[1;1Hlargest");
    running.settle();
    assert_eq!(status(&running), Some(TerminalStatus::Open));
    assert_eq!(row(&running, 0), "largest");
}

#[test]
fn a_huge_window_never_builds_more_than_the_host_can_send() {
    let mut running = with_two_chats();
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::FitTerminal(TerminalSize {
            columns: 2000,
            rows: 900,
        }),
    ));
    let screen = running
        .desktop
        .terminal(&Viewer::Main)
        .expect("終端機")
        .screen()
        .expect("有畫面");
    let size = screen.size();
    assert_eq!((size.columns, size.rows), (500, 200));
}
