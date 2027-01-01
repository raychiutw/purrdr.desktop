use crate::support;

use purrdr_desktop_core::{
    Action, ConnectionDraft, ConnectionTest, HostStatus, Language, LinkPart, PartStatus, Text,
    Typed,
};
use purrdr_desktop_testing::{Certificate, Computer, Error, Herdr, HostKey};
use support::Running;

use LinkPart::*;
use PartStatus::*;

const HOME: &str = "https://192.0.2.20:47821";
const NEARBY: &str = "https://studio.local:47821";
const TAILNET: &str = "https://studio.example.ts.net";
const STUDIO: &str = "me@studio.lan -p 2222";
const CODE: &str = "K7QM-2XPA";

fn over_https(address: &str) -> Running {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.host.answers_at(address, Certificate::Trusted);
    let mut running = Running::on(computer);
    running.apply(Action::AddHost);
    running.apply(Action::EnterAddress);
    running.apply(Action::PairAt {
        address: Typed::new(address),
        code: Typed::new(CODE),
    });
    running.computer.host.approve();
    running.wait(3);
    finish(running)
}

fn over_ssh() -> Running {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.ssh().leads_to(STUDIO, &computer.host);
    let mut running = Running::on(computer);
    running.apply(Action::AddHost);
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
    finish(running)
}

fn on_this_computer() -> Running {
    let computer = Computer::new();
    computer.here().runs(&computer.host);
    let mut running = Running::on(computer);
    running.apply(Action::AddHost);
    running.apply(Action::JoinThisComputer);
    finish(running)
}

fn finish(mut running: Running) -> Running {
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    assert_eq!(running.status(), HostStatus::Connected);
    running
}

fn start(running: &mut Running) {
    let host = running.state().hosts[0].id.clone();
    running.apply(Action::TestConnection(host));
}

fn shown(running: &Running) -> &ConnectionTest {
    running.state().connection_test.as_ref().expect("連線測試")
}

fn test(running: &mut Running) -> &ConnectionTest {
    start(running);
    let test = shown(running);
    assert!(test.is_over, "{test:?}");
    test
}

fn parts(test: &ConnectionTest) -> Vec<LinkPart> {
    test.parts.iter().map(|(part, _)| *part).collect()
}

fn broken(test: &ConnectionTest) -> Option<LinkPart> {
    let place = test
        .parts
        .iter()
        .position(|(_, status)| *status == Problem)?;
    let (before, after) = test.parts.split_at(place);
    assert!(before.iter().all(|(_, status)| *status == Working));
    assert!(after[1..].iter().all(|(_, status)| *status == NotTested));
    Some(test.parts[place].0)
}

fn headline(test: &ConnectionTest) -> Option<Text> {
    test.finding.as_ref().map(|finding| finding.headline)
}

fn commands(test: &ConnectionTest) -> Vec<&'static str> {
    let steps = test.finding.iter().flat_map(|finding| &finding.steps);
    steps.filter_map(|step| step.command).collect()
}

#[test]
fn every_kind_of_connection_is_tested_part_by_part() {
    let relay = Running::with_a_host();
    let expected = [
        (
            relay,
            vec![
                ThisComputer,
                Network,
                RelayService,
                HostOnRelay,
                HostPurrdr,
                Agents,
            ],
        ),
        (
            over_https(HOME),
            vec![ThisComputer, Network, HostLink, HostPurrdr, Agents],
        ),
        (
            over_ssh(),
            vec![ThisComputer, Network, SignIn, HostPurrdr, Agents],
        ),
        (on_this_computer(), vec![ThisComputer, HostPurrdr, Agents]),
    ];
    for (mut running, expected) in expected {
        let test = test(&mut running);
        assert_eq!(parts(test), expected);
        assert!(test.parts.iter().all(|(_, status)| *status == Working));
        assert_eq!(test.finding, None);
        assert_eq!(running.status(), HostStatus::Connected);
        assert_eq!(running.computer.host.devices(), 1);
    }
}

#[test]
fn an_address_nearby_that_cannot_be_reached_is_the_network() {
    let mut running = over_https(NEARBY);
    running.computer.host.is_reachable_at(NEARBY, false);
    let test = test(&mut running);
    assert_eq!(broken(test), Some(Network));
    assert_eq!(headline(test), Some(Text::HostUnreachable));
}

