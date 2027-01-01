use crate::support;

use std::fs;
use std::time::Duration;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use purrdr_desktop_core::{Action, QuotaLevel, RelayQuota};
use purrdr_desktop_testing::{Computer, FakeHost, FakePlan, Timers};
use serde_json::json;
use support::writing::talking;
use support::{Running, opened_at_noon};

const ME: &str = "demo@example.com";
const MORNING: &str = "2025-12-05T01:00:00Z";
const THIS_TIME: &str = "2999-01-01T00:00:00Z";
const NEXT_TIME: &str = "2999-02-01T00:00:00Z";
const AT_80: &str = "Claude Usage Is at 80%";
const AT_95: &str = "Claude Usage Is at 95%";
const HOUR: Duration = Duration::from_hours(1);
const STUDIO: &str = "c57417d8-636c-4cdd-9985-06645f814fee";
const SECOND: &str = "5f0c1f86-3f0e-4a53-9d8c-0a4d9b1f7f11";

fn used(percentage: f64) -> FakePlan {
    FakePlan::of(ME, MORNING).used("five_hour", percentage, THIS_TIME)
}

fn with_a_plan() -> Running {
    let running = Running::with_a_host();
    running.computer.host.stays_in_touch();
    running.computer.host.usage().is("claude", used(41.));
    running
}

fn pass(running: &mut Running, minutes: u64) {
    for _ in 0..minutes {
        running.wait(60);
    }
}

fn tell_me(running: &mut Running) {
    running.apply(Action::TurnNotifications(true));
    running.apply(Action::TurnUsageNotifications(true));
}

fn telling_me() -> Running {
    let mut running = with_a_plan();
    tell_me(&mut running);
    running
}

fn times_read(host: &FakeHost) -> usize {
    host.usage().asked("claude").len()
}

fn reads(running: &Running) -> usize {
    times_read(&running.computer.host)
}

fn titles(running: &Running) -> Vec<&str> {
    let told = running.state().notifications().iter();
    told.map(|told| told.title.as_str()).collect()
}

fn day_on(computer: &Computer) -> String {
    let now = computer.opens_at.expect("固定的時鐘");
    let now = Timestamp::try_from(now).expect("時間");
    now.to_zoned_datetime(TimeZone::UTC).date().to_string()
}

fn is_used_up(running: &Running) -> bool {
    let quotas = &running.state().relay_quotas;
    !quotas.is_empty() && quotas.iter().map(RelayQuota::level).all(is_the_end)
}

fn is_the_end(level: QuotaLevel) -> bool {
    level == QuotaLevel::UsedUp
}

fn looks_at_usage_once(running: &mut Running) {
    running.apply(Action::SeeUsage(true));
    running.apply(Action::SeeUsage(false));
}

#[test]
fn usage_is_read_once_at_the_start_and_then_every_fifteen_minutes() {
    let running = telling_me();
    assert_eq!(reads(&running), 1);
    let mut running = running.reopen();
    assert_eq!(reads(&running), 2);
    pass(&mut running, 14);
    assert_eq!(reads(&running), 2);
    pass(&mut running, 1);
    assert_eq!(reads(&running), 3);
    pass(&mut running, 60);
    assert_eq!(reads(&running), 7);
    let asked = running.computer.host.usage().asked("claude");
    assert!(asked.iter().all(|anew| !anew));
}

#[test]
fn nothing_is_read_while_i_am_not_to_be_told() {
    let mut running = with_a_plan();
    pass(&mut running, 60);
    running.apply(Action::TurnNotifications(true));
    pass(&mut running, 60);
    assert_eq!(reads(&running), 0);
    running.apply(Action::TurnUsageNotifications(true));
    assert_eq!(reads(&running), 1);
}

#[test]
fn turning_either_choice_off_stops_the_readings() {
    for (off, on) in [
        (
            Action::TurnNotifications(false),
            Action::TurnNotifications(true),
        ),
        (
            Action::TurnUsageNotifications(false),
            Action::TurnUsageNotifications(true),
        ),
    ] {
        let mut running = telling_me();
        pass(&mut running, 10);
        running.apply(off);
        pass(&mut running, 60);
        assert_eq!(reads(&running), 1);
        running.apply(on);
        assert_eq!(reads(&running), 2);
    }
}

#[test]
fn a_host_that_has_no_usage_to_give_is_left_alone() {
    let mut running = Running::with_a_host();
    running.computer.host.stays_in_touch();
    tell_me(&mut running);
    pass(&mut running, 60);
    assert_eq!(reads(&running), 1);

    running.computer.host.usage().is("claude", used(85.));
    looks_at_usage_once(&mut running);
    assert_eq!(titles(&running), [AT_80]);
    pass(&mut running, 15);
    assert_eq!(reads(&running), 3);
}

#[test]
fn a_host_that_is_too_old_is_never_asked() {
    let mut running = Running::new();
    let host = running.computer.host.clone();
    host.is_version("0.18.2");
    host.usage().is("claude", used(85.));
    running.add(&host, "Studio Mac");
    tell_me(&mut running);
    pass(&mut running, 60);
    assert_eq!(times_read(&host), 0);
}

