use crate::support;

use std::fs;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use purrdr_desktop_core::{
    Action, AddingHost, AddingWay, HostStatus, LeftOnHost, PairingFailure, Typed,
};
use purrdr_desktop_testing::{FakeChat, TOKEN};
use support::Running;

const REVOKE: &str = "device.revoke_self";

fn approved_but_not_heard(running: &mut Running) {
    running.pair();
    running.computer.host.approve();
    running.computer.settle();
}

fn cannot_write_settings(running: &Running) {
    let file = running.computer.settings_file();
    fs::remove_file(&file).ok();
    fs::create_dir_all(&file).expect("擋住設定檔");
}

#[test]
fn a_cancelled_success_that_cannot_be_taken_back_says_so() {
    let mut running = Running::new();
    approved_but_not_heard(&mut running);
    running.computer.host.refuses(REVOKE, "internal_error");
    running.desktop.apply(Action::CancelAddingHost);
    running.settle();
    assert_eq!(running.adding(), None);
    assert!(running.names().is_empty());
    assert_eq!(running.computer.secrets.count(), 0);
    let left = running.state().left_on_host.clone();
    assert_eq!(left, Some(LeftOnHost { name: None }));
}

#[test]
fn a_cancelled_success_does_not_touch_the_attempt_that_came_after() {
    let mut running = Running::new();
    approved_but_not_heard(&mut running);
    let link = Typed::new(running.computer.host.link());
    running.desktop.apply(Action::CancelAddingHost);
    running.desktop.apply(Action::AddHost);
    running.desktop.apply(Action::PairHost(link));
    running.settle();
    let code = running.shown_code().map(str::to_owned);
    assert!(code.is_some());
    assert_eq!(code, running.computer.host.code());
    assert!(running.names().is_empty());

    running.computer.host.approve();
    running.settle();
    assert!(matches!(running.adding(), Some(AddingHost::Added(_))));
    assert_eq!(running.names(), ["Host"]);
    assert_eq!(running.computer.host.tokens(), [format!("{TOKEN}-2")]);
    assert_eq!(running.computer.secrets.count(), 1);
}

#[test]
fn pairing_again_keeps_the_new_sign_in_even_when_cancelled_too_late() {
    let mut running = Running::with_a_host();
    let id = running.state().hosts[0].id.clone();
    approved_but_not_heard(&mut running);
    running.desktop.apply(Action::CancelAddingHost);
    running.settle();
    assert_eq!(running.adding(), None);
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.state().hosts[0].id, id);
    let chat = FakeChat::new("t1", "Refund retries");
    running.computer.host.shows([chat]);
    running.settle();
    assert_eq!(running.chat_names(), ["Refund retries"]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.tokens(), [format!("{TOKEN}-2")]);
    assert_eq!(running.computer.secrets.count(), 1);
    assert_eq!(running.reopen().status(), HostStatus::Connected);
}

#[test]
fn pairing_again_says_when_the_old_sign_in_stays_on_the_host() {
    let mut running = Running::with_a_host();
    let id = running.state().hosts[0].id.clone();
    running.computer.host.refuses(REVOKE, "internal_error");
    approved_but_not_heard(&mut running);
    running.settle();
    assert_eq!(running.adding(), Some(&AddingHost::AlreadyHere(id)));
    let name = Some("Studio Mac".into());
    assert_eq!(running.state().left_on_host, Some(LeftOnHost { name }));
}

#[test]
fn what_cannot_be_kept_says_when_it_stays_on_the_host() {
    for cannot_save in [true, false] {
        let mut running = Running::new();
        running.pair();
        if cannot_save {
            running.computer.secrets.cannot_save.store(true, SeqCst);
        } else {
            cannot_write_settings(&running);
        }
        running.computer.host.refuses(REVOKE, "internal_error");
        running.computer.host.approve();
        running.settle();
        let left_on_host = true;
        assert_eq!(running.failure(), PairingFailure::NotSaved { left_on_host });
        assert_eq!(running.state().left_on_host, None);
        assert!(running.names().is_empty());
        assert_eq!(running.computer.secrets.count(), 0);
    }
}

#[test]
fn cancelling_while_it_is_being_undone_still_says_what_stays_on_the_host() {
    let mut running = Running::new();
    cannot_write_settings(&running);
    running.computer.host.refuses(REVOKE, "internal_error");
    approved_but_not_heard(&mut running);
    while running.adding() != Some(&AddingHost::Saving(AddingWay::Link)) {
        assert_eq!(running.take_in_one(), 1);
    }
    assert_eq!(running.take_in_one(), 1);
    assert_eq!(running.adding(), Some(&AddingHost::Saving(AddingWay::Link)));
    running.desktop.apply(Action::CancelAddingHost);
    running.settle();
    assert_eq!(running.adding(), None);
    assert!(running.names().is_empty());
    let left = running.state().left_on_host.clone();
    assert_eq!(left, Some(LeftOnHost { name: None }));
}

