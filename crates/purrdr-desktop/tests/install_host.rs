use crate::support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, Installing, Removing, ServiceSetup};
use support::{ADD_HOST, Notices, Screen, add_host_keys, open_host_page, type_text};

const STUDIO: &str = "me@studio.example";
const LONG_ENOUGH: Duration = Duration::from_secs(200);

fn reachable() -> Computer {
    let computer = Computer::new();
    can_reach(&computer);
    computer
}

fn can_reach(computer: &Computer) {
    computer.host.identifies_as("studio");
    computer.ssh().leads_to(STUDIO, &computer.host);
}

fn join(screen: &mut Screen) {
    let main = screen.main;
    screen.press(ADD_HOST);
    screen.click(main, "use-ssh");
    type_text(screen, STUDIO);
    screen.press("enter");
}

fn offered(cx: &mut TestAppContext) -> Screen<'_> {
    let computer = reachable();
    computer.ssh().setup().is_missing();
    let mut screen = Screen::open_on(computer, cx);
    join(&mut screen);
    screen
}

fn service<'a>(screen: &'a Screen) -> &'a ServiceSetup {
    screen.computer.ssh().setup()
}

fn wait(screen: &mut Screen) {
    screen.computer.wait(LONG_ENOUGH);
    screen.settle();
}

#[gpui_kit::test]
fn what_changes_is_listed_before_installing(cx: &mut TestAppContext) {
    let mut screen = offered(cx);
    let main = screen.main;
    assert!(screen.shows(main, "Install the Host Service"));
    assert!(screen.shows(main, "You’re signed in to me@studio.example over SSH, but it doesn’t have the host service. Purrdr can install it for you. This is what changes:"));
    for change in [
        "Install the host service in ~/.purrdr/host-service, For this account only. No administrator access needed",
        "Add the purrdr command, Adds its location to your shell settings",
        "Start it when you sign in, Adds a login item so it comes back after a restart",
        "Turn on automatic updates, You can turn this off later on the host page",
        "Add a herdr shortcut, Opens the pairing screen from herdr",
    ] {
        assert!(screen.shows(main, change), "{change}");
    }
    screen.press("enter");
    assert_eq!(service(&screen).times_installed(), 0);
    screen.click(main, "cancel-adding-host");
    assert_eq!(service(&screen).times_installed(), 0);
}

#[gpui_kit::test]
fn the_host_is_installed_and_added_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = offered(cx);
    let main = screen.main;
    service(&screen).takes_long(true);
    for _ in 0..40 {
        if screen.find(main, "install-host-service").focused() == Some(true) {
            break;
        }
        screen.press("tab");
    }
    let install = screen.find(main, "install-host-service");
    assert_eq!(install.focused(), Some(true));
    support::strike(&mut screen, "enter");
    assert!(screen.shows(main, "Installing the Host Service…"));
    assert!(screen.shows(main, "Look at the host, Done"));
    assert!(screen.shows(main, "Download, verify, and install, In progress"));
    assert!(screen.shows(main, "Make sure it started, Not started"));
    service(&screen).takes_long(false);
    screen.settle();
    assert!(screen.shows(main, "The Host Service Is Installed"));
    screen.click(main, "add-installed-host");
    assert!(screen.shows(main, "Host Added"));
}

#[gpui_kit::test]
fn each_way_it_can_stop_says_what_to_do_next(cx: &mut TestAppContext) {
    let mut screen = offered(cx);
    let main = screen.main;
    service(&screen).installing(Installing::Says("download failed: offline"));
    screen.click(main, "install-host-service");
    for (next, title, told) in [
        (
            Installing::Fails("disk", "no space left"),
            "Not Installed",
            "The host couldn’t download the installer, and nothing on it was changed. Make sure it’s online, then try again.",
        ),
        (
            Installing::DoesNotStart,
            "Not Installed",
            "The host says: no space left",
        ),
    ] {
        wait(&mut screen);
        assert!(screen.shows(main, title), "{title}");
        assert!(screen.shows(main, told), "{told}");
        service(&screen).installing(next);
        screen.click(main, "try-install-again");
    }
    wait(&mut screen);
    assert!(screen.shows(main, "The Host Service Didn’t Start"));
    assert!(screen.shows(main, "purrdr install --yes"));
    assert!(!screen.has(main, "try-install-again"));
    service(&screen).starts();
    screen.click(main, "check-install");
    assert!(screen.shows(main, "The Host Service Is Installed"));
}

