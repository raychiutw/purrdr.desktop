use crate::support;

use std::sync::atomic::Ordering;
use std::time::Duration;

use purrdr_desktop_core::{
    Action, HostId, HostStatus, HostTrouble, NotificationKind, NotificationTag, SettingsPage,
};
use purrdr_desktop_testing::{FakeHost, Herdr, Timers};
use support::Running;

const OFFLINE: NotificationKind = NotificationKind::HostOffline;
const MINUTE: u64 = 60;

fn two_hosts() -> (Running, FakeHost) {
    let mut running = Running::with_a_host();
    let office = running.computer.another_host();
    running.add(&office, "Office PC");
    running.apply(Action::TurnNotifications(true));
    (running, office)
}

fn id(running: &Running, host: usize) -> HostId {
    running.state().hosts[host].id.clone()
}

fn chooses(running: &Running, host: usize) -> bool {
    running.state().hosts[host].notifications.chooses(OFFLINE)
}

fn tells_offline(running: &mut Running, host: usize, is_chosen: bool) {
    let host = id(running, host);
    running.apply(Action::TurnNotificationKind(host, OFFLINE, is_chosen));
}

#[test]
fn being_told_about_a_host_is_off_until_i_choose_it_for_that_host() {
    let (mut running, _office) = two_hosts();
    assert!(!chooses(&running, 0));
    assert!(!chooses(&running, 1));
    tells_offline(&mut running, 1, true);
    let running = running.reopen();
    assert!(!chooses(&running, 0));
    assert!(chooses(&running, 1));
}

fn told(running: &Running) -> Vec<(&str, &str)> {
    let told = running.state().notifications().iter();
    told.map(|told| (told.title.as_str(), told.body.as_str()))
        .collect()
}

const OFFICE_OFFLINE: (&str, &str) = (
    "Office PC Is Offline",
    "It hasn’t been reachable for 15 minutes.",
);

fn goes_offline(running: &mut Running, host: &FakeHost) {
    host.goes_offline();
    running.settle();
}

#[test]
fn a_host_is_told_once_after_fifteen_minutes_offline() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    goes_offline(&mut running, &office);
    running.wait(14 * MINUTE + 55);
    assert_eq!(told(&running), []);
    running.wait(10);
    assert_eq!(told(&running), [OFFICE_OFFLINE]);
    let first = running.state().notifications().to_vec();
    running.wait(60 * MINUTE);
    assert_eq!(running.state().notifications(), first);
}

#[test]
fn only_a_host_i_chose_is_told_when_it_goes_offline() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    let studio = running.computer.host.clone();
    goes_offline(&mut running, &studio);
    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [OFFICE_OFFLINE]);
}

const OFFICE_BACK: (&str, &str) = (
    "Office PC Is Back Online",
    "You can read and reply to chats again.",
);

fn comes_back(running: &mut Running, host: &FakeHost) {
    host.comes_back();
    running.finish_retries();
    running.wait(10);
}

#[test]
fn a_host_that_comes_back_replaces_its_offline_notification() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    let offline = running.state().notifications()[0].clone();
    comes_back(&mut running, &office);
    assert_eq!(told(&running), [OFFICE_BACK]);
    let back = running.state().notifications()[0].clone();
    assert_eq!(back.tag, offline.tag);
    assert!(back.number > offline.number);

    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [OFFICE_OFFLINE]);
}

#[test]
fn a_host_that_goes_away_again_is_no_longer_told_as_back() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    comes_back(&mut running, &office);
    assert_eq!(told(&running), [OFFICE_BACK]);

    goes_offline(&mut running, &office);
    assert_eq!(told(&running), []);
    running.wait(14 * MINUTE);
    assert_eq!(told(&running), []);
    comes_back(&mut running, &office);
    assert_eq!(told(&running), []);

    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [OFFICE_OFFLINE]);
}

#[test]
fn short_breaks_are_never_told_and_do_not_add_up() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    for _ in 0..3 {
        goes_offline(&mut running, &office);
        running.wait(13 * MINUTE);
        assert_eq!(told(&running), []);
        comes_back(&mut running, &office);
        assert_eq!(told(&running), []);
    }
}

