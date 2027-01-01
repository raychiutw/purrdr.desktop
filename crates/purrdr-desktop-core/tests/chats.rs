use crate::support;

use std::sync::atomic::Ordering::SeqCst;

use purrdr_desktop_core::{Action, ChatStatus, HostStatus, HostTrouble};
use purrdr_desktop_testing::{FakeChat, Herdr, Reply};
use support::Running;

#[test]
fn chats_of_every_host_are_in_one_list() {
    let mut running = Running::with_a_host();
    let office = running.computer.another_host();
    running
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries")
            .workspace("payments")
            .status("blocked")
            .said("May I run cargo test?", "2026-12-24T01:00:00.000Z")]);
    office.shows([FakeChat::new("t1", "Release notes").workspace("website")]);
    running.add(&office, "Office PC");

    assert_eq!(running.chat_names(), ["Refund retries", "Release notes"]);
    let chats = running.chats();
    let refund = chats[0];
    assert_eq!(
        (refund.host.as_str(), refund.workspace.as_str()),
        ("Studio Mac", "payments")
    );
    assert_eq!(refund.agent.as_deref(), Some("Claude Code"));
    assert_eq!(refund.status, ChatStatus::NeedsYou);
    assert_eq!(refund.last_message(), Some("May I run cargo test?"));
    assert_eq!(chats[1].host, "Office PC");
    assert_eq!(chats[1].last_message(), None);
    assert_ne!(chats[0].key, chats[1].key);
}

#[test]
fn a_change_on_the_host_shows_up_by_itself() {
    let mut running = Running::with_a_host();
    assert_eq!(running.status(), HostStatus::Connected);
    assert!(running.chat_names().is_empty());
    let chat = FakeChat::new("t1", "Refund retries").status("working");
    running.computer.host.shows([chat.clone()]);
    running.settle();
    assert_eq!(running.chats()[0].status, ChatStatus::Working);

    let another = FakeChat::new("t2", "Release notes");
    running.computer.host.shows([chat.status("done"), another]);
    running.settle();
    assert_eq!(running.chats()[0].status, ChatStatus::Done);
    assert_eq!(running.chat_names(), ["Refund retries", "Release notes"]);
}

#[test]
fn an_offline_host_leaves_the_others_alone_and_says_why() {
    let mut running = Running::with_a_host();
    let office = running.computer.another_host();
    running
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries")]);
    office.shows([FakeChat::new("t1", "Release notes").status("working")]);
    running.add(&office, "Office PC");
    office.goes_offline();
    running.finish_retries();

    let hosts = &running.state().hosts;
    assert_eq!(hosts[0].status, HostStatus::Connected);
    assert_eq!(hosts[1].status, HostStatus::Troubled(HostTrouble::Offline));
    assert_eq!(running.chat_names(), ["Refund retries", "Release notes"]);
    assert_eq!(running.chats()[1].status, ChatStatus::Unknown);

    running
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries").status("working")]);
    running.settle();
    assert_eq!(running.chats()[0].status, ChatStatus::Working);
}

#[test]
fn a_dropped_connection_recovers_by_itself() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    let chat = FakeChat::new("t1", "Refund retries").said("Done.", "2026-12-24T01:00:00.000Z");
    host.shows([chat.clone().status("working")]);
    running.settle();
    host.goes_offline();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Troubled(HostTrouble::Offline));
    host.shows([chat.status("done")]);
    host.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.chats()[0].status, ChatStatus::Done);
    assert_eq!(running.chats()[0].last_message(), Some("Done."));
}

