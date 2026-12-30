mod support;

use std::sync::atomic::Ordering;
use std::time::Duration;

use purrdr_desktop_core::{
    Action, ConnectionDraft, ConnectionId, ConnectionKind, EditingStep, HostStatus, HostTrouble,
    PairingFailure, PresentedHostKey, SshTrouble, Typed, WhyNotChanged,
};
use purrdr_desktop_testing::{Certificate, Computer, Error, HostKey};
use support::Running;
use support::writing::{open, two_chats};

const HOME: &str = "https://192.0.2.20:47821";
const AWAY: &str = "https://studio.example";
const STUDIO: &str = "me@studio.example -p 2222";
const MOVED: &str = "me@studio.lan -p 2222";
const CODE: &str = "K7QM-2XPA";

fn https(address: &str, code: &str) -> ConnectionDraft {
    ConnectionDraft::Https {
        address: Typed::new(address),
        code: Typed::new(code),
    }
}

fn ssh(host: &str, port: &str, user: &str) -> ConnectionDraft {
    ConnectionDraft::Ssh {
        host: Typed::new(host),
        port: Typed::new(port),
        user: Typed::new(user),
    }
}

fn moved() -> ConnectionDraft {
    ssh("studio.lan", "2222", "me")
}

fn finish(running: &mut Running) {
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    assert_eq!(running.status(), HostStatus::Connected);
}

fn over_https() -> Running {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.host.answers_at(AWAY, Certificate::Trusted);
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    let mut running = Running::on(computer);
    running.apply(Action::AddHost);
    running.apply(Action::EnterAddress);
    running.apply(Action::PairAt {
        address: Typed::new(AWAY),
        code: Typed::new(CODE),
    });
    approve(&mut running);
    finish(&mut running);
    running
}

fn over_ssh() -> Running {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.ssh().leads_to(STUDIO, &computer.host);
    let mut running = Running::on(computer);
    running.apply(Action::AddHost);
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
    finish(&mut running);
    running
}

fn approve(running: &mut Running) {
    running.computer.host.approve();
    running.wait(3);
}

fn method(running: &Running) -> ConnectionId {
    running.state().hosts[0].connections.current().id.clone()
}

fn address(running: &Running) -> Option<&str> {
    let current = running.state().hosts[0].connections.current();
    current.address.as_deref()
}

fn edit(running: &mut Running) {
    let host = running.state().hosts[0].id.clone();
    let method = method(running);
    running.apply(Action::EditConnection(host, method));
    assert_eq!(step(running), Some(&EditingStep::Filling));
}

fn save(running: &mut Running, draft: ConnectionDraft) {
    edit(running);
    running.apply(Action::SaveConnection(draft));
}

fn step(running: &Running) -> Option<&EditingStep> {
    let editing = running.state().editing_connection.as_ref();
    editing.map(|editing| &editing.step)
}

fn why(running: &Running) -> Option<WhyNotChanged> {
    match step(running) {
        Some(EditingStep::NotChanged(why)) => Some(*why),
        _ => None,
    }
}

fn may_save_anyway(running: &Running) -> bool {
    let editing = running.state().editing_connection.as_ref();
    editing.is_some_and(|editing| editing.may_save_anyway)
}