#[test]
fn a_computer_that_may_only_look_still_reads() {
    let running = with_a_plan();
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    tell_me(&mut running);
    assert!(running.state().hosts[0].is_reached);
    assert_eq!(reads(&running), 1);
    pass(&mut running, 15);
    assert_eq!(reads(&running), 2);
}

#[test]
fn a_host_that_was_offline_is_read_once_and_only_after_the_time_has_passed() {
    let mut running = telling_me();
    let host = running.computer.host.clone();
    host.goes_offline();
    running.settle();
    host.comes_back();
    running.finish_retries();
    assert!(running.state().hosts[0].is_reached);
    assert_eq!(reads(&running), 1);

    host.goes_offline();
    pass(&mut running, 60);
    assert_eq!(reads(&running), 1);
    host.comes_back();
    pass(&mut running, 5);
    assert!(running.state().hosts[0].is_reached);
    assert_eq!(reads(&running), 2);
    pass(&mut running, 15);
    assert_eq!(reads(&running), 3);
}

#[test]
fn waking_up_reads_once_and_only_after_the_time_has_passed() {
    for timers in [Timers::Stop, Timers::GoOn] {
        let mut running = telling_me();
        running
            .computer
            .sleeps(Duration::from_mins(5), Timers::Stop);
        pass(&mut running, 1);
        assert_eq!(reads(&running), 1);
        running.computer.sleeps(5 * HOUR, timers);
        pass(&mut running, 2);
        assert_eq!(reads(&running), 2);
        pass(&mut running, 10);
        assert_eq!(reads(&running), 2);
    }
}

#[test]
fn a_reading_cut_off_for_long_waits_for_the_next_time() {
    let mut running = with_a_plan();
    let host = running.computer.host.clone();
    host.usage().holds();
    tell_me(&mut running);
    host.goes_offline();
    pass(&mut running, 2);
    host.comes_back();
    pass(&mut running, 2);
    assert!(running.state().hosts[0].is_reached);
    assert_eq!(reads(&running), 1);
    host.usage().answers();
    pass(&mut running, 11);
    assert_eq!(reads(&running), 2);
}

#[test]
fn a_reading_cut_off_for_a_moment_is_sent_again_only_once() {
    let mut running = with_a_plan();
    let host = running.computer.host.clone();
    host.usage().holds();
    tell_me(&mut running);
    host.usage().is("claude", used(85.));
    host.goes_offline();
    running.settle();
    host.usage().answers();
    host.comes_back();
    running.wait(20);
    assert!(running.state().hosts[0].is_reached);
    assert_eq!(reads(&running), 2);
    assert_eq!(titles(&running), [AT_80]);
    pass(&mut running, 10);
    assert_eq!(reads(&running), 2);
}

#[test]
fn a_reading_under_way_is_not_told_once_i_turn_it_off() {
    let mut running = with_a_plan();
    let host = running.computer.host.clone();
    host.usage().is("claude", used(85.));
    host.usage().holds();
    tell_me(&mut running);
    running.apply(Action::TurnUsageNotifications(false));
    host.usage().answers();
    running.settle();
    assert_eq!(reads(&running), 1);
    assert_eq!(titles(&running), [""; 0]);
}

#[test]
fn antigravity_without_its_integration_is_left_alone() {
    let mut running = with_a_plan();
    let host = running.computer.host.clone();
    let off = FakePlan::of_antigravity(None, false);
    host.usage().is("antigravity", off);
    tell_me(&mut running);
    pass(&mut running, 60);
    assert_eq!(host.usage().asked("antigravity"), [false]);
    assert_eq!(reads(&running), 5);
}

#[test]
fn what_i_read_myself_counts() {
    let mut running = with_a_plan();
    running.apply(Action::SeeUsage(true));
    pass(&mut running, 10);
    tell_me(&mut running);
    assert_eq!(reads(&running), 1);
    pass(&mut running, 5);
    assert_eq!(reads(&running), 2);
    pass(&mut running, 10);
    running.apply(Action::ReloadUsage);
    assert_eq!(reads(&running), 3);
    pass(&mut running, 14);
    assert_eq!(reads(&running), 3);
    pass(&mut running, 1);
    assert_eq!(reads(&running), 4);
}

#[test]
fn opening_usage_during_a_reading_does_not_read_twice() {
    let mut running = with_a_plan();
    let host = running.computer.host.clone();
    host.usage().holds();
    tell_me(&mut running);
    running.apply(Action::SeeUsage(true));
    host.usage().answers();
    running.settle();
    assert_eq!(reads(&running), 1);
    assert_eq!(running.state().plan_usage.len(), 1);
}