#[test]
fn a_host_i_was_not_told_about_is_not_told_as_back() {
    let (mut running, office) = two_hosts();
    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    tells_offline(&mut running, 1, true);
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), []);
    comes_back(&mut running, &office);
    assert_eq!(told(&running), []);
}

#[test]
fn turning_the_kind_or_the_host_off_takes_the_notification_back() {
    let (mut running, office) = two_hosts();
    let office_id = id(&running, 1);
    tells_offline(&mut running, 1, true);
    for is_the_host in [false, true] {
        goes_offline(&mut running, &office);
        running.wait(16 * MINUTE);
        assert_eq!(told(&running), [OFFICE_OFFLINE]);
        let turn = |is_on| match is_the_host {
            true => Action::TurnHostNotifications(office_id.clone(), is_on),
            false => Action::TurnNotificationKind(office_id.clone(), OFFLINE, is_on),
        };
        running.apply(turn(false));
        assert_eq!(told(&running), []);
        comes_back(&mut running, &office);
        assert_eq!(told(&running), []);
        running.apply(turn(true));
        assert_eq!(told(&running), []);
    }
}

const NIGHT: Duration = Duration::from_secs(8 * 60 * MINUTE);

fn sleeps(running: &mut Running, timers: Timers) {
    running.computer.sleeps(NIGHT, timers);
    running.take_in();
}

#[test]
fn the_time_my_computer_sleeps_does_not_count() {
    for timers in [Timers::Stop, Timers::GoOn] {
        let (mut running, office) = two_hosts();
        tells_offline(&mut running, 1, true);
        goes_offline(&mut running, &office);
        running.wait(14 * MINUTE + 30);
        sleeps(&mut running, timers);
        assert_eq!(told(&running), [], "{timers:?}");
        running.wait(2 * MINUTE);
        assert_eq!(told(&running), [], "{timers:?}");
        comes_back(&mut running, &office);
        assert_eq!(told(&running), [], "{timers:?}");
    }
}

#[test]
fn a_host_still_offline_long_after_i_wake_my_computer_is_told() {
    for timers in [Timers::Stop, Timers::GoOn] {
        let (mut running, office) = two_hosts();
        tells_offline(&mut running, 1, true);
        goes_offline(&mut running, &office);
        running.wait(10 * MINUTE);
        sleeps(&mut running, timers);
        running.wait(17 * MINUTE);
        assert_eq!(told(&running), [OFFICE_OFFLINE], "{timers:?}");
    }
}

#[test]
fn a_host_that_was_already_offline_when_purrdr_opened_is_not_told() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    goes_offline(&mut running, &office);
    let mut running = running.reopen();
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), []);
    comes_back(&mut running, &office);
    assert_eq!(told(&running), []);
    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [OFFICE_OFFLINE]);
}

#[test]
fn a_host_i_remove_is_not_told_and_its_notification_goes_away() {
    for is_told in [false, true] {
        let (mut running, office) = two_hosts();
        tells_offline(&mut running, 1, true);
        goes_offline(&mut running, &office);
        running.wait(if is_told { 16 } else { 10 } * MINUTE);
        assert_eq!(told(&running).len(), usize::from(is_told));
        let secrets = &running.computer.secrets;
        secrets.cannot_delete.store(true, Ordering::SeqCst);
        let host = id(&running, 1);
        running.apply(Action::RemoveHost(host));
        assert_eq!(told(&running), []);
        running.wait(20 * MINUTE);
        assert_eq!(running.state().hosts[1].status, HostStatus::NotRemoved);
        assert_eq!(told(&running), []);
    }
}

#[test]
fn a_host_that_signed_me_out_is_not_told() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    office.removes_every_device();
    running.finish_retries();
    let signed_out = HostStatus::Troubled(HostTrouble::Removed);
    assert_eq!(running.state().hosts[1].status, signed_out);
    running.wait(20 * MINUTE);
    assert_eq!(told(&running), []);
}

#[test]
fn a_host_that_signs_me_out_after_a_break_takes_its_notification_back() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [OFFICE_OFFLINE]);
    office.removes_every_device();
    comes_back(&mut running, &office);
    let signed_out = HostStatus::Troubled(HostTrouble::Removed);
    assert_eq!(running.state().hosts[1].status, signed_out);
    assert_eq!(told(&running), []);
}