#[test]
fn an_address_elsewhere_that_does_not_answer_is_the_link() {
    for address in [HOME, TAILNET] {
        let mut running = over_https(address);
        running.computer.host.is_reachable_at(address, false);
        let test = test(&mut running);
        assert_eq!(broken(test), Some(HostLink), "{address}");
        assert_eq!(headline(test), Some(Text::HostDidNotAnswer));
        assert_eq!(commands(test), ["purrdr status"]);
    }
}

#[test]
fn a_host_that_left_the_relay_is_told_apart_from_the_relay() {
    let mut running = Running::with_a_host();
    running.computer.host.goes_offline();
    running.settle();
    let test = test(&mut running);
    assert_eq!(broken(test), Some(HostOnRelay));
    assert_eq!(headline(test), Some(Text::HostNotOnline));
    assert_eq!(commands(test), ["purrdr status"]);
}

#[test]
fn what_stops_ssh_is_told_apart() {
    for (error, part, told) in [
        (Error::SshNotInstalled, Some(ThisComputer), Text::NoSsh),
        (Error::SshUnreachable, Some(Network), Text::HostUnreachable),
        (
            Error::SshPasswordRequired,
            Some(SignIn),
            Text::HostRefusesSignIn,
        ),
        (Error::SshKeyRefused, Some(SignIn), Text::HostRefusesSignIn),
        (
            Error::TailscaleSignInRequired,
            Some(SignIn),
            Text::TailscaleSignInNeeded,
        ),
        (
            Error::TailscaleSignInTimedOut,
            Some(SignIn),
            Text::TailscaleSignInNotFinished,
        ),
        (
            Error::TailscaleOffline,
            Some(Network),
            Text::CannotReachOverTailscale,
        ),
        (
            Error::TailscaleNotAllowed,
            Some(SignIn),
            Text::TailscaleNotAllowed,
        ),
        (
            Error::HostNotInstalled,
            Some(HostPurrdr),
            Text::NoHostService,
        ),
        (
            Error::HostNotRunning,
            Some(HostPurrdr),
            Text::PurrdrNotRunning,
        ),
        (Error::HostTooOld, Some(HostPurrdr), Text::PurrdrTooOld),
        (Error::ConnectionFailed, None, Text::CannotConnect),
    ] {
        let mut running = over_ssh();
        running.computer.ssh().refuses(error);
        let test = test(&mut running);
        assert_eq!(broken(test), part, "{error:?}");
        assert_eq!(headline(test), Some(told), "{error:?}");
        assert!(!test.finding.as_ref().unwrap().steps.is_empty());
    }
}

#[test]
fn a_changed_host_key_stops_at_the_sign_in() {
    let mut running = over_ssh();
    running.computer.ssh().host_key_is(HostKey::Changed);
    let test = test(&mut running);
    assert_eq!(broken(test), Some(SignIn));
    assert_eq!(headline(test), Some(Text::SshHostKeyChanged));
}

#[test]
fn another_host_answering_is_never_called_working() {
    let mut running = over_ssh();
    running.computer.host.identifies_as("office");
    let test = test(&mut running);
    assert_eq!(broken(test), Some(SignIn));
    assert_eq!(headline(test), Some(Text::NotTheHostYouAdded));
}

#[test]
fn a_changed_certificate_is_not_called_another_host() {
    let computer = Computer::new();
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    let mut running = Running::on(computer);
    running.apply(Action::AddHost);
    running.apply(Action::EnterAddress);
    running.apply(Action::PairAt {
        address: Typed::new(HOME),
        code: Typed::new(CODE),
    });
    running.apply(Action::ConfirmFingerprint);
    running.computer.host.approve();
    running.wait(3);
    let mut running = finish(running);
    running.computer.host.certificate_changes();
    let test = test(&mut running);
    assert_eq!(broken(test), Some(HostLink));
    assert_eq!(headline(test), Some(Text::HostCertificateChanged));
}

#[test]
fn a_device_the_host_removed_has_to_sign_in_again() {
    let mut running = over_https(HOME);
    running.computer.host.removes_every_device();
    running.settle();
    let test = test(&mut running);
    assert_eq!(broken(test), Some(HostLink));
    assert_eq!(headline(test), Some(Text::ComputerWasRemoved));
}

