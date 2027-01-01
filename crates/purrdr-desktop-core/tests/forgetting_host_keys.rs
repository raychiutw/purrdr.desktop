use crate::support;

use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use purrdr_desktop_core::{
    Action, AddingHost, ConnectionDraft, ConnectionId, ConnectionKind, HostId, HostStatus,
    PresentedHostKey, Typed,
};
use purrdr_desktop_testing::{Computer, Error, FakeHost, HostKey, Reply};
use support::Running;

const STUDIO: &str = "me@studio.example -p 2222";
const AS_ROOT: &str = "root@studio.example -p 2222";
const MOVED: &str = "me@studio.lan -p 2222";
const ELSEWHERE: &str = "me@studio.away -p 2222";
const AT_STUDIO: &str = "studio.example -p 2222";
const AT_MOVED: &str = "studio.lan -p 2222";
const AT_ELSEWHERE: &str = "studio.away -p 2222";
const LONGEST: Duration = Duration::from_secs(5);

fn join(running: &mut Running, host: &FakeHost, destination: &str) {
    running.computer.ssh().leads_to(destination, host);
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(destination)));
    running.apply(Action::ConfirmHostKey);
}

fn add(running: &mut Running, host: &FakeHost, destination: &str) -> HostId {
    running.apply(Action::AddHost);
    join(running, host, destination);
    let name = destination.into();
    running.apply(Action::FinishAddingHost { name });
    let hosts = &running.state().hosts;
    let added = hosts.last().expect("主機");
    assert_eq!(added.name, destination);
    added.id.clone()
}

fn add_way(running: &mut Running, host: &HostId, destination: &str) -> ConnectionId {
    let fake = running.computer.host.clone();
    running.apply(Action::AddConnectionTo(host.clone()));
    join(running, &fake, destination);
    running.apply(Action::AddAsConnectionMethod);
    running.apply(Action::CancelAddingHost);
    let methods = running.state().hosts[0].connections.all();
    let added = methods.last().expect("連線方式");
    assert_eq!(added.address.as_deref(), Some(destination));
    added.id.clone()
}

fn never_seen() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.ssh().host_key_is(HostKey::New);
    computer
}

fn over_ssh() -> (Running, HostId) {
    let mut running = Running::on(never_seen());
    let studio = running.computer.host.clone();
    let host = add(&mut running, &studio, STUDIO);
    assert_eq!(remembered(&running), [AT_STUDIO]);
    (running, host)
}

fn with_an_office_at(destination: &str) -> (Running, HostId, HostId) {
    let (mut running, studio) = over_ssh();
    let another = running.computer.another_host();
    another.identifies_as("office");
    let office = add(&mut running, &another, destination);
    (running, studio, office)
}

fn remembered(running: &Running) -> Vec<String> {
    let mut remembered = running.computer.ssh().remembers();
    remembered.sort();
    remembered
}

fn first_way(running: &Running) -> ConnectionId {
    running.state().hosts[0].connections.all()[0].id.clone()
}

fn save(running: &mut Running, host: &str, user: &str) {
    let id = running.state().hosts[0].id.clone();
    let way = first_way(running);
    running.apply(Action::EditConnection(id, way));
    running.apply(Action::SaveConnection(ConnectionDraft::Ssh {
        host: Typed::new(host),
        port: Typed::new("2222"),
        user: Typed::new(user),
    }));
}

#[test]
fn a_removed_host_is_confirmed_anew_when_it_comes_back() {
    let (mut running, host) = over_ssh();
    running.apply(Action::RemoveHost(host));
    assert!(remembered(&running).is_empty());
    assert!(running.state().host_keys_left.is_empty());

    running.computer.ssh().presents_another_key();
    running.apply(Action::AddHost);
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
    let asked = AddingHost::ConfirmHostKey(PresentedHostKey {
        destination: STUDIO.into(),
        algorithm: "ssh-ed25519".into(),
        fingerprint: running.computer.ssh().fingerprint(),
    });
    assert_eq!(running.adding(), Some(&asked));
}

#[test]
fn a_host_that_is_offline_is_forgotten_too() {
    let (mut running, host) = over_ssh();
    running.computer.host.replies(Reply::Offline);
    running.computer.ssh().refuses(Error::SshUnreachable);
    running.apply(Action::RemoveHost(host));
    running.finish_retries();
    assert!(running.names().is_empty());
    assert!(remembered(&running).is_empty());
}

#[test]
fn a_key_another_host_still_uses_stays_until_that_one_goes() {
    let (mut running, studio, office) = with_an_office_at(AS_ROOT);
    running.apply(Action::RemoveHost(studio));
    assert_eq!(running.names(), [AS_ROOT]);
    assert_eq!(remembered(&running), [AT_STUDIO]);
    assert_eq!(running.status(), HostStatus::Connected);
    running.apply(Action::RemoveHost(office));
    assert!(remembered(&running).is_empty());
}

