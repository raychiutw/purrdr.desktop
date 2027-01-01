use crate::support;

use std::fs;
use std::time::Duration;

use purrdr_desktop_core::{Action, HostTraffic, NetworkTraffic, TrafficAct, TrafficPeriod};
use purrdr_desktop_testing::{FakeHost, Timers};
use support::{Running, opened_at_noon};

const FIVE_MINUTES: u64 = 5 * 60 + 1;
const DAY: Duration = Duration::from_hours(24);

fn act(running: &mut Running, act: TrafficAct) {
    running.apply(Action::OnTraffic(act));
}

fn look(running: &mut Running) {
    running.apply(Action::SeeUsage(true));
}

fn traffic(running: &Running) -> &NetworkTraffic {
    &running.state().traffic
}

fn told(host: &HostTraffic) -> (&str, u64, u64) {
    (&host.name, host.received, host.sent)
}

fn all(running: &Running) -> Vec<(&str, u64, u64)> {
    traffic(running).hosts.iter().map(told).collect()
}

fn today(running: &Running) -> (u64, u64) {
    let day = traffic(running).days.last().expect("今天");
    (day.received, day.sent)
}

fn written(running: &Running) -> usize {
    let file = running.settings();
    let file: serde_json::Value = serde_json::from_str(&file).expect("設定檔");
    file["traffic"]["hosts"].as_array().map_or(0, Vec::len)
}

fn on_two_hosts() -> (Running, FakeHost) {
    let mut running = Running::with_the_host_of(opened_at_noon());
    let office = running.computer.another_host();
    running.add(&office, "Office PC");
    running.computer.host.moves(214, 18);
    office.moves(96, 8);
    look(&mut running);
    (running, office)
}

#[test]
fn what_each_host_receives_and_sends_is_counted() {
    let mut running = Running::with_the_host_of(opened_at_noon());
    assert!(traffic(&running).is_empty());
    assert_eq!(traffic(&running).since, None);
    running.computer.host.moves(214, 18);
    look(&mut running);
    running.computer.host.moves(6, 2);
    look(&mut running);
    assert_eq!(all(&running), [("Studio Mac", 220, 20)]);
    let shown = traffic(&running);
    assert_eq!(shown.days.len(), 7);
    assert_eq!(shown.since, shown.days.last().map(|day| day.date));
    assert_eq!(today(&running), (220, 20));
}

#[test]
fn the_days_can_be_of_one_host_or_all() {
    let (mut running, _) = on_two_hosts();
    assert_eq!(
        all(&running),
        [("Studio Mac", 214, 18), ("Office PC", 96, 8)]
    );
    assert_eq!(today(&running), (310, 26));
    let office = running.state().hosts[1].id.clone();
    act(&mut running, TrafficAct::ShowHost(Some(office)));
    assert_eq!(today(&running), (96, 8));
    act(&mut running, TrafficAct::ShowHost(None));
    assert_eq!(today(&running), (310, 26));
}

#[test]
fn a_new_connection_goes_on_counting() {
    let mut running = Running::with_the_host_of(opened_at_noon());
    let host = running.computer.host.clone();
    host.moves(100, 10);
    host.goes_offline();
    running.settle();
    host.comes_back();
    running.finish_retries();
    host.moves(1, 1);
    look(&mut running);
    assert_eq!(all(&running), [("Studio Mac", 101, 11)]);
}