#[test]
fn pairing_a_host_that_is_removed_meanwhile_comes_to_an_end() {
    let mut running = Running::with_a_host();
    let id = running.state().hosts[0].id.clone();
    approved_but_not_heard(&mut running);
    running.desktop.apply(Action::RemoveHost(id));
    running.settle();
    assert_eq!(running.failure(), PairingFailure::Unknown);
    assert!(running.names().is_empty());
    assert_eq!(running.state().left_on_host, None);
    assert_eq!(running.computer.host.devices(), 0);
    assert_eq!(running.computer.secrets.count(), 0);
}

#[test]
fn removing_a_host_while_it_is_approved_again_leaves_nothing_behind() {
    let mut running = Running::with_a_host();
    let id = running.state().hosts[0].id.clone();
    running.pair();
    running.computer.host.approve();
    running.desktop.apply(Action::RemoveHost(id));
    running.settle();
    let kept = running.names().len();
    assert_eq!(running.computer.host.devices(), kept);
    assert_eq!(running.computer.secrets.count(), kept);
    assert_eq!(running.state().left_on_host, None);
}

#[test]
fn approving_the_same_host_twice_in_a_row_keeps_one_sign_in() {
    let mut running = Running::with_a_host();
    let link = Typed::new(running.computer.host.link());
    approved_but_not_heard(&mut running);
    running.desktop.apply(Action::CancelAddingHost);
    running.desktop.apply(Action::AddHost);
    running.desktop.apply(Action::PairHost(link));
    running.computer.settle();
    running.computer.host.approve();
    running.settle();
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.computer.host.devices(), 1);
    assert_eq!(running.computer.secrets.count(), 1);
    assert_eq!(running.state().left_on_host, None);
    assert_eq!(running.reopen().status(), HostStatus::Connected);
}

#[test]
fn asking_to_add_a_host_again_does_not_disturb_what_is_going_on() {
    let mut running = Running::new();
    running.pair();
    let code = running.shown_code().map(str::to_owned);
    running.pair();
    assert!(code.is_some());
    assert_eq!(running.shown_code().map(str::to_owned), code);
    assert_eq!(running.computer.host.requests(), 1);
    running.apply(Action::PasteAnotherLink);
    assert_eq!(running.shown_code().map(str::to_owned), code);

    running.computer.host.approve();
    running.settle();
    running.apply(Action::CancelAddingHost);
    assert_eq!(running.names(), ["Host"]);
    assert_eq!(running.computer.host.devices(), 1);
    running.apply(Action::AddHost);
    assert_eq!(
        running.adding(),
        Some(&AddingHost::PasteLink { problem: None })
    );
}

fn withdraws(running: &mut Running) {
    let withdrawing = running.desktop.withdraw();
    let limit = Duration::from_secs(5);
    assert!(running.computer.finishes(withdrawing, limit));
    assert_eq!(running.computer.host.devices(), 0);
    assert_eq!(running.computer.secrets.count(), 0);
}

#[test]
fn leaving_the_app_takes_back_a_sign_in_that_was_not_added_yet() {
    let mut running = Running::new();
    approved_but_not_heard(&mut running);
    assert_eq!(running.computer.host.devices(), 1);
    withdraws(&mut running);
    assert!(running.reopen().names().is_empty());
}

#[test]
fn leaving_the_app_takes_back_an_approval_that_crosses_it() {
    let mut running = Running::new();
    running.pair();
    running.computer.host.approve();
    withdraws(&mut running);
}

#[test]
fn leaving_the_app_takes_back_access_that_ssh_was_just_given() {
    const STUDIO: &str = "me@studio.example";
    let mut running = Running::new();
    let host = running.computer.host.clone();
    let ssh = running.computer.ssh().clone();
    ssh.leads_to(STUDIO, &host);
    ssh.answers(false);
    running.apply(Action::AddHost);
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
    assert_eq!(host.devices(), 1);
    let withdrawing = running.desktop.withdraw();
    running.computer.settle();
    ssh.answers(true);
    let limit = Duration::from_secs(5);
    assert!(running.computer.finishes(withdrawing, limit));
    assert_eq!(host.devices(), 0);
}

#[test]
fn leaving_the_app_keeps_a_host_that_was_already_added() {
    let mut running = Running::with_a_host();
    let withdrawing = running.desktop.withdraw();
    assert!(running.computer.finishes(withdrawing, Duration::ZERO));
    assert_eq!(running.computer.host.devices(), 1);
    assert_eq!(running.reopen().names(), ["Studio Mac"]);
}
