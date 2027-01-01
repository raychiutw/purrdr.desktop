use crate::support;

use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use purrdr_desktop_core::{
    Action, Language, NoUsage, OldUsage, Plan, PlanLimit, SettingsPage, UsageAgent, UsageCard,
    UsageLevel, UsagePeriod, told_reset,
};
use purrdr_desktop_testing::{FakeHost, FakePlan};
use support::Running;

const ME: &str = "demo@example.com";
const LATER: &str = "2999-01-01T00:00:00Z";
const LONG_AGO: &str = "2025-01-01T00:00:00Z";
const MORNING: &str = "2025-12-05T01:00:00Z";
const NOON: &str = "2025-12-05T04:00:00Z";

fn used(read_at: &str, percentage: f64) -> FakePlan {
    FakePlan::of(ME, read_at).used("five_hour", percentage, LATER)
}

fn seen_with(plan: FakePlan) -> Running {
    let mut running = Running::with_a_host();
    running.computer.host.usage().is("claude", plan);
    running.apply(Action::SeeUsage(true));
    running
}

fn on_two_hosts(here: FakePlan, there: FakePlan) -> (Running, FakeHost) {
    let mut running = Running::with_a_host();
    let office = running.computer.another_host();
    running.computer.host.usage().is("claude", here);
    office.usage().is("claude", there);
    running.add(&office, "Office PC");
    running.apply(Action::SeeUsage(true));
    (running, office)
}

fn cards(running: &Running) -> &[UsageCard] {
    &running.state().plan_usage
}

fn plans(running: &Running) -> Vec<&Plan> {
    let plans = cards(running).iter().filter_map(|card| match card {
        UsageCard::Plan(plan) => Some(plan),
        _ => None,
    });
    plans.collect()
}

fn plan(running: &Running) -> &Plan {
    match plans(running)[..] {
        [plan] => plan,
        ref others => panic!("應該只有一份:{others:?}"),
    }
}

fn names(plan: &Plan) -> Vec<&str> {
    plan.hosts.iter().map(|(_, name)| name.as_str()).collect()
}

fn why(running: &Running) -> Option<(UsageAgent, NoUsage)> {
    cards(running).iter().find_map(|card| match card {
        UsageCard::Nothing { agent, why, .. } => Some((*agent, *why)),
        _ => None,
    })
}

fn limit(used: u8) -> PlanLimit {
    PlanLimit {
        period: UsagePeriod::Week,
        models: None,
        used,
        resets_at: None,
        is_over: false,
    }
}

#[test]
fn the_plans_are_read_when_the_page_is_seen() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    let read = FakePlan::of(ME, NOON)
        .in_workspace("Acme")
        .used("five_hour", 41.4, LATER)
        .used("week", 27.6, LATER);
    host.usage().is("claude", read);
    assert!(host.usage().asked("claude").is_empty());
    assert!(cards(&running).is_empty());

    host.usage().holds();
    running.apply(Action::SeeUsage(true));
    assert_eq!(
        cards(&running),
        [
            UsageCard::Reading(UsageAgent::Claude),
            UsageCard::Reading(UsageAgent::Codex)
        ]
    );
    host.usage().answers();
    running.settle();
    let plan = plan(&running);
    assert_eq!(plan.agent, UsageAgent::Claude);
    assert_eq!(names(plan), ["Studio Mac"]);
    assert_eq!(plan.read_at, NOON.parse().ok());
    assert_eq!(plan.old, None);
    let shown = plan.limits.iter().map(|limit| (limit.period, limit.used));
    let expected = [(UsagePeriod::FiveHours, 41), (UsagePeriod::Week, 28)];
    assert_eq!(shown.collect::<Vec<_>>(), expected);
    assert_eq!(cards(&running).len(), 1);
    assert_eq!(host.usage().asked("claude"), [false]);
}

#[test]
fn a_host_that_connects_while_the_page_is_seen_is_read() {
    let mut running = Running::new();
    running.apply(Action::SeeUsage(true));
    running.computer.host.usage().is("claude", used(NOON, 41.));
    let host = running.computer.host.clone();
    running.add(&host, "Studio Mac");
    assert_eq!(names(plan(&running)), ["Studio Mac"]);
}

#[test]
fn one_plan_on_two_hosts_is_shown_once_with_the_newest_numbers() {
    let there = FakePlan::of("Demo@Example.com", NOON).used("five_hour", 62., LATER);
    let (running, _) = on_two_hosts(used(MORNING, 41.), there);
    let plan = plan(&running);
    assert_eq!(names(plan), ["Studio Mac", "Office PC"]);
    assert_eq!(plan.limits[0].used, 62);
}

