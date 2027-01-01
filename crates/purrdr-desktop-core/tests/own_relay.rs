use crate::support;

use std::time::Duration;

use jiff::{Timestamp, ToSpan, ZonedDateTime, tz::TimeZone};
use purrdr_desktop_core::{Action, RelayAct, RelayPage, RelayService, RelaySetupStage, Typed};
use purrdr_desktop_testing::{CLOUDFLARE_TOKEN, PERSONAL, Timers};
use support::{Running, noon, opened_at_noon};

fn act(running: &mut Running, act: RelayAct) {
    running.apply(Action::OnRelay(act));
}

fn submit(running: &mut Running, token: &str) {
    act(running, RelayAct::Submit(Typed::new(token)));
}

fn set_up(running: &mut Running) {
    act(running, RelayAct::SetUp);
    submit(running, CLOUDFLARE_TOKEN);
    assert!(matches!(stage(running), RelaySetupStage::Ready { .. }));
}

fn stage(running: &Running) -> RelaySetupStage {
    match &running.state().relay_page {
        Some(RelayPage::SetUp(setup)) => setup.stage.clone(),
        other => panic!("沒有在設定中繼：{other:?}"),
    }
}

fn only(running: &Running) -> &RelayService {
    match running.state().relays.as_slice() {
        [relay] => relay,
        others => panic!("應該只有一個中繼：{others:?}"),
    }
}

fn with_a_relay() -> (Running, String) {
    let computer = opened_at_noon();
    let address = computer.cloudflare.has_relay(PERSONAL, "ada", "2.0.0");
    computer.host.relay().moves_to(&address);
    let mut running = Running::with_the_host_of(computer);
    act(&mut running, RelayAct::RenewToken(address.clone()));
    submit(&mut running, CLOUDFLARE_TOKEN);
    act(&mut running, RelayAct::Leave);
    act(&mut running, RelayAct::Show(address.clone()));
    (running, address)
}

fn days_later(days: i64) -> String {
    let opened = Timestamp::try_from(noon()).expect("時間");
    let opened = ZonedDateTime::new(opened, TimeZone::system());
    let expires = opened.checked_add(days.days()).expect("時間");
    expires.timestamp().to_string()
}

fn kept_until(expires: &str) -> Running {
    let mut running = Running::on(opened_at_noon());
    running
        .computer
        .cloudflare
        .gives(CLOUDFLARE_TOKEN, Some(expires));
    running.apply(Action::TurnNotifications(true));
    set_up(&mut running);
    act(&mut running, RelayAct::Leave);
    running
}

fn told(running: &Running) -> Vec<(String, String)> {
    let told = running.state().notifications().iter();
    told.map(|told| (told.title.clone(), told.body.clone()))
        .collect()
}

#[test]
fn a_running_app_tells_of_an_expiring_token_by_itself() {
    let mut running = kept_until(&days_later(31));
    assert!(told(&running).is_empty());
    running
        .computer
        .sleeps(Duration::from_secs(25 * 3600), Timers::GoOn);
    running.settle();
    running.wait(3600);
    let told = told(&running);
    assert_eq!(told.len(), 1);
    assert!(told[0].0.contains("Cloudflare"), "{told:?}");
}

#[test]
fn pressing_delete_twice_sends_one() {
    let (mut running, address) = with_a_relay();
    let cloudflare = running.computer.cloudflare.clone();
    cloudflare.holds("DELETE ");
    act(
        &mut running,
        RelayAct::DeleteFromCloudflare(address.clone()),
    );
    act(&mut running, RelayAct::DeleteFromCloudflare(address));
    cloudflare.goes_on();
    running.settle();
    assert_eq!(cloudflare.changes().len(), 1);
}

#[test]
fn deleting_one_of_two_relays_leaves_the_other_and_its_host() {
    let computer = opened_at_noon();
    computer.cloudflare.has_account("acc1work", "Work");
    let personal = computer.cloudflare.has_relay(PERSONAL, "ada", "2.0.0");
    let work = computer.cloudflare.has_relay("acc1work", "firm", "2.0.0");
    computer.host.relay().moves_to(&personal);
    let mut running = Running::with_the_host_of(computer);
    let office = running.computer.another_host();
    office.relay().moves_to(&work);
    running.add(&office, "Office PC");
    act(&mut running, RelayAct::RenewToken(personal.clone()));
    submit(&mut running, CLOUDFLARE_TOKEN);
    act(&mut running, RelayAct::Leave);
    act(&mut running, RelayAct::Show(personal.clone()));
    act(&mut running, RelayAct::DeleteFromCloudflare(personal));
    assert_eq!(only(&running).address, work);
    assert_eq!(
        running
            .computer
            .cloudflare
            .relay_version_in("acc1work")
            .as_deref(),
        Some("2.0.0")
    );
    assert!(running.state().hosts[1].connects_through(&work));
}
