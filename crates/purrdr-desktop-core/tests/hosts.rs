use crate::support;

use std::fs;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use purrdr_desktop_core::{
    Action, AddingHost, HostStatus, HostTrouble, LeftOnHost, LinkProblem, PairingFailure,
    SecretStore as _, Typed,
};
use purrdr_desktop_testing::{
    APP_KEY, DialError, FailureReason, FakeChat, PAIRING_KEY, Reply, TOKEN,
};
use support::Running;

#[test]
fn an_approved_host_is_kept_after_reopening() {
    let mut running = Running::new();
    running.pair();
    let code = running.shown_code().expect("驗證碼").to_owned();
    assert_eq!(code.len(), 6);
    assert_eq!(Some(code), running.computer.host.code());
    assert_eq!(
        running.computer.host.device_name().as_deref(),
        Some("Test Laptop")
    );
    assert!(running.names().is_empty());

    running.computer.host.approve();
    running.settle();
    assert!(matches!(running.adding(), Some(AddingHost::Added(_))));
    assert_eq!(running.names(), ["Host"]);
    running.apply(Action::FinishAddingHost {
        name: "  Studio \n Mac ".into(),
    });
    assert_eq!(running.adding(), None);
    assert_eq!(running.names(), ["Studio Mac"]);

    let running = running.reopen();
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.requests(), 1);
}

#[test]
fn a_link_broken_over_lines_still_works() {
    let mut running = Running::new();
    let link = running.computer.host.link();
    let (start, end) = link.split_at(80);
    running.pair_with(&format!(" {start}\r\n{end}\n"));
    assert!(running.shown_code().is_some());
}

#[test]
fn something_that_is_not_a_link_can_be_pasted_again() {
    let mut running = Running::new();
    running.pair_with("https://example.com");
    assert_eq!(
        running.adding(),
        Some(&AddingHost::PasteLink {
            problem: Some(LinkProblem::NotALink)
        })
    );
    assert_eq!(running.computer.host.dials(), 0);
    let link = running.computer.host.link();
    running.apply(Action::PairHost(Typed::new(&link)));
    assert!(running.shown_code().is_some());
}

#[test]
fn every_failure_says_its_reason_and_is_not_tried_again() {
    use PairingFailure::*;
    let cases = [
        (
            Reply::Refuse(FailureReason::InvalidPairingCode),
            LinkNotAccepted,
        ),
        (
            Reply::Unreachable(DialError::Rejected(401)),
            LinkNotAccepted,
        ),
        (
            Reply::Refuse(FailureReason::NoApproverAvailable),
            NoApprover,
        ),
        (Reply::Refuse(FailureReason::NoApprovedDevice), NoApprover),
        (Reply::Refuse(FailureReason::UnsupportedVersion), HostTooOld),
        (Reply::Refuse(FailureReason::RateLimited), HostBusy),
        (Reply::Refuse(FailureReason::InvalidMessage), Unknown),
        (Reply::OldVersion, HostTooOld),
        (Reply::Offline, HostOffline),
        (Reply::Unreachable(DialError::Network), RelayUnreachable),
        (Reply::Unreachable(DialError::Rejected(409)), TooManyDevices),
        (Reply::Unreachable(DialError::Rejected(503)), RelayBusy),
    ];
    for (reply, failure) in cases {
        let mut running = Running::new();
        running.computer.host.replies(reply);
        running.pair();
        assert_eq!(running.failure(), failure, "{reply:?}");
        running.finish_retries();
        assert_eq!(running.failure(), failure, "{reply:?}");
        assert_eq!(running.computer.host.dials(), 1, "{reply:?}");
        assert!(running.names().is_empty());
        running.apply(Action::PasteAnotherLink);
        assert_eq!(
            running.adding(),
            Some(&AddingHost::PasteLink { problem: None })
        );
    }
}

