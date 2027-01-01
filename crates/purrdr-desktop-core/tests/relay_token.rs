use crate::support;

use std::sync::atomic::Ordering;
use std::time::Duration;

use jiff::Timestamp;
use purrdr_desktop_core::{
    Action, RelayAct, RelayPage, RelaySetupStage, RelayTrouble, SettingsPage, TokenNotice, Typed,
};
use purrdr_desktop_testing::{CLOUDFLARE_TOKEN, FakeCloudflare, PERSONAL, Timers};
use support::{Running, noon, opened_at_noon};

const DAY: u64 = 24 * 60 * 60;
const NEW_TOKEN: &str = "cf-new-token";
const TITLE: &str = "Your Cloudflare Token Is Expiring";

fn in_days(days: u64) -> String {
    let at = noon() + Duration::from_secs(days * DAY);
    Timestamp::try_from(at).expect("時間").to_string()
}

fn with_token(expires_at: Option<&str>) -> Running {
    let mut running = Running::on(opened_at_noon());
    running.apply(Action::TurnNotifications(true));
    cloudflare(&running).gives(CLOUDFLARE_TOKEN, expires_at);
    running.apply(Action::OnRelay(RelayAct::SetUp));
    submit(&mut running, CLOUDFLARE_TOKEN);
    running.apply(Action::OnRelay(RelayAct::GoBack));
    assert_eq!(running.state().relays.len(), 1);
    running
}

fn cloudflare(running: &Running) -> FakeCloudflare {
    running.computer.cloudflare.clone()
}

fn submit(running: &mut Running, token: &str) {
    let token = Typed::new(token);
    running.apply(Action::OnRelay(RelayAct::Submit(token)));
}

fn sleeps(running: &mut Running, days: u64) {
    let time = Duration::from_secs(days * DAY);
    running.computer.sleeps(time, Timers::Stop);
    running.wait(120);
    running.settle();
}

fn told(running: &Running) -> Vec<&str> {
    let told = running.state().notifications().iter();
    told.inspect(|told| assert_eq!(told.title, TITLE))
        .map(|told| told.body.as_str())
        .collect()
}

fn notice(running: &Running) -> Option<TokenNotice> {
    running.state().relays[0].token.expect("權杖").notice
}

fn address(running: &Running) -> String {
    running.state().relays[0].address.clone()
}

#[test]
fn each_reminder_comes_once_and_only_the_latest_after_a_long_sleep() {
    let mut running = with_token(Some(&in_days(60)));
    assert!(running.state().notifies_about_tokens);
    assert_eq!(notice(&running), None);
    sleeps(&mut running, 20);
    assert_eq!(told(&running), [""; 0]);
    sleeps(&mut running, 12);
    assert_eq!(notice(&running), Some(TokenNotice::DaysLeft(28)));
    assert_eq!(
        told(&running),
        ["It expires in 28 days. Create a new one in Purrdr to keep updating the relay."]
    );
    let first = running.state().notifications()[0].number;
    sleeps(&mut running, 2);
    assert_eq!(running.state().notifications()[0].number, first);
    let mut running = running.reopen();
    running.settle();
    assert_eq!(told(&running), [""; 0]);
    sleeps(&mut running, 25);
    assert_eq!(
        told(&running),
        ["It expires tomorrow. Create a new one in Purrdr to keep updating the relay."]
    );
    sleeps(&mut running, 2);
    assert_eq!(notice(&running), Some(TokenNotice::Expired));
}

#[test]
fn a_token_without_an_end_is_never_told() {
    let mut running = with_token(None);
    sleeps(&mut running, 400);
    assert_eq!(notice(&running), None);
    assert_eq!(told(&running), [""; 0]);
}

#[test]
fn a_new_token_that_ends_soon_waits_for_the_next_reminder() {
    let mut running = with_token(Some(&in_days(20)));
    assert_eq!(notice(&running), Some(TokenNotice::DaysLeft(20)));
    assert_eq!(told(&running), [""; 0]);
    sleeps(&mut running, 14);
    assert_eq!(told(&running).len(), 1);
    assert!(told(&running)[0].starts_with("It expires in 6 days."));
}

#[test]
fn reminders_can_be_turned_off() {
    let mut running = with_token(Some(&in_days(40)));
    running.apply(Action::TurnTokenNotifications(false));
    sleeps(&mut running, 12);
    assert_eq!(told(&running), [""; 0]);
    running.apply(Action::TurnTokenNotifications(true));
    assert_eq!(told(&running), [""; 0]);
    assert_eq!(notice(&running), Some(TokenNotice::DaysLeft(28)));
    running.apply(Action::TurnTokenNotifications(false));
    assert!(!running.reopen().state().notifies_about_tokens);
}

#[test]
fn the_reminder_opens_the_relay() {
    let mut running = with_token(Some(&in_days(40)));
    sleeps(&mut running, 12);
    let tag = running.state().notifications()[0].tag.clone();
    assert!(running.state().opens_settings(&tag));
    running.apply(Action::OpenNotification(tag));
    assert_eq!(running.state().settings_page, SettingsPage::Hosts);
    let shown = RelayPage::Service(address(&running));
    assert_eq!(running.state().relay_page, Some(shown));
    assert_eq!(told(&running), [""; 0]);
}

