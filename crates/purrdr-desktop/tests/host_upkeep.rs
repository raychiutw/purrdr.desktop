use crate::support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext, px};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeChat, Herdr};
use serde_json::json;
use support::{Notices, Screen, add_host, open_host_page, strike};

const UPDATE: &str = "host_service.update";

fn with_its_page(system: System, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = Screen::open_as(system, cx);
    add_host(&mut screen, "Studio Mac");
    screen.computer.host.upkeep().latest_is("0.31.0");
    let settings = open_host_page(&mut screen);
    (screen, settings)
}

fn wait(screen: &mut Screen, seconds: u64) {
    screen.computer.wait(Duration::from_secs(seconds));
    screen.settle();
}

fn with_herdr(herdr: Herdr, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, "Studio Mac");
    screen.computer.host.herdr(herdr);
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    let settings = open_host_page(&mut screen);
    (screen, settings)
}

fn updates_the_host(system: System, cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(system, cx);
    let studio = screen.computer.host.clone();
    studio.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    screen.settle();
    let door = screen.find(settings, "open-host-service");
    let expected = "Host Service, 0.30.0 · Update available";
    assert_eq!(door.label(), Some(expected));
    screen.click(settings, "open-host-service");
    assert_eq!(
        screen.find(settings, "host-name").label(),
        Some("Host Service")
    );
    assert_eq!(
        screen.find(settings, "leave-host").label(),
        Some("Back to Studio Mac")
    );
    assert!(screen.shows(settings, "Version, 0.30.0"));
    assert!(screen.shows(settings, "Latest Version, 0.31.0"));

    screen.click(settings, "update-host-service");
    assert!(screen.is_asked(settings, "Update the Host Service?"));
    let told = "Agents working now: 1. Updating restarts the host service and may interrupt them. The connection drops for a moment, then Purrdr reconnects and checks the result.";
    assert!(screen.is_asked(settings, told));
    match screen.panels.question() {
        Some(asked) => {
            let rows = [("Refund retries".to_owned(), "Claude Code".to_owned())];
            assert_eq!(asked.list.expect("工作中的 Agent").rows, rows);
        }
        None => assert!(screen.shows(settings, "Refund retries, Claude Code")),
    }
    assert_eq!(studio.upkeep().times_asked(UPDATE), 0);
    screen.answer(settings, true);
    assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
    assert!(screen.shows(settings, "Updating to 0.31.0…"));
    assert!(screen.shows(settings, "The host starts updating, Done"));
    assert!(screen.shows(settings, "Check the version, Not started"));

    studio.goes_offline();
    screen.settle();
    assert!(screen.shows(
        settings,
        "Reconnecting… Once connected, the version is checked. The update isn’t sent again."
    ));
    studio.is_version("0.31.0");
    studio.upkeep().is_updating(Some(false));
    studio.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    assert!(screen.shows(settings, "Host service updated to 0.31.0."));
    assert!(screen.shows(settings, "Latest Version, Up to date"));
    assert!(!screen.has(settings, "update-host-service"));
    screen.click(settings, "leave-host");
    assert!(screen.shows(settings, "Host Service, 0.31.0"));
    assert_eq!(
        screen.find(settings, "host-name").label(),
        Some("Studio Mac")
    );
}

#[gpui_kit::test]
fn the_host_is_updated_from_its_page_on_a_mac(cx: &mut TestAppContext) {
    updates_the_host(System::Mac, cx);
}

#[gpui_kit::test]
fn the_host_is_updated_from_its_page_on_windows(cx: &mut TestAppContext) {
    updates_the_host(System::Windows, cx);
}

fn tab_to(screen: &mut Screen, window: AnyWindowHandle, id: &'static str) {
    for _ in 0..40 {
        if screen.find(window, id).focused() == Some(true) {
            return;
        }
        screen.press("tab");
    }
    panic!("Tab 到不了 {id}");
}

#[gpui_kit::test]
fn the_pages_of_a_host_are_walked_with_the_keyboard(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    tab_to(&mut screen, settings, "open-host-service");
    strike(&mut screen, "enter");
    assert!(screen.shows(settings, "Version, 0.30.0"));
    tab_to(&mut screen, settings, "update-host-service");
    tab_to(&mut screen, settings, "leave-host");
    strike(&mut screen, "enter");
    assert!(screen.has(settings, "open-host-service"));
}