#[test]
fn each_day_has_its_own_numbers() {
    let mut running = Running::with_the_host_of(opened_at_noon());
    running.computer.host.moves(100, 10);
    look(&mut running);
    running.computer.sleeps(DAY, Timers::Stop);
    running.settle();
    running.computer.host.moves(1, 2);
    look(&mut running);
    let days = &traffic(&running).days;
    let shown: Vec<_> = days[5..]
        .iter()
        .map(|day| (day.received, day.sent))
        .collect();
    assert_eq!(shown, [(100, 10), (1, 2)]);
    assert_eq!(all(&running), [("Studio Mac", 101, 12)]);
    let yesterday = days[5].date;
    assert_eq!(traffic(&running).chosen, 6);
    act(&mut running, TrafficAct::ChooseDay(yesterday));
    let chosen = traffic(&running).chosen_day().expect("那一天");
    assert_eq!(chosen.received, 100);
    act(&mut running, TrafficAct::ShowPeriod(TrafficPeriod::Month));
    assert_eq!(traffic(&running).days.len(), 30);
    let chosen = traffic(&running).chosen_day().expect("那一天");
    assert_eq!(chosen.date, yesterday);
}

#[test]
fn the_numbers_are_kept_when_purrdr_opens_again() {
    let mut running = Running::with_the_host_of(opened_at_noon());
    running.computer.host.moves(214, 18);
    look(&mut running);
    assert_eq!(written(&running), 0);
    running.wait(FIVE_MINUTES);
    running.wait(1);
    let running = running.reopen();
    assert_eq!(all(&running), [("Studio Mac", 214, 18)]);
    assert_eq!(today(&running), (214, 18));
}

#[test]
fn what_was_not_written_yet_is_kept_when_i_quit() {
    let mut running = Running::with_the_host_of(opened_at_noon());
    running.computer.host.moves(214, 18);
    running.desktop.finish_saving();
    let running = running.reopen();
    assert_eq!(all(&running), [("Studio Mac", 214, 18)]);
}

#[test]
fn resetting_starts_again_from_zero() {
    let (mut running, office) = on_two_hosts();
    running.wait(FIVE_MINUTES);
    assert_eq!(written(&running), 2);
    act(&mut running, TrafficAct::Reset);
    assert_eq!(written(&running), 0);
    assert!(traffic(&running).is_empty());
    assert_eq!(today(&running), (0, 0));
    assert!(traffic(&running).since.is_some());
    office.moves(5, 6);
    look(&mut running);
    assert_eq!(all(&running), [("Studio Mac", 0, 0), ("Office PC", 5, 6)]);
}

#[test]
fn removing_a_host_clears_its_numbers() {
    let (mut running, _) = on_two_hosts();
    running.wait(FIVE_MINUTES);
    assert_eq!(written(&running), 2);
    let office = running.state().hosts[1].id.clone();
    act(&mut running, TrafficAct::ShowHost(Some(office.clone())));
    running.apply(Action::RemoveHost(office));
    running.settle();
    assert_eq!(written(&running), 1);
    assert_eq!(all(&running), [("Studio Mac", 214, 18)]);
    assert_eq!(traffic(&running).only, None);
    assert_eq!(today(&running), (214, 18));
}

#[test]
fn traffic_alone_never_writes_over_a_damaged_file() {
    let running = Running::with_the_host_of(opened_at_noon());
    let mut damaged: serde_json::Value = serde_json::from_str(&running.settings()).expect("設定檔");
    damaged["language"] = "xx".into();
    let damaged = damaged.to_string();
    let file = running.computer.settings_file();
    fs::write(&file, &damaged).expect("弄壞設定檔");
    let mut running = running.reopen();
    running.wait(1);
    running.computer.host.moves(214, 18);
    look(&mut running);
    running.wait(FIVE_MINUTES);
    assert_eq!(fs::read_to_string(&file).expect("設定檔"), damaged);
}

#[test]
fn a_settings_file_without_traffic_still_opens() {
    let running = Running::with_the_host_of(opened_at_noon());
    let mut old: serde_json::Value = serde_json::from_str(&running.settings()).expect("設定檔");
    old.as_object_mut().expect("設定").remove("traffic");
    let file = running.computer.settings_file();
    fs::write(&file, old.to_string()).expect("換成舊的設定檔");
    let running = running.reopen();
    assert!(running.state().settings_trouble.is_none());
    assert_eq!(all(&running), [("Studio Mac", 0, 0)]);
}
