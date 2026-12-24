use std::fs;
use std::sync::atomic::Ordering::SeqCst;

use purrdr_desktop_core::{
    Action, AddingHost, Desktop, HostStatus, LeftOnHost, PairingFailure, PairingLink, Update,
    Updates,
};
use purrdr_desktop_testing::{
    APP_KEY, Computer, DialError, FailureReason, PAIRING_KEY, Reply, TOKEN,
};

struct Running {
    computer: Computer,
    desktop: Desktop,
    updates: Updates,
}

impl Running {
    fn new() -> Self {
        Self::on(Computer::new())
    }

    fn on(computer: Computer) -> Self {
        let mut desktop = computer.open("en-US");
        let updates = desktop.take_updates().expect("更新");
        let mut running = Self {
            computer,
            desktop,
            updates,
        };
        running.settle();
        running
    }

    fn with_a_host() -> Self {
        let mut running = Self::new();
        running.pair();
        running.computer.host.approve();
        running.settle();
        running.apply(Action::FinishAddingHost {
            name: "Studio Mac".into(),
        });
        assert_eq!(running.names(), ["Studio Mac"]);
        running
    }

    fn reopen(self) -> Self {
        drop(self.desktop);
        Self::on(self.computer)
    }

    fn apply(&mut self, action: Action) {
        self.desktop.apply(action);
        self.settle();
    }

    fn settle(&mut self) {
        self.computer.settle();
        self.take_in();
    }

    fn finish_retries(&mut self) {
        self.computer.finish_retries();
        self.take_in();
    }

    fn take_in(&mut self) {
        while let Some(update) = ready(&mut self.updates) {
            self.desktop.receive(update);
            self.computer.settle();
        }
    }

    fn pair(&mut self) {
        let link = self.computer.host.link();
        self.pair_with(&link);
    }

    fn pair_with(&mut self, link: &str) {
        self.apply(Action::AddHost);
        self.apply(Action::PairHost(PairingLink::new(link)));
    }

    fn adding(&self) -> Option<&AddingHost> {
        self.desktop.state().adding_host.as_ref()
    }

    fn shown_code(&self) -> Option<&str> {
        match self.adding() {
            Some(AddingHost::WaitingForApproval(code)) => Some(code.digits()),
            _ => None,
        }
    }

    fn failure(&self) -> PairingFailure {
        match self.adding() {
            Some(AddingHost::Failed(failure)) => *failure,
            other => panic!("應該失敗:{other:?}"),
        }
    }

    fn names(&self) -> Vec<&str> {
        let hosts = &self.desktop.state().hosts;
        hosts.iter().map(|host| host.name.as_str()).collect()
    }

    fn status(&self) -> HostStatus {
        self.desktop.state().hosts[0].status
    }

    fn remove_first(&mut self) {
        let host = self.desktop.state().hosts[0].id.clone();
        self.apply(Action::RemoveHost(host));
    }

    fn settings(&self) -> String {
        fs::read_to_string(self.computer.settings_file()).unwrap_or_default()
    }
}

fn ready(updates: &mut Updates) -> Option<Update> {
    use std::task::{Context, Poll, Waker};
    let next = std::pin::pin!(updates.next());
    match next.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(update) => update,
        Poll::Pending => None,
    }
}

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
    assert_eq!(running.status(), HostStatus::Ready);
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
        Some(&AddingHost::PasteLink { not_a_link: true })
    );
    assert_eq!(running.computer.host.dials(), 0);
    let link = running.computer.host.link();
    running.apply(Action::PairHost(PairingLink::new(&link)));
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
            Some(&AddingHost::PasteLink { not_a_link: false })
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
        running.pair();
        running.computer.host.approve();
        running.settle();
        running.apply(Action::FinishAddingHost { name: " ".into() });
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
    let mut printed = format!("{:?}", Action::PairHost(PairingLink::new(&link)));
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
