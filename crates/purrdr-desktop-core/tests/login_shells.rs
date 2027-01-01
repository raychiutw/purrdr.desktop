use purrdr_desktop_core::{
    Action, KeyModifiers, ScreenPoint, ShellAct, ShellBarrier, ShellKey, ShellQuestion,
    ShellWindow, TerminalEnd, TerminalKey, TerminalSize, TerminalStatus, ViewAct, Viewer,
};
use purrdr_desktop_testing::Computer;
use support::Running;

use crate::support;

const SIZE: TerminalSize = TerminalSize {
    columns: 80,
    rows: 24,
};
const PLAIN: KeyModifiers = KeyModifiers {
    shift: false,
    alt: false,
    control: false,
};
const START: ScreenPoint = ScreenPoint {
    row: 2,
    column: 5,
    right_half: false,
};

fn act(running: &mut Running, act: ShellAct) {
    running.apply(Action::OnShell(running.host_id(), act));
}

fn see_last(running: &mut Running) -> ShellKey {
    let key = window(running).key.clone();
    let viewer = Viewer::Shell(key.clone());
    running.apply(Action::InView(viewer.clone(), ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(viewer, ViewAct::FitTerminal(SIZE)));
    key
}

fn open(running: &mut Running) -> ShellKey {
    act(running, ShellAct::Open);
    see_last(running)
}

fn window(running: &Running) -> &ShellWindow {
    running.state().shell_windows.last().expect("Shell 視窗")
}

fn status(running: &Running, key: &ShellKey) -> Option<TerminalStatus> {
    let view = running.state().view(&Viewer::Shell(key.clone()));
    view.expect("Shell 視窗").terminal
}

fn row(running: &Running, key: &ShellKey, row: usize) -> String {
    let terminal = running.desktop.terminal(&Viewer::Shell(key.clone()));
    let screen = terminal.expect("終端機").screen();
    screen.expect("畫面").row_text(row)
}

fn knows_shells_go_on(running: &mut Running) {
    let key = open(running);
    act(running, ShellAct::Close(key));
    act(running, ShellAct::Answer(true));
}

#[test]
fn a_shell_opens_in_its_own_window_and_takes_what_you_type() {
    let mut running = Running::with_a_direct_host();
    let key = open(&mut running);
    assert_eq!(status(&running, &key), Some(TerminalStatus::Open));
    assert_eq!(window(&running).number, 1);
    assert_eq!(window(&running).host_name, "Studio Mac");
    let shells = running.computer.host.shells();
    assert_eq!(shells.running(), ["opened-1"]);
    assert_eq!(shells.sizes().last(), Some(&(80, 24)));

    let viewer = Viewer::Shell(key.clone());
    let terminal = running.desktop.terminal_mut(&viewer).expect("終端機");
    terminal.type_text("中文");
    terminal.press(TerminalKey::Enter, PLAIN);
    running.settle();
    running.computer.host.shells().shows("opened-1", "$ ls\r\n");
    running.settle();
    assert_eq!(running.computer.host.shells().typed(), "中文\r");
    assert_eq!(row(&running, &key, 0).trim_end(), "$ ls");
}

#[test]
fn leaving_a_shell_explains_once_that_it_goes_on() {
    let mut running = Running::with_a_direct_host();
    let key = open(&mut running);
    act(&mut running, ShellAct::Close(key.clone()));
    assert_eq!(
        running.state().shell_question,
        Some(ShellQuestion::GoesOn(key.clone()))
    );
    act(&mut running, ShellAct::Answer(false));
    assert_eq!(running.state().shell_windows.len(), 1);
    act(&mut running, ShellAct::Close(key));
    act(&mut running, ShellAct::Answer(true));
    assert!(running.state().shell_windows.is_empty());
    let shells = running.computer.host.shells();
    assert_eq!(shells.running(), ["opened-1"]);
    assert!(shells.attached().is_empty());

    let mut running = running.reopen();
    assert!(running.state().shell_windows.is_empty());
    let key = open(&mut running);
    act(&mut running, ShellAct::Close(key));
    assert_eq!(running.state().shell_question, None);
    assert!(running.state().shell_windows.is_empty());
}

#[test]
fn the_host_page_lists_open_shells_and_brings_them_back() {
    let mut running = Running::with_a_direct_host();
    let host = running.host_id();
    let shells = running.computer.host.shells();
    shells.has_running("later", "2026-12-28T07:00:00Z", "later\r\n");
    shells.has_running("first", "2026-12-28T06:00:00Z", "$ make\r\n");
    running.apply(Action::ShowHostPage(host));
    let listed = running.state().host_shells.shells.clone().expect("清單");
    let numbers: Vec<_> = listed.iter().map(|shell| shell.number).collect();
    assert_eq!(numbers, [1, 2]);
    assert!(listed[0].opened_at < listed[1].opened_at);
    assert!(listed[0].opened_at.is_some());

    act(&mut running, ShellAct::Reattach(listed[0].id.clone()));
    let key = see_last(&mut running);
    assert_eq!(window(&running).number, 1);
    assert_eq!(row(&running, &key, 0).trim_end(), "$ make");
    assert_eq!(running.computer.host.shells().attached(), ["first"]);

    let asked = window(&running).times_asked;
    act(&mut running, ShellAct::Reattach(listed[0].id.clone()));
    assert_eq!(running.state().shell_windows.len(), 1);
    assert_eq!(window(&running).times_asked, asked + 1);
}

#[test]
fn ending_a_shell_asks_first_and_closes_its_window() {
    let mut running = Running::with_a_direct_host();
    let key = open(&mut running);
    act(&mut running, ShellAct::EndIn(key.clone()));
    assert!(matches!(
        running.state().shell_question,
        Some(ShellQuestion::End { number: 1, .. })
    ));
    act(&mut running, ShellAct::Answer(false));
    assert_eq!(running.computer.host.shells().running(), ["opened-1"]);
    act(&mut running, ShellAct::EndIn(key));
    act(&mut running, ShellAct::Answer(true));
    assert!(running.computer.host.shells().running().is_empty());
    assert!(running.state().shell_windows.is_empty());
}

fn ask_to_end_the_only_shell(running: &mut Running) {
    let host = running.host_id();
    let shells = running.computer.host.shells();
    shells.has_running("first", "2026-12-28T06:00:00Z", "");
    running.apply(Action::ShowHostPage(host));
    let shells = running.state().host_shells.shells.clone().expect("清單");
    act(running, ShellAct::End(shells[0].id.clone()));
}

#[test]
fn ending_that_fails_is_told_on_the_host_page() {
    let mut running = Running::with_a_direct_host();
    ask_to_end_the_only_shell(&mut running);
    running.computer.host.goes_offline();
    running.settle();
    act(&mut running, ShellAct::Answer(true));
    assert!(running.state().host_shells.not_ended.is_some());
    act(&mut running, ShellAct::DismissTrouble);
    assert_eq!(running.state().host_shells.not_ended, None);
}

#[test]
fn a_shell_that_was_already_over_counts_as_ended() {
    let mut running = Running::with_a_direct_host();
    ask_to_end_the_only_shell(&mut running);
    running.computer.host.shells().ends("first", "exited");
    act(&mut running, ShellAct::Answer(true));
    assert_eq!(running.state().host_shells.not_ended, None);
    assert_eq!(running.state().host_shells.shells, Some(Vec::new()));
}

#[test]
fn a_shell_says_why_it_is_over_and_another_can_be_opened_there() {
    for (reason, end) in [
        ("exited", TerminalEnd::Exited),
        ("idle", TerminalEnd::Idle),
        ("shutdown", TerminalEnd::HostStopped),
        ("device_revoked", TerminalEnd::DeviceRevoked),
    ] {
        let mut running = Running::with_a_direct_host();
        let key = open(&mut running);
        running.computer.host.shells().shows("opened-1", "bye\r\n");
        running.settle();
        running.computer.host.shells().ends("opened-1", reason);
        running.settle();
        assert_eq!(
            status(&running, &key),
            Some(TerminalStatus::Ended(end)),
            "{reason}"
        );
        assert!(window(&running).is_over());
        assert_eq!(row(&running, &key, 0).trim_end(), "bye");
        act(&mut running, ShellAct::OpenAnotherIn(key.clone()));
        assert_eq!(status(&running, &key), Some(TerminalStatus::Open));
        assert_eq!(running.computer.host.shells().running(), ["opened-2"]);
        act(&mut running, ShellAct::Close(key));
        act(&mut running, ShellAct::Answer(true));
        assert!(running.state().shell_windows.is_empty());
    }
}

#[test]
fn a_lost_line_comes_back_to_the_same_shell() {
    let mut running = Running::with_a_direct_host();
    let key = open(&mut running);
    running
        .computer
        .host
        .shells()
        .shows("opened-1", "$ make\r\n");
    running.settle();
    running.computer.host.goes_offline();
    running.settle();
    assert_ne!(status(&running, &key), Some(TerminalStatus::Open));
    assert_eq!(row(&running, &key, 0).trim_end(), "$ make");
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(status(&running, &key), Some(TerminalStatus::Open));
    assert_eq!(running.computer.host.shells().running(), ["opened-1"]);
    assert_eq!(running.computer.host.shells().attached(), ["opened-1"]);
}

#[test]
fn only_three_shells_fit_on_a_host() {
    let mut running = Running::with_a_direct_host();
    knows_shells_go_on(&mut running);
    open(&mut running);
    open(&mut running);
    act(&mut running, ShellAct::Open);
    assert_eq!(window(&running).barrier, Some(ShellBarrier::TooMany));
    assert_eq!(running.computer.host.shells().running().len(), 3);
}

#[test]
fn a_shell_tells_why_it_cannot_open() {
    let mut running = Running::with_a_direct_host();
    running.computer.host.goes_offline();
    running.settle();
    act(&mut running, ShellAct::Open);
    assert_eq!(window(&running).barrier, Some(ShellBarrier::Offline));

    let running = Running::with_a_direct_host();
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    act(&mut running, ShellAct::Open);
    see_last(&mut running);
    assert_eq!(window(&running).barrier, Some(ShellBarrier::ReadOnly));
    assert!(running.computer.host.shells().running().is_empty());

    let running = Running::with_a_direct_host();
    running.computer.host.shells().is_too_old();
    let mut running = running.reopen();
    act(&mut running, ShellAct::Open);
    see_last(&mut running);
    assert_eq!(window(&running).barrier, Some(ShellBarrier::HostTooOld));
    assert_eq!(running.computer.host.shells().times_listed(), 0);
}

#[test]
fn a_shell_never_goes_through_a_relay() {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let mut running = Running::on(computer);
    running.pair();
    running.computer.host.approve();
    running.wait(3);
    let name = "Studio Mac".into();
    running.apply(Action::FinishAddingHost { name });
    let host = running.host_id();
    running.apply(Action::ShowHostPage(host));
    assert_eq!(
        running.state().host_shells.barrier,
        Some(ShellBarrier::ThroughRelay)
    );
    act(&mut running, ShellAct::Open);
    see_last(&mut running);
    assert_eq!(window(&running).barrier, Some(ShellBarrier::ThroughRelay));
    assert!(running.computer.host.shells().running().is_empty());
}

#[test]
fn pasting_and_scrolling_follow_what_the_program_asks_for() {
    let mut running = Running::with_a_direct_host();
    let key = open(&mut running);
    let viewer = Viewer::Shell(key);
    let terminal = running.desktop.terminal_mut(&viewer).expect("終端機");
    terminal.paste("a\nb");
    running.settle();
    assert_eq!(running.computer.host.shells().typed(), "a\rb");

    let shells = running.computer.host.shells();
    shells.shows("opened-1", "\x1b[?2004h\x1b[?1049h");
    running.settle();
    let terminal = running.desktop.terminal_mut(&viewer).expect("終端機");
    terminal.paste("c");
    terminal.wheel(1, START);
    running.settle();
    assert_eq!(
        running.computer.host.shells().typed(),
        "a\rb\x1b[200~c\x1b[201~\x1b[A"
    );
}

#[test]
fn removing_a_host_closes_its_shell_windows() {
    let mut running = Running::with_a_direct_host();
    open(&mut running);
    let host = running.host_id();
    running.apply(Action::RemoveHost(host));
    assert!(running.state().shell_windows.is_empty());
}

#[test]
fn a_shell_that_ends_while_the_list_is_read_leaves_the_list() {
    let mut running = Running::with_a_direct_host();
    let key = open(&mut running);
    running.apply(Action::ShowHostPage(running.host_id()));
    let host = running.computer.host.clone();
    let before = host.shells().times_listed();
    host.holds("shell.list");
    running.apply(Action::ReloadHost(running.host_id()));
    host.shells().ends("opened-1", "exited");
    running.settle();
    assert!(
        running
            .state()
            .shell_window(&key)
            .is_some_and(ShellWindow::is_over)
    );
    host.answers_again("shell.list");
    running.settle();
    assert_eq!(host.shells().times_listed(), before + 2);
}