#[test]
fn the_host_can_decline_or_let_the_request_expire() {
    let mut running = Running::new();
    running.pair();
    running.computer.host.deny();
    running.settle();
    assert_eq!(running.failure(), PairingFailure::Denied);

    running.apply(Action::PasteAnotherLink);
    running.pair();
    assert!(running.shown_code().is_some());
    running.computer.host.expire();
    running.settle();
    assert_eq!(running.failure(), PairingFailure::LinkNotAccepted);
}

fn may_be_left_on_the_host(running: &Running) -> bool {
    match running.adding() {
        Some(AddingHost::Failed { left_on_host, .. }) => *left_on_host,
        other => panic!("應該失敗:{other:?}"),
    }
}

#[test]
fn losing_the_host_while_it_decides_says_what_may_stay_on_it() {
    let mut running = Running::new();
    running.pair();
    assert!(running.shown_code().is_some());
    running.computer.host.hangs_up_while_waiting();
    running.settle();
    assert!(may_be_left_on_the_host(&running));
    assert_eq!(running.state().left_on_host, None);
    running.apply(Action::PasteAnotherLink);
    running.pair();
    running.computer.host.approve();
    running.settle();
    let saved = running.adding();
    assert!(matches!(saved, Some(AddingHost::Added(_))), "{saved:?}");
}

#[test]
fn cancelling_before_the_loss_is_shown_still_says_what_may_stay_on_the_host() {
    let mut running = Running::new();
    running.pair();
    running.computer.host.hangs_up_while_waiting();
    running.computer.settle();
    running.desktop.apply(Action::CancelAddingHost);
    running.settle();
    assert_eq!(running.adding(), None);
    let left = running.state().left_on_host.clone();
    assert_eq!(left, Some(LeftOnHost { name: None }));
}

#[test]
fn a_host_that_said_no_or_was_never_asked_has_nothing_left_on_it() {
    let mut running = Running::new();
    running.pair();
    running.computer.host.deny();
    running.settle();
    assert!(!may_be_left_on_the_host(&running));

    running.apply(Action::PasteAnotherLink);
    running.pair();
    running.computer.host.expire();
    running.settle();
    assert!(!may_be_left_on_the_host(&running));

    running.computer.host.goes_offline();
    running.apply(Action::PasteAnotherLink);
    running.pair();
    running.finish_retries();
    assert!(!may_be_left_on_the_host(&running));
}

#[test]
fn a_different_host_gets_no_request() {
    let mut running = Running::new();
    let link = running.computer.host.link_to_another_host();
    running.pair_with(&link);
    assert_eq!(running.failure(), PairingFailure::DifferentHost);
    assert_eq!(running.computer.host.requests(), 0);
}

#[test]
fn cancelling_withdraws_the_request() {
    let mut running = Running::new();
    running.pair();
    assert!(running.computer.host.is_waiting());
    running.apply(Action::CancelAddingHost);
    assert_eq!(running.adding(), None);
    assert!(!running.computer.host.is_waiting());
    running.computer.host.approve();
    running.finish_retries();
    assert_eq!(running.computer.host.devices(), 0);
    assert!(running.names().is_empty());
    assert_eq!(running.state().left_on_host, None);
}

#[test]
fn an_approval_that_crosses_a_cancellation_is_taken_back() {
    let mut running = Running::new();
    running.computer.host.replies(Reply::ApproveWhileCancelling);
    running.pair();
    running.apply(Action::CancelAddingHost);
    running.finish_retries();
    assert_eq!(running.computer.host.dials(), 2);
    assert_eq!(running.computer.host.devices(), 0);
    assert!(running.names().is_empty());
    assert_eq!(running.desktop.state().left_on_host, None);
}

#[test]
fn a_cancellation_the_host_did_not_confirm_says_what_may_stay_on_it() {
    let mut running = Running::new();
    let host = &running.computer.host;
    host.replies(Reply::LoseTheLineWhileCancelling);
    running.pair();
    running.apply(Action::CancelAddingHost);
    running.finish_retries();
    assert_eq!(running.adding(), None);
    assert!(running.names().is_empty());
    let left = running.state().left_on_host.clone();
    assert_eq!(left, Some(LeftOnHost { name: None }));
}

