use crate::support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_testing::{Certificate, Computer};
use support::{Notices, Screen, names_host, open_host_page, pair};

fn with_a_host(system: System, computer: Computer, cx: &mut TestAppContext) -> Screen<'_> {
    computer.host.identifies_as("studio");
    computer
        .host
        .answers_at("https://192.0.2.20:47821", Certificate::SelfSigned);
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    screen.resize(1080.);
    pair(&mut screen);
    screen.computer.host.approve();
    screen.computer.wait(Duration::from_secs(3));
    screen.settle();
    names_host(&mut screen, "Studio Mac");
    screen
}

fn shells_page(screen: &mut Screen) -> AnyWindowHandle {
    let settings = open_host_page(screen);
    screen.click(settings, "open-shells");
    settings
}

fn open_shell(screen: &mut Screen, settings: AnyWindowHandle) -> AnyWindowHandle {
    let known = screen.cx.windows();
    screen.click(settings, "open-shell");
    screen.opened_since(&known).expect("Shell 視窗")
}

fn a_shell_takes_what_is_typed_and_goes_on(system: System, cx: &mut TestAppContext) {
    let mut screen = with_a_host(system, Computer::new(), cx);
    let host = screen.computer.host.clone();
    let settings = shells_page(&mut screen);
    let shell = open_shell(&mut screen, settings);
    assert_eq!(
        screen.title_of(shell).as_deref(),
        Some("Shell 1 — Studio Mac")
    );
    assert_eq!(host.shells().attached(), ["opened-1"]);
    screen.write_in(shell, "ls");
    screen.press_in(shell, "enter");
    assert_eq!(host.shells().typed(), "ls\r");

    screen.close(shell);
    assert!(screen.is_open(shell));
    assert!(screen.is_asked(shell, "The Shell Keeps Running on the Host"));
    screen.answer(shell, true);
    assert!(!screen.is_open(shell));
    assert_eq!(host.shells().running(), ["opened-1"]);
    assert!(host.shells().attached().is_empty());

    let known = screen.cx.windows();
    screen.click(settings, ("show-shell", 0_usize));
    let shell = screen.opened_since(&known).expect("Shell 視窗");
    assert_eq!(host.shells().attached(), ["opened-1"]);
    screen.close(shell);
    assert!(!screen.is_open(shell), "只說明一次");
}

#[gpui_kit::test]
fn a_shell_takes_what_is_typed_and_goes_on_on_a_mac(cx: &mut TestAppContext) {
    a_shell_takes_what_is_typed_and_goes_on(System::Mac, cx);
}

#[gpui_kit::test]
fn a_shell_takes_what_is_typed_and_goes_on_on_windows(cx: &mut TestAppContext) {
    a_shell_takes_what_is_typed_and_goes_on(System::Windows, cx);
}

fn ending_asks_first(system: System, cx: &mut TestAppContext) {
    let mut screen = with_a_host(system, Computer::new(), cx);
    let host = screen.computer.host.clone();
    let settings = shells_page(&mut screen);
    let shell = open_shell(&mut screen, settings);
    screen.click(shell, "end-shell");
    assert!(screen.is_asked(shell, "End “Shell 1”?"));
    screen.answer(shell, false);
    assert_eq!(host.shells().running(), ["opened-1"]);
    screen.click(shell, "end-shell");
    screen.answer(shell, true);
    assert!(host.shells().running().is_empty());
    assert!(!screen.is_open(shell));
    assert!(screen.is_open(settings));
}

#[gpui_kit::test]
fn ending_asks_first_on_a_mac(cx: &mut TestAppContext) {
    ending_asks_first(System::Mac, cx);
}

#[gpui_kit::test]
fn ending_asks_first_on_windows(cx: &mut TestAppContext) {
    ending_asks_first(System::Windows, cx);
}

#[gpui_kit::test]
fn a_shell_can_be_ended_from_the_host_page(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let running = computer.host.clone();
    running
        .shells()
        .has_running("first", "2026-12-28T06:00:00Z", "$ make\r\n");
    let mut screen = with_a_host(System::Mac, computer, cx);
    let settings = shells_page(&mut screen);
    screen.click(settings, ("end-shell", 0_usize));
    assert!(screen.is_asked(settings, "End “Shell 1”?"));
    screen.answer(settings, true);
    assert!(running.shells().running().is_empty());
    assert!(screen.shows(settings, "No shells are open."));
}

#[gpui_kit::test]
fn the_reason_a_shell_ended_is_told(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, Computer::new(), cx);
    let host = screen.computer.host.clone();
    let settings = shells_page(&mut screen);
    let shell = open_shell(&mut screen, settings);
    host.shells().ends("opened-1", "idle");
    screen.settle();
    assert!(screen.shows(
        shell,
        "The host ended this shell because no one used it for a day."
    ));
    screen.close(shell);
    assert!(!screen.is_open(shell));
}

#[gpui_kit::test]
fn a_fourth_shell_is_told_there_are_three(cx: &mut TestAppContext) {
    let computer = Computer::new();
    for id in ["one", "two", "three"] {
        let shells = computer.host.shells();
        shells.has_running(id, "2026-12-28T06:00:00Z", "");
    }
    let mut screen = with_a_host(System::Mac, computer, cx);
    let known = screen.cx.windows();
    screen.choose_in("Open Login Shell", "Studio Mac");
    let shell = screen.opened_since(&known).expect("Shell 視窗");
    assert!(screen.is_asked(shell, "3 Shells Are Already Open"));
    screen.answer(shell, false);
    assert!(!screen.is_open(shell));
}

#[gpui_kit::test]
fn a_read_only_pairing_is_told_why_it_has_no_shell(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let mut screen = with_a_host(System::Mac, computer, cx);
    let known = screen.cx.windows();
    screen.choose_in("Open Login Shell", "Studio Mac");
    let shell = screen.opened_since(&known).expect("Shell 視窗");
    assert!(screen.shows(
        shell,
        "This Computer Is Paired as Read-Only and Can’t Use the Login Shell"
    ));
}

#[gpui_kit::test]
fn an_old_host_is_told_to_update_for_shells(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.shells().is_too_old();
    computer.host.is_version("0.22.0");
    let mut screen = with_a_host(System::Mac, computer, cx);
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-shells");
    assert!(screen.shows(settings, "Update the Host Service to Use the Login Shell"));
    let told = "The host service on Studio Mac is 0.22.0. This needs 0.23.0 or later.";
    assert!(screen.shows(settings, told));
}

#[gpui_kit::test]
fn a_screen_reader_reads_the_shell(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Linux, Computer::new(), cx);
    let host = screen.computer.host.clone();
    let settings = shells_page(&mut screen);
    let shell = open_shell(&mut screen, settings);
    host.shells().shows("opened-1", "\x1b[2J\x1b[1;1Huptime");
    screen.settle();
    let read = screen.lines_read_in(shell, "Terminal screen");
    assert_eq!(read[0], "uptime");
}
