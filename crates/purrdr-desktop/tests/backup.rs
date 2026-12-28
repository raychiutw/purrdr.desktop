mod support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext, px, size};
use purrdr_desktop_core::Connections;
use purrdr_desktop_testing::{Certificate, Computer, Error};
use support::{Screen, add_host};

const HOME: &str = "HTTPS · 192.0.2.20:47821";
const SSH: &str = "SSH · me@studio.example";
const OTHERS: &str = "Use another connection when the one in use doesn't work";
const RELAY_TOO: &str = "The relay service may be used too";

fn connections(screen: &Screen) -> Connections {
    screen.saved().state().hosts[0].connections.clone()
}

fn wait(screen: &mut Screen, seconds: u64) {
    screen.computer.wait(Duration::from_secs(seconds));
    screen.settle();
}

fn add_connection(screen: &mut Screen, way: &'static str, fields: [(&'static str, &str); 2]) {
    let main = screen.main;
    let settings = screen.other_window().expect("設定視窗");
    screen.click(settings, "add-connection");
    screen.step(main, |window, _| window.activate_window());
    screen.click(main, way);
    for (field, text) in fields.into_iter().filter(|(field, _)| !field.is_empty()) {
        screen.click(main, field);
        screen.cx.simulate_input(main, text);
        screen.settle();
    }
}

fn finish_adding(screen: &mut Screen, go: &'static str) {
    let main = screen.main;
    screen.click(main, go);
    screen.computer.host.approve();
    wait(screen, 3);
    screen.click(main, "add-connection-method");
    screen.click(main, "back-to-connections");
}

fn with_three<'a>(cx: &'a mut TestAppContext) -> (Screen<'a>, AnyWindowHandle) {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    add_host(&mut screen, "Studio Mac");
    screen.resize(1080.);
    screen.click(main, "hosts");
    let settings = screen.other_window().expect("設定視窗已開啟");
    let tall = size(px(720.), px(1000.));
    screen.cx.simulate_window_resize(settings, tall);
    screen.click(settings, ("show-connections", 0_usize));
    assert!(!screen.shows(settings, OTHERS));
    assert!(!screen.shows(settings, RELAY_TOO));

    let studio = screen.computer.host.clone();
    studio.answers_at("https://192.0.2.20:47821", Certificate::Trusted);
    let fields = [
        ("host-address", "192.0.2.20:47821"),
        ("pairing-code", "K7QM-2XPA"),
    ];
    add_connection(&mut screen, "enter-address", fields);
    finish_adding(&mut screen, "pair-at-address");
    screen.computer.ssh().leads_to("me@studio.example", &studio);
    let fields = [("ssh-destination", "me@studio.example"), ("", "")];
    add_connection(&mut screen, "use-ssh", fields);
    finish_adding(&mut screen, "join-over-ssh");
    screen.click_label(settings, &format!("Use {HOME}"));
    assert!(screen.shows(settings, &format!("{HOME}, In Use")));
    (screen, settings)
}

fn loses_home(screen: &mut Screen) {
    let studio = screen.computer.host.clone();
    studio.is_reachable_at("https://192.0.2.20:47821", false);
    studio.goes_offline();
    screen.settle();
    studio.comes_back();
}

#[gpui_kit::test]
fn both_switches_start_off_and_the_relay_waits_for_the_first(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_three(cx);
    assert!(screen.shows(settings, OTHERS));
    assert!(screen.shows(
        settings,
        "This counts toward your relay service's limits, such as messages per day and connected devices."
    ));
    screen.click(settings, "try-relay-too");
    assert!(!connections(&screen).tries_relay());
    screen.click(settings, "try-other-connections");
    assert!(connections(&screen).tries_others());
    assert!(!connections(&screen).tries_relay());
    screen.click(settings, "try-relay-too");
    assert!(connections(&screen).tries_relay());
    screen.click(settings, "try-other-connections");
    assert!(!connections(&screen).tries_others());
}

#[gpui_kit::test]
fn the_page_says_what_is_used_for_now_and_can_switch_back(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_three(cx);
    screen.click(settings, "try-other-connections");
    assert!(!screen.shows(settings, "Switch back to HTTPS · 192.0.2.20:47821"));
    loses_home(&mut screen);
    wait(&mut screen, 16);
    let told = format!("{HOME} didn't work, so Purrdr is using {SSH} for now.");
    assert!(screen.shows(settings, &told));
    assert!(screen.shows(settings, "Connected · Over SSH"));
    assert!(screen.shows(settings, &format!("{HOME}, Your Choice")));
    assert!(screen.shows(settings, &format!("{SSH}, Using for Now")));
    screen.click(settings, "leave-connections");
    assert!(screen.shows(settings, &told));
    screen.click(settings, ("show-connections", 0_usize));

    let studio = screen.computer.host.clone();
    studio.is_reachable_at("https://192.0.2.20:47821", true);
    screen.click(settings, "switch-back");
    assert!(screen.shows(settings, &format!("{HOME}, In Use")));
    assert!(screen.shows(settings, "Connected · Over HTTPS"));
    assert!(!screen.shows(settings, &told));
}

#[gpui_kit::test]
fn a_paused_one_says_why_and_can_be_resumed(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_three(cx);
    screen.click(settings, "try-other-connections");
    screen
        .computer
        .ssh()
        .refuses(Some(Error::SshPasswordRequired));
    loses_home(&mut screen);
    for _ in 0..5 {
        wait(&mut screen, 16);
    }
    assert!(screen.shows(
        settings,
        "Paused. SSH couldn't sign in without a password, and Purrdr doesn't use passwords. If your key has a passphrase, unlock it with ssh-add, then try again. When it's fixed, choose Resume from this connection's ⋯ menu."
    ));
    assert!(screen.shows(
        settings,
        "None of the connections work right now. The list of connections says why. Purrdr keeps trying the ones that aren't paused, waiting longer each time."
    ));
    assert!(screen.shows(settings, "Try Studio Mac again"));

    screen.computer.ssh().refuses(None);
    screen.click_label(settings, &format!("More for {SSH}"));
    screen.click_label(settings, "Resume");
    wait(&mut screen, 16);
    assert!(screen.shows(settings, &format!("{SSH}, Using for Now")));
}

#[gpui_kit::test]
fn a_paused_choice_is_not_said_to_come_back_by_itself(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_three(cx);
    screen.click(settings, "try-other-connections");
    screen
        .computer
        .ssh()
        .refuses(Some(Error::SshPasswordRequired));
    screen.click_label(settings, &format!("Use {SSH}"));
    assert!(screen.shows(settings, &format!("{SSH}, Your Choice")));
    assert!(!screen.shows(
        settings,
        "Your choice hasn't changed. Purrdr tries it first the next time it has to connect."
    ));
    assert!(screen.shows(
        settings,
        "Your choice hasn't changed, but it's paused. When it's fixed, switch back."
    ));
}

#[gpui_kit::test]
fn one_that_broke_is_explained_on_its_own_while_there_are_others(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_three(cx);
    screen.computer.host.identifies_as("another");
    screen.click_label(settings, &format!("Use {SSH}"));
    assert!(screen.shows(
        settings,
        "A different host answered. If you reinstalled the host, remove this connection, then add it again. Or use another connection."
    ));

    screen.computer.host.identifies_as("studio");
    screen.computer.secrets.forget_all();
    screen.click_label(settings, &format!("Use {HOME}"));
    assert!(screen.shows(
        settings,
        "This computer can no longer sign in this way. Add this connection again, or use another one."
    ));
}
