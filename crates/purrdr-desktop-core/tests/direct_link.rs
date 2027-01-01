use crate::support;

use std::sync::atomic::Ordering::SeqCst;

use purrdr_desktop_core::{
    Action, AddingHost, AddingWay, ConnectionKind, HostStatus, HostTrouble, LeftOnHost,
    PairingFailure,
};
use purrdr_desktop_testing::{Certificate, Computer, DialError, Reply, TOKEN};
use support::Running;
use support::writing::{open, outgoing, send};

const HOME: &str = "https://192.0.2.20:47821";
const AWAY: &str = "https://studio.example";
type Trouble = fn(&Running);

const HTTPS: ConnectionKind = ConnectionKind::Https;
const RELAY: ConnectionKind = ConnectionKind::Relay;

fn reachable() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    computer.host.answers_at(AWAY, Certificate::Trusted);
    computer
}

fn unreachable() -> Computer {
    let computer = reachable();
    computer.host.is_reachable_at(HOME, false);
    computer.host.is_reachable_at(AWAY, false);
    computer
}

fn approve(running: &mut Running) {
    running.computer.host.approve();
    running.wait(3);
}

fn added(computer: Computer) -> Running {
    let mut running = Running::on(computer);
    running.pair();
    approve(&mut running);
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    assert_eq!(running.names(), ["Studio Mac"]);
    running
}

fn ways(running: &Running) -> Vec<(ConnectionKind, Option<&str>)> {
    let methods = running.state().hosts[0].connections.all().iter();
    methods
        .map(|method| (method.kind, method.address.as_deref()))
        .collect()
}

fn places_that_got_the_code(running: &Running) -> Vec<String> {
    let asked = running.computer.host.asked_over_https().into_iter();
    asked
        .filter(|(_, asked)| asked == "POST /v1/pair")
        .map(|(address, _)| address)
        .collect()
}