#[test]
fn a_new_token_starts_over() {
    let mut running = with_token(Some(&in_days(33)));
    sleeps(&mut running, 5);
    assert_eq!(told(&running).len(), 1);
    cloudflare(&running).gives(NEW_TOKEN, Some(&in_days(5 + 60)));
    let relay = address(&running);
    running.apply(Action::OnRelay(RelayAct::Show(relay.clone())));
    running.apply(Action::OnRelay(RelayAct::RenewToken(relay.clone())));
    submit(&mut running, NEW_TOKEN);
    assert_eq!(running.state().relay_page, Some(RelayPage::Service(relay)));
    assert_eq!(notice(&running), None);
    assert_eq!(told(&running), [""; 0]);
    let kept = running.computer.secrets.count();
    assert_eq!(kept, 1);
    sleeps(&mut running, 32);
    assert_eq!(told(&running).len(), 1);
}

#[test]
fn another_account_cannot_replace_the_token() {
    let mut running = with_token(None);
    let cloudflare = cloudflare(&running);
    cloudflare.has_no_account();
    cloudflare.has_account("acc9other", "Other");
    cloudflare.has_relay("acc9other", "other", "1.0.0");
    let relay = address(&running);
    running.apply(Action::OnRelay(RelayAct::RenewToken(relay)));
    submit(&mut running, CLOUDFLARE_TOKEN);
    let Some(RelayPage::SetUp(setup)) = &running.state().relay_page else {
        panic!("應該還在換權杖");
    };
    assert_eq!(
        setup.stage,
        RelaySetupStage::EnterToken(Some(RelayTrouble::OtherRelay))
    );
}

#[test]
fn the_token_is_looked_at_once_a_day() {
    let mut running = with_token(Some(&in_days(100)));
    let cloudflare = cloudflare(&running);
    let checks = || {
        let asked = cloudflare.asked();
        asked
            .iter()
            .filter(|asked| asked.contains("/verify"))
            .count()
    };
    let before = checks();
    running.wait(12 * 60 * 60);
    assert_eq!(checks(), before);
    running.wait(13 * 60 * 60);
    assert_eq!(checks(), before + 1);
    let mut running = running.reopen();
    running.wait(60 * 60);
    assert_eq!(checks(), before + 1);
}

#[test]
fn a_revoked_token_is_told_on_the_page() {
    let mut running = with_token(None);
    cloudflare(&running).revokes(CLOUDFLARE_TOKEN);
    sleeps(&mut running, 2);
    assert_eq!(notice(&running), Some(TokenNotice::NoLongerWorks));
    assert_eq!(told(&running), [""; 0]);
}

#[test]
fn a_day_without_a_network_changes_nothing() {
    let mut running = with_token(Some(&in_days(100)));
    cloudflare(&running).is_offline(true);
    sleeps(&mut running, 2);
    assert_eq!(notice(&running), None);
    cloudflare(&running).is_offline(false);
    cloudflare(&running).turns_off(CLOUDFLARE_TOKEN);
    running.wait(2 * 60 * 60);
    assert_eq!(notice(&running), Some(TokenNotice::NoLongerWorks));
}

#[test]
fn the_token_can_be_deleted_and_added_again() {
    let mut running = with_token(Some(&in_days(100)));
    let relay = address(&running);
    running.apply(Action::OnRelay(RelayAct::Show(relay.clone())));
    let secrets = running.computer.secrets.clone();
    secrets.cannot_delete.store(true, Ordering::SeqCst);
    running.apply(Action::OnRelay(RelayAct::DeleteToken(relay.clone())));
    assert!(running.state().relays[0].token_not_deleted);
    assert_ne!(running.state().relays[0].token, None);
    secrets.cannot_delete.store(false, Ordering::SeqCst);
    running.apply(Action::OnRelay(RelayAct::DeleteToken(relay.clone())));
    assert!(!running.state().relays[0].token_not_deleted);
    assert_eq!(running.state().relays[0].token, None);
    assert_eq!(secrets.count(), 0);
    assert!(cloudflare(&running).relay_version_in(PERSONAL).is_some());

    let mut running = running.reopen();
    assert_eq!(running.state().relays[0].token, None);
    running.apply(Action::OnRelay(RelayAct::RenewToken(relay)));
    submit(&mut running, CLOUDFLARE_TOKEN);
    assert_ne!(running.state().relays[0].token, None);
}

#[test]
fn quitting_right_after_deleting_the_token_waits_until_it_is_gone() {
    let mut running = with_token(None);
    let relay = address(&running);
    let secrets = running.computer.secrets.clone();
    assert_eq!(secrets.count(), 1);
    secrets.is_slow_to_delete.store(true, Ordering::SeqCst);
    let delete = Action::OnRelay(RelayAct::DeleteToken(relay));
    running.desktop.apply(delete);
    let withdrawing = running.desktop.withdraw();
    let limit = Duration::from_secs(5);
    assert!(running.computer.finishes(withdrawing, limit));
    assert_eq!(secrets.count(), 0);
}

#[test]
fn a_check_of_the_old_token_says_nothing_about_the_new_one() {
    let mut running = with_token(None);
    let cloudflare = cloudflare(&running);
    cloudflare.gives(NEW_TOKEN, None);
    cloudflare.revokes(CLOUDFLARE_TOKEN);
    cloudflare.holds("/verify");
    sleeps(&mut running, 2);
    let secrets = running.computer.secrets.clone();
    let [name] = &secrets.names()[..] else {
        panic!("應該只有一個權杖");
    };
    secrets.put(name, NEW_TOKEN);
    cloudflare.goes_on();
    running.settle();
    assert_eq!(notice(&running), None);
}