fn assert_unchanged(running: &Running, at: &str, tokens: &[String]) {
    assert_eq!(address(running), Some(at));
    assert_eq!(running.computer.host.tokens(), tokens);
    assert_eq!(running.computer.secrets.count(), 1);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn an_address_is_changed_after_pairing_there_again() {
    let mut running = over_https();
    let (id, old) = (method(&running), running.computer.host.tokens());
    save(&mut running, https(HOME, CODE));
    let confirm = EditingStep::ConfirmFingerprint {
        address: "192.0.2.20:47821".into(),
        fingerprint: running.computer.host.fingerprint(),
    };
    assert_eq!(step(&running), Some(&confirm));
    assert_unchanged(&running, "studio.example", &old);
    running.apply(Action::ConfirmWhileEditing);
    assert!(matches!(
        step(&running),
        Some(EditingStep::WaitingForApproval(_))
    ));
    approve(&mut running);
    assert_eq!(step(&running), None);
    assert_eq!(address(&running), Some("192.0.2.20:47821"));
    assert_eq!(method(&running), id);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.devices(), 1);
    assert_ne!(running.computer.host.tokens(), old);
    assert_eq!(running.computer.secrets.count(), 1);
    assert_eq!(running.names(), ["Studio Mac"]);
    let running = running.reopen();
    assert_eq!(address(&running), Some("192.0.2.20:47821"));
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn what_cannot_be_saved_is_pointed_out_before_anything_is_sent() {
    let mut running = over_https();
    let (old, asked) = (
        running.computer.host.tokens(),
        running.computer.host.asked_over_https().len(),
    );
    for (draft, expected) in [
        (https("studio example", CODE), WhyNotChanged::NotAnAddress),
        (https(HOME, ""), WhyNotChanged::NeedsCode),
        (ssh("studio", "", ""), WhyNotChanged::NotAnAddress),
    ] {
        save(&mut running, draft);
        assert_eq!(why(&running), Some(expected));
        assert!(!may_save_anyway(&running));
    }
    assert_eq!(running.computer.host.asked_over_https().len(), asked);
    assert_unchanged(&running, "studio.example", &old);

    let mut running = over_ssh();
    for port in ["0", "65536", "ssh", "22 -v"] {
        save(&mut running, ssh("studio", port, "me"));
        assert_eq!(why(&running), Some(WhyNotChanged::NotAnAddress), "{port}");
    }
}

#[test]
fn saving_what_did_not_change_only_closes() {
    let mut running = over_https();
    let old = running.computer.host.tokens();
    save(&mut running, https(" Studio.example:443 ", ""));
    assert_eq!(step(&running), None);
    assert_unchanged(&running, "studio.example", &old);

    let mut running = over_ssh();
    let old = running.computer.host.tokens();
    save(&mut running, ssh("studio.example", "2222", "me"));
    assert_eq!(step(&running), None);
    assert_unchanged(&running, STUDIO, &old);
}

#[test]
fn a_code_alone_signs_in_again_at_the_same_address() {
    let mut running = over_https();
    let old = running.computer.host.tokens();
    save(&mut running, https(AWAY, CODE));
    approve(&mut running);
    assert_eq!(step(&running), None);
    assert_eq!(address(&running), Some("studio.example"));
    assert_ne!(running.computer.host.tokens(), old);
    assert_eq!(running.computer.host.devices(), 1);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn another_destination_over_ssh_is_changed_once_it_signs_in() {
    let mut running = over_ssh();
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    running.computer.ssh().answers(false);
    save(&mut running, moved());
    assert_eq!(step(&running), Some(&EditingStep::Testing));
    assert_eq!(address(&running), Some(STUDIO));
    assert_eq!(running.status(), HostStatus::Connected);
    running.computer.ssh().answers(true);
    running.settle();
    assert_eq!(step(&running), None);
    assert_eq!(address(&running), Some(MOVED));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(host.devices(), 1);
    assert_eq!(host.lines(), 1);
}

#[test]
fn a_host_key_not_seen_before_is_confirmed_and_a_changed_one_stops() {
    let mut running = over_ssh();
    let host = running.computer.host.clone();
    let old = host.tokens();
    running.computer.ssh().leads_to(MOVED, &host);
    running.computer.ssh().host_key_is(HostKey::Changed);
    save(&mut running, moved());
    let changed = PairingFailure::Ssh(SshTrouble::HostKeyChanged);
    assert_eq!(why(&running), Some(WhyNotChanged::Failed(changed)));
    assert!(!may_save_anyway(&running));
    running.apply(Action::SaveConnectionAnyway);
    assert_eq!(address(&running), Some(STUDIO));

    running.computer.ssh().host_key_is(HostKey::New);
    running.apply(Action::SaveConnection(moved()));
    let confirm = EditingStep::ConfirmHostKey(PresentedHostKey {
        destination: MOVED.into(),
        algorithm: "ssh-ed25519".into(),
        fingerprint: running.computer.ssh().fingerprint(),
    });
    assert_eq!(step(&running), Some(&confirm));
    assert_unchanged(&running, STUDIO, &old);
    running.apply(Action::ConfirmWhileEditing);
    assert_eq!(step(&running), None);
    assert_eq!(address(&running), Some(MOVED));
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn another_host_is_never_saved() {
    let mut running = over_ssh();
    let old = running.computer.host.tokens();
    let office = running.computer.another_host();
    office.identifies_as("office");
    running.computer.ssh().leads_to(MOVED, &office);
    save(&mut running, moved());
    assert_eq!(why(&running), Some(WhyNotChanged::AnotherHost));
    assert!(!may_save_anyway(&running));
    assert_eq!(office.devices(), 0);
    assert_unchanged(&running, STUDIO, &old);

    let unknown = running.computer.another_host();
    running.computer.ssh().leads_to(MOVED, &unknown);
    running.apply(Action::SaveConnection(moved()));
    assert_eq!(why(&running), Some(WhyNotChanged::CannotTell));
    assert_eq!(unknown.devices(), 0);
    assert_unchanged(&running, STUDIO, &old);
}

#[test]
fn nothing_is_installed_on_a_host_while_editing() {
    let mut running = over_ssh();
    let host = running.computer.host.clone();
    let old = host.tokens();
    running.computer.ssh().leads_to(MOVED, &host);
    running.computer.ssh().setup().is_missing();
    save(&mut running, moved());
    let missing = WhyNotChanged::Failed(PairingFailure::HostNotInstalled);
    assert_eq!(why(&running), Some(missing));
    assert_eq!(running.computer.ssh().setup().times_installed(), 0);
    assert_unchanged(&running, STUDIO, &old);
}

#[test]
fn cancelling_or_failing_keeps_the_old_one() {
    let mut running = over_https();
    let old = running.computer.host.tokens();
    save(&mut running, https(HOME, CODE));
    running.apply(Action::CancelEditing);
    running.apply(Action::ConfirmWhileEditing);
    assert_eq!(step(&running), None);
    save(&mut running, https(HOME, CODE));
    running.apply(Action::ConfirmWhileEditing);
    running.apply(Action::CancelEditing);
    running.computer.host.approve();
    running.wait(60);
    assert_eq!(step(&running), None);
    assert_unchanged(&running, "studio.example", &old);

    let mut running = over_ssh();
    let host = running.computer.host.clone();
    let old = host.tokens();
    running.computer.ssh().leads_to(MOVED, &host);
    let secrets = running.computer.secrets.clone();
    secrets.cannot_save.store(true, Ordering::SeqCst);
    save(&mut running, moved());
    let not_saved = PairingFailure::NotSaved {
        left_on_host: false,
    };
    assert_eq!(why(&running), Some(WhyNotChanged::Failed(not_saved)));
    assert!(!may_save_anyway(&running));
    secrets.cannot_save.store(false, Ordering::SeqCst);
    assert_unchanged(&running, STUDIO, &old);
}

#[test]
fn settings_that_cannot_be_written_put_the_old_sign_in_back() {
    let mut running = over_ssh();
    let host = running.computer.host.clone();
    let old = host.tokens();
    running.computer.ssh().leads_to(MOVED, &host);
    let file = running.computer.settings_file();
    std::fs::remove_file(&file).ok();
    std::fs::create_dir_all(&file).unwrap();
    save(&mut running, moved());
    assert!(matches!(
        why(&running),
        Some(WhyNotChanged::Failed(PairingFailure::NotSaved { .. }))
    ));
    assert_eq!(address(&running), Some(STUDIO));
    assert_eq!(host.tokens(), old);
    host.goes_offline();
    host.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_destination_that_is_out_of_reach_is_only_saved_when_asked_and_signs_in_later() {
    let mut running = over_ssh();
    let host = running.computer.host.clone();
    let old = host.tokens();
    save(&mut running, moved());
    let unreachable = PairingFailure::Ssh(SshTrouble::Unreachable);
    assert_eq!(why(&running), Some(WhyNotChanged::Failed(unreachable)));
    assert!(may_save_anyway(&running));
    assert_unchanged(&running, STUDIO, &old);

    running.apply(Action::SaveConnectionAnyway);
    assert_eq!(step(&running), None);
    assert_eq!(address(&running), Some(MOVED));
    let trouble = HostTrouble::Ssh(SshTrouble::Unreachable);
    assert_eq!(running.status(), HostStatus::Troubled(trouble));

    let mut running = running.reopen();
    running.computer.ssh().leads_to(MOVED, &host);
    running.wait(60);
    assert_eq!(address(&running), Some(MOVED));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(host.devices(), 1);
    assert_ne!(host.tokens(), old);
    let running = running.reopen();
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_destination_saved_out_of_reach_still_has_to_be_the_same_host() {
    let mut running = over_ssh();
    save(&mut running, moved());
    running.apply(Action::SaveConnectionAnyway);
    let office = running.computer.another_host();
    office.identifies_as("office");
    running.computer.ssh().leads_to(MOVED, &office);
    running.wait(60);
    let elsewhere = HostStatus::Troubled(HostTrouble::IdentityChanged);
    assert_eq!(running.status(), elsewhere);
    assert_eq!(office.devices(), 0);
}

#[test]
fn an_address_saved_out_of_reach_waits_for_a_new_code() {
    let mut running = over_https();
    let old = running.computer.host.tokens();
    running.computer.host.is_reachable_at(HOME, false);
    save(&mut running, https(HOME, CODE));
    let unreachable = PairingFailure::HostUnreachable;
    assert_eq!(why(&running), Some(WhyNotChanged::Failed(unreachable)));
    assert!(may_save_anyway(&running));
    running.apply(Action::SaveConnectionAnyway);
    assert_eq!(address(&running), Some("192.0.2.20:47821"));
    assert_eq!(running.status(), HostStatus::CredentialsMissing);
    assert_eq!(running.computer.host.tokens(), old);

    running.computer.host.is_reachable_at(HOME, true);
    save(&mut running, https(HOME, ""));
    assert_eq!(why(&running), Some(WhyNotChanged::NeedsCode));
    running.apply(Action::SaveConnection(https(HOME, CODE)));
    running.apply(Action::ConfirmWhileEditing);
    approve(&mut running);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.devices(), 1);
}

#[test]
fn losing_the_host_while_it_decides_says_what_may_stay_on_it() {
    let mut running = over_https();
    save(&mut running, https(AWAY, CODE));
    let waiting = matches!(step(&running), Some(EditingStep::WaitingForApproval(_)));
    assert!(waiting, "{:?}", step(&running));
    running.computer.host.is_reachable_at(AWAY, false);
    running.wait(900);
    let editing = running.state().editing_connection.as_ref();
    let editing = editing.expect("編輯中");
    assert!(matches!(editing.step, EditingStep::NotChanged(_)));
    assert!(editing.left_on_host);
    running.computer.host.is_reachable_at(AWAY, true);
    running.apply(Action::SaveConnection(https(AWAY, CODE)));
    let editing = running.state().editing_connection.as_ref();
    assert!(!editing.expect("編輯中").left_on_host);
}

#[test]
fn a_code_that_is_not_accepted_cannot_be_saved_anyway() {
    let mut running = over_https();
    let refusal = (401, "pairing_code_invalid");
    running.computer.host.refuses_the_code(refusal);
    save(&mut running, https(HOME, CODE));
    running.apply(Action::ConfirmWhileEditing);
    assert!(matches!(why(&running), Some(WhyNotChanged::Failed(_))));
    assert!(!may_save_anyway(&running));
}

#[test]
fn the_open_chat_and_what_is_written_stay_when_the_method_in_use_changes() {
    let mut running = over_ssh();
    let host = running.computer.host.clone();
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    let chat = running.key("Refund retries");
    running.apply(Action::Write(chat, Typed::new("half a sentence")));
    running.computer.ssh().leads_to(MOVED, &host);
    save(&mut running, moved());
    assert_eq!(address(&running), Some(MOVED));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.opened(), Some("Refund retries"));
    assert_eq!(&*running.state().composer().draft, "half a sentence");
}

#[test]
fn only_addresses_and_destinations_can_be_edited() {
    let mut running = Running::with_a_host();
    let host = running.state().hosts[0].id.clone();
    let relay = method(&running);
    assert_eq!(
        running.state().hosts[0].connections.current().kind,
        ConnectionKind::Relay
    );
    running.apply(Action::EditConnection(host, relay));
    assert_eq!(step(&running), None);
}

#[test]
fn an_address_another_method_already_has_is_not_used_twice() {
    let mut running = over_ssh();
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::AddConnectionTo(id));
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(MOVED)));
    running.apply(Action::AddAsConnectionMethod);
    assert_eq!(running.state().hosts[0].connections.all().len(), 2);
    save(&mut running, moved());
    assert_eq!(why(&running), Some(WhyNotChanged::AlreadyUsed));
}