#[test]
fn an_approval_that_arrives_after_cancelling_is_taken_back() {
    let mut running = Running::new();
    running.pair();
    running.computer.host.approve();
    running.computer.settle();
    running.desktop.apply(Action::CancelAddingHost);
    running.settle();
    assert_eq!(running.computer.host.devices(), 0);
    assert_eq!(running.computer.secrets.count(), 0);
    assert!(running.names().is_empty());
}

#[test]
fn a_new_attempt_is_not_mixed_up_with_the_cancelled_one() {
    let mut running = Running::new();
    running.pair();
    let first = running.shown_code().expect("驗證碼").to_owned();
    running.apply(Action::CancelAddingHost);
    running.pair();
    let second = running.shown_code().expect("驗證碼").to_owned();
    assert_ne!(first, second);
    assert_eq!(Some(second), running.computer.host.code());
}

#[test]
fn without_secure_storage_the_host_is_never_contacted() {
    let mut running = Running::new();
    running.computer.secrets.cannot_load.store(true, SeqCst);
    running.pair();
    assert_eq!(running.failure(), PairingFailure::NoSecureStorage);
    assert_eq!(running.computer.host.dials(), 0);
}

#[test]
fn credentials_that_cannot_be_saved_fail_the_whole_thing() {
    let mut running = Running::new();
    running.pair();
    running.computer.secrets.cannot_save.store(true, SeqCst);
    running.computer.host.approve();
    running.settle();
    assert_eq!(
        running.failure(),
        PairingFailure::NotSaved {
            left_on_host: false
        }
    );
    assert_eq!(running.computer.host.devices(), 0);
    assert!(running.names().is_empty());
    assert!(running.reopen().names().is_empty());
}

#[test]
fn a_host_that_cannot_be_written_down_is_undone() {
    let mut running = Running::new();
    running.pair();
    let file = running.computer.settings_file();
    fs::create_dir_all(&file).expect("擋住設定檔");
    running.computer.host.approve();
    running.settle();
    assert_eq!(
        running.failure(),
        PairingFailure::NotSaved {
            left_on_host: false
        }
    );
    assert_eq!(running.computer.host.devices(), 0);
    assert_eq!(running.computer.secrets.count(), 0);
}

#[test]
fn hosts_get_names_that_can_be_told_apart_and_changed() {
    let mut running = Running::with_a_host();
    for _ in 0..2 {
        let another = running.computer.another_host();
        running.add(&another, " ");
    }
    assert_eq!(running.names(), ["Studio Mac", "Host", "Host 2"]);
    let host = running.desktop.state().hosts[1].id.clone();
    running.apply(Action::RenameHost(host.clone(), "Office PC".into()));
    running.apply(Action::RenameHost(host, "\t".into()));
    let running = running.reopen();
    assert_eq!(running.names(), ["Studio Mac", "Office PC", "Host 2"]);
}

#[test]
fn removing_a_host_takes_this_computer_off_it() {
    let mut running = Running::with_a_host();
    assert_eq!(running.computer.host.devices(), 1);
    running.remove_first();
    assert!(running.names().is_empty());
    assert_eq!(running.computer.host.devices(), 0);
    assert_eq!(running.computer.secrets.count(), 0);
    assert_eq!(running.desktop.state().left_on_host, None);
    assert!(running.reopen().names().is_empty());
}

#[test]
fn removing_an_unreachable_host_says_it_may_still_know_this_computer() {
    let mut running = Running::with_a_host();
    running.computer.host.replies(Reply::Offline);
    running.remove_first();
    assert_eq!(running.status(), HostStatus::Removing);
    running.finish_retries();
    assert!(running.names().is_empty());
    assert_eq!(running.computer.secrets.count(), 0);
    assert_eq!(
        running.desktop.state().left_on_host,
        Some(LeftOnHost {
            name: Some("Studio Mac".into())
        })
    );
    running.apply(Action::DismissLeftOnHost);
    assert_eq!(running.desktop.state().left_on_host, None);
}

