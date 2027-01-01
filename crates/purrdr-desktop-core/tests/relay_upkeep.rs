use crate::support;

use std::fs;
use std::sync::atomic::Ordering;

use purrdr_desktop_core::{
    Action, RelayAct, RelayPage, RelayRemoval, RelayService, RelayStanding, RelayUpkeep, Typed,
    relay_service_version,
};
use purrdr_desktop_testing::{CLOUDFLARE_TOKEN, FakeCloudflare, PERSONAL};
use serde_json::{Value, json};
use support::Running;

const OLD: &str = "1.4.0";
const DEMO: &str = "https://purrdr-relay.demo.workers.dev";
const DOMAIN: &str = "purrdr-relay.demo";

fn act(running: &mut Running, act: RelayAct) {
    running.apply(Action::OnRelay(act));
    running.settle();
}

fn cloudflare(running: &Running) -> FakeCloudflare {
    running.computer.cloudflare.clone()
}

fn set_up(running: &mut Running) {
    cloudflare(running).has_relay(PERSONAL, "demo", relay_service_version());
    act(running, RelayAct::SetUp);
    act(running, RelayAct::Submit(Typed::new(CLOUDFLARE_TOKEN)));
    act(running, RelayAct::GoBack);
}

fn outdated(mut running: Running) -> Running {
    set_up(&mut running);
    cloudflare(&running).has_relay(PERSONAL, "demo", OLD);
    act(&mut running, RelayAct::Show(DEMO.into()));
    assert_eq!(service(&running).standing, RelayStanding::HasUpdate);
    running
}

fn through_the_relay() -> Running {
    let mut running = Running::new();
    running.computer.host.relay().moves_to(DEMO);
    let host = running.computer.host.clone();
    running.add(&host, "Studio Mac");
    running
}

fn service(running: &Running) -> &RelayService {
    let mut relays = running.state().relays.iter();
    relays.find(|relay| relay.address == DEMO).expect("中繼")
}

fn update(running: &mut Running) {
    act(running, RelayAct::Update(DEMO.into()));
}

fn delete(running: &mut Running) {
    act(running, RelayAct::DeleteFromCloudflare(DEMO.into()));
}

fn uploads(running: &Running) -> usize {
    let changes = cloudflare(running).changes();
    changes
        .iter()
        .filter(|change| change.starts_with("PUT"))
        .count()
}

fn deletions(running: &Running) -> usize {
    let changes = cloudflare(running).changes();
    let deletions = changes.iter().filter(|change| change.starts_with("DELETE"));
    deletions.count()
}

#[test]
fn a_relay_the_phone_set_up_is_known_without_a_token() {
    let running = through_the_relay();
    let service = service(&running);
    assert_eq!(service.hosts, [running.state().hosts[0].id.clone()]);
    assert_eq!(service.token, None);
    let mut running = running;
    cloudflare(&running).has_relay(PERSONAL, "demo", OLD);
    act(&mut running, RelayAct::Show(DEMO.into()));
    assert_eq!(self::service(&running).version.as_deref(), Some(OLD));
    update(&mut running);
    assert_eq!(self::service(&running).upkeep, None);
    assert_eq!(cloudflare(&running).changes(), [""; 0]);
    act(&mut running, RelayAct::RenewToken(DEMO.into()));
    act(&mut running, RelayAct::Submit(Typed::new(CLOUDFLARE_TOKEN)));
    assert!(self::service(&running).token.is_some());
    assert_eq!(running.state().relays.len(), 1);
}

#[test]
fn an_update_puts_the_new_version_in_cloudflare() {
    let mut running = outdated(through_the_relay());
    let host = running.state().hosts[0].clone();
    assert!(host.connects_through(DEMO));
    update(&mut running);
    let version = relay_service_version().to_owned();
    assert_eq!(
        service(&running).upkeep,
        Some(RelayUpkeep::Updated {
            version: version.clone(),
            dropped: vec![host.id],
        })
    );
    assert_eq!(service(&running).version.as_deref(), Some(version.as_str()));
    assert_eq!(service(&running).standing, RelayStanding::Current);
    let deployed = cloudflare(&running).relay_version_in(PERSONAL);
    assert_eq!(deployed, Some(version));
    act(&mut running, RelayAct::GoBack);
    assert_eq!(service(&running).upkeep, None);
}