#[test]
fn removing_the_host_closes_the_form() {
    let mut running = over_ssh();
    edit(&mut running);
    running.remove_first();
    assert_eq!(step(&running), None);
}

#[test]
fn nothing_secret_is_told_when_the_state_is_printed() {
    let mut running = over_https();
    save(&mut running, https(HOME, CODE));
    running.apply(Action::ConfirmWhileEditing);
    let printed = format!("{:?}", https(HOME, CODE));
    assert!(!printed.contains("192.0.2.20"));
    let tells = |running: &Running, printed: &str| {
        let tokens = running.computer.host.tokens();
        let mut secrets = tokens.iter().map(String::as_str).chain([CODE]);
        secrets.any(|secret| printed.contains(secret) || running.settings().contains(secret))
    };
    assert!(!tells(&running, &printed));
    assert!(!tells(&running, &format!("{:?}", running.state())));
    approve(&mut running);
    assert_eq!(address(&running), Some("192.0.2.20:47821"));
    assert!(!tells(&running, &format!("{:?}", running.state())));
}

#[test]
fn trying_again_while_signing_in_at_the_new_place_leaves_one_device() {
    let mut running = over_ssh();
    save(&mut running, moved());
    running.apply(Action::SaveConnectionAnyway);
    assert_eq!(address(&running), Some(MOVED));
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    running.computer.ssh().answers(false);
    let id = running.state().hosts[0].id.clone();
    running.wait(5);
    running.apply(Action::TryHostAgain(id.clone()));
    running.apply(Action::TryHostAgain(id));
    running.computer.ssh().answers(true);
    running.wait(120);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(host.devices(), 1);
}

