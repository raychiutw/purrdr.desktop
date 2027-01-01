mod support;

use gpui_kit::TestAppContext;
use purrdr_desktop::System;
use purrdr_desktop_testing::{Computer, FakeRelease};
use support::{Notices, Screen, add_host, check_for_updates};

const CRASHED: &str = "Purrdr Closed Unexpectedly";
const OFFER: &str = "Version 0.2.0 Is Available";

fn after_a_crash() -> Computer {
    let computer = Computer::new();
    std::mem::forget(computer.open("en-US"));
    computer
}

fn choose_place(screen: &mut Screen, file: &str) -> std::path::PathBuf {
    let file = screen.computer.folder().join(file);
    let chosen = file.clone();
    let main = screen.main;
    screen.click(main, "choose-log-place");
    screen.cx.simulate_new_path_selection(|_| Some(chosen));
    screen.settle();
    file
}

fn told(screen: &mut Screen) -> String {
    let main = screen.main;
    let told = screen.find(main, "log-export");
    let label = told.label().unwrap_or_default().to_owned();
    let told = told.bounds();
    for next in ["choose-log-place", "reveal-log"] {
        if screen.has(main, next) {
            let next = screen.find(main, next).bounds();
            assert!(told.right() <= next.left(), "{told:?} {next:?}");
        }
    }
    label
}

#[gpui_kit::test]
fn an_unexpected_close_is_told_before_a_new_version(cx: &mut TestAppContext) {
    let computer = after_a_crash();
    computer.github.publishes([FakeRelease::new("0.2.0")]);
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    assert_eq!(screen.times_read(main, CRASHED), 1);
    assert_eq!(screen.times_read(main, OFFER), 0);
    screen.click(main, "dismiss-unexpected-close");
    assert_eq!(screen.times_read(main, CRASHED), 0);
    assert_eq!(screen.times_read(main, OFFER), 1);
}

#[gpui_kit::test]
fn the_log_is_saved_where_i_choose(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(after_a_crash(), cx);
    let main = screen.main;
    add_host(&mut screen, "Studio Mac");
    screen.click(main, "save-log");
    for text in [
        "Purrdr and system versions",
        "Number of hosts",
        "Chats and terminal content",
        "Accounts, keys, and tokens",
    ] {
        assert!(screen.shows(main, text), "{text}");
    }
    choose_place(&mut screen, "missing/log.jsonl");
    assert_eq!(
        told(&mut screen),
        "The Diagnostic Log Wasn’t Saved. You can’t write to that folder. Choose another place and try again."
    );
    let file = choose_place(&mut screen, "log.jsonl");
    assert_eq!(told(&mut screen), "The diagnostic log was saved. log.jsonl");
    assert!(file.exists());
    screen.find(main, "reveal-log");
    screen.click(main, "close-log-export");
    screen.settle();
    assert!(!screen.has(main, "log-export"));
    assert_eq!(screen.times_read(main, CRASHED), 0);
}

#[gpui_kit::test]
fn the_help_menu_exports_the_log_at_any_time(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.choose("Export Diagnostic Log…");
    screen.settle();
    let main = screen.main;
    screen.find(main, "choose-log-place");
    screen.press("escape");
    screen.settle();
    assert!(!screen.has(main, "choose-log-place"));
}

#[gpui_kit::test]
fn the_log_is_exported_after_every_window_is_closed(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let main = screen.main;
    screen.step(main, |window, _| window.remove_window());
    assert!(!screen.cx.windows().contains(&main));
    screen.choose("Export Diagnostic Log…");
    screen.settle();
    let main = screen.cx.windows()[0];
    screen.find(main, "choose-log-place");
}

fn is_told_after(system: System, ends: impl FnOnce(&mut Screen), cx: &mut TestAppContext) -> bool {
    let mut screen = Screen::open_as(system, cx);
    add_host(&mut screen, "Studio Mac");
    ends(&mut screen);
    let next = screen.computer.open("en-US");
    next.state().diagnostics.closed_unexpectedly
}

fn signs_out(screen: &mut Screen) {
    screen.cx.update(|cx| cx.shutdown());
}

#[gpui_kit::test]
fn signing_out_of_a_mac_is_not_unexpected(cx: &mut TestAppContext) {
    assert!(!is_told_after(System::Mac, signs_out, cx));
}

#[gpui_kit::test]
fn signing_out_of_windows_is_not_unexpected(cx: &mut TestAppContext) {
    assert!(!is_told_after(System::Windows, signs_out, cx));
}

#[gpui_kit::test]
fn signing_out_of_linux_is_not_unexpected(cx: &mut TestAppContext) {
    assert!(!is_told_after(System::Linux, signs_out, cx));
}

#[gpui_kit::test]
fn being_stopped_without_a_warning_is_unexpected(cx: &mut TestAppContext) {
    assert!(is_told_after(System::CURRENT, |_| {}, cx));
}

#[cfg(target_os = "linux")]
#[gpui_kit::test]
fn the_system_asking_linux_to_end_it_quits(cx: &mut TestAppContext) {
    use std::time::{Duration, Instant};

    let mut screen = Screen::open_as(System::Linux, cx);
    screen.cx.update(purrdr_desktop::quit_when_asked);
    signal_hook::low_level::raise(signal_hook::consts::SIGTERM).expect("送出結束的要求");
    let started = Instant::now();
    while screen.tray.look().is_some() {
        assert!(started.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
        screen.settle();
    }
}

fn is_told_of_the_new_version_first(system: System, cx: &mut TestAppContext) {
    let computer = after_a_crash();
    computer.github.publishes([FakeRelease::new("0.2.0")]);
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    let main = screen.main;
    assert_eq!(screen.times_read(main, OFFER), 0);
    check_for_updates(&mut screen);
    assert_eq!(screen.times_read(main, OFFER), 1);
    screen.click(main, "put-off-new-version");
    assert_eq!(screen.times_read(main, OFFER), 0);
    assert_eq!(screen.times_read(main, CRASHED), 1);
}

#[gpui_kit::test]
fn a_new_version_i_asked_about_is_told_before_an_unexpected_close(cx: &mut TestAppContext) {
    is_told_of_the_new_version_first(System::Mac, cx);
}

#[gpui_kit::test]
fn windows_tells_of_the_new_version_i_asked_about_first(cx: &mut TestAppContext) {
    is_told_of_the_new_version_first(System::Windows, cx);
}

#[gpui_kit::test]
fn linux_tells_of_the_new_version_i_asked_about_first(cx: &mut TestAppContext) {
    is_told_of_the_new_version_first(System::Linux, cx);
}
