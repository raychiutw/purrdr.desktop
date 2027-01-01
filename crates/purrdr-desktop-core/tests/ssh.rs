use crate::support;

use purrdr_desktop_core::{
    Action, AddingHost, AddingWay, ConnectionKind, HostStatus, HostTrouble, LeftOnHost,
    PairingFailure, PresentedHostKey, SshTrouble, TerminalSize, TerminalStatus, Typed, ViewAct,
    Viewer,
};
use purrdr_desktop_testing::{Computer, Error, FakeChat, FakeMessage, HostKey};
use support::Running;
use support::writing::{open, outgoing, send};

const STUDIO: &str = "me@studio.example -p 2222";
const SSH: ConnectionKind = ConnectionKind::Ssh;
const RELAY: ConnectionKind = ConnectionKind::Relay;

fn reachable() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.ssh().leads_to(STUDIO, &computer.host);
    computer
}

fn not_seen_before() -> Computer {
    let computer = reachable();
    computer.ssh().host_key_is(HostKey::New);
    computer
}

fn join(running: &mut Running, typed: &str) {
    running.apply(Action::AddHost);
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(typed)));
}

fn added() -> Running {
    let mut running = Running::on(reachable());
    join(&mut running, STUDIO);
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

fn presented(running: &Running) -> AddingHost {
    AddingHost::ConfirmHostKey(PresentedHostKey {
        destination: STUDIO.into(),
        algorithm: "ssh-ed25519".into(),
        fingerprint: running.computer.ssh().fingerprint(),
    })
}

fn assert_nothing_was_kept(running: &Running) {
    assert!(running.names().is_empty());
    assert_eq!(running.computer.host.devices(), 0);
    assert_eq!(running.computer.secrets.count(), 0);
    assert!(!running.settings().contains("studio"));
}

#[test]
fn a_host_is_added_with_what_is_typed_after_ssh() {
    let mut running = Running::on(reachable());
    running.apply(Action::AddHost);
    running.apply(Action::EnterSshDestination);
    let form = AddingHost::EnterSshDestination {
        not_a_destination: false,
    };
    assert_eq!(running.adding(), Some(&form));
    running.computer.ssh().answers(false);
    let typed = Typed::new("  ssh -p 2222 me@studio.example ");
    running.apply(Action::JoinOverSsh(typed));
    let connecting = AddingHost::Connecting(AddingWay::Ssh);
    assert_eq!(running.adding(), Some(&connecting));
    running.computer.ssh().answers(true);
    running.settle();
    let id = running.state().hosts[0].id.clone();
    assert_eq!(running.adding(), Some(&AddingHost::Added(id)));
    assert_eq!(ways(&running), [(SSH, Some(STUDIO))]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.dials(), 0);
    assert_eq!(running.computer.host.requests(), 0);
    let device = running.computer.host.device_name();
    assert_eq!(device.as_deref(), Some("Test Laptop"));
}

#[test]
fn the_kept_sign_in_connects_again_the_next_time() {
    let running = added();
    let signed_in = running.computer.ssh().times_signed_in();
    let running = running.reopen();
    assert_eq!(ways(&running), [(SSH, Some(STUDIO))]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.devices(), 1);
    assert_eq!(running.computer.ssh().times_signed_in(), signed_in);
}

#[test]
fn chats_conversations_and_the_terminal_work_over_ssh() {
    let mut running = added();
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a1", "Refunds fail at night")]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    open(&mut running, "Refund retries");
    assert_eq!(running.state().conversation().rows.len(), 1);
    send(&mut running, "Check the logs");
    assert_eq!(outgoing(&running)[0].0, "Check the logs");
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    let (columns, rows) = (80, 24);
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::FitTerminal(TerminalSize { columns, rows }),
    ));
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
}

#[test]
fn something_ssh_cannot_use_is_pointed_out_right_away() {
    let mut running = Running::on(reachable());
    for typed in ["", "ssh", "-v studio", "studio uptime", "ssh://studio"] {
        join(&mut running, typed);
        let expected = AddingHost::EnterSshDestination {
            not_a_destination: true,
        };
        assert_eq!(running.adding(), Some(&expected), "{typed}");
    }
    assert_eq!(running.computer.ssh().times_signed_in(), 0);
}

#[test]
fn a_new_host_key_is_shown_before_signing_in() {
    let mut running = Running::on(not_seen_before());
    join(&mut running, STUDIO);
    assert_eq!(running.adding(), Some(&presented(&running)));
    assert_eq!(running.computer.ssh().times_signed_in(), 0);
    assert!(running.computer.ssh().trusted().is_empty());

    running.apply(Action::ConfirmHostKey);
    let fingerprint = running.computer.ssh().fingerprint();
    assert_eq!(running.computer.ssh().trusted(), [fingerprint]);
    assert_eq!(ways(&running), [(SSH, Some(STUDIO))]);
    assert_eq!(running.reopen().status(), HostStatus::Connected);
}

