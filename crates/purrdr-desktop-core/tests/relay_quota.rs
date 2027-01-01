use crate::support;

use std::time::Duration;

use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};
use purrdr_desktop_core::{Action, HostRelayUsage, NoRelayUsage, QuotaLevel, RelayQuota};
use purrdr_desktop_testing::{FakeHost, Timers};
use support::Running;

const DAY: Duration = Duration::from_hours(24);

fn today() -> String {
    Timestamp::now()
        .to_zoned_datetime(TimeZone::UTC)
        .date()
        .to_string()
}

fn yesterday() -> String {
    let now = Timestamp::now().to_zoned_datetime(TimeZone::UTC);
    now.date().saturating_sub(1.day()).to_string()
}

fn on_two_hosts() -> (Running, FakeHost) {
    let mut running = Running::with_a_host();
    let office = running.computer.another_host();
    running
        .computer
        .host
        .relay()
        .used(&today(), 200_000, 62_400);
    office.relay().used(&today(), 100_000, 38_200);
    running.add(&office, "Office PC");
    (running, office)
}

fn seen(mut running: Running) -> Running {
    running.apply(Action::SeeUsage(true));
    running
}

fn quota(running: &Running) -> &RelayQuota {
    match &running.state().relay_quotas[..] {
        [quota] => quota,
        others => panic!("應該只有一個中繼:{others:?}"),
    }
}

fn hosts(quota: &RelayQuota) -> Vec<(&str, Option<u64>)> {
    let hosts = quota.hosts.iter();
    hosts
        .map(|host| (host.name.as_str(), host.messages))
        .collect()
}

fn with(messages: u64) -> RelayQuota {
    let running = seen(Running::with_a_host());
    let mut quota = quota(&running).clone();
    quota.hosts = vec![HostRelayUsage {
        messages: Some(messages),
        why: None,
        ..quota.hosts[0].clone()
    }];
    quota
}

#[test]
fn hosts_on_one_relay_share_its_quota() {
    let (running, _) = on_two_hosts();
    assert_eq!(quota(&running).read_at, None);
    let running = seen(running);
    let quota = quota(&running);
    assert_eq!(
        hosts(quota),
        [("Studio Mac", Some(262_400)), ("Office PC", Some(138_200))]
    );
    assert_eq!(quota.used(), 400_600);
    assert_eq!(quota.told_share(), "20%");
    assert_eq!(quota.level(), QuotaLevel::Fine);
    assert!(quota.read_at.is_some());
    assert!(quota.may_refresh);
    let resets_at = quota.resets_at.to_zoned_datetime(TimeZone::UTC);
    assert_eq!(resets_at.strftime("%H:%M:%S").to_string(), "00:00:00");
    assert!(quota.resets_at > Timestamp::now());
}

#[test]
fn hosts_on_different_relays_are_counted_apart() {
    let mut running = Running::with_a_host();
    let office = running.computer.another_host();
    office
        .relay()
        .moves_to("https://purrdr-relay.demo.workers.dev");
    office.relay().used(&today(), 3, 4);
    running.computer.host.relay().used(&today(), 1, 1);
    running.add(&office, "Office PC");
    let running = seen(running);
    let quotas = &running.state().relay_quotas;
    let used: Vec<_> = quotas.iter().map(RelayQuota::used).collect();
    assert_eq!(used, [2, 7]);
}

#[test]
fn numbers_from_an_earlier_day_are_not_counted_today() {
    let running = Running::with_a_host();
    running.computer.host.relay().used(&yesterday(), 500, 500);
    let mut running = seen(running);
    assert_eq!(hosts(quota(&running)), [("Studio Mac", Some(0))]);

    running.computer.host.relay().used(&today(), 500, 500);
    running.apply(Action::ReloadUsage);
    assert_eq!(quota(&running).used(), 1_000);
    running.computer.host.relay().is_silent();
    running.computer.sleeps(DAY, Timers::Stop);
    running.settle();
    running.apply(Action::SeeUsage(true));
    assert_eq!(hosts(quota(&running)), [("Studio Mac", None)]);
}

#[test]
fn an_offline_host_is_named_and_left_out_of_the_total() {
    let (mut running, office) = on_two_hosts();
    office.goes_offline();
    running.settle();
    let mut running = seen(running);
    let shown = quota(&running);
    assert_eq!(shown.used(), 262_400);
    let left_out: Vec<_> = shown.not_counted().collect();
    assert_eq!(left_out.len(), 1);
    assert_eq!(left_out[0].name, "Office PC");
    assert_eq!(left_out[0].why, Some(NoRelayUsage::Offline));
    office.comes_back();
    running.finish_retries();
    assert_eq!(quota(&running).used(), 400_600);
    assert_eq!(quota(&running).not_counted().count(), 0);
}

#[test]
fn a_failure_keeps_the_last_numbers_and_can_be_tried_again() {
    let (running, office) = on_two_hosts();
    let mut running = seen(running);
    office.relay().fails(true);
    let address = quota(&running).address.clone();
    running.apply(Action::ReadRelayQuotaAgain(address.clone()));
    assert!(quota(&running).is_old());
    assert_eq!(quota(&running).used(), 400_600);
    office.relay().fails(false);
    office.relay().used(&today(), 100_000, 100_000);
    running.apply(Action::ReadRelayQuotaAgain(address));
    assert!(!quota(&running).is_old());
    assert_eq!(quota(&running).used(), 462_400);
}

#[test]
fn a_first_reading_that_fails_has_no_numbers() {
    let running = Running::with_a_host();
    running.computer.host.relay().fails(true);
    let running = seen(running);
    let shown = quota(&running);
    assert!(!shown.has_numbers());
    assert_eq!(shown.hosts[0].why, Some(NoRelayUsage::NotRead));
    assert!(!shown.is_reading);
}

#[test]
fn a_reading_under_way_is_told() {
    let running = Running::with_a_host();
    running.computer.host.relay().is_silent();
    let running = seen(running);
    assert!(quota(&running).is_reading);
    assert!(!quota(&running).may_refresh);
    assert!(!quota(&running).has_numbers());
}

#[test]
fn nearly_used_and_used_up_are_told_apart() {
    let told = [
        0, 1, 20_000, 1_599_999, 1_600_000, 1_999_999, 2_000_000, 2_500_000,
    ]
    .map(|used| {
        let quota = with(used);
        (quota.told_share(), quota.level())
    });
    let expected = [
        ("0%", QuotaLevel::Fine),
        ("<1%", QuotaLevel::Fine),
        ("1%", QuotaLevel::Fine),
        ("80%", QuotaLevel::Fine),
        ("80%", QuotaLevel::NearlyUsed),
        ("99%", QuotaLevel::NearlyUsed),
        ("100%", QuotaLevel::UsedUp),
        ("125%", QuotaLevel::UsedUp),
    ];
    assert_eq!(
        told,
        expected.map(|(share, level)| (share.to_owned(), level))
    );
}

#[test]
fn a_relay_that_refuses_the_host_is_used_up() {
    let running = Running::with_a_host();
    running.computer.host.relay().used(&today(), 10, 10);
    running.computer.host.relay().is_out_of_quota();
    let running = seen(running);
    assert_eq!(quota(&running).used(), 20);
    assert_eq!(quota(&running).level(), QuotaLevel::UsedUp);
}