fn saved_out_of_reach_and_now_leading_there() -> Running {
    let mut running = over_ssh();
    save(&mut running, moved());
    running.apply(Action::SaveConnectionAnyway);
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    running
}

#[test]
fn the_new_place_is_used_at_once_even_if_the_old_one_no_longer_answers() {
    let mut running = saved_out_of_reach_and_now_leading_there();
    running.computer.ssh().never_answers_at(STUDIO);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::TryHostAgain(id));
    running.wait(2);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn leaving_the_app_finishes_signing_in_at_the_new_place() {
    let mut running = saved_out_of_reach_and_now_leading_there();
    let old = running.computer.host.tokens();
    running.computer.ssh().answers(false);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::TryHostAgain(id));
    let withdrawing = running.desktop.withdraw();
    running.computer.settle();
    running.computer.ssh().answers(true);
    let limit = Duration::from_secs(5);
    assert!(running.computer.finishes(withdrawing, limit));
    assert_eq!(running.computer.host.devices(), 1);
    assert_ne!(running.computer.host.tokens(), old);
    assert_eq!(running.reopen().status(), HostStatus::Connected);
}

#[test]
fn adding_the_old_address_again_never_takes_the_place_of_the_new_one() {
    let mut running = over_https();
    running.computer.host.is_reachable_at(HOME, false);
    save(&mut running, https(HOME, CODE));
    running.apply(Action::SaveConnectionAnyway);
    assert_eq!(address(&running), Some("192.0.2.20:47821"));
    running.apply(Action::AddHost);
    running.apply(Action::EnterAddress);
    running.apply(Action::PairAt {
        address: Typed::new(AWAY),
        code: Typed::new(CODE),
    });
    approve(&mut running);
    running.apply(Action::AddAsConnectionMethod);
    let connections = &running.state().hosts[0].connections;
    let addresses: Vec<_> = connections
        .all()
        .iter()
        .map(|it| it.address.as_deref())
        .collect();
    assert_eq!(
        addresses,
        [Some("192.0.2.20:47821"), Some("studio.example")]
    );
}