#[test]
fn different_accounts_and_workspaces_stay_apart() {
    let (running, _) = on_two_hosts(used(NOON, 41.), used(NOON, 62.).in_workspace("Acme"));
    assert_eq!(plans(&running).len(), 2);

    let other = FakePlan::of("work@example.org", NOON).used("week", 5., LATER);
    let (running, _) = on_two_hosts(used(NOON, 41.), other);
    assert_eq!(plans(&running).len(), 2);

    let unknown = || FakePlan::without_an_account(NOON).used("week", 5., LATER);
    let (running, _) = on_two_hosts(unknown(), unknown());
    assert_eq!(plans(&running).len(), 2);
}

#[test]
fn the_account_is_hidden_unless_asked_for() {
    let running = seen_with(used(NOON, 41.).in_workspace("Acme"));
    let shown = plan(&running);
    assert_eq!(shown.email(false).as_deref(), Some("d•••@example.com"));
    assert_eq!(shown.email(true).as_deref(), Some(ME));
    assert_eq!(shown.workspace(false), Some("Acme"));
    assert!(!format!("{shown:?}").contains(ME));

    let running = seen_with(used(NOON, 41.).in_workspace("demo@example.com's Organization"));
    let shown = plan(&running);
    assert_eq!(shown.workspace(false), None);
    assert!(shown.workspace(true).is_some());
}

#[test]
fn what_is_chosen_to_be_shown_is_remembered() {
    let mut running = Running::with_a_host();
    assert!(!running.state().shows_usage_left);
    assert!(!running.state().shows_account_email);
    running.apply(Action::ShowUsageLeft(true));
    running.apply(Action::ShowAccountEmail(true));
    running.apply(Action::ShowSettingsPage(SettingsPage::Usage));
    running.wait(1);
    let running = running.reopen();
    assert!(running.state().shows_usage_left);
    assert!(running.state().shows_account_email);
    assert_eq!(running.state().settings_page, SettingsPage::Usage);
}

#[test]
fn reading_again_keeps_the_numbers_until_new_ones_arrive() {
    let mut running = seen_with(used(MORNING, 41.));
    let host = running.computer.host.clone();
    let id = running.state().hosts[0].id.clone();
    host.usage().is("claude", used(NOON, 55.));
    host.usage().holds();
    running.apply(Action::ReadUsageAgain(UsageAgent::Claude, id));
    let shown = plan(&running);
    assert!(shown.is_reading);
    assert!(!shown.may_refresh);
    assert_eq!(shown.limits[0].used, 41);
    host.usage().answers();
    running.settle();
    let shown = plan(&running);
    assert!(!shown.is_reading);
    assert_eq!(shown.limits[0].used, 55);
    assert_eq!(host.usage().asked("claude"), [false, true]);
    assert_eq!(host.usage().asked("codex"), [false]);
}

#[test]
fn reloading_asks_one_host_for_each_plan() {
    let (mut running, office) = on_two_hosts(used(MORNING, 41.), used(NOON, 62.));
    running.apply(Action::ReloadUsage);
    let studio = running.computer.host.clone();
    assert_eq!(studio.usage().asked("claude"), [false]);
    assert_eq!(office.usage().asked("claude"), [false, true]);
    assert_eq!(studio.usage().asked("codex"), [false, true]);
}

#[test]
fn a_failure_keeps_the_last_numbers_and_says_so() {
    let mut running = seen_with(used(MORNING, 41.));
    let host = running.computer.host.clone();
    host.usage().fails("claude", "claude_usage_failed");
    running.apply(Action::ReloadUsage);
    let shown = plan(&running);
    assert_eq!(shown.old, Some(OldUsage::NotUpdated));
    assert_eq!(shown.limits[0].used, 41);

    host.usage().is("claude", used(NOON, 50.));
    running.apply(Action::ReloadUsage);
    assert_eq!(plan(&running).old, None);

    let running = seen_with(used(MORNING, 41.).from_last_time());
    assert_eq!(plan(&running).old, Some(OldUsage::NotUpdated));
}

#[test]
fn an_offline_host_keeps_its_last_numbers() {
    let mut running = seen_with(used(MORNING, 41.));
    running.computer.host.goes_offline();
    running.settle();
    let shown = plan(&running);
    assert_eq!(shown.old, Some(OldUsage::Offline("Studio Mac".into())));
    assert!(!shown.may_refresh);
    let host = running.computer.host.clone();
    host.usage().is("claude", used(NOON, 50.));
    host.comes_back();
    running.finish_retries();
    let shown = plan(&running);
    assert_eq!(shown.old, None);
    assert_eq!(shown.limits[0].used, 50);
}