#[test]
fn removing_only_the_way_over_ssh_forgets_its_key() {
    let mut running = Running::on(never_seen());
    let studio = running.computer.host.clone();
    let host = running.add(&studio, "Studio Mac");
    let way = add_way(&mut running, &host, STUDIO);
    let other = add_way(&mut running, &host, MOVED);
    assert_eq!(remembered(&running), [AT_STUDIO, AT_MOVED]);
    running.apply(Action::RemoveConnection(host.clone(), way));
    assert_eq!(remembered(&running), [AT_MOVED]);
    running.apply(Action::RemoveConnection(host, other));
    assert!(remembered(&running).is_empty());
    let ways = running.state().hosts[0].connections.all();
    assert_eq!(ways.len(), 1);
    assert_eq!(ways[0].kind, ConnectionKind::Relay);
}

#[test]
fn a_host_with_two_ways_to_the_same_place_leaves_nothing() {
    let (mut running, host) = over_ssh();
    add_way(&mut running, &host, AS_ROOT);
    let way = first_way(&running);
    running.apply(Action::RemoveConnection(host.clone(), way));
    assert_eq!(remembered(&running), [AT_STUDIO]);
    add_way(&mut running, &host, STUDIO);
    running.apply(Action::RemoveHost(host));
    assert!(remembered(&running).is_empty());
}

#[test]
fn a_changed_address_forgets_the_old_one() {
    let (mut running, _) = over_ssh();
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    save(&mut running, "studio.lan", "me");
    running.apply(Action::ConfirmWhileEditing);
    assert_eq!(remembered(&running), [AT_MOVED]);
    assert_eq!(host.devices(), 1);
    assert_eq!(running.state().left_on_host, None);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn changing_only_the_user_keeps_the_key() {
    let (mut running, _) = over_ssh();
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(AS_ROOT, &host);
    save(&mut running, "studio.example", "root");
    let address = running.state().hosts[0].connections.current();
    assert_eq!(address.address.as_deref(), Some(AS_ROOT));
    assert_eq!(remembered(&running), [AT_STUDIO]);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn an_address_saved_out_of_reach_keeps_the_old_key_until_it_has_moved() {
    let (mut running, id) = over_ssh();
    save(&mut running, "studio.lan", "me");
    running.apply(Action::SaveConnectionAnyway);
    assert_eq!(remembered(&running), [AT_STUDIO]);

    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    running.computer.ssh().host_key_is(HostKey::Recorded);
    running.apply(Action::TryHostAgain(id));
    running.wait(5);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(host.devices(), 1);
    assert_eq!(running.state().left_on_host, None);
    assert!(remembered(&running).is_empty());
}

#[test]
fn removing_a_host_that_has_not_moved_yet_forgets_where_it_was() {
    let (mut running, id) = over_ssh();
    save(&mut running, "studio.lan", "me");
    running.apply(Action::SaveConnectionAnyway);
    running.apply(Action::RemoveHost(id));
    assert_eq!(running.computer.host.devices(), 0);
    assert!(remembered(&running).is_empty());
}

#[test]
fn a_place_given_up_before_moving_there_is_forgotten() {
    let (mut running, _) = over_ssh();
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    save(&mut running, "studio.lan", "me");
    running.computer.ssh().setup().is_missing();
    running.apply(Action::ConfirmWhileEditing);
    running.apply(Action::SaveConnectionAnyway);
    assert_eq!(remembered(&running), [AT_STUDIO, AT_MOVED]);
    save(&mut running, "studio.away", "me");
    running.apply(Action::SaveConnectionAnyway);
    let current = running.state().hosts[0].connections.current();
    assert_eq!(current.address.as_deref(), Some(ELSEWHERE));
    assert!(!remembered(&running).contains(&AT_ELSEWHERE.to_owned()));
    assert_eq!(remembered(&running), [AT_STUDIO]);
}

#[test]
fn a_host_being_added_at_the_same_place_keeps_the_key() {
    let (mut running, studio) = over_ssh();
    let another = running.computer.another_host();
    another.identifies_as("office");
    running.computer.ssh().leads_to(AS_ROOT, &another);
    running.computer.ssh().answers(false);
    running.apply(Action::AddHost);
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(AS_ROOT)));
    running.apply(Action::RemoveHost(studio));
    assert_eq!(remembered(&running), [AT_STUDIO]);
    running.computer.ssh().answers(true);
    running.settle();
    assert_eq!(running.names().len(), 1);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_host_whose_sign_in_cannot_be_deleted_keeps_its_key() {
    let (mut running, host) = over_ssh();
    running.computer.secrets.cannot_delete.store(true, SeqCst);
    running.apply(Action::RemoveHost(host.clone()));
    assert_eq!(running.status(), HostStatus::NotRemoved);
    assert_eq!(remembered(&running), [AT_STUDIO]);
    running.computer.secrets.cannot_delete.store(false, SeqCst);
    running.apply(Action::RemoveHost(host));
    assert!(remembered(&running).is_empty());
}

#[test]
fn a_key_that_cannot_be_deleted_is_told_and_the_host_still_goes() {
    for trouble in [
        Error::LocalFile,
        Error::SshNotInstalled,
        Error::ConnectionFailed,
    ] {
        let (mut running, host) = over_ssh();
        running.computer.ssh().cannot_forget(trouble);
        running.apply(Action::RemoveHost(host));
        assert!(running.names().is_empty());
        assert_eq!(running.computer.secrets.count(), 0);
        assert_eq!(running.state().host_keys_left, [STUDIO], "{trouble:?}");
        assert_eq!(remembered(&running), [AT_STUDIO]);
        running.apply(Action::DismissHostKeysLeft);
        assert!(running.state().host_keys_left.is_empty());
    }
}

#[test]
fn quitting_right_after_removing_a_host_waits_until_its_key_is_gone() {
    let (mut running, host) = over_ssh();
    running.computer.ssh().is_slow_to_forget();
    running.desktop.apply(Action::RemoveHost(host));
    let withdrawing = running.desktop.withdraw();
    assert!(running.computer.finishes(withdrawing, LONGEST));
    assert_eq!(running.computer.secrets.count(), 0);
    assert!(remembered(&running).is_empty());
}

#[test]
fn quitting_right_after_changing_an_address_waits_until_the_old_key_is_gone() {
    let (mut running, _) = over_ssh();
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    running.computer.ssh().is_slow_to_forget();
    save(&mut running, "studio.lan", "me");
    running.apply(Action::ConfirmWhileEditing);
    assert_eq!(remembered(&running), [AT_STUDIO, AT_MOVED]);
    let withdrawing = running.desktop.withdraw();
    assert!(running.computer.finishes(withdrawing, LONGEST));
    assert_eq!(remembered(&running), [AT_MOVED]);
}

#[test]
fn a_key_kept_for_a_host_that_is_not_added_after_all_goes_too() {
    let (mut running, studio) = over_ssh();
    let another = running.computer.another_host();
    another.identifies_as("office");
    running.computer.ssh().leads_to(AS_ROOT, &another);
    running.computer.ssh().answers(false);
    running.apply(Action::AddHost);
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(AS_ROOT)));
    running.apply(Action::RemoveHost(studio));
    assert_eq!(remembered(&running), [AT_STUDIO]);
    running.apply(Action::CancelAddingHost);
    running.computer.ssh().answers(true);
    running.settle();
    assert_eq!(another.devices(), 0);
    assert_eq!(running.state().left_on_host, None);
    assert!(remembered(&running).is_empty());
}