#[gpui_kit::test]
fn the_channel_and_automatic_updates_wait_for_the_host(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    let studio = screen.computer.host.clone();
    screen.click(settings, "open-host-service");
    studio.upkeep().holds("host_service.set_auto_update");
    screen.click(settings, "update-automatically");
    assert!(screen.shows(settings, "Waiting for the host"));
    let switch = screen.find(settings, "update-automatically");
    assert_eq!(switch.disabled(), Some(true));
    assert_eq!(
        screen.find(settings, "update-host-service").disabled(),
        Some(true)
    );
    studio.upkeep().answers();
    screen.settle();
    assert!(!studio.upkeep().updates_itself());
    assert!(!screen.shows(settings, "Waiting for the host"));

    screen.click(settings, "update-channel");
    screen.pick(settings, "Beta");
    assert!(screen.is_asked(settings, "Join Beta?"));
    assert_eq!(studio.upkeep().channel(), "stable");
    screen.answer(settings, true);
    assert_eq!(studio.upkeep().channel(), "beta");
    let channel = screen.find(settings, "update-channel");
    assert_eq!(channel.label(), Some("Update Channel: Beta"));
}

#[gpui_kit::test]
fn what_went_wrong_is_told_with_what_to_do_next(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    let studio = screen.computer.host.clone();
    screen.click(settings, "open-host-service");
    studio.refuses(UPDATE, "update_failed");
    screen.click(settings, "update-host-service");
    screen.answer(settings, true);
    assert!(screen.shows(
        settings,
        "The host couldn’t start the update. Make sure the host is online, then try again."
    ));
    studio.accepts(UPDATE);
    let again = screen.find(settings, "try-updating-again");
    assert_eq!(again.label(), Some("Try Again…"));
    screen.click(settings, "update-host-service");
    screen.answer(settings, true);
    let why = "update failed: no space left";
    studio.upkeep().last_update_was("2026-12-30T01:00:00Z", why);
    studio.upkeep().is_updating(Some(false));
    wait(&mut screen, 3);
    assert!(screen.shows(settings, "The host service wasn’t updated. The host says: update failed: no space left\nMake sure the host is online, then try again."));
}

#[gpui_kit::test]
fn the_steps_of_an_update_are_below_what_it_is_doing(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    screen.click(settings, "open-host-service");
    screen.click(settings, "update-host-service");
    screen.answer(settings, true);
    let doing = screen
        .find(settings, "outcome Updating to 0.31.0…")
        .bounds();
    let steps = screen.find(settings, "steps").bounds();
    assert!(
        steps.top() - doing.bottom() > px(16.),
        "{doing:?} {steps:?}"
    );
}

#[gpui_kit::test]
fn a_newest_version_that_was_not_found_is_looked_up_again(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.upkeep().cannot_look_up_latest("no network");
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-host-service");
    assert!(screen.shows(settings, "Latest Version, Couldn’t check"));
    let again = screen.find(settings, "check-host-again");
    assert_eq!(again.label(), Some("Try Again"));
}