fn adds_ssh_too(running: &mut Running) {
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(STUDIO, &host);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::AddConnectionTo(id));
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
    running.apply(Action::AddAsConnectionMethod);
    assert_eq!(running.state().hosts[0].connections.all().len(), 2);
}

#[test]
fn a_second_method_asks_once_whether_to_use_others_by_itself() {
    let mut running = over_https();
    let id = running.state().hosts[0].id.clone();
    let asks = |running: &Running| running.state().hosts[0].asks_about_backup;
    assert!(!asks(&running));
    adds_ssh_too(&mut running);
    assert!(asks(&running));
    running.apply(Action::DeclineBackup(id.clone()));
    assert!(!asks(&running));
    assert!(!running.state().hosts[0].connections.tries_others());

    let mut running = running.reopen();
    let ssh = running.state().hosts[0].connections.all()[1].id.clone();
    running.apply(Action::RemoveConnection(id, ssh));
    adds_ssh_too(&mut running);
    assert!(!asks(&running));
}

#[test]
fn saying_yes_turns_it_on_and_ends_the_question() {
    let mut running = over_https();
    let id = running.state().hosts[0].id.clone();
    adds_ssh_too(&mut running);
    running.apply(Action::TryOtherConnections(id, true));
    assert!(!running.state().hosts[0].asks_about_backup);
    assert!(running.state().hosts[0].connections.tries_others());
}

#[test]
fn a_refused_key_may_be_saved_anyway_because_it_can_be_put_right_later() {
    let mut running = over_ssh();
    let host = running.computer.host.clone();
    running.computer.ssh().leads_to(MOVED, &host);
    running.computer.ssh().refuses(Error::SshKeyRefused);
    save(&mut running, moved());
    let refused = PairingFailure::Ssh(SshTrouble::KeyRefused);
    assert_eq!(why(&running), Some(WhyNotChanged::Failed(refused)));
    assert!(may_save_anyway(&running));
}
