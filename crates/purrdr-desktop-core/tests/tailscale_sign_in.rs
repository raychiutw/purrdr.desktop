use crate::support;

use purrdr_desktop_core::{
    Action, AddingHost, AddingWay, HostId, HostStatus, HostTrouble, Language, PairingFailure,
    SshTrouble, TailscaleSignIn, Typed,
};
use purrdr_desktop_testing::{Computer, Error, Installing, SIGN_IN_PAGE};
use support::Running;

const STUDIO: &str = "me@studio.example.ts.net";
const TIMED_OUT: SshTrouble = SshTrouble::TailscaleSignInTimedOut;

fn reachable() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.ssh().leads_to(STUDIO, &computer.host);
    computer
}

fn join(running: &mut Running) {
    running.apply(Action::AddHost);
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
}

fn added() -> Running {
    let mut running = Running::on(reachable());
    join(&mut running);
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    running
}

fn asked_again() -> Running {
    let running = added();
    running.computer.ssh().asks_to_sign_in_to_tailscale();
    running.reopen()
}

fn sign_in(running: &Running) -> &TailscaleSignIn {
    let sign_in = running.state().tailscale_sign_in.as_ref();
    sign_in.expect("要登入 Tailscale")
}

fn is_asked(running: &Running) -> bool {
    running.state().tailscale_sign_in.is_some()
}

fn ends(running: &mut Running, result: Result<(), Error>) {
    running.computer.ssh().tailscale_sign_in_ends(result);
    running.settle();
}

fn opens(running: &mut Running) {
    let key = sign_in(running).key;
    running.apply(Action::TailscaleSignInOpened(key));
}

fn host(running: &Running) -> HostId {
    running.state().hosts[0].id.clone()
}

#[test]
fn adding_a_host_goes_on_by_itself_after_the_sign_in() {
    let computer = reachable();
    computer.ssh().asks_to_sign_in_to_tailscale();
    let mut running = Running::on(computer);
    join(&mut running);
    let asked = sign_in(&running);
    assert_eq!(asked.destination, STUDIO);
    assert_eq!(asked.host, None);
    assert_eq!(asked.page(), SIGN_IN_PAGE);
    assert!(!asked.is_opened);
    let connecting = AddingHost::Connecting(AddingWay::Ssh);
    assert_eq!(running.adding(), Some(&connecting));

    opens(&mut running);
    assert!(sign_in(&running).is_opened);
    ends(&mut running, Ok(()));
    assert!(!is_asked(&running));
    let added = AddingHost::Added(host(&running));
    assert_eq!(running.adding(), Some(&added));
}

#[test]
fn cancelling_the_sign_in_stops_what_asked_for_it() {
    let computer = reachable();
    computer.ssh().asks_to_sign_in_to_tailscale();
    let mut running = Running::on(computer);
    join(&mut running);
    let key = sign_in(&running).key;
    running.apply(Action::CancelTailscaleSignIn(key));
    assert!(!is_asked(&running));
    let needed = PairingFailure::Ssh(SshTrouble::TailscaleSignInNeeded);
    assert_eq!(running.failure(), needed);
}

#[test]
fn giving_up_what_asked_takes_the_sign_in_away() {
    let computer = reachable();
    computer.ssh().asks_to_sign_in_to_tailscale();
    let mut running = Running::on(computer);
    join(&mut running);
    assert!(is_asked(&running));
    running.apply(Action::CancelAddingHost);
    running.wait(3);
    assert!(!is_asked(&running));
}