#[test]
fn a_sign_in_that_is_missing_or_locked_is_told_without_asking_the_host() {
    let mut running = over_https(HOME);
    running.computer.secrets.forget_all();
    let missing = test(&mut running);
    assert_eq!(broken(missing), Some(HostLink));
    assert_eq!(headline(missing), Some(Text::NotSignedInHere));
    let secrets = running.computer.secrets.clone();
    secrets
        .cannot_load
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let locked = test(&mut running);
    assert_eq!(broken(locked), Some(ThisComputer));
    assert_eq!(headline(locked), Some(Text::NoSecureStorage));
}

#[test]
fn herdr_that_is_not_ready_is_the_last_part() {
    for (herdr, told, expected) in [
        (Herdr::NotInstalled, Text::HostHasNoHerdr, vec![]),
        (Herdr::NotRunning, Text::HerdrIsNotRunning, vec!["herdr"]),
    ] {
        let mut running = over_https(HOME);
        running.computer.host.herdr(herdr);
        running.settle();
        let test = test(&mut running);
        assert_eq!(broken(test), Some(Agents));
        assert_eq!(headline(test), Some(told));
        assert_eq!(commands(test), expected);
    }
}

#[test]
fn a_test_shows_where_it_is_and_can_be_cancelled() {
    let mut running = over_https(HOME);
    running.computer.host.is_silent_at(HOME, true);
    start(&mut running);
    let test = shown(&running);
    assert!(!test.is_over);
    assert_eq!(test.parts[0].1, Working);
    assert_eq!(test.parts[1].1, Testing);
    assert_eq!(test.parts[2].1, NotTested);
    running.apply(Action::CloseConnectionTest);
    assert_eq!(running.state().connection_test, None);
    running.wait(90);
    assert_eq!(running.state().connection_test, None);
}

#[test]
fn a_test_that_gets_no_answer_ends_by_itself() {
    let mut running = over_https(HOME);
    running.computer.host.is_silent_at(HOME, true);
    start(&mut running);
    running.wait(90);
    let test = shown(&running);
    assert!(test.is_over);
    assert_eq!(broken(test), Some(HostLink));
}

#[test]
fn it_can_be_tested_again_after_putting_it_right() {
    let mut running = over_https(HOME);
    running.computer.host.is_reachable_at(HOME, false);
    assert!(test(&mut running).finding.is_some());
    running.computer.host.is_reachable_at(HOME, true);
    assert_eq!(test(&mut running).finding, None);
}

#[test]
fn the_result_to_copy_has_no_address_account_key_or_token() {
    let mut running = over_ssh();
    running.computer.ssh().refuses(Error::SshKeyRefused);
    start(&mut running);
    let version = running.state().version.clone();
    let told = shown(&running).report(&version, Language::English);
    let lines: Vec<_> = told.lines().collect();
    assert!(lines[0].starts_with("Purrdr connection test · "), "{told}");
    assert_eq!(
        lines[1..7],
        [
            "Method: SSH",
            "This computer: OK",
            "Connection to the host: OK",
            "Signing in to the host: Problem (The Host Didn’t Let You In)",
            "Purrdr on the host: Not tested",
            "Your coding agents: Not tested",
        ]
    );
    assert!(lines[7].starts_with(&format!("Purrdr {version} · ")));
    let tokens = running.computer.host.tokens();
    let fingerprint = running.computer.ssh().fingerprint();
    let secrets = ["studio", "me@", "2222", "Studio Mac", fingerprint.as_str()];
    for secret in secrets.into_iter().chain(tokens.iter().map(String::as_str)) {
        assert!(!told.contains(secret), "{secret}");
    }
    let told = shown(&running).report(&version, Language::TraditionalChinese);
    assert!(
        told.contains("登入主機：有問題（主機不讓你登入）"),
        "{told}"
    );
}

#[test]
fn removing_the_host_ends_the_test() {
    let mut running = over_https(HOME);
    test(&mut running);
    running.remove_first();
    assert_eq!(running.state().connection_test, None);
}

#[test]
fn testing_the_relay_never_cuts_off_the_line_in_use() {
    let mut running = Running::with_a_host();
    let dials = running.computer.host.dials();
    assert_eq!(test(&mut running).finding, None);
    running.settle();
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.dials(), dials);
    assert_eq!(running.computer.host.lines(), 1);
}