#[gpui_kit::test]
fn a_read_only_device_sees_the_version_and_why_it_cannot_change_it(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    computer.host.upkeep().latest_is("0.31.0");
    computer.host.herdr(Herdr::NotRunning);
    let mut screen = Screen::open_with(computer, System::CURRENT, Notices::default(), cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    assert!(screen.shows(
        settings,
        "Host Service, 0.30.0 · Update available, You can look, not update"
    ));
    screen.click(settings, "open-host-service");
    assert!(screen.shows(settings, "Latest Version, 0.31.0"));
    assert!(!screen.has(settings, "update-host-service"));
    let why = "This computer is paired read-only and can’t update the host service or change automatic updates.";
    assert!(screen.shows(settings, why));
    assert!(!screen.shows(settings, "Read-Only Device"));
    for id in ["update-automatically", "update-channel"] {
        assert_eq!(screen.find(settings, id).disabled(), Some(true), "{id}");
    }
    screen.click(settings, "leave-host");
    screen.click(settings, "open-herdr");
    assert!(screen.shows(settings, "Status, Not running"));
    assert!(!screen.has(settings, "set-up-herdr"));
    let why = "This computer is paired read-only and can’t change this host.";
    assert!(screen.shows(settings, why));
}

#[gpui_kit::test]
fn a_host_that_is_too_old_shows_the_command_to_run_there(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.is_version("0.6.0");
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-host-service");
    assert!(screen.shows(settings, "purrdr update"));
    assert!(screen.has(settings, "update-host-command"));
    assert!(screen.shows(
        settings,
        "Update It Once on the Host To be managed from Purrdr, the host service needs 0.6.1 or later (this host has 0.6.0). Run this on the host:"
    ));
}

#[gpui_kit::test]
fn an_offline_host_shows_what_it_was_last_time(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    let door = screen.find(settings, "open-host-service");
    assert_eq!(door.label(), Some("Host Service, Was 0.30.0"));
    assert_eq!(door.disabled(), Some(true));
}

#[gpui_kit::test]
fn herdr_is_installed_after_agreeing_to_what_it_changes(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_herdr(Herdr::NotInstalled, cx);
    let studio = screen.computer.host.clone();
    let door = screen.find(settings, "open-herdr");
    assert_eq!(door.label(), Some("herdr, Not installed"));
    screen.click(settings, "open-herdr");
    screen.click(settings, "set-up-herdr");
    assert!(screen.is_asked(settings, "Install herdr on Studio Mac?"));
    screen.answer(settings, false);
    assert_eq!(studio.upkeep().times_asked("herdr.setup"), 0);
    screen.click(settings, "set-up-herdr");
    screen.answer(settings, true);
    assert_eq!(studio.upkeep().times_asked("herdr.setup"), 1);
    assert!(screen.shows(
        settings,
        "Installing herdr on Studio Mac… It starts by itself when it’s done, and this page updates."
    ));
    screen.click(settings, "leave-host");
    screen.click(settings, "leave-host");
    screen.click(settings, ("show-host", 0_usize));
    let door = screen.find(settings, "open-herdr");
    assert_eq!(door.label(), Some("herdr, Setting up…"));
    screen.click(settings, "open-herdr");
    studio.upkeep().setup_is(json!({
        "phase": "failed", "failure": "permission", "detail": "permission denied",
    }));
    wait(&mut screen, 2);
    assert!(screen.shows(settings, "herdr wasn’t installed. The host doesn’t have permission to write there.\nThe host says: permission denied"));
    let unix = screen.find(settings, "install-herdr-command");
    assert_eq!(unix.label(), Some("Copy the command for macOS or Linux"));
    let windows = screen.find(settings, "install-herdr-on-windows-command");
    let name = "Copy the command for Windows (PowerShell)";
    assert_eq!(windows.label(), Some(name));
    assert!(screen.has(settings, "set-up-herdr"));
    studio.upkeep().setup_is(json!({"phase": "done"}));
    studio.herdr(Herdr::Running);
    wait(&mut screen, 5);
    assert!(screen.shows(settings, "Status, Running"));
    assert!(!screen.has(settings, "set-up-herdr"));
}

#[gpui_kit::test]
fn a_host_that_cannot_start_herdr_shows_the_command(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.upkeep().lacks(["herdr_setup"]);
    computer.host.herdr(Herdr::NotRunning);
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-herdr");
    assert!(screen.has(settings, "start-herdr-command"));
    assert!(!screen.has(settings, "set-up-herdr"));
}

fn updates_herdr(system: System, cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(system, cx);
    add_host(&mut screen, "Studio Mac");
    let studio = screen.computer.host.clone();
    studio.upkeep().newest_herdr_is(Some("0.10.1"));
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-herdr");
    assert!(screen.shows(settings, "Version, 0.9.5"));
    assert!(screen.shows(settings, "Latest Version, 0.10.1"));
    screen.click(settings, "update-herdr");
    assert!(screen.is_asked(settings, "Update herdr?"));
    assert!(screen.is_asked(settings, "Purrdr updates herdr on this host from 0.9.5 to 0.10.1. Updating doesn’t interrupt agents, but herdr has to restart to use the new version, and that interrupts the agents running in it."));
    assert_eq!(studio.upkeep().times_asked("herdr.update"), 0);
    screen.answer(settings, true);
    assert!(screen.shows(settings, "Updating herdr on Studio Mac…"));
    assert!(!screen.has(settings, "update-herdr"));
    studio.upkeep().herdr_was_updated("0.10.1");
    wait(&mut screen, 2);
    assert!(screen.shows(settings, "herdr was updated. Restart herdr on the host, then check again. Restarting interrupts the agents running in it."));
    assert!(screen.shows(settings, "Latest Version, Up to date"));
    studio.upkeep().herdr_restarts();
    screen.click(settings, "check-host-again");
    assert!(screen.shows(settings, "herdr was updated."));
    assert!(!screen.has(settings, "check-host-again"));
}

#[gpui_kit::test]
fn herdr_is_updated_from_its_page_on_a_mac(cx: &mut TestAppContext) {
    updates_herdr(System::Mac, cx);
}

#[gpui_kit::test]
fn herdr_is_updated_from_its_page_on_windows(cx: &mut TestAppContext) {
    updates_herdr(System::Windows, cx);
}

#[gpui_kit::test]
fn a_herdr_that_is_too_old_is_updated_from_what_says_so(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, "Studio Mac");
    let studio = screen.computer.host.clone();
    studio.upkeep().herdr_is_too_old("0.8.2");
    studio.upkeep().newest_herdr_is(Some("0.10.1"));
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-herdr");
    assert!(screen.shows(settings, "herdr 0.8.2 Is Too Old Purrdr needs 0.9.0 or later. Chats on this host don’t show until you update."));
    screen.click(settings, "update-herdr");
    screen.answer(settings, true);
    studio.upkeep().herdr_update_is(json!({
        "phase": "failed", "failure": "permission", "detail": "permission denied",
        "command": "sudo herdr update",
    }));
    wait(&mut screen, 2);
    assert!(screen.shows(settings, "Couldn’t update herdr. The host doesn’t have permission to write there.\nThe host says: permission denied"));
    assert!(screen.shows(settings, "sudo herdr update"));
    let again = screen.find(settings, "update-herdr");
    assert_eq!(again.label(), Some("Try Again…"));
}

