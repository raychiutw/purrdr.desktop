use crate::support;

use purrdr_desktop_core::{
    Action, AddingHost, AddingWay, ConnectionKind, HostStatus, PairingFailure, Typed,
};
use purrdr_desktop_testing::{Certificate, Computer, TOKEN};
use support::Running;

const HOME: &str = "https://192.0.2.20:47821";
const AWAY: &str = "https://studio.example";
const CODE: &str = "K7QM-2XPA";

fn reachable() -> Running {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    computer.host.answers_at(AWAY, Certificate::Trusted);
    Running::on(computer)
}

fn pair_at(running: &mut Running, address: &str, code: &str) {
    running.apply(Action::AddHost);
    running.apply(Action::EnterAddress);
    let (address, code) = (Typed::new(address), Typed::new(code));
    running.apply(Action::PairAt { address, code });
}

fn approve(running: &mut Running) {
    running.computer.host.approve();
    running.wait(3);
}

fn address(running: &Running) -> Option<String> {
    let method = running.state().hosts[0].connections.current();
    assert_eq!(method.kind, ConnectionKind::Https);
    method.address.clone()
}

fn got_the_code(running: &Running) -> bool {
    let asked = running.computer.host.asked_over_https();
    asked.iter().any(|(_, asked)| asked == "POST /v1/pair")
}

#[test]
fn a_trusted_address_needs_no_confirmation() {
    let typed = [
        AWAY,
        "studio.example",
        " Studio.example:443 ",
        "https://studio.example/",
    ];
    for typed in typed {
        let mut running = reachable();
        pair_at(&mut running, typed, CODE);
        assert!(running.shown_code().is_some(), "{typed}");
        assert_eq!(
            running.shown_code().map(str::to_owned),
            running.computer.host.code()
        );
        approve(&mut running);
        assert!(matches!(running.adding(), Some(AddingHost::Added(_))));
        assert_eq!(address(&running).as_deref(), Some("studio.example"));
        assert_eq!(running.status(), HostStatus::Connected);
    }
}

#[test]
fn a_self_signed_address_shows_its_fingerprint_before_the_code_is_sent() {
    let mut running = reachable();
    pair_at(&mut running, "192.0.2.20:47821", CODE);
    let confirm = AddingHost::ConfirmFingerprint {
        address: "192.0.2.20:47821".into(),
        fingerprint: running.computer.host.fingerprint(),
    };
    assert_eq!(running.adding(), Some(&confirm));
    running.wait(600);
    assert_eq!(running.adding(), Some(&confirm));
    assert!(!got_the_code(&running));

    running.apply(Action::ConfirmFingerprint);
    assert!(running.shown_code().is_some());
    running.apply(Action::ConfirmFingerprint);
    approve(&mut running);
    assert_eq!(address(&running).as_deref(), Some("192.0.2.20:47821"));
    let running = running.reopen();
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn saying_no_to_the_fingerprint_sends_nothing() {
    let mut running = reachable();
    pair_at(&mut running, HOME, CODE);
    running.apply(Action::CancelAddingHost);
    running.apply(Action::ConfirmFingerprint);
    running.wait(60);
    assert_eq!(running.adding(), None);
    assert!(!got_the_code(&running));
    assert!(running.names().is_empty());
}

#[test]
fn a_key_that_changes_after_it_was_confirmed_gets_no_code() {
    let mut running = reachable();
    pair_at(&mut running, HOME, CODE);
    running.computer.host.changes_its_key();
    running.apply(Action::ConfirmFingerprint);
    assert_eq!(running.failure(), PairingFailure::StoppedHalfway);
    assert!(!got_the_code(&running));
}

#[test]
fn something_that_is_not_an_address_is_pointed_out_right_away() {
    for typed in [
        "",
        "studio example",
        "http://studio.example",
        "https://studio.example/chats",
        "studio.example:99999",
        "192.0.2",
        "工作室",
    ] {
        let mut running = reachable();
        pair_at(&mut running, typed, CODE);
        let not_an_address = true;
        let start = AddingHost::EnterAddress { not_an_address };
        assert_eq!(running.adding(), Some(&start), "{typed}");
        assert!(running.computer.host.asked_over_https().is_empty());
        let (address, code) = (Typed::new(AWAY), Typed::new(CODE));
        running.apply(Action::PairAt { address, code });
        assert!(running.shown_code().is_some());
    }
}

#[test]
fn what_went_wrong_is_told_and_the_address_can_be_entered_again() {
    use PairingFailure::*;
    let nowhere = "https://192.0.2.99:47821";
    let cases = [
        (nowhere, CODE, HostUnreachable),
        (AWAY, "9TRW-4LCD", CodeNotAccepted),
    ];
    for (typed, code, failure) in cases {
        let mut running = reachable();
        pair_at(&mut running, typed, code);
        let way = AddingWay::Address;
        let failed = AddingHost::Failed {
            way,
            failure,
            left_on_host: false,
        };
        assert_eq!(running.adding(), Some(&failed));
        running.apply(Action::EnterAddress);
        let not_an_address = false;
        let start = AddingHost::EnterAddress { not_an_address };
        assert_eq!(running.adding(), Some(&start));
        assert_eq!(running.computer.host.devices(), 0);
    }
}

#[test]
fn a_code_that_nobody_approved_in_time_is_not_called_a_link() {
    let mut running = reachable();
    pair_at(&mut running, AWAY, CODE);
    running.computer.host.expire();
    running.wait(3);
    assert_eq!(running.failure(), PairingFailure::CodeNotAccepted);
}

#[test]
fn going_back_shows_the_other_ways_again() {
    let mut running = reachable();
    running.apply(Action::AddHost);
    running.apply(Action::EnterAddress);
    running.apply(Action::PasteAnotherLink);
    let start = AddingHost::PasteLink { problem: None };
    assert_eq!(running.adding(), Some(&start));
    running.pair();
    running.apply(Action::EnterAddress);
    assert!(running.shown_code().is_some());
}

#[test]
fn addresses_are_kept_but_codes_are_never_written_or_printed() {
    let mut running = reachable();
    let (address, code) = (Typed::new(HOME), Typed::new(CODE));
    let mut printed = format!("{:?}", Action::PairAt { address, code });
    pair_at(&mut running, HOME, CODE);
    printed += &format!("{:?}", running.state());
    running.apply(Action::ConfirmFingerprint);
    printed += &format!("{:?}", running.state());
    approve(&mut running);
    printed += &running.settings();
    assert!(printed.contains("192.0.2.20:47821"));
    for secret in [CODE, TOKEN] {
        assert!(!printed.contains(secret), "洩漏了不該出現的內容");
    }
}
