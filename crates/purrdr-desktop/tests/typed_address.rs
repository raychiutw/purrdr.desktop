use crate::support;

use std::time::Duration;

use gpui_kit::TestAppContext;
use purrdr_desktop_testing::{Certificate, Computer};
use support::{ADD_HOST, Screen, type_text};

const HOME: &str = "192.0.2.20:47821";
const AWAY: &str = "studio.example";
const CODE: &str = "K7QM-2XPA";

fn reachable() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let home = format!("https://{HOME}");
    computer.host.answers_at(&home, Certificate::SelfSigned);
    let away = format!("https://{AWAY}");
    computer.host.answers_at(&away, Certificate::Trusted);
    computer
}

fn enter(screen: &mut Screen, address: &str, code: &str) {
    let main = screen.main;
    screen.press(ADD_HOST);
    screen.click(main, "enter-address");
    type_text(screen, address);
    screen.press("enter");
    type_text(screen, code);
    screen.press("enter");
}

fn got_the_code(screen: &Screen) -> bool {
    let asked = screen.computer.host.asked_over_https();
    asked.iter().any(|(_, asked)| asked == "POST /v1/pair")
}

#[gpui_kit::test]
fn an_address_and_a_code_are_enough_to_add_a_host(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    enter(&mut screen, AWAY, CODE);
    let code = screen.computer.host.code().expect("驗證碼");
    assert!(screen.shows(main, &format!("Verification code: {code}")));
    screen.computer.host.approve();
    screen.computer.wait(Duration::from_secs(3));
    screen.settle();
    assert!(screen.shows(main, "Host Added"));
}

#[gpui_kit::test]
fn the_fingerprint_is_compared_before_anything_is_sent(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    enter(&mut screen, HOME, CODE);
    assert!(screen.shows(main, "Is This Your Host?"));
    assert!(screen.shows(main, "purrdr https status"));
    let fingerprint = screen.computer.host.fingerprint();
    assert!(screen.shows(main, &format!("TLS fingerprint: {fingerprint}")));
    screen.press("enter");
    screen.press("space");
    assert!(screen.shows(main, "Is This Your Host?"));
    assert!(!got_the_code(&screen));

    assert!(screen.looks_the_same(main, "confirm-fingerprint", "cancel-adding-host"));
    screen.click(main, "confirm-fingerprint");
    assert!(screen.shows(main, "Enter These 6 Digits on the Host"));
    assert!(got_the_code(&screen));
}

#[gpui_kit::test]
fn a_bad_address_is_explained_and_what_was_typed_stays(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    enter(&mut screen, "studio.example/chats", CODE);
    assert!(screen.shows(
        main,
        "This isn’t an address Purrdr can use. Type the whole address the host shows next to Address."
    ));
    let typed = screen.find(main, "host-address");
    assert_eq!(typed.value(), Some("studio.example/chats"));
    screen.click(main, "back-to-link");
    assert!(screen.shows(main, "purrdr pair --computer"));
    assert!(screen.shows(main, "Other ways to add a host:"));
}

#[gpui_kit::test]
fn after_a_failure_the_address_is_kept_and_the_code_is_not(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    enter(&mut screen, AWAY, "9TRW-4LCD");
    assert!(screen.shows(main, "This Pairing Code Didn’t Work"));
    screen.click(main, "enter-again");
    let address = screen.find(main, "host-address");
    assert_eq!(address.value(), Some(AWAY));
    let code = screen.find(main, "pairing-code");
    assert_eq!(code.value().unwrap_or_default(), "");
    type_text(&mut screen, CODE);
    screen.press("enter");
    assert!(screen.shows(main, "Enter These 6 Digits on the Host"));
}

#[gpui_kit::test]
fn an_address_that_cannot_be_reached_reminds_about_the_number(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    enter(&mut screen, "192.0.2.20", CODE);
    assert!(screen.shows(main, "Can’t Reach the Host"));
    assert!(screen.shows(
        main,
        "Check the address, including the number at the end, such as :47821. Also make sure the host is on and awake, and that this computer is on a network that can reach it."
    ));
}