#[gpui_kit::test]
fn a_host_purrdr_cannot_install_on_points_to_the_guide(cx: &mut TestAppContext) {
    let mut screen = offered(cx);
    let main = screen.main;
    service(&screen).installing(Installing::Says("unsupported system: FreeBSD"));
    screen.click(main, "install-host-service");
    assert!(screen.shows(main, "Can’t Install on This Host"));
    assert!(!screen.has(main, "try-install-again"));
    screen.click(main, "install-guide");
    let opened = screen.cx.opened_url();
    let guide = "https://github.com/raychiutw/purrdr.host#readme";
    assert_eq!(opened.as_deref(), Some(guide));
}

#[gpui_kit::test]
fn an_unknown_result_is_checked_and_not_installed_again(cx: &mut TestAppContext) {
    let mut screen = offered(cx);
    let main = screen.main;
    service(&screen).installing(Installing::LeavesNoWayBack);
    screen.click(main, "install-host-service");
    screen.computer.wait(Duration::from_secs(10));
    screen.settle();
    assert!(screen.shows(
        main,
        "SSH dropped. Purrdr is looking at the host for the result and won’t install again."
    ));
    wait(&mut screen);
    assert!(screen.shows(main, "Not Sure It Was Installed"));
    service(&screen).is_back();
    service(&screen).is_there();
    screen.click(main, "check-install");
    assert!(screen.shows(main, "The Host Service Is Installed"));
    assert_eq!(service(&screen).times_installed(), 1);
}

#[gpui_kit::test]
fn stopping_says_the_host_may_go_on(cx: &mut TestAppContext) {
    let mut screen = offered(cx);
    let main = screen.main;
    service(&screen).takes_long(true);
    screen.click(main, "install-host-service");
    screen.click(main, "stop-waiting-for-install");
    assert!(screen.shows(main, "Purrdr Stopped Waiting"));
    assert!(screen.shows(main, "The host may still finish installing. Check Again only looks at the host and doesn’t install again."));
}

fn only_shows_a_command(system: System, place: &str, command: &str, cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(system, cx);
    let main = screen.main;
    screen.press(add_host_keys(system));
    assert!(screen.shows(main, "This Computer"));
    assert!(screen.shows(main, command));
    let told = format!(
        "The host service isn’t installed on this computer yet. Paste this command {place} Purrdr doesn’t run it for you. When it’s done, choose Check Again."
    );
    assert!(screen.shows(main, &told), "{told}");
    assert!(screen.has(main, "install-guide"));
    let host = screen.computer.host.clone();
    screen.computer.here().runs(&host);
    screen.click(main, "look-for-this-computer");
    assert!(screen.has(main, "join-this-computer"));
    assert!(!screen.shows(main, command));
}

#[gpui_kit::test]
fn this_computer_only_shows_a_command_to_copy_on_a_mac(cx: &mut TestAppContext) {
    let command = "curl -fsSL https://github.com/raychiutw/purrdr.host/releases/latest/download/install.sh | sh";
    only_shows_a_command(System::Mac, "in Terminal.", command, cx);
}

#[gpui_kit::test]
fn this_computer_only_shows_a_command_to_copy_on_windows(cx: &mut TestAppContext) {
    let command =
        "irm https://github.com/raychiutw/purrdr.host/releases/latest/download/install.ps1 | iex";
    only_shows_a_command(System::Windows, "in PowerShell.", command, cx);
}

#[gpui_kit::test]
fn this_computer_only_shows_a_command_to_copy_on_linux(cx: &mut TestAppContext) {
    let command = "curl -fsSL https://github.com/raychiutw/purrdr.host/releases/latest/download/install.sh | sh";
    only_shows_a_command(System::Linux, "in a terminal.", command, cx);
}

fn with_its_service(computer: Computer, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = Screen::open_with(computer, System::CURRENT, Notices::default(), cx);
    join(&mut screen);
    let main = screen.main;
    screen.click(main, "show-chats");
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-host-service");
    (screen, settings)
}

#[gpui_kit::test]
fn the_service_is_removed_after_agreeing_and_can_be_installed_again(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_service(reachable(), cx);
    assert!(screen.shows(settings, "Maintenance"));
    let after = "After removing it, reinstall it to use this host in Purrdr again.";
    assert!(screen.shows(settings, after));
    screen.click(settings, "remove-host-service");
    assert!(screen.is_asked(settings, "Remove the Host Service?"));
    assert!(screen.is_asked(settings, "After removing it, this host can’t be used in Purrdr until you reinstall the host service. All paired devices will disconnect and must be paired again. herdr and its agents aren’t affected."));
    screen.answer(settings, false);
    assert_eq!(service(&screen).times_removed(), 0);
    service(&screen).takes_long(true);
    screen.click(settings, "remove-host-service");
    screen.answer(settings, true);
    assert!(screen.shows(
        settings,
        "Removing the host service… The connection ends when it’s done."
    ));
    assert!(!screen.has(settings, "remove-host-service"));
    service(&screen).takes_long(false);
    screen.settle();
    assert!(screen.shows(settings, "Host service removed. The host stays in your list. Reinstall to use it again, or remove the host."));
    assert!(screen.has(settings, "remove-host"));
    screen.click(settings, "leave-host");
    let door = screen.find(settings, "open-host-service");
    assert_eq!(door.label(), Some("Host Service, Removed"));
    screen.click(settings, "open-host-service");
    screen.click(settings, "reinstall-host-service");
    let main = screen.main;
    assert!(screen.shows(main, "Install the Host Service"));
    screen.click(main, "install-host-service");
    screen.click(main, "add-installed-host");
    assert!(screen.has(main, "back-to-connections"));
}