#[test]
fn cancelling_at_the_host_key_keeps_nothing() {
    let mut running = Running::on(not_seen_before());
    join(&mut running, STUDIO);
    assert_eq!(running.adding(), Some(&presented(&running)));
    running.apply(Action::CancelAddingHost);
    assert_eq!(running.adding(), None);
    assert!(running.computer.ssh().trusted().is_empty());
    assert_eq!(running.computer.ssh().times_signed_in(), 0);
    assert_nothing_was_kept(&running);
}

#[test]
fn a_host_key_that_changes_after_it_was_confirmed_is_stopped() {
    let mut running = Running::on(not_seen_before());
    join(&mut running, STUDIO);
    running.computer.ssh().presents_another_key();
    running.apply(Action::ConfirmHostKey);
    let changed = PairingFailure::Ssh(SshTrouble::HostKeyChanged);
    assert_eq!(running.failure(), changed);
    running.apply(Action::ConfirmHostKey);
    assert_eq!(running.failure(), changed);
    assert!(running.computer.ssh().trusted().is_empty());
    assert_eq!(running.computer.ssh().times_signed_in(), 0);
    assert_nothing_was_kept(&running);
}

#[test]
fn every_failure_says_why_and_leads_back_to_the_form() {
    let mut running = Running::on(reachable());
    for (refusal, failure) in [
        (
            Error::SshNotInstalled,
            PairingFailure::Ssh(SshTrouble::NotInstalled),
        ),
        (
            Error::SshUnreachable,
            PairingFailure::Ssh(SshTrouble::Unreachable),
        ),
        (
            Error::SshPasswordRequired,
            PairingFailure::Ssh(SshTrouble::PasswordRequired),
        ),
        (
            Error::SshKeyRefused,
            PairingFailure::Ssh(SshTrouble::KeyRefused),
        ),
        (
            Error::SshHostKeyChanged,
            PairingFailure::Ssh(SshTrouble::HostKeyChanged),
        ),
        (
            Error::TailscaleSignInRequired,
            PairingFailure::Ssh(SshTrouble::TailscaleSignInNeeded),
        ),
        (
            Error::TailscaleSignInTimedOut,
            PairingFailure::Ssh(SshTrouble::TailscaleSignInTimedOut),
        ),
        (
            Error::TailscaleNotAllowed,
            PairingFailure::Ssh(SshTrouble::TailscaleNotAllowed),
        ),
        (
            Error::TailscaleOffline,
            PairingFailure::Ssh(SshTrouble::TailscaleOffline),
        ),
        (Error::HostNotInstalled, PairingFailure::HostNotInstalled),
        (Error::HostNotRunning, PairingFailure::HostNotRunning),
        (Error::HostTooOld, PairingFailure::HostTooOld),
        (Error::HostBusy, PairingFailure::HostBusy),
        (Error::ConnectionFailed, PairingFailure::Unknown),
    ] {
        running.computer.ssh().refuses(refusal);
        join(&mut running, STUDIO);
        let way = AddingWay::Ssh;
        let failed = AddingHost::Failed {
            way,
            failure,
            left_on_host: false,
        };
        assert_eq!(running.adding(), Some(&failed), "{refusal:?}");
        running.apply(Action::EnterSshDestination);
        let form = AddingHost::EnterSshDestination {
            not_a_destination: false,
        };
        assert_eq!(running.adding(), Some(&form));
    }
    assert_nothing_was_kept(&running);
    running.computer.ssh().refuses(None);
    running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
    assert_eq!(ways(&running), [(SSH, Some(STUDIO))]);
}

#[test]
fn cancelling_after_the_host_gave_access_takes_it_back() {
    let mut running = Running::on(reachable());
    running.computer.ssh().answers(false);
    join(&mut running, STUDIO);
    assert_eq!(running.computer.host.devices(), 1);
    running.apply(Action::CancelAddingHost);
    running.computer.ssh().answers(true);
    running.settle();
    assert_eq!(running.adding(), None);
    assert_eq!(running.state().left_on_host, None::<LeftOnHost>);
    assert_nothing_was_kept(&running);
}