#[test]
fn what_the_chat_panel_reads_counts() {
    let mut running = talking();
    running.computer.host.stays_in_touch();
    running.computer.host.usage().is("claude", used(41.));
    running.apply(Action::ToggleChatPanel);
    assert_eq!(reads(&running), 1);
    tell_me(&mut running);
    pass(&mut running, 14);
    assert_eq!(reads(&running), 1);
    pass(&mut running, 1);
    assert_eq!(reads(&running), 2);
}

#[test]
fn opening_the_chat_panel_during_a_reading_does_not_read_twice() {
    let mut running = talking();
    running.computer.host.stays_in_touch();
    let host = running.computer.host.clone();
    host.usage().is("claude", used(41.));
    host.usage().holds();
    tell_me(&mut running);
    running.apply(Action::ToggleChatPanel);
    host.usage().answers();
    running.settle();
    assert_eq!(reads(&running), 1);
}

#[test]
fn each_threshold_is_told_once_in_each_period_without_opening_anything() {
    let mut running = telling_me();
    let host = running.computer.host.clone();
    for (percentage, resets_at, told) in [
        (80., THIS_TIME, &[AT_80][..]),
        (60., THIS_TIME, &[AT_80]),
        (83., THIS_TIME, &[AT_80]),
        (96., THIS_TIME, &[AT_80, AT_95]),
    ] {
        let plan = FakePlan::of(ME, MORNING).used("five_hour", percentage, resets_at);
        host.usage().is("claude", plan);
        pass(&mut running, 15);
        assert_eq!(titles(&running), told);
    }
    let mut running = running.reopen();
    assert_eq!(titles(&running), [""; 0]);
    let next = FakePlan::of(ME, MORNING).used("five_hour", 81., NEXT_TIME);
    host.usage().is("claude", next);
    pass(&mut running, 15);
    assert_eq!(titles(&running), [AT_80]);
}

#[test]
fn a_plan_on_two_hosts_is_told_once_without_opening_anything() {
    let mut running = with_a_plan();
    let office = running.computer.another_host();
    office.stays_in_touch();
    running.add(&office, "Office PC");
    office.usage().is("claude", used(85.));
    running.computer.host.usage().is("claude", used(85.));
    tell_me(&mut running);
    assert_eq!((reads(&running), times_read(&office)), (1, 1));
    assert_eq!(titles(&running), [AT_80]);
    pass(&mut running, 15);
    assert_eq!(titles(&running), [AT_80]);
}

#[test]
fn a_failure_is_not_told_and_waits_for_the_next_time() {
    let mut running = with_a_plan();
    let host = running.computer.host.clone();
    host.usage().fails("claude", "internal_error");
    tell_me(&mut running);
    pass(&mut running, 14);
    assert_eq!(reads(&running), 1);
    assert_eq!(titles(&running), [""; 0]);
    host.usage().is("claude", used(85.));
    pass(&mut running, 1);
    assert_eq!(reads(&running), 2);
    assert_eq!(titles(&running), [AT_80]);
}

#[test]
fn nothing_is_read_through_a_relay_that_is_used_up_until_its_next_day() {
    let mut running = Running::with_the_host_of(opened_at_noon());
    let host = running.computer.host.clone();
    host.stays_in_touch();
    host.usage().is("claude", used(41.));
    host.relay().used(&day_on(&running.computer), 2_000_000, 0);
    looks_at_usage_once(&mut running);
    assert!(is_used_up(&running));
    tell_me(&mut running);
    pass(&mut running, 60);
    assert_eq!(reads(&running), 1);
    running.computer.sleeps(24 * HOUR, Timers::Stop);
    pass(&mut running, 2);
    assert_eq!(reads(&running), 2);
}

#[test]
fn a_used_up_relay_does_not_matter_to_a_host_reached_without_it() {
    let computer = opened_at_noon();
    let second = computer.another_host();
    let settings = json!({"hosts": [{
        "id": STUDIO,
        "name": "Studio Mac",
        "connections": [
            {"id": STUDIO, "kind": "relay"},
            {"id": SECOND, "kind": "https", "address": "studio.example"},
        ],
        "current_connection": SECOND,
    }]});
    let file = computer.settings_file();
    fs::create_dir_all(file.parent().expect("上層資料夾")).expect("建立資料夾");
    fs::write(file, settings.to_string()).expect("寫入設定檔");
    let kept = computer.host.credentials_kept_by_0_1_0();
    computer.secrets.put(STUDIO, kept);
    let kept = second.credentials_kept_by_0_1_0();
    let name = format!("{STUDIO}:{SECOND}");
    computer.secrets.put(&name, kept);
    second.stays_in_touch();
    second.usage().is("claude", used(41.));
    second.relay().used(&day_on(&computer), 2_000_000, 0);
    let mut running = on(computer);
    looks_at_usage_once(&mut running);
    assert!(is_used_up(&running));
    tell_me(&mut running);
    pass(&mut running, 15);
    assert_eq!(times_read(&second), 2);
}

fn on(computer: Computer) -> Running {
    let mut running = Running::on(computer);
    running.finish_retries();
    assert!(running.state().hosts[0].is_reached);
    running
}