#[test]
fn a_known_host_is_named_and_connects_after_the_sign_in() {
    let mut running = asked_again();
    assert_eq!(sign_in(&running).host.as_deref(), Some("Studio Mac"));
    assert_eq!(sign_in(&running).destination, STUDIO);
    ends(&mut running, Ok(()));
    assert!(!is_asked(&running));
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_cancelled_sign_in_does_not_come_back_by_itself() {
    let mut running = asked_again();
    let key = sign_in(&running).key;
    running.apply(Action::CancelTailscaleSignIn(key));
    running.finish_retries();
    assert!(!is_asked(&running));
    let needed = HostTrouble::Ssh(SshTrouble::TailscaleSignInNeeded);
    assert_eq!(running.status(), HostStatus::Troubled(needed));
    let host = host(&running);
    running.apply(Action::TryHostAgain(host));
    assert!(is_asked(&running));
}

#[test]
fn a_sign_in_that_took_too_long_is_told_once_and_tried_again() {
    let mut running = asked_again();
    ends(&mut running, Err(Error::TailscaleSignInTimedOut));
    let id = host(&running);
    assert!(!is_asked(&running));
    assert_eq!(running.state().unfinished_sign_in, Some(id.clone()));
    let timed_out = HostStatus::Troubled(HostTrouble::Ssh(TIMED_OUT));
    assert_eq!(running.status(), timed_out);
    running.apply(Action::DismissUnfinishedSignIn);
    running.finish_retries();
    assert_eq!(running.state().unfinished_sign_in, None);
    assert!(!is_asked(&running));

    running.apply(Action::TryHostAgain(id.clone()));
    ends(&mut running, Err(Error::TailscaleSignInTimedOut));
    assert_eq!(running.state().unfinished_sign_in, Some(id.clone()));
    running.apply(Action::TryHostAgain(id));
    assert_eq!(running.state().unfinished_sign_in, None);
    ends(&mut running, Ok(()));
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_connection_test_waits_for_the_sign_in() {
    let mut running = added();
    let host = host(&running);
    running.computer.host.goes_offline();
    running.settle();
    running.computer.ssh().asks_to_sign_in_to_tailscale();
    running.apply(Action::TestConnection(host));
    assert!(is_asked(&running));
    running.wait(20);
    assert!(is_asked(&running));
    running.computer.host.comes_back();
    ends(&mut running, Ok(()));
    let test = running.state().connection_test.as_ref().expect("連線測試");
    assert!(test.is_over);
    assert_eq!(test.finding, None);
}

#[test]
fn the_sign_in_page_is_never_printed_or_copied_with_a_test() {
    let mut running = asked_again();
    let said = format!("{:?}", running.state());
    assert!(!said.contains("login.tailscale.com"), "{said}");
    ends(&mut running, Err(Error::TailscaleSignInTimedOut));
    let host = host(&running);
    running.apply(Action::TestConnection(host));
    ends(&mut running, Err(Error::TailscaleSignInTimedOut));
    let test = running.state().connection_test.as_ref().expect("連線測試");
    let report = test.report("0.1.0", Language::English);
    assert!(
        report.contains("Tailscale Sign-In Didn’t Finish"),
        "{report}"
    );
    assert!(!report.contains("login.tailscale.com"), "{report}");
}

#[test]
fn installing_the_host_service_also_waits_for_the_sign_in() {
    let computer = reachable();
    computer.ssh().setup().is_missing();
    computer.ssh().setup().installing(Installing::Works);
    computer.ssh().asks_to_sign_in_to_tailscale();
    let mut running = Running::on(computer);
    join(&mut running);
    ends(&mut running, Ok(()));
    let adding = running.adding();
    assert!(
        matches!(adding, Some(AddingHost::SettingUp(_))),
        "{adding:?}"
    );
    running.apply(Action::GoOnSettingUp);
    running.apply(Action::GoOnSettingUp);
    assert_eq!(running.adding(), Some(&AddingHost::Added(host(&running))));
}

#[test]
fn several_sign_ins_come_one_after_the_other() {
    let running = added();
    running.computer.ssh().asks_to_sign_in_to_tailscale();
    let mut running = running.reopen();
    join(&mut running);
    let first = sign_in(&running).key;
    running.apply(Action::CancelTailscaleSignIn(first));
    let second = sign_in(&running).key;
    assert_ne!(first, second);
    running.apply(Action::CancelTailscaleSignIn(second));
    assert!(!is_asked(&running));
}

#[test]
fn another_way_in_waits_while_i_am_asked_to_sign_in() {
    let mut running = added();
    let studio = running.computer.host.clone();
    running.pair_with(&studio.link());
    studio.approve();
    running.settle();
    running.apply(Action::AddAsConnectionMethod);
    let id = host(&running);
    let relay = running.state().hosts[0].connections.all()[1].id.clone();
    running.apply(Action::TryOtherConnections(id.clone(), true));
    running.apply(Action::TryRelayToo(id, true));
    running.computer.ssh().asks_to_sign_in_to_tailscale();
    let mut running = running.reopen();
    running.wait(40);
    let key = sign_in(&running).key;
    running.apply(Action::CancelTailscaleSignIn(key));
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
    let instead = running.state().hosts[0].using_instead();
    assert_eq!(instead.map(|method| &method.id), Some(&relay));
}