#[test]
fn a_link_connects_straight_to_the_host() {
    let mut running = Running::on(reachable());
    running.pair();
    let code = running.shown_code().map(str::to_owned);
    assert!(code.is_some());
    assert_eq!(code, running.computer.host.code());
    approve(&mut running);
    assert!(matches!(running.adding(), Some(AddingHost::Added(_))));
    assert_eq!(ways(&running), [(HTTPS, Some("192.0.2.20:47821"))]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(places_that_got_the_code(&running), [HOME]);
    assert_eq!(running.computer.host.dials(), 0);

    let running = running.reopen();
    assert_eq!(ways(&running), [(HTTPS, Some("192.0.2.20:47821"))]);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn addresses_are_tried_in_order_and_only_the_one_that_answered_is_added() {
    let computer = reachable();
    computer.host.is_reachable_at(HOME, false);
    let running = added(computer);
    assert_eq!(ways(&running), [(HTTPS, Some("studio.example"))]);
    assert_eq!(places_that_got_the_code(&running), [AWAY]);
    assert_eq!(running.computer.host.dials(), 0);
}

#[test]
fn the_relay_is_only_used_after_saying_yes() {
    let mut running = Running::on(unreachable());
    running.pair();
    let reason = PairingFailure::HostUnreachable;
    assert_eq!(running.adding(), Some(&AddingHost::RelayOffered { reason }));
    running.wait(600);
    assert_eq!(running.adding(), Some(&AddingHost::RelayOffered { reason }));
    assert_eq!(running.computer.host.dials(), 0);

    running.apply(Action::UseRelay);
    assert!(running.shown_code().is_some());
    running.apply(Action::UseRelay);
    approve(&mut running);
    assert_eq!(ways(&running), [(RELAY, None)]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert!(places_that_got_the_code(&running).is_empty());
}

#[test]
fn saying_no_to_the_relay_adds_nothing() {
    let mut running = Running::on(unreachable());
    running.pair();
    running.apply(Action::CancelAddingHost);
    assert_eq!(running.adding(), None);
    running.apply(Action::UseRelay);
    running.wait(60);
    assert_eq!(running.computer.host.dials(), 0);
    assert_eq!(running.computer.host.requests(), 0);
    assert!(running.names().is_empty());
}

#[test]
fn a_relay_that_fails_after_saying_yes_says_why() {
    let mut running = Running::on(unreachable());
    let host = running.computer.host.clone();
    host.replies(Reply::Unreachable(DialError::Network));
    running.pair();
    running.apply(Action::UseRelay);
    assert_eq!(running.failure(), PairingFailure::RelayUnreachable);
}

#[test]
fn a_link_without_a_relay_says_why_the_host_cannot_be_reached() {
    use PairingFailure::*;
    fn nowhere(running: &Running) {
        let host = &running.computer.host;
        host.is_reachable_at(HOME, false);
        host.is_reachable_at(AWAY, false);
    }
    fn untrusted(running: &Running) {
        let host = &running.computer.host;
        host.is_reachable_at(HOME, false);
        host.is_no_longer_trusted_at(AWAY);
    }
    fn another(running: &Running) {
        let host = &running.computer.host;
        host.changes_its_key();
        host.is_reachable_at(AWAY, false);
    }
    let cases: [(Trouble, PairingFailure); 3] = [
        (nowhere, HostUnreachable),
        (untrusted, HostNotTrusted),
        (another, DifferentHost),
    ];
    for (happens, failure) in cases {
        let mut running = Running::on(reachable());
        let link = running.computer.host.link_without_a_relay();
        happens(&running);
        running.pair_with(&link);
        let way = AddingWay::Link;
        let failed = AddingHost::Failed {
            way,
            failure,
            left_on_host: false,
        };
        assert_eq!(running.adding(), Some(&failed));
        assert!(places_that_got_the_code(&running).is_empty());
        assert_eq!(running.computer.host.devices(), 0);
    }
}

#[test]
fn what_the_host_says_about_the_link_is_told() {
    use PairingFailure::*;
    let cases = [
        ((401, "pairing_code_expired"), LinkNotAccepted),
        ((429, "internal_error"), HostBusy),
        ((503, "internal_error"), HostNotRunning),
    ];
    for (refusal, failure) in cases {
        let mut running = Running::on(reachable());
        running.computer.host.refuses_the_code(refusal);
        running.pair();
        assert_eq!(running.failure(), failure, "{refusal:?}");
        assert_eq!(running.computer.host.dials(), 0);
    }
    let mut running = Running::on(reachable());
    running.pair();
    running.computer.host.deny();
    running.wait(3);
    assert_eq!(running.failure(), Denied);
    running.apply(Action::PasteAnotherLink);
    running.pair();
    assert!(running.shown_code().is_some());
}

#[test]
fn a_certificate_that_changes_after_the_code_was_sent_is_not_called_unsent() {
    for is_trusted in [true, false] {
        let computer = reachable();
        let host = computer.host.clone();
        host.is_reachable_at(HOME, !is_trusted);
        let mut running = Running::on(computer);
        running.pair();
        assert!(running.shown_code().is_some());
        if is_trusted {
            host.is_no_longer_trusted_at(AWAY);
        } else {
            host.changes_its_key();
        }
        running.wait(3);
        assert_eq!(running.failure(), PairingFailure::StoppedHalfway);
        assert!(running.names().is_empty());
    }
}

#[test]
fn cancelling_a_direct_pairing_leaves_nothing_on_the_host() {
    let mut running = Running::on(reachable());
    running.pair();
    assert!(running.computer.host.is_waiting());
    running.apply(Action::CancelAddingHost);
    assert!(!running.computer.host.is_waiting());

    running.pair();
    running.computer.host.approve();
    running.apply(Action::CancelAddingHost);
    running.wait(10);
    assert_eq!(running.computer.host.devices(), 0);
    assert!(running.names().is_empty());
    assert_eq!(running.state().left_on_host, None);
}

#[test]
fn the_same_address_again_renews_its_sign_in() {
    let mut running = added(reachable());
    let id = running.state().hosts[0].id.clone();
    running.pair();
    approve(&mut running);
    assert_eq!(running.adding(), Some(&AddingHost::AlreadyHere(id)));
    assert_eq!(ways(&running), [(HTTPS, Some("192.0.2.20:47821"))]);
    assert_eq!(running.computer.host.tokens(), [format!("{TOKEN}-2")]);
    assert_eq!(running.computer.secrets.count(), 1);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_host_with_a_new_key_at_the_same_address_keeps_one_way() {
    let mut running = added(reachable());
    let host = running.computer.host.clone();
    host.changes_its_key();
    host.is_reachable_at(HOME, false);
    host.answers_again_at(HOME);
    running.pair();
    approve(&mut running);
    let id = running.state().hosts[0].id.clone();
    assert_eq!(running.adding(), Some(&AddingHost::AlreadyHere(id)));
    assert_eq!(ways(&running), [(HTTPS, Some("192.0.2.20:47821"))]);
    assert_eq!(running.status(), HostStatus::Connected);
    let name = Some("Studio Mac".into());
    assert_eq!(running.state().left_on_host, Some(LeftOnHost { name }));
}

#[test]
fn the_first_sign_in_stays_when_the_one_in_its_place_cannot_be_saved() {
    let mut running = added(reachable());
    let host = running.computer.host.clone();
    host.changes_its_key();
    host.is_reachable_at(HOME, false);
    host.answers_again_at(HOME);
    running.pair();
    let secrets = running.computer.secrets.clone();
    secrets.cannot_save.store(true, SeqCst);
    approve(&mut running);
    let left_on_host = false;
    assert_eq!(running.failure(), PairingFailure::NotSaved { left_on_host });
    assert_eq!(host.tokens(), [TOKEN]);
    assert_eq!(secrets.count(), 1);
    host.changes_its_key();
    assert_eq!(running.reopen().status(), HostStatus::Connected);
}

#[test]
fn another_address_of_the_same_host_is_asked_about_and_kept_beside_the_first() {
    let lan = "https://192.0.2.77:47821";
    for knows_which_host_it_is in [true, false] {
        let computer = reachable();
        if !knows_which_host_it_is {
            computer.host.does_not_say_which_it_is();
        }
        let mut running = added(computer);
        let host = running.computer.host.clone();
        host.is_reachable_at(HOME, false);
        host.is_reachable_at(AWAY, false);
        host.answers_at(lan, Certificate::SelfSigned);
        running.pair();
        approve(&mut running);
        let id = running.state().hosts[0].id.clone();
        let same = AddingHost::SameHost {
            host: id.clone(),
            kind: HTTPS,
        };
        assert_eq!(running.adding(), Some(&same));
        running.apply(Action::AddAsConnectionMethod);
        assert_eq!(running.adding(), Some(&AddingHost::MethodAdded(id)));
        let first = (HTTPS, Some("192.0.2.20:47821"));
        let second = (HTTPS, Some("192.0.2.77:47821"));
        assert_eq!(ways(&running), [first, second]);
        assert_eq!(host.devices(), 2);
        assert_eq!(ways(&running.reopen()), [first, second]);
    }
}

#[test]
fn a_host_that_was_added_through_the_relay_gets_https_as_another_way() {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let mut running = added(computer);
    assert_eq!(ways(&running), [(RELAY, None)]);
    running.computer.host.answers_at(AWAY, Certificate::Trusted);
    running.pair();
    approve(&mut running);
    running.apply(Action::AddAsConnectionMethod);
    assert_eq!(
        ways(&running),
        [(RELAY, None), (HTTPS, Some("studio.example"))]
    );
}

#[test]
fn chats_work_and_a_lost_host_is_explained_and_found_again() {
    let mut running = added(reachable());
    let host = running.computer.host.clone();
    host.shows([purrdr_desktop_testing::FakeChat::new(
        "t1",
        "Refund retries",
    )]);
    running.settle();
    open(&mut running, "Refund retries");
    send(&mut running, "Check the logs");
    assert_eq!(outgoing(&running)[0].0, "Check the logs");

    host.is_reachable_at(HOME, false);
    let mut running = running.reopen();
    let troubled = HostStatus::Troubled;
    assert_eq!(running.status(), troubled(HostTrouble::Unreachable));
    host.is_reachable_at(HOME, true);
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);

    host.changes_its_key();
    let mut running = running.reopen();
    assert_eq!(running.status(), troubled(HostTrouble::DifferentHost));
    host.changes_its_key();
    running.finish_retries();
    assert_eq!(running.status(), troubled(HostTrouble::DifferentHost));
}

#[test]
fn links_and_fingerprints_are_never_written_or_printed() {
    let mut running = Running::on(unreachable());
    let host = running.computer.host.clone();
    let link = host.link();
    let mut printed = format!(
        "{:?}",
        Action::PairHost(purrdr_desktop_core::Typed::new(link.as_str()))
    );
    running.pair();
    printed += &format!("{:?}", running.state());
    running.apply(Action::CancelAddingHost);
    host.is_reachable_at(HOME, true);
    running.pair();
    printed += &format!("{:?}", running.state());
    approve(&mut running);
    printed += &format!("{:?}", running.state());
    printed += &running.settings();
    assert!(printed.contains("192.0.2.20:47821"));
    for secret in [&link, "K7QM-2XPA", &host.fingerprint(), TOKEN] {
        assert!(!printed.contains(secret), "洩漏了不該出現的內容");
    }
}
