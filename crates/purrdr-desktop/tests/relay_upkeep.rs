use crate::support;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice, relay_service_version};
use purrdr_desktop_testing::{CLOUDFLARE_TOKEN, Computer, FakeCloudflare, PERSONAL};
use support::{Notices, Screen, add_host, open_tall_hosts, type_text};

const OLD: &str = "1.4.0";
const NEWER: &str = "99.0.0";
const DEMO: &str = "https://purrdr-relay.demo.workers.dev";
const TOKENS: &str = "https://dash.cloudflare.com/profile/api-tokens";

fn through_the_relay(
    computer: Computer,
    system: System,
    cx: &mut TestAppContext,
) -> (Screen<'_>, AnyWindowHandle) {
    computer.host.relay().moves_to(DEMO);
    let latest = relay_service_version();
    computer.cloudflare.has_relay(PERSONAL, "demo", latest);
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    add_host(&mut screen, "Home Server");
    let settings = open_tall_hosts(&mut screen);
    screen.come_back(settings);
    (screen, settings)
}

fn page<'a>(
    computer: Computer,
    system: System,
    version: &str,
    cx: &'a mut TestAppContext,
) -> (Screen<'a>, AnyWindowHandle) {
    let (mut screen, settings) = through_the_relay(computer, system, cx);
    screen.click(settings, "set-up-relay");
    type_text(&mut screen, CLOUDFLARE_TOKEN);
    screen.press("enter");
    screen.click(settings, "finish-relay-setup");
    cloudflare(&screen).has_relay(PERSONAL, "demo", version);
    screen.click(settings, ("show-relay", 0_usize));
    (screen, settings)
}

fn open<'a>(version: &str, cx: &'a mut TestAppContext) -> (Screen<'a>, AnyWindowHandle) {
    page(Computer::new(), System::CURRENT, version, cx)
}

fn cloudflare(screen: &Screen) -> FakeCloudflare {
    screen.computer.cloudflare.clone()
}

#[gpui_kit::test]
fn an_update_says_what_drops_before_it_begins(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(OLD, cx);
    let latest = relay_service_version();
    assert!(screen.shows(settings, "Version, 1.4.0 · Update available"));
    assert!(screen.shows(settings, &format!("Latest Version, {latest}")));
    assert!(screen.shows(settings, "Home Server, Using the relay now"));
    screen.click(settings, "update-relay");
    assert!(screen.is_asked(settings, &format!("Update the Relay to {latest}?")));
    let told = "Home Server is connected through the relay. It drops for a few seconds, then \
                reconnects by itself. Hosts connected over HTTPS or SSH aren’t affected.";
    assert!(screen.is_asked(settings, told));
    screen.answer(settings, false);
    let before = cloudflare(&screen).relay_version_in(PERSONAL);
    assert_eq!(before.as_deref(), Some(OLD));
    screen.click(settings, "update-relay");
    screen.answer(settings, true);
    let told = format!("Relay updated to {latest}. Home Server is connected again.");
    assert!(screen.shows(settings, &told));
    assert!(screen.shows(settings, &format!("Version, {latest} · Up to date")));
    assert!(!screen.has(settings, "update-relay"));
}

#[gpui_kit::test]
fn a_failed_update_can_be_tried_again(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(OLD, cx);
    cloudflare(&screen).is_offline(true);
    screen.click(settings, "update-relay");
    screen.answer(settings, true);
    let told = "The Relay Wasn’t Updated It’s still 1.4.0, and you can keep using it. \
                Check your internet connection and the token, then try again.";
    assert!(screen.shows(settings, told));
    cloudflare(&screen).is_offline(false);
    screen.click(settings, "try-relay-again");
    let latest = relay_service_version();
    let deployed = cloudflare(&screen).relay_version_in(PERSONAL);
    assert_eq!(deployed.as_deref(), Some(latest));
}

#[gpui_kit::test]
fn a_newer_relay_asks_me_to_update_purrdr(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(NEWER, cx);
    let told = "Your Relay Is Newer Than This Version of Purrdr \
                Update Purrdr. Current connections aren’t affected.";
    assert!(screen.shows(settings, told));
    assert!(screen.has(settings, "check-for-updates"));
    assert!(!screen.has(settings, "update-relay"));
}

