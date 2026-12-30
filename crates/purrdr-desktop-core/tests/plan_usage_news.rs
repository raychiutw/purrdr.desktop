mod support;

use purrdr_desktop_core::{Action, SettingsPage, UsageAgent};
use purrdr_desktop_testing::{FakeHost, FakePlan};
use support::Running;

const ME: &str = "demo@example.com";
const THIS_TIME: &str = "2999-01-01T00:00:00Z";
const NEXT_TIME: &str = "2999-02-01T00:00:00Z";
const LONG_AGO: &str = "2025-01-01T00:00:00Z";
const MORNING: &str = "2025-12-05T01:00:00Z";
const NOON: &str = "2025-12-05T04:00:00Z";
const AT_80: &str = "Claude Usage Is at 80%";
const AT_95: &str = "Claude Usage Is at 95%";

fn used(percentage: f64) -> FakePlan {
    FakePlan::of(ME, MORNING).used("five_hour", percentage, THIS_TIME)
}

fn with_notifications() -> Running {
    let mut running = Running::with_a_host();
    running.apply(Action::TurnNotifications(true));
    running.apply(Action::TurnUsageNotifications(true));
    running
}

fn reads(running: &mut Running, plan: FakePlan) {
    running.computer.host.usage().is("claude", plan);
    running.apply(Action::SeeUsage(true));
    running.apply(Action::ReloadUsage);
    running.settle();
}

fn titles(running: &Running) -> Vec<&str> {
    let told = running.state().notifications().iter();
    told.map(|told| told.title.as_str()).collect()
}

fn with_another_host(running: &mut Running) -> FakeHost {
    let office = running.computer.another_host();
    running.add(&office, "Office PC");
    office
}

#[test]
fn running_low_is_told_only_when_i_choose_so() {
    let mut running = Running::with_a_host();
    running.apply(Action::TurnNotifications(true));
    assert!(!running.state().notifies_about_usage);
    reads(&mut running, used(85.));
    assert_eq!(titles(&running), [""; 0]);
    running.apply(Action::TurnUsageNotifications(true));
    assert_eq!(titles(&running), [""; 0]);
    reads(&mut running, used(85.));
    assert_eq!(titles(&running), [AT_80]);
    running.apply(Action::TurnUsageNotifications(false));
    assert_eq!(titles(&running), [""; 0]);
    let running = running.reopen();
    assert!(!running.state().notifies_about_usage);
}

#[test]
fn each_threshold_is_told_once_in_each_period() {
    let mut running = with_notifications();
    reads(&mut running, used(79.9));
    assert_eq!(titles(&running), [""; 0]);
    reads(&mut running, used(80.));
    assert_eq!(titles(&running), [AT_80]);
    let first = running.state().notifications()[0].clone();
    assert!(!first.has_sound);
    reads(&mut running, used(94.));
    reads(&mut running, used(60.));
    reads(&mut running, used(83.));
    assert_eq!(running.state().notifications(), [first]);
    reads(&mut running, used(95.));
    assert_eq!(titles(&running), [AT_80, AT_95]);

    let mut running = running.reopen();
    reads(&mut running, used(97.));
    assert_eq!(titles(&running), [""; 0]);
    let next = FakePlan::of(ME, NOON).used("five_hour", 81., NEXT_TIME);
    reads(&mut running, next);
    assert_eq!(titles(&running), [AT_80]);
}

#[test]
fn passing_both_thresholds_at_once_tells_both() {
    let mut running = with_notifications();
    reads(&mut running, used(96.));
    assert_eq!(titles(&running), [AT_80, AT_95]);
}

#[test]
fn each_period_is_told_by_itself() {
    let mut running = with_notifications();
    let plan = used(82.).used("seven_day", 90., NEXT_TIME);
    reads(&mut running, plan);
    let told = running.state().notifications().iter();
    let bodies: Vec<_> = told.map(|told| told.body.as_str()).collect();
    assert_eq!(bodies.len(), 2);
    assert!(bodies[0].starts_with("5-hour usage. Resets "));
    assert!(bodies[1].starts_with("7-day usage. Resets "));
}

#[test]
fn a_plan_on_two_hosts_is_told_once() {
    let mut running = with_notifications();
    let office = with_another_host(&mut running);
    office.usage().is("claude", used(85.));
    reads(&mut running, used(85.));
    assert_eq!(titles(&running), [AT_80]);
}

#[test]
fn old_numbers_are_not_told() {
    for plan in [
        used(90.).from_last_time(),
        FakePlan::of(ME, MORNING).used("five_hour", 90., LONG_AGO),
    ] {
        let mut running = with_notifications();
        reads(&mut running, plan);
        assert_eq!(titles(&running), [""; 0]);
    }
}

#[test]
fn numbers_older_than_another_host_has_are_not_told() {
    let mut running = with_notifications();
    let office = with_another_host(&mut running);
    let newer = FakePlan::of(ME, NOON).used("five_hour", 20., NEXT_TIME);
    office.usage().is("claude", newer);
    running.apply(Action::SeeUsage(true));
    running.settle();
    let id = running.state().hosts[0].id.clone();
    running.computer.host.usage().is("claude", used(90.));
    running.apply(Action::SeeUsage(false));
    running.apply(Action::SeeUsage(true));
    running.settle();
    assert_eq!(titles(&running), [""; 0]);
    running.apply(Action::ReadUsageAgain(UsageAgent::Claude, id));
    running.settle();
    assert_eq!(titles(&running), [""; 0]);
}

#[test]
fn nothing_is_read_only_to_tell_me() {
    let mut running = with_notifications();
    running.computer.host.usage().is("claude", used(90.));
    running.wait(60 * 60);
    assert_eq!(running.computer.host.usage().asked("claude"), [false; 0]);
    assert_eq!(titles(&running), [""; 0]);
}

#[test]
fn a_click_opens_usage_and_nothing_tells_my_account() {
    let mut running = with_notifications();
    reads(&mut running, used(85.));
    let told = running.state().notifications()[0].clone();
    for text in [told.title.as_str(), told.body.as_str(), told.tag.as_str()] {
        assert!(!text.contains("demo"), "{text}");
    }
    assert!(running.state().opens_settings(&told.tag));
    running.apply(Action::ShowSettingsPage(SettingsPage::General));
    running.apply(Action::OpenNotification(told.tag));
    assert_eq!(running.state().settings_page, SettingsPage::Usage);
    assert_eq!(titles(&running), [""; 0]);
}