#[test]
fn going_back_to_the_old_address_while_it_is_being_left_keeps_its_key() {
    let (mut running, _) = over_ssh();
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    running.computer.ssh().never_answers_at(STUDIO);
    save(&mut running, "studio.lan", "me");
    running.apply(Action::ConfirmWhileEditing);
    running.computer.ssh().refuses(Error::SshUnreachable);
    save(&mut running, "studio.example", "me");
    running.apply(Action::SaveConnectionAnyway);
    let current = running.state().hosts[0].connections.current();
    assert_eq!(current.address.as_deref(), Some(STUDIO));
    running.wait(60);
    assert_eq!(remembered(&running), [AT_STUDIO, AT_MOVED]);
}

#[test]
fn a_key_stays_while_another_host_is_still_signing_out_there() {
    let (mut running, _, office) = with_an_office_at(AS_ROOT);
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    running.computer.ssh().never_answers_at(STUDIO);
    save(&mut running, "studio.lan", "me");
    running.apply(Action::ConfirmWhileEditing);
    running.apply(Action::RemoveHost(office));
    assert_eq!(running.names(), [STUDIO]);
    assert_eq!(remembered(&running), [AT_STUDIO, AT_MOVED]);
    running.wait(60);
    assert_eq!(remembered(&running), [AT_MOVED]);
}

#[test]
fn a_key_that_is_still_needed_is_never_told_to_be_left_behind() {
    let (mut running, _) = over_ssh();
    running
        .computer
        .ssh()
        .cannot_forget(Error::ConnectionFailed);
    save(&mut running, "studio.lan", "me");
    running.apply(Action::SaveConnectionAnyway);
    let current = running.state().hosts[0].connections.current();
    assert_eq!(current.address.as_deref(), Some(MOVED));
    assert!(running.state().host_keys_left.is_empty());
    assert_eq!(remembered(&running), [AT_STUDIO]);
}
