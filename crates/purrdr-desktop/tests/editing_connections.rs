mod support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_testing::{Certificate, Computer, HostKey};
use support::{ADD_HOST, SELECT_ALL, Screen, open_tall_hosts, type_text};

const HOME: &str = "192.0.2.20:47821";
const AWAY: &str = "studio.example";
const STUDIO: &str = "me@studio.example -p 2222";
const MOVED: &str = "me@studio.lan -p 2222";
const CODE: &str = "K7QM-2XPA";

fn reachable() -> Computer {
    let computer = Computer::new();
    let host = &computer.host;
    host.identifies_as("studio");
    host.answers_at(&format!("https://{AWAY}"), Certificate::Trusted);
    host.answers_at(&format!("https://{HOME}"), Certificate::SelfSigned);
    computer.ssh().leads_to(STUDIO, host);
    computer
}

fn name_it(screen: &mut Screen) -> AnyWindowHandle {
    let main = screen.main;
    screen.press(SELECT_ALL);
    type_text(screen, "Studio Mac");
    screen.click(main, "show-chats");
    screen.click(main, "not-now");
    let settings = open_tall_hosts(screen);
    screen.click_label(settings, "Studio Mac");
    settings
}

fn over_https(screen: &mut Screen) -> AnyWindowHandle {
    let main = screen.main;
    screen.press(ADD_HOST);
    screen.click(main, "enter-address");
    type_text(screen, AWAY);
    screen.press("enter");
    type_text(screen, CODE);
    screen.press("enter");
    approve(screen);
    name_it(screen)
}

fn over_ssh(screen: &mut Screen) -> AnyWindowHandle {
    let main = screen.main;
    screen.press(ADD_HOST);
    screen.click(main, "use-ssh");
    type_text(screen, STUDIO);
    screen.press("enter");
    name_it(screen)
}

fn approve(screen: &mut Screen) {
    screen.computer.host.approve();
    screen.computer.wait(Duration::from_secs(3));
    screen.settle();
}

fn edit(screen: &mut Screen, settings: AnyWindowHandle, method: &str) {
    screen.click_label(settings, &format!("More for {method}"));
    screen.pick(settings, "Edit…");
}

fn fill(screen: &mut Screen, settings: AnyWindowHandle, field: &'static str, text: &str) {
    screen.click(settings, field);
    screen.press(SELECT_ALL);
    type_text(screen, text);
}

fn address(screen: &Screen) -> Option<String> {
    let saved = screen.saved();
    let host = &saved.state().hosts[0];
    host.connections.current().address.clone()
}

#[gpui_kit::test]
fn an_address_is_changed_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let settings = over_https(&mut screen);
    edit(&mut screen, settings, "HTTPS · studio.example");
    assert!(screen.shows(settings, "Edit HTTPS Connection"));
    let promise = "Save tests the connection first and only changes it if it works.";
    assert!(screen.shows(settings, promise));
    assert!(!screen.has(settings, "save-anyway"));
    screen.press(SELECT_ALL);
    type_text(&mut screen, HOME);
    screen.press("tab");
    type_text(&mut screen, CODE);
    screen.press("enter");
    assert!(screen.shows(settings, "Is This Your Host?"));
    screen.press("enter");
    assert!(screen.shows(settings, "Is This Your Host?"));
    screen.click(settings, "confirm-fingerprint");
    let code = screen.computer.host.code().expect("驗證碼");
    assert!(screen.shows(settings, &format!("Verification code: {code}")));
    approve(&mut screen);
    assert!(!screen.shows(settings, "Edit HTTPS Connection"));
    assert_eq!(address(&screen).as_deref(), Some(HOME));
    assert!(screen.shows(settings, &format!("HTTPS · {HOME}, In Use")));
}

#[gpui_kit::test]
fn what_is_missing_is_said_and_escape_changes_nothing(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let settings = over_https(&mut screen);
    edit(&mut screen, settings, "HTTPS · studio.example");
    fill(&mut screen, settings, "edited-address", HOME);
    screen.click(settings, "save-connection");
    let needs = "Enter a pairing code to use a new address or to sign in again.";
    assert!(screen.shows(settings, needs));
    type_text(&mut screen, CODE);
    screen.press("enter");
    assert!(screen.shows(settings, "Is This Your Host?"));
    screen.press("escape");
    assert!(!screen.shows(settings, "Edit HTTPS Connection"));
    assert_eq!(address(&screen).as_deref(), Some(AWAY));
}