#[test]
fn a_host_whose_credentials_cannot_be_erased_stays_in_the_list() {
    let mut running = Running::with_a_host();
    running.computer.secrets.cannot_delete.store(true, SeqCst);
    running.remove_first();
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.status(), HostStatus::NotRemoved);
}

#[test]
fn reopening_tells_when_credentials_are_unreadable_or_gone() {
    let running = Running::with_a_host();
    running.computer.secrets.cannot_load.store(true, SeqCst);
    let running = running.reopen();
    assert_eq!(running.status(), HostStatus::CredentialsUnreadable);
    running.computer.secrets.cannot_load.store(false, SeqCst);
    running.computer.secrets.forget_all();
    let running = running.reopen();
    assert_eq!(running.status(), HostStatus::CredentialsMissing);
}

fn locked() -> Running {
    let running = Running::with_a_host();
    let secrets = running.computer.secrets.clone();
    secrets.cannot_load.store(true, SeqCst);
    let before = secrets.times_loaded();
    let running = running.reopen();
    assert_eq!(running.status(), HostStatus::CredentialsUnreadable);
    assert_eq!(secrets.times_loaded(), before + 1);
    running
}

#[test]
fn unlocking_the_password_storage_connects_the_host_by_itself() {
    let mut running = locked();
    running.wait(30 * 60);
    assert_eq!(running.status(), HostStatus::CredentialsUnreadable);
    running.computer.secrets.cannot_load.store(false, SeqCst);
    running.wait(60);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.state().relays.len(), 1);
}

#[test]
fn a_locked_password_storage_asks_me_only_once_and_is_looked_at_ever_less_often() {
    let mut running = locked();
    let secrets = running.computer.secrets.clone();
    let asked = secrets.times_loaded();
    running.wait(60);
    let first_minute = secrets.times_loaded_quietly();
    assert!((3..=4).contains(&first_minute), "{first_minute}");
    running.wait(60 * 60);
    let in_an_hour = secrets.times_loaded_quietly() - first_minute;
    assert!((55..=61).contains(&in_an_hour), "{in_an_hour}");
    assert_eq!(secrets.times_loaded(), asked);

    let host = running.state().hosts[0].id.clone();
    running.apply(Action::TryHostAgain(host));
    assert_eq!(secrets.times_loaded(), asked + 1);
}

#[test]
fn nothing_is_looked_for_once_the_host_is_gone_or_purrdr_has_quit() {
    let mut running = locked();
    let secrets = running.computer.secrets.clone();
    running.wait(60);
    running.remove_first();
    assert!(running.names().is_empty());
    let looked = secrets.times_loaded_quietly();
    assert!(looked > 0);
    running.wait(10 * 60);
    assert_eq!(secrets.times_loaded_quietly(), looked);

    let mut running = locked();
    running.wait(60);
    let Running {
        computer, desktop, ..
    } = running;
    drop(desktop);
    computer.settle();
    let looked = computer.secrets.times_loaded_quietly();
    assert!(looked > 0);
    computer.wait(Duration::from_secs(10 * 60));
    assert_eq!(computer.secrets.times_loaded_quietly(), looked);
}

#[test]
fn credentials_found_missing_after_unlocking_are_not_looked_for_again() {
    let mut running = locked();
    let secrets = running.computer.secrets.clone();
    let name = secrets.names()[0].clone();
    secrets.cannot_load.store(false, SeqCst);
    let secret = secrets.load(&name).expect("讀得到").expect("還在");
    secrets.forget_all();
    running.wait(60);
    assert_eq!(running.status(), HostStatus::CredentialsMissing);
    secrets.put(&name, secret);
    running.wait(10 * 60);
    assert_eq!(running.status(), HostStatus::CredentialsMissing);
}