#[test]
fn a_host_that_is_offline_at_first_is_tried_again_less_and_less_often() {
    let running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.goes_offline();
    let mut running = running.reopen();
    assert_eq!(running.status(), HostStatus::Troubled(HostTrouble::Offline));
    let before = host.dials();
    running.wait(3600);
    let dials = host.dials() - before;
    assert!((55..=65).contains(&dials), "{dials}");
    host.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn trying_again_does_not_wait() {
    let running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.goes_offline();
    let mut running = running.reopen();
    running.wait(3600);
    host.comes_back();
    let id = running.state().hosts[0].id.clone();
    running.desktop.apply(Action::TryHostAgain(id.clone()));
    assert_eq!(running.status(), HostStatus::Reconnecting);
    running.settle();
    assert_eq!(running.status(), HostStatus::Connected);
    running.apply(Action::TryHostAgain(id));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(host.lines(), 1);
}

#[test]
fn a_host_that_removed_this_computer_is_not_asked_again() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.removes_every_device();
    running.settle();
    assert_eq!(running.status(), HostStatus::Troubled(HostTrouble::Removed));
    let dials = host.dials();
    running.wait(3600);
    assert_eq!(host.dials(), dials);
}

#[test]
fn a_host_that_refuses_says_why() {
    for (asked, code, trouble) in [
        ("hello", "protocol_version_unsupported", HostTrouble::TooOld),
        ("agents.list", "invalid_message", HostTrouble::TooOld),
        ("agents.list", "herdr_error", HostTrouble::HerdrFailed),
        ("agents.list", "internal_error", HostTrouble::Busy),
        ("agents.list", "read_only_device", HostTrouble::Unknown),
    ] {
        let running = Running::with_a_host();
        running.computer.host.refuses(asked, code);
        let mut running = running.reopen();
        running.settle();
        let status = HostStatus::Troubled(trouble);
        assert_eq!(running.status(), status, "{asked} {code}");
    }
}

#[test]
fn a_host_without_herdr_says_so_until_it_runs() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    for (herdr, trouble) in [
        (Herdr::NotInstalled, HostTrouble::HerdrMissing),
        (Herdr::NotRunning, HostTrouble::HerdrStopped),
    ] {
        host.herdr(herdr);
        running.finish_retries();
        assert_eq!(running.status(), HostStatus::Troubled(trouble));
    }
    host.herdr(Herdr::Running);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.chat_names(), ["Refund retries"]);
}

#[test]
fn removing_a_host_takes_its_chats_away_and_hangs_up() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    assert_eq!((running.chat_names().len(), host.lines()), (1, 1));
    running.remove_first();
    assert!(running.chat_names().is_empty());
    assert_eq!(host.lines(), 0);
    let dials = host.dials();
    running.wait(3600);
    assert_eq!(host.dials(), dials);
}

#[test]
fn a_host_that_is_leaving_or_not_signed_in_no_longer_tells_what_its_agents_do() {
    let working = || {
        let mut running = Running::with_a_host();
        let chat = FakeChat::new("t1", "Refund retries");
        let waiting = FakeChat::new("t2", "Release notes").status("blocked");
        running
            .computer
            .host
            .shows([chat.status("working"), waiting]);
        running.settle();
        running
    };
    let nothing_known = |running: &Running, status| {
        assert_eq!(running.status(), status);
        assert_eq!(running.chats().len(), 2, "{status:?}");
        let mut chats = running.chats().into_iter();
        assert!(
            chats.all(|chat| chat.status == ChatStatus::Unknown),
            "{status:?}"
        );
    };

    let mut running = working();
    running.computer.host.replies(Reply::Offline);
    running.remove_first();
    nothing_known(&running, HostStatus::Removing);

    let mut running = working();
    running.computer.secrets.cannot_delete.store(true, SeqCst);
    running.remove_first();
    nothing_known(&running, HostStatus::NotRemoved);

    for status in [
        HostStatus::CredentialsMissing,
        HostStatus::CredentialsUnreadable,
    ] {
        let mut running = working();
        running.computer.host.goes_offline();
        running.finish_retries();
        match status {
            HostStatus::CredentialsMissing => running.computer.secrets.forget_all(),
            _ => running.computer.secrets.cannot_load.store(true, SeqCst),
        }
        let host = running.state().hosts[0].id.clone();
        running.apply(Action::TryHostAgain(host));
        nothing_known(&running, status);
    }
}