#[gpui_kit::test]
fn a_destination_out_of_reach_is_saved_only_when_asked(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let settings = over_ssh(&mut screen);
    edit(&mut screen, settings, &format!("SSH · {STUDIO}"));
    assert!(screen.shows(settings, "Edit SSH Connection"));
    assert!(screen.shows(settings, "SSH Key"));
    fill(&mut screen, settings, "edited-address", "studio.lan");
    screen.click(settings, "save-connection");
    assert!(screen.shows(settings, "Can’t Reach This Address"));
    assert_eq!(address(&screen).as_deref(), Some(STUDIO));
    fill(&mut screen, settings, "edited-address", "office.lan");
    assert!(!screen.has(settings, "save-anyway"));
    fill(&mut screen, settings, "edited-address", "studio.lan");
    screen.click(settings, "save-connection");
    screen.click(settings, "save-anyway");
    assert!(!screen.shows(settings, "Edit SSH Connection"));
    assert_eq!(address(&screen).as_deref(), Some(MOVED));
}

#[gpui_kit::test]
fn testing_is_shown_and_can_be_cancelled(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let settings = over_ssh(&mut screen);
    let host = screen.computer.host.clone();
    screen.computer.ssh().leads_to(MOVED, &host);
    screen.computer.ssh().answers(false);
    edit(&mut screen, settings, &format!("SSH · {STUDIO}"));
    fill(&mut screen, settings, "edited-address", "studio.lan");
    screen.press("enter");
    assert!(screen.shows(settings, "Testing the new address…"));
    screen.press("escape");
    assert!(!screen.shows(settings, "Edit SSH Connection"));
    screen.computer.ssh().answers(true);
    screen.settle();
    assert_eq!(address(&screen).as_deref(), Some(STUDIO));
}

#[gpui_kit::test]
fn a_changed_fingerprint_stops_and_cannot_be_saved_anyway(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let settings = over_ssh(&mut screen);
    let host = screen.computer.host.clone();
    screen.computer.ssh().leads_to(MOVED, &host);
    screen.computer.ssh().host_key_is(HostKey::Changed);
    edit(&mut screen, settings, &format!("SSH · {STUDIO}"));
    fill(&mut screen, settings, "edited-address", "studio.lan");
    screen.press("enter");
    assert!(screen.shows(settings, "The Host’s Fingerprint Has Changed"));
    assert!(!screen.has(settings, "save-anyway"));
    screen.click(settings, "cancel-editing");
    assert_eq!(address(&screen).as_deref(), Some(STUDIO));
}

#[gpui_kit::test]
fn closing_the_window_gives_up_the_edit(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let settings = over_ssh(&mut screen);
    edit(&mut screen, settings, &format!("SSH · {STUDIO}"));
    screen.step(settings, |window, _| window.remove_window());
    let settings = open_tall_hosts(&mut screen);
    assert!(!screen.shows(settings, "Edit SSH Connection"));
    edit_again(&mut screen, settings);
    assert!(screen.shows(settings, "Edit SSH Connection"));
}

fn edit_again(screen: &mut Screen, settings: AnyWindowHandle) {
    if !screen.has(settings, "add-connection") {
        screen.click_label(settings, "Studio Mac");
    }
    edit(screen, settings, &format!("SSH · {STUDIO}"));
}

#[gpui_kit::test]
fn a_relay_connection_has_nothing_to_edit(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Windows, cx);
    support::add_host(&mut screen, "Studio Mac");
    let settings = support::open_host_page(&mut screen);
    screen.click_label(settings, "More for Relay Service");
    assert!(screen.shows(settings, "Move Up"));
    assert!(!screen.shows(settings, "Edit…"));
}

#[gpui_kit::test]
fn trying_others_is_offered_once_after_a_second_method(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let settings = over_https(&mut screen);
    let main = screen.main;
    assert!(!screen.has(settings, "decline-backup"));
    screen.click(settings, "add-connection");
    screen.click(main, "use-ssh");
    screen.click(main, "ssh-destination");
    screen.cx.simulate_input(main, STUDIO);
    screen.click(main, "join-over-ssh");
    screen.click(main, "add-connection-method");
    screen.click(main, "back-to-connections");
    assert!(screen.has(settings, "accept-backup"));
    screen.click(settings, "decline-backup");
    assert!(!screen.has(settings, "accept-backup"));
    assert!(!screen.saved().state().hosts[0].connections.tries_others());
}