#[test]
fn an_update_that_cannot_begin_changes_nothing() {
    let mut running = outdated(Running::new());
    cloudflare(&running).is_offline(true);
    update(&mut running);
    assert_eq!(service(&running).upkeep, Some(RelayUpkeep::NotUpdated));
    assert_eq!(service(&running).version.as_deref(), Some(OLD));
    cloudflare(&running).is_offline(false);
    cloudflare(&running).turns_off(CLOUDFLARE_TOKEN);
    update(&mut running);
    assert_eq!(service(&running).upkeep, Some(RelayUpkeep::NotUpdated));
    let token = service(&running).token.expect("權杖");
    assert!(token.notice.is_some());
    assert_eq!(uploads(&running), 0);
}

#[test]
fn an_update_without_an_answer_is_looked_up_and_not_done_again() {
    let mut running = outdated(Running::new());
    cloudflare(&running).loses_answers(1);
    update(&mut running);
    let shown = service(&running).upkeep.clone();
    assert!(
        matches!(shown, Some(RelayUpkeep::Updated { .. })),
        "{shown:?}"
    );
    assert_eq!(uploads(&running), 1);
}

#[test]
fn a_relay_deleted_elsewhere_is_not_made_again() {
    let mut running = outdated(Running::new());
    cloudflare(&running).has_no_account();
    cloudflare(&running).has_account(PERSONAL, "Personal");
    update(&mut running);
    let shown = service(&running).upkeep.clone();
    assert_eq!(shown, Some(RelayUpkeep::NotInCloudflare));
    assert_eq!(cloudflare(&running).changes(), [""; 0]);
}

#[test]
fn removing_it_here_leaves_cloudflare_alone() {
    let mut running = Running::new();
    set_up(&mut running);
    let secrets = running.computer.secrets.count();
    act(&mut running, RelayAct::Show(DEMO.into()));
    act(&mut running, RelayAct::Remove(DEMO.into()));
    assert_eq!(running.state().relays, []);
    assert_eq!(running.state().relay_page, None);
    let farewell = running.state().relay_farewell.clone().expect("結果");
    assert_eq!(farewell.from, RelayRemoval::ThisComputer);
    assert_eq!(running.computer.secrets.count(), secrets - 1);
    let deployed = cloudflare(&running).relay_version_in(PERSONAL);
    assert!(deployed.is_some());
    assert_eq!(deletions(&running), 0);
    act(&mut running, RelayAct::Leave);
    assert_eq!(running.state().relay_farewell, None);
    let running = running.reopen();
    assert_eq!(running.state().relays, []);
}

#[test]
fn a_removed_relay_stays_away_though_a_host_uses_it() {
    let mut running = through_the_relay();
    act(&mut running, RelayAct::Remove(DEMO.into()));
    assert_eq!(running.state().relays, []);
    let host = &running.state().hosts[0];
    assert!(host.connects_through(DEMO));
    let is_told = |running: &Running| {
        let state = format!("{:?} {:#?}", running.state(), running.state());
        let settings = running.settings();
        assert!(settings.contains("relays_hidden"));
        settings.contains(DOMAIN) || state.contains(DOMAIN)
    };
    assert!(!is_told(&running));
    let mut running = running.reopen();
    running.settle();
    assert_eq!(running.state().relays, []);
    assert!(!is_told(&running));
    set_up(&mut running);
    assert_eq!(service(&running).hosts.len(), 1);
}