#[test]
fn a_host_that_answers_without_herdr_is_not_offline() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    office.herdr(Herdr::NotRunning);
    running.wait(20 * MINUTE);
    let stopped = HostStatus::Troubled(HostTrouble::HerdrStopped);
    assert_eq!(running.state().hosts[1].status, stopped);
    assert_eq!(told(&running), []);
}

#[test]
fn a_notification_about_a_host_shows_the_hosts_in_settings() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    running.apply(Action::ShowHostPage(id(&running, 0)));
    running.apply(Action::ShowSettingsPage(SettingsPage::Notifications));
    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    let tag = running.state().notifications()[0].tag.clone();
    let clicked = NotificationTag::new(tag.as_str());
    assert_eq!(running.state().host_of(&clicked), Some(&id(&running, 1)));
    running.apply(Action::OpenNotification(clicked));
    assert_eq!(running.state().settings_page, SettingsPage::Hosts);
    assert_eq!(told(&running), []);
    comes_back(&mut running, &office);
    assert_eq!(told(&running), [OFFICE_BACK]);
}

#[test]
fn a_notification_about_a_host_i_removed_changes_nothing() {
    let (mut running, _office) = two_hosts();
    let page = running.state().settings_page;
    let gone = NotificationTag::new("gone");
    assert_eq!(running.state().host_of(&gone), None);
    running.apply(Action::OpenNotification(gone));
    assert_eq!(running.state().settings_page, page);
}

#[test]
fn a_host_that_answers_again_without_herdr_is_no_longer_offline_and_can_go_offline_again() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [OFFICE_OFFLINE]);
    office.herdr(Herdr::NotRunning);
    office.comes_back();
    running.computer.finish_retries();
    while running.take_in_one() > 0 {
        assert_ne!(told(&running), [OFFICE_BACK]);
        running.computer.settle();
    }
    let stopped = HostStatus::Troubled(HostTrouble::HerdrStopped);
    assert_eq!(running.state().hosts[1].status, stopped);
    assert_eq!(told(&running), []);

    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    assert_eq!(told(&running), [OFFICE_OFFLINE]);
    comes_back(&mut running, &office);
    assert_eq!(told(&running), []);
    office.herdr(Herdr::Running);
    running.finish_retries();
    running.wait(10);
    assert_eq!(told(&running), [OFFICE_BACK]);
}

#[test]
fn a_host_that_is_back_only_for_a_moment_stays_told_as_offline() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    let offline = running.state().notifications().to_vec();
    reconnects(&mut running, &office);
    goes_offline(&mut running, &office);
    running.wait(20 * MINUTE);
    assert_eq!(running.state().notifications(), offline);
    comes_back(&mut running, &office);
    assert_eq!(told(&running), [OFFICE_BACK]);
}

fn reconnects(running: &mut Running, host: &FakeHost) {
    host.comes_back();
    running.apply(Action::TryHostAgain(id(running, 1)));
    assert_eq!(running.state().hosts[1].status, HostStatus::Connected);
    running.wait(2);
}

#[test]
fn a_host_that_goes_offline_right_after_herdr_starts_again_is_told() {
    let (mut running, office) = two_hosts();
    tells_offline(&mut running, 1, true);
    goes_offline(&mut running, &office);
    running.wait(16 * MINUTE);
    office.herdr(Herdr::NotRunning);
    comes_back(&mut running, &office);
    assert_eq!(told(&running), []);
    goes_offline(&mut running, &office);
    office.herdr(Herdr::Running);
    reconnects(&mut running, &office);
    goes_offline(&mut running, &office);
    running.wait(14 * MINUTE);
    assert_eq!(told(&running), []);
    running.wait(2 * MINUTE);
    assert_eq!(told(&running), [OFFICE_OFFLINE]);
}

#[test]
fn a_host_is_not_told_as_back_right_after_i_wake_my_computer() {
    for timers in [Timers::Stop, Timers::GoOn] {
        let (mut running, office) = two_hosts();
        tells_offline(&mut running, 1, true);
        goes_offline(&mut running, &office);
        running.wait(16 * MINUTE);
        reconnects(&mut running, &office);
        sleeps(&mut running, timers);
        running.wait(4);
        assert_eq!(told(&running), [OFFICE_OFFLINE], "{timers:?}");
        running.wait(10);
        assert_eq!(told(&running), [OFFICE_BACK], "{timers:?}");
    }
}