#[gpui_kit::test]
fn a_removal_that_failed_shows_the_command_to_run_there(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_service(reachable(), cx);
    service(&screen).removing(Removing::Says("permission denied"));
    screen.click(settings, "remove-host-service");
    screen.answer(settings, true);
    assert!(screen.shows(
        settings,
        "The host service wasn’t removed. The host says: permission denied\nRun this on the host:"
    ));
    assert!(screen.shows(settings, "purrdr uninstall"));
    service(&screen).removing(Removing::LeavesNoWayBack);
    screen.click(settings, "remove-host-service");
    screen.answer(settings, true);
    wait(&mut screen);
    assert!(screen.shows(settings, "Not Sure It Was Removed The connection dropped before the host replied. Run this on the host to check."));
    assert!(screen.shows(settings, "purrdr status"));
    assert!(!screen.has(settings, "remove-host-service"));
}

#[gpui_kit::test]
fn a_service_that_is_too_old_to_manage_can_still_be_removed(cx: &mut TestAppContext) {
    let computer = reachable();
    computer.host.is_version("0.6.0");
    let (mut screen, settings) = with_its_service(computer, cx);
    assert!(screen.has(settings, "update-host-command"));
    screen.click(settings, "remove-host-service");
    screen.answer(settings, true);
    assert_eq!(service(&screen).times_removed(), 1);
}

#[gpui_kit::test]
fn nothing_is_removed_when_ssh_leads_to_another_host(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_service(reachable(), cx);
    screen.computer.host.identifies_as("office");
    screen.click(settings, "remove-host-service");
    screen.answer(settings, true);
    assert!(screen.shows(settings, "The host service wasn’t removed. This SSH connection now leads to a different host, so Purrdr changed nothing. Fix the connection, or run this on the right host:"));
    assert_eq!(service(&screen).times_removed(), 0);
}

#[gpui_kit::test]
fn an_unknown_removal_can_still_be_opened_while_the_host_is_away(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_service(reachable(), cx);
    service(&screen).removing(Removing::LeavesNoWayBack);
    screen.click(settings, "remove-host-service");
    screen.answer(settings, true);
    wait(&mut screen);
    screen.click(settings, "leave-host");
    let door = screen.find(settings, "open-host-service");
    assert_eq!(door.label(), Some("Host Service, Not sure it was removed"));
    screen.click(settings, "open-host-service");
    assert!(screen.shows(settings, "purrdr status"));
}

#[gpui_kit::test]
fn a_host_without_its_service_offers_to_reinstall_after_reopening(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_service(reachable(), cx);
    service(&screen).is_missing();
    screen.computer.host.goes_offline();
    screen.computer.wait(Duration::from_secs(30));
    screen.settle();
    assert!(screen.shows(settings, "This Host Has No Host Service The host service isn’t on this host any more. Reinstall to use the host again, or remove the host."));
    assert!(screen.has(settings, "reinstall-host-service"));
}

#[gpui_kit::test]
fn a_read_only_device_is_not_offered_to_remove_it(cx: &mut TestAppContext) {
    let computer = reachable();
    computer.host.terminal().is_read_only();
    let (mut screen, settings) = with_its_service(computer, cx);
    assert!(!screen.has(settings, "remove-host-service"));
}

#[gpui_kit::test]
fn installing_is_written_in_chinese_too(cx: &mut TestAppContext) {
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    let mut screen = Screen::open_after(Some(chinese), cx);
    let main = screen.main;
    can_reach(&screen.computer);
    service(&screen).is_missing();
    join(&mut screen);
    assert!(screen.shows(main, "安裝主機服務"));
    assert!(screen.shows(main, "加入 purrdr 指令, 在 shell 的設定檔加上它的位置"));
    screen.click(main, "install-host-service");
    assert!(screen.shows(main, "主機服務安裝好了"));
}