#[test]
fn one_unreadable_host_does_not_lose_the_others() {
    let running = Running::with_a_host();
    let mut settings: serde_json::Value =
        serde_json::from_str(&running.settings()).expect("設定檔");
    let hosts = settings["hosts"].as_array_mut().expect("主機");
    hosts.insert(0, serde_json::json!({"id": 3}));
    fs::write(running.computer.settings_file(), settings.to_string()).expect("寫入");
    assert_eq!(running.reopen().names(), ["Studio Mac"]);
}

#[test]
fn links_codes_keys_and_tokens_are_never_written_or_printed() {
    let mut running = Running::new();
    let link = running.computer.host.link();
    let mut printed = format!("{:?}", Action::PairHost(Typed::new(&link)));
    running.pair();
    printed += &format!("{:?}", running.desktop.state());
    let code = running.shown_code().expect("驗證碼").to_owned();
    running.computer.host.approve();
    running.settle();
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    printed += &format!("{:?}", running.desktop.state());
    printed += &running.settings();
    assert!(printed.contains("Studio Mac"));
    for secret in [
        link.as_str(),
        "K7QM-2XPA",
        "relay.example",
        code.as_str(),
        PAIRING_KEY,
        APP_KEY,
        TOKEN,
    ] {
        assert!(!printed.contains(secret), "洩漏了不該出現的內容");
    }
}

fn pair_again(running: &mut Running) {
    running.pair();
    running.computer.host.approve();
    running.settle();
}

#[test]
fn pairing_the_same_host_again_replaces_its_sign_in() {
    let mut running = Running::with_a_host();
    let id = running.state().hosts[0].id.clone();
    let host = running.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    running.apply(Action::TogglePin(running.key("Refund retries")));

    pair_again(&mut running);
    assert_eq!(running.adding(), Some(&AddingHost::AlreadyHere(id.clone())));
    running.apply(Action::FinishAddingHost {
        name: "Ignored".into(),
    });
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.state().hosts[0].id, id);
    assert_eq!(host.tokens(), [format!("{TOKEN}-2")]);
    assert_eq!(running.computer.secrets.count(), 1);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(host.lines(), 1);
    assert_eq!(running.pinned_names(), ["Refund retries"]);
    assert_eq!(running.reopen().status(), HostStatus::Connected);
}

#[test]
fn pairing_again_brings_back_a_host_that_removed_this_computer() {
    let mut running = Running::with_a_host();
    running.computer.host.removes_every_device();
    running.settle();
    assert_eq!(running.status(), HostStatus::Troubled(HostTrouble::Removed));
    pair_again(&mut running);
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn the_old_sign_in_stays_when_the_new_one_does_not_work() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    running.pair();
    host.replies(Reply::Offline);
    host.approve();
    running.finish_retries();
    assert_eq!(running.failure(), PairingFailure::HostOffline);
    assert!(host.tokens().contains(&TOKEN.to_owned()));
    host.comes_back();
    let running = running.reopen();
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn the_old_sign_in_stays_when_the_new_one_cannot_be_saved() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    running.pair();
    running.computer.secrets.cannot_save.store(true, SeqCst);
    host.approve();
    running.settle();
    assert_eq!(
        running.failure(),
        PairingFailure::NotSaved {
            left_on_host: false
        }
    );
    assert_eq!(host.tokens(), [TOKEN]);
    let running = running.reopen();
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn quitting_right_after_removing_a_host_waits_until_its_sign_in_is_gone() {
    let mut running = Running::with_a_host();
    let secrets = running.computer.secrets.clone();
    assert_eq!(secrets.count(), 1);
    secrets.is_slow_to_delete.store(true, SeqCst);
    let host = running.state().hosts[0].id.clone();
    running.desktop.apply(Action::RemoveHost(host));
    let withdrawing = running.desktop.withdraw();
    let limit = Duration::from_secs(5);
    assert!(running.computer.finishes(withdrawing, limit));
    assert_eq!(secrets.count(), 0);
}
