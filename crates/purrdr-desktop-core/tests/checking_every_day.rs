use crate::support;

use std::fs;
use std::time::Duration;

use purrdr_desktop_core::{Action, CheckFailure, VersionCheck};
use purrdr_desktop_testing::{Computer, FakeRelease, Timers};
use support::Running;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

fn times_checked(running: &Running) -> usize {
    running.computer.github.asked().len()
}

fn offered(running: &Running) -> Option<&str> {
    let offered = running.state().new_version.as_ref();
    offered.map(|offered| offered.version.as_str())
}

#[test]
fn it_checks_when_it_opens_and_every_day_after() {
    let computer = Computer::new();
    let github = computer.github.clone();
    github.publishes([FakeRelease::new("0.2.0")]);
    let mut running = Running::on(computer);
    assert_eq!(times_checked(&running), 1);
    assert_eq!(offered(&running), Some("0.2.0"));
    assert_eq!(running.state().version_check, VersionCheck::NotAsked);
    github.publishes([FakeRelease::new("0.3.0")]);
    running.wait(DAY - 2 * MINUTE);
    assert_eq!(times_checked(&running), 1);
    running.wait(3 * MINUTE);
    assert_eq!(times_checked(&running), 2);
    assert_eq!(offered(&running), Some("0.3.0"));
    running.wait(DAY);
    assert_eq!(times_checked(&running), 3);
}

#[test]
fn a_check_missed_while_asleep_is_made_up_on_waking() {
    for timers in [Timers::Stop, Timers::GoOn] {
        let mut running = Running::new();
        running.wait(20 * HOUR);
        running
            .computer
            .sleeps(Duration::from_secs(8 * HOUR), timers);
        running.wait(2 * MINUTE);
        assert_eq!(times_checked(&running), 2, "{timers:?}");
        running.wait(20 * HOUR);
        assert_eq!(times_checked(&running), 2, "{timers:?}");
        running.wait(5 * HOUR);
        assert_eq!(times_checked(&running), 3, "{timers:?}");
    }
}

#[test]
fn a_failed_daily_check_says_nothing_and_keeps_the_offer() {
    let mut running = Running::new();
    let github = running.computer.github.clone();
    github.publishes([FakeRelease::new("0.2.0")]);
    running.wait(DAY + MINUTE);
    github.is_offline(true);
    running.wait(DAY);
    assert_eq!(times_checked(&running), 3);
    assert_eq!(running.state().version_check, VersionCheck::NotAsked);
    assert_eq!(offered(&running), Some("0.2.0"));
}

fn with_an_offer() -> Running {
    let computer = Computer::new();
    computer.github.publishes([FakeRelease::new("0.2.0")]);
    let running = Running::on(computer);
    assert_eq!(offered(&running), Some("0.2.0"));
    running
}

#[test]
fn a_version_put_off_is_offered_again_only_when_i_check() {
    let mut running = with_an_offer();
    running.apply(Action::PutOffNewVersion);
    running.wait(DAY + MINUTE);
    assert_eq!(times_checked(&running), 2);
    assert_eq!(offered(&running), None);
    let mut running = running.reopen();
    assert_eq!(times_checked(&running), 3);
    assert_eq!(offered(&running), None);
    running.apply(Action::CheckForNewVersion);
    assert_eq!(running.state().version_check, VersionCheck::Found);
    assert_eq!(offered(&running), Some("0.2.0"));
    running.apply(Action::DismissVersionCheck);
    running.wait(DAY);
    assert_eq!(offered(&running), Some("0.2.0"));
}

#[test]
fn a_version_after_the_one_put_off_is_offered() {
    let mut running = with_an_offer();
    running.apply(Action::PutOffNewVersion);
    running.apply(Action::PutOffNewVersion);
    let github = running.computer.github.clone();
    github.publishes([FakeRelease::new("0.3.0"), FakeRelease::new("0.2.0")]);
    let mut running = running.reopen();
    assert_eq!(offered(&running), Some("0.3.0"));
    github.publishes([FakeRelease::new("0.2.0")]);
    running.wait(DAY + MINUTE);
    assert_eq!(offered(&running), None);
}

#[test]
fn turning_it_off_stops_every_check_but_mine() {
    let mut running = with_an_offer();
    assert!(running.state().checks_every_day);
    running.apply(Action::CheckEveryDay(false));
    running.wait(3 * DAY);
    assert_eq!(times_checked(&running), 1);
    let mut running = running.reopen();
    assert!(!running.state().checks_every_day);
    running.wait(3 * DAY);
    assert_eq!(times_checked(&running), 1);
    running.apply(Action::CheckForNewVersion);
    assert_eq!(times_checked(&running), 2);
    assert_eq!(offered(&running), Some("0.2.0"));
    running.wait(3 * DAY);
    assert_eq!(times_checked(&running), 2);
    running.apply(Action::CheckEveryDay(true));
    assert_eq!(times_checked(&running), 3);
    running.apply(Action::CheckEveryDay(true));
    assert_eq!(times_checked(&running), 3);
    running.wait(DAY + MINUTE);
    assert_eq!(times_checked(&running), 4);
    assert!(running.reopen().state().checks_every_day);
}

fn while_checking_by_itself() -> Running {
    let computer = Computer::new();
    computer.github.is_silent(true);
    let running = Running::on(computer);
    assert_eq!(times_checked(&running), 1);
    assert_eq!(running.state().version_check, VersionCheck::NotAsked);
    running
}

#[test]
fn my_check_joins_the_one_under_way() {
    let unreachable = VersionCheck::Failed(CheckFailure::Unreachable);
    for turns_off in [false, true] {
        let mut running = while_checking_by_itself();
        running.apply(Action::CheckForNewVersion);
        assert_eq!(running.state().version_check, VersionCheck::Checking);
        if turns_off {
            running.apply(Action::CheckEveryDay(false));
        }
        assert_eq!(times_checked(&running), 1);
        running.wait(MINUTE);
        assert_eq!(running.state().version_check, unreachable, "{turns_off}");
    }
}

#[test]
fn turning_it_off_ends_the_check_under_way() {
    let mut running = while_checking_by_itself();
    let github = running.computer.github.clone();
    github.publishes([FakeRelease::new("0.2.0")]);
    running.apply(Action::CheckEveryDay(false));
    github.is_silent(false);
    running.apply(Action::CheckForNewVersion);
    assert_eq!(times_checked(&running), 2);
    assert_eq!(running.state().version_check, VersionCheck::Found);
}

#[test]
fn settings_from_before_are_kept_and_it_checks() {
    let computer = Computer::new();
    let file = computer.settings_file();
    fs::create_dir_all(file.parent().expect("上層資料夾")).expect("建立資料夾");
    fs::write(&file, include_str!("fixtures/settings-0.1.0.json")).expect("寫入設定檔");
    let mut running = Running::on(computer);
    assert_eq!(running.state().settings_trouble, None);
    assert!(running.state().checks_every_day);
    assert_eq!(times_checked(&running), 1);
    running.apply(Action::CheckEveryDay(false));
    let running = running.reopen();
    assert!(!running.state().checks_every_day);
    assert_eq!(running.names(), ["Studio Mac", "Office PC"]);
}