#[test]
fn a_host_that_is_already_here_gets_ssh_as_another_way() {
    let mut running = Running::on(reachable());
    let host = running.computer.host.clone();
    let id = running.add(&host, "Studio Mac");
    join(&mut running, STUDIO);
    let asked = AddingHost::SameHost {
        host: id.clone(),
        kind: SSH,
    };
    assert_eq!(running.adding(), Some(&asked));
    running.apply(Action::CancelAddingHost);
    assert_eq!(ways(&running), [(RELAY, None)]);
    assert_eq!(running.computer.host.devices(), 1);

    join(&mut running, STUDIO);
    running.apply(Action::AddAsConnectionMethod);
    assert_eq!(running.adding(), Some(&AddingHost::MethodAdded(id)));
    assert_eq!(ways(&running), [(RELAY, None), (SSH, Some(STUDIO))]);
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.computer.host.devices(), 2);
}

#[test]
fn the_same_destination_renews_its_sign_in_and_another_one_is_another_way() {
    let mut running = added();
    let id = running.state().hosts[0].id.clone();
    let old = running.computer.host.tokens();
    join(&mut running, STUDIO);
    let already_here = AddingHost::AlreadyHere(id.clone());
    assert_eq!(running.adding(), Some(&already_here));
    assert_eq!(running.computer.host.devices(), 1);
    assert_ne!(running.computer.host.tokens(), old);

    let host = running.computer.host.clone();
    let shouted = "Me@studio.example -p 2222";
    running.computer.ssh().leads_to(shouted, &host);
    join(&mut running, shouted);
    let asked = AddingHost::SameHost {
        host: id,
        kind: SSH,
    };
    assert_eq!(running.adding(), Some(&asked));
    running.apply(Action::AddAsConnectionMethod);
    assert_eq!(ways(&running), [(SSH, Some(STUDIO)), (SSH, Some(shouted))]);

    running.computer.secrets.forget_all();
    let mut running = running.reopen();
    assert_eq!(running.status(), HostStatus::CredentialsMissing);
    join(&mut running, STUDIO);
    assert_eq!(running.adding(), Some(&already_here));
    assert_eq!(ways(&running).len(), 2);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_different_host_at_the_same_destination_is_added_as_a_new_one() {
    let mut running = added();
    let studio = running.computer.host.clone();
    let old = running.state().hosts[0].clone();
    let office = running.computer.another_host();
    office.identifies_as("office");
    running.computer.ssh().leads_to(STUDIO, &office);
    join(&mut running, STUDIO);
    let hosts = &running.state().hosts;
    assert_eq!(hosts.len(), 2);
    assert_eq!(hosts[0].service, old.service);
    assert_eq!(hosts[0].connections, old.connections);
    let new = hosts[1].id.clone();
    assert_eq!(running.adding(), Some(&AddingHost::Added(new)));
    assert_eq!(running.state().adding_connection_to, Some(old.id));
    assert_eq!((studio.devices(), office.devices()), (1, 1));
    assert_eq!(running.computer.secrets.count(), 2);
}

#[test]
fn only_what_may_pass_by_itself_is_tried_again() {
    for (refusal, trouble, tries_again) in [
        (Error::SshUnreachable, SshTrouble::Unreachable, true),
        (Error::SshNotInstalled, SshTrouble::NotInstalled, true),
        (
            Error::SshPasswordRequired,
            SshTrouble::PasswordRequired,
            false,
        ),
        (Error::SshKeyRefused, SshTrouble::KeyRefused, false),
        (Error::SshHostKeyChanged, SshTrouble::HostKeyChanged, false),
        (Error::SshHostKeyUnknown, SshTrouble::HostKeyUnknown, false),
        (Error::TailscaleOffline, SshTrouble::TailscaleOffline, true),
        (
            Error::TailscaleSignInTimedOut,
            SshTrouble::TailscaleSignInTimedOut,
            false,
        ),
        (
            Error::TailscaleSignInRequired,
            SshTrouble::TailscaleSignInNeeded,
            false,
        ),
        (
            Error::TailscaleNotAllowed,
            SshTrouble::TailscaleNotAllowed,
            false,
        ),
    ] {
        let running = added();
        running.computer.ssh().refuses(refusal);
        let mut running = running.reopen();
        let troubled = HostStatus::Troubled(HostTrouble::Ssh(trouble));
        assert_eq!(running.status(), troubled);
        running.computer.ssh().refuses(None);
        running.finish_retries();
        assert_eq!(
            running.status() == HostStatus::Connected,
            tries_again,
            "{refusal:?}"
        );
        let id = running.state().hosts[0].id.clone();
        running.apply(Action::TryHostAgain(id));
        assert_eq!(running.status(), HostStatus::Connected);
    }
}