#[test]
fn a_removed_relay_comes_back_with_a_host_added_later() {
    let mut running = through_the_relay();
    act(&mut running, RelayAct::Remove(DEMO.into()));
    running.remove_first();
    running.settle();
    assert!(!running.settings().contains("relays_hidden"));
    let host = running.computer.host.clone();
    running.add(&host, "Studio Mac");
    assert_eq!(service(&running).hosts.len(), 1);
}

#[test]
fn an_address_left_by_an_early_build_is_thrown_away() {
    let computer = through_the_relay().crashes();
    let file = computer.settings_file();
    let mut kept: Value = serde_json::from_slice(&fs::read(&file).expect("設定")).expect("設定");
    kept["relays_hidden"] = json!([DEMO]);
    fs::write(&file, kept.to_string()).expect("設定");
    let mut running = Running::on(computer);
    running.settle();
    assert_eq!(running.state().settings_trouble, None);
    assert_eq!(service(&running).address, DEMO);
    running.apply(Action::ShowUsageLeft(true));
    assert!(!running.settings().contains(DOMAIN));
}

#[test]
fn a_token_that_cannot_be_deleted_keeps_the_relay_here() {
    let mut running = Running::new();
    set_up(&mut running);
    let secrets = running.computer.secrets.clone();
    secrets.cannot_delete.store(true, Ordering::Relaxed);
    act(&mut running, RelayAct::Remove(DEMO.into()));
    assert!(service(&running).token_not_deleted);
    assert_eq!(running.state().relay_farewell, None);
    secrets.cannot_delete.store(false, Ordering::Relaxed);
    act(&mut running, RelayAct::DeleteTokenAgain(DEMO.into()));
    assert_eq!(running.state().relays, []);
    assert!(running.state().relay_farewell.is_some());
}

#[test]
fn deleting_from_cloudflare_tells_which_hosts_are_stranded() {
    let mut running = through_the_relay();
    set_up(&mut running);
    act(&mut running, RelayAct::Show(DEMO.into()));
    let host = running.state().hosts[0].clone();
    assert!(host.needs_relay(DEMO));
    delete(&mut running);
    assert_eq!(cloudflare(&running).relay_version_in(PERSONAL), None);
    let farewell = running.state().relay_farewell.clone().expect("結果");
    assert_eq!(farewell.from, RelayRemoval::Cloudflare);
    assert_eq!(farewell.stranded, [host.id]);
    assert_eq!(running.state().relays, []);
    assert_eq!(running.state().hosts.len(), 1);
}

#[test]
fn a_lost_answer_while_deleting_is_looked_up() {
    let mut running = Running::new();
    set_up(&mut running);
    cloudflare(&running).loses_answers(1);
    delete(&mut running);
    assert!(running.state().relay_farewell.is_some());
    assert_eq!(deletions(&running), 1);
}

#[test]
fn a_deletion_that_may_have_worked_is_looked_up_when_i_ask() {
    let mut running = Running::new();
    set_up(&mut running);
    cloudflare(&running).is_cut_off_by_the_next_change();
    delete(&mut running);
    let shown = service(&running).upkeep.clone();
    assert_eq!(shown, Some(RelayUpkeep::NotSureDeleted));
    assert_eq!(running.state().relay_farewell, None);
    cloudflare(&running).is_offline(false);
    act(&mut running, RelayAct::LookAgain(DEMO.into()));
    assert_eq!(running.state().relays, []);
    assert!(running.state().relay_farewell.is_some());
    assert_eq!(deletions(&running), 1);
}

#[test]
fn a_deletion_that_fails_can_be_tried_again() {
    let mut running = Running::new();
    set_up(&mut running);
    act(&mut running, RelayAct::Show(DEMO.into()));
    cloudflare(&running).may_only_look(true);
    delete(&mut running);
    assert_eq!(service(&running).upkeep, Some(RelayUpkeep::NotDeleted));
    assert_eq!(
        running.state().relay_page,
        Some(RelayPage::Service(DEMO.into()))
    );
    cloudflare(&running).may_only_look(false);
    delete(&mut running);
    assert_eq!(running.state().relays, []);
}