#[test]
fn a_reading_that_was_cut_off_starts_over() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.usage().is("claude", used(NOON, 41.));
    host.usage().holds();
    running.apply(Action::SeeUsage(true));
    host.goes_offline();
    running.settle();
    assert!(cards(&running).is_empty());
    host.usage().answers();
    host.comes_back();
    running.finish_retries();
    assert_eq!(plan(&running).limits[0].used, 41);
}

#[test]
fn each_reason_for_having_no_usage_is_told() {
    for (code, expected) in [
        ("claude_cli_not_found", None),
        ("claude_not_signed_in", Some(NoUsage::NotSignedIn)),
        ("claude_usage_failed", Some(NoUsage::NotRead)),
    ] {
        let mut running = Running::with_a_host();
        running.computer.host.usage().fails("claude", code);
        running.apply(Action::SeeUsage(true));
        let expected = expected.map(|why| (UsageAgent::Claude, why));
        assert_eq!(why(&running), expected, "{code}");
    }
    let running = seen_with(FakePlan::of(ME, NOON));
    assert_eq!(
        why(&running),
        Some((UsageAgent::Claude, NoUsage::NoNumbers))
    );
}

#[test]
fn antigravity_needs_its_integration() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    let off = FakePlan::of_antigravity(None, false);
    host.usage().is("antigravity", off);
    running.apply(Action::SeeUsage(true));
    let nothing = Some((UsageAgent::Antigravity, NoUsage::NotEnabled));
    assert_eq!(why(&running), nothing);

    let on = FakePlan::of_antigravity(Some(NOON), true);
    let on = on.used_by("gemini", "week", 12.);
    host.usage()
        .is("antigravity", on.used_by("third_party", "week", 90.));
    running.apply(Action::ReloadUsage);
    let shown = plan(&running);
    assert_eq!(shown.limits.len(), 2);
    assert!(shown.limits.iter().all(|limit| limit.models.is_some()));
    assert_eq!(shown.old, None);
}

#[test]
fn a_host_that_is_too_old_is_told_once() {
    let mut running = Running::new();
    running.computer.host.is_version("0.18.2");
    let host = running.computer.host.clone();
    let id = running.add(&host, "Studio Mac");
    running.apply(Action::SeeUsage(true));
    let name = "Studio Mac".to_owned();
    let too_old = UsageCard::HostTooOld { host: id, name };
    assert_eq!(cards(&running), [too_old]);
    assert!(host.usage().asked("claude").is_empty());
}

#[test]
fn a_period_that_has_already_reset_says_so() {
    let plan = FakePlan::of(ME, MORNING).used("five_hour", 90., LONG_AGO);
    let running = seen_with(plan);
    assert!(self::plan(&running).limits[0].is_over);
    let running = seen_with(used(NOON, 41.));
    assert!(!self::plan(&running).limits[0].is_over);
}

#[test]
fn a_removed_host_takes_its_usage_along() {
    let mut running = seen_with(used(NOON, 41.));
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::RemoveHost(id));
    assert!(cards(&running).is_empty());
}

#[test]
fn numbers_are_told_used_or_left_with_a_level() {
    assert_eq!(limit(41).shown(false), 41);
    assert_eq!(limit(41).shown(true), 59);
    let levels = [69, 70, 84, 85, 100].map(|used| limit(used).level());
    assert_eq!(
        levels,
        [
            UsageLevel::Fine,
            UsageLevel::High,
            UsageLevel::High,
            UsageLevel::VeryHigh,
            UsageLevel::VeryHigh
        ]
    );
}

#[test]
fn the_reset_is_told_by_how_far_away_it_is() {
    let taipei = TimeZone::fixed(jiff::tz::offset(8));
    let now: Timestamp = "2025-12-05T04:00:00Z".parse().expect("時間");
    let now: ZonedDateTime = now.to_zoned_datetime(taipei);
    let told = |at: &str, language| told_reset(at.parse().expect("時間"), &now, language);
    let (zh, en) = (Language::TraditionalChinese, Language::English);
    assert_eq!(told("2025-12-05T09:00:00Z", zh), "17:00");
    assert_eq!(told("2025-12-05T23:00:00Z", zh), "星期六 07:00");
    assert_eq!(told("2025-12-05T23:00:00Z", en), "Saturday 07:00");
    assert_eq!(told("2025-12-12T09:00:00Z", zh), "12/12");
}

#[test]
fn reloading_again_before_the_answer_does_not_ask_twice() {
    let mut running = seen_with(used(MORNING, 41.));
    let host = running.computer.host.clone();
    host.usage().holds();
    running.apply(Action::ReloadUsage);
    running.apply(Action::ReloadUsage);
    host.usage().answers();
    running.settle();
    assert_eq!(host.usage().asked("claude"), [false, true]);
}