#[gpui_kit::test]
fn a_herdr_from_a_package_manager_shows_the_command_instead(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, "Studio Mac");
    let studio = screen.computer.host.clone();
    studio.upkeep().newest_herdr_is(Some("0.10.1"));
    let way = json!({"method": "homebrew", "command": "brew upgrade herdr"});
    studio.upkeep().updates_herdr_by(way);
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-herdr");
    assert!(screen.shows(settings, "Latest Version, 0.10.1"));
    assert!(screen.shows(settings, "brew upgrade herdr"));
    assert!(screen.has(settings, "update-herdr-command"));
    assert!(!screen.has(settings, "update-herdr"));
}

#[gpui_kit::test]
fn a_herdr_the_host_cannot_update_shows_the_usual_command(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.upkeep().lacks(["herdr_update"]);
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-herdr");
    assert!(screen.shows(settings, "herdr update"));
    assert!(screen.shows(settings, "Purrdr shows the agents that run in herdr 0.9.0 or later. This page only affects chats started in herdr, not chats in Orca."));
    assert!(screen.shows(settings, "Update herdr on the Host Update the host service to update herdr from here.\nRun this on Studio Mac:"));
}

#[gpui_kit::test]
fn both_pages_are_written_in_chinese_too(cx: &mut TestAppContext) {
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    let mut screen = Screen::open_after(Some(chinese), cx);
    add_host(&mut screen, "Studio Mac");
    screen.computer.host.upkeep().latest_is("0.31.0");
    let settings = open_host_page(&mut screen);
    assert!(screen.shows(settings, "主機服務, 0.30.0 · 有新版"));
    screen.click(settings, "open-host-service");
    assert_eq!(
        screen.find(settings, "leave-host").label(),
        Some("返回：Studio Mac")
    );
    screen.click(settings, "leave-host");
    screen.click(settings, "open-herdr");
    assert!(screen.shows(settings, "狀態, 執行中"));
    assert!(screen.shows(settings, "最新版本, 已是最新版"));
}