#[test]
fn a_host_that_comes_back_is_connected_again_after_the_test() {
    let mut running = Running::with_a_host();
    running.computer.host.goes_offline();
    running.wait(60);
    assert_eq!(broken(test(&mut running)), Some(HostOnRelay));
    running.computer.host.comes_back();
    assert_eq!(test(&mut running).finding, None);
    running.settle();
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.lines(), 1);
}

#[test]
fn a_line_lost_during_the_test_is_not_blamed_on_purrdr() {
    let mut running = Running::with_a_host();
    running.computer.host.holds_lists();
    start(&mut running);
    running.settle();
    running.computer.host.goes_offline();
    running.wait(20);
    let test = shown(&running);
    assert_eq!(broken(test), Some(HostOnRelay));
    assert_eq!(headline(test), Some(Text::HostNotOnline));
}

#[test]
fn a_host_the_relay_reaches_but_that_never_answers_is_the_host() {
    let mut running = Running::with_a_host();
    running.computer.host.falls_silent();
    running.settle();
    start(&mut running);
    running.wait(30);
    assert_eq!(broken(shown(&running)), Some(HostOnRelay));
}

#[test]
fn nothing_else_dials_the_relay_until_the_test_is_over() {
    let mut running = Running::with_a_host();
    running.computer.host.goes_offline();
    running.wait(20);
    assert!(matches!(running.status(), HostStatus::Troubled(_)));
    running.computer.host.falls_silent();
    start(&mut running);
    running.settle();
    let dials = running.computer.host.dials();
    let host = running.state().hosts[0].id.clone();
    running.apply(Action::TryHostAgain(host));
    running.wait(20);
    assert!(!shown(&running).is_over);
    assert_eq!(running.computer.host.dials(), dials);
    running.computer.host.comes_back();
    running.apply(Action::CloseConnectionTest);
    running.wait(2);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.lines(), 1);
}

#[test]
fn trying_another_method_does_not_go_back_to_the_relay_during_the_test() {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let mut running = Running::with_the_host_of(computer);
    running.computer.host.answers_at(HOME, Certificate::Trusted);
    let host = running.state().hosts[0].id.clone();
    let relay = running.state().hosts[0].connections.current().id.clone();
    running.apply(Action::AddConnectionTo(host.clone()));
    running.apply(Action::EnterAddress);
    running.apply(Action::PairAt {
        address: Typed::new(HOME),
        code: Typed::new(CODE),
    });
    running.computer.host.approve();
    running.wait(3);
    running.apply(Action::AddAsConnectionMethod);
    running.apply(Action::UseConnection(host.clone(), relay));
    running.apply(Action::TryOtherConnections(host, true));
    running.settle();
    assert_eq!(running.status(), HostStatus::Connected);
    running.computer.host.is_silent_at(HOME, true);
    running.computer.host.falls_silent();
    running.wait(20);
    start(&mut running);
    running.settle();
    let dials = running.computer.host.dials();
    running.wait(20);
    assert!(!shown(&running).is_over);
    assert_eq!(running.computer.host.dials(), dials);
}

#[test]
fn a_host_that_does_not_list_its_chats_is_not_answering() {
    let mut running = over_https(HOME);
    running.computer.host.holds_lists();
    start(&mut running);
    running.wait(20);
    let test = shown(&running);
    assert_eq!(broken(test), Some(HostPurrdr));
    assert_eq!(headline(test), Some(Text::PurrdrDoesNotAnswer));
}

#[test]
fn testing_a_new_destination_signs_in_once() {
    let mut running = over_ssh();
    let host = running.state().hosts[0].id.clone();
    let method = running.state().hosts[0].connections.current().id.clone();
    running.apply(Action::EditConnection(host, method));
    running.apply(Action::SaveConnection(ConnectionDraft::Ssh {
        host: Typed::new("studio.home"),
        port: Typed::default(),
        user: Typed::new("me"),
    }));
    running.apply(Action::SaveConnectionAnyway);
    let studio = running.computer.host.clone();
    running.computer.ssh().leads_to("me@studio.home", &studio);
    assert_eq!(test(&mut running).finding, None);
    running.wait(120);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(studio.devices(), 1);
}