#[gpui_kit::test]
fn a_relay_from_the_phone_needs_a_token_to_be_changed(cx: &mut TestAppContext) {
    let (mut screen, settings) = through_the_relay(Computer::new(), System::CURRENT, cx);
    cloudflare(&screen).has_relay(PERSONAL, "demo", OLD);
    screen.click(settings, ("show-relay", 0_usize));
    assert!(screen.shows(settings, "Cloudflare Token, Not on this computer"));
    assert!(screen.shows(settings, "Version, 1.4.0 · Update available"));
    assert!(!screen.has(settings, "update-relay"));
    let delete = screen.find(settings, "delete-relay");
    assert_eq!(delete.disabled(), Some(true));
    let remove = screen.find(settings, "remove-relay");
    assert_ne!(remove.disabled(), Some(true));
}

#[gpui_kit::test]
fn removing_it_here_keeps_the_relay_in_cloudflare(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(relay_service_version(), cx);
    screen.click(settings, "remove-relay");
    assert!(screen.is_asked(settings, "Remove This Relay from This Computer?"));
    screen.answer(settings, true);
    let told = "The Relay Was Removed from This Computer Revoke the token you made for \
                Purrdr in Cloudflare so it can’t be used any more.";
    assert!(screen.shows(settings, told));
    assert!(!screen.has(settings, ("show-relay", 0_usize)));
    assert!(cloudflare(&screen).relay_version_in(PERSONAL).is_some());
    screen.click(settings, "open-cloudflare");
    assert_eq!(screen.browser.opened(), [TOKENS]);
}

#[gpui_kit::test]
fn deleting_it_lists_the_hosts_that_lose_it(cx: &mut TestAppContext) {
    let (mut screen, settings) = page(
        Computer::new(),
        System::Windows,
        relay_service_version(),
        cx,
    );
    screen.click(settings, "delete-relay");
    let title = "Delete This Relay from Cloudflare?";
    assert!(screen.is_asked(settings, title));
    let told = "Hosts that your phone and other computers reach through this relay will \
                stop connecting too. You can’t undo this.";
    assert!(screen.is_asked(settings, told));
    let read = screen.read_by_screen_reader(settings).join("\n");
    assert!(read.contains("Hosts on this computer that use it"));
    assert!(read.contains("Can’t connect. No other connection"));
    screen.answer(settings, true);
    assert_eq!(cloudflare(&screen).relay_version_in(PERSONAL), None);
    let told = "Home Server Has No Connection Left \
                It stays in your list. Add a connection to use it again.";
    assert!(screen.shows(settings, told));
    assert!(screen.has(settings, ("add-connection-for", 0_usize)));
    assert!(screen.has(settings, ("show-host", 0_usize)));
}

#[gpui_kit::test]
fn a_deletion_that_fails_says_so(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(relay_service_version(), cx);
    cloudflare(&screen).may_only_look(true);
    screen.click(settings, "delete-relay");
    screen.answer(settings, true);
    let told = "Couldn’t Delete the Relay from Cloudflare Check your internet connection \
                and that the token still works, then try again.";
    assert!(screen.shows(settings, told));
    cloudflare(&screen).may_only_look(false);
    screen.click(settings, "try-relay-again");
    assert_eq!(cloudflare(&screen).relay_version_in(PERSONAL), None);
}

#[gpui_kit::test]
fn relay_upkeep_is_in_chinese_too(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    let (mut screen, settings) = page(computer, System::Mac, OLD, cx);
    screen.click(settings, "update-relay");
    let told = "Home Server 現在經中繼連線，更新時會中斷幾秒，之後自動重新連線。\
                用 HTTPS 或 SSH 連線的主機不受影響。";
    assert!(screen.is_asked(settings, told));
    screen.answer(settings, true);
    let latest = relay_service_version();
    let told = format!("中繼已更新到 {latest}。 Home Server 已重新連線。");
    assert!(screen.shows(settings, &told));
}
