mod support;

use purrdr_desktop_core::{
    Action, RelayAct, RelayOnHost, RelayOnHostStage, RelayPage, RelayStanding, Typed,
};
use purrdr_desktop_testing::{CLOUDFLARE_TOKEN, FakeHost, PERSONAL};
use support::Running;

const RELAY: &str = "https://relay.example";

fn act(running: &mut Running, act: RelayAct) {
    running.apply(Action::OnRelay(act));
}

fn ready() -> Running {
    let mut running = Running::with_a_host();
    act(&mut running, RelayAct::SetUp);
    act(&mut running, RelayAct::Submit(Typed::new(CLOUDFLARE_TOKEN)));
    running
}

fn studio(running: &Running) -> FakeHost {
    running.computer.host.clone()
}

fn let_use(running: &mut Running) {
    let host = running.state().hosts[0].id.clone();
    act(running, RelayAct::LetUse(Some(host)));
}

fn on_host(running: &Running) -> &RelayOnHost {
    match &running.state().relay_page {
        Some(RelayPage::OnHost(on_host)) => on_host,
        page => panic!("應該在主機設定中繼:{page:?}"),
    }
}

#[test]
fn the_code_is_for_one_host_and_thrown_away_when_i_leave() {
    let mut running = ready();
    studio(&running).relay().is("not_configured");
    let_use(&mut running);
    let first = on_host(&running).code().to_owned();
    assert!(first.starts_with("purrdr-relay-v1:"));
    assert_eq!(first.lines().count(), 1);
    assert!(on_host(&running).is_unfinished());
    assert!(!format!("{:?}", running.state()).contains(&first));
    assert!(!running.settings().contains("purrdr-relay-v1"));
    act(&mut running, RelayAct::GoBack);
    assert!(matches!(
        running.state().relay_page,
        Some(RelayPage::SetUp(_))
    ));
    let_use(&mut running);
    let second = on_host(&running).code().to_owned();
    assert_ne!(second, first);
    act(&mut running, RelayAct::MakeNewCode);
    assert_ne!(on_host(&running).code(), second);
}

#[test]
fn it_waits_until_the_host_is_on_the_relay() {
    let mut running = ready();
    studio(&running).relay().is("not_configured");
    let_use(&mut running);
    running.wait(30);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Waiting);
    assert!(!on_host(&running).replaces_another);
    studio(&running).relay().is("connecting");
    running.wait(5);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Waiting);
    studio(&running).relay().is("connected");
    running.wait(5);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
    assert!(!on_host(&running).is_unfinished());
    assert_eq!(on_host(&running).code(), "");
}

#[test]
fn a_host_that_takes_long_can_be_looked_at_again() {
    let mut running = ready();
    studio(&running).relay().is("not_configured");
    let_use(&mut running);
    let code = on_host(&running).code().to_owned();
    running.wait(6 * 60);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::NotYet);
    let asked = running.computer.asked()["relay.status"];
    running.wait(60);
    assert_eq!(running.computer.asked()["relay.status"], asked);
    studio(&running).relay().is("connected");
    act(&mut running, RelayAct::CheckHost);
    running.wait(5);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
    assert!(!code.is_empty());
}

#[test]
fn a_host_on_another_relay_is_told_and_waits_for_the_change() {
    let mut running = ready();
    let_use(&mut running);
    assert!(on_host(&running).replaces_another);
    running.wait(30);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Waiting);
    studio(&running).relay().is("connecting");
    running.wait(5);
    studio(&running).relay().is("connected");
    running.wait(5);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
}

#[test]
fn an_old_host_service_has_to_be_updated_first() {
    let mut running = ready();
    studio(&running).is_version("0.20.0");
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.comes_back();
    running.finish_retries();
    let_use(&mut running);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::HostTooOld);
}

#[test]
fn a_host_not_added_yet_gets_a_code_without_waiting() {
    let mut running = ready();
    act(&mut running, RelayAct::LetUse(None));
    assert_eq!(on_host(&running).host, None);
    assert!(on_host(&running).code().starts_with("purrdr-relay-v1:"));
    running.wait(6 * 60);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Waiting);
}

#[test]
fn removing_the_host_closes_its_page() {
    let mut running = ready();
    studio(&running).relay().is("not_configured");
    let_use(&mut running);
    running.remove_first();
    assert!(!matches!(
        running.state().relay_page,
        Some(RelayPage::OnHost(_))
    ));
}

#[test]
fn a_relay_set_up_on_my_phone_is_known_from_the_host() {
    let running = Running::with_a_host();
    let known = |running: &Running| {
        let relays = &running.state().relays;
        assert_eq!(relays.len(), 1);
        assert_eq!(relays[0].address, RELAY);
        assert_eq!(relays[0].token, None);
        assert_eq!(relays[0].account, None);
        assert_eq!(relays[0].hosts, [running.state().hosts[0].id.clone()]);
        assert_eq!(relays[0].standing, RelayStanding::Unknown);
    };
    known(&running);
    assert!(running.settings().contains(RELAY));
    known(&running.reopen());
}

#[test]
fn the_version_of_a_phone_relay_is_read_without_a_token() {
    let mut running = Running::new();
    let cloudflare = running.computer.cloudflare.clone();
    let relay = cloudflare.has_relay(PERSONAL, "demo", "1.0.0");
    running.computer.host.relay().moves_to(&relay);
    let host = running.computer.host.clone();
    running.add(&host, "Studio Mac");
    assert_eq!(running.state().relays[0].address, relay);
    act(&mut running, RelayAct::Show(relay));
    assert_eq!(running.state().relays[0].version.as_deref(), Some("1.0.0"));
    assert_eq!(running.state().relays[0].standing, RelayStanding::HasUpdate);
    assert_eq!(cloudflare.asked(), [""; 0]);
}

#[test]
fn losing_touch_with_the_host_is_not_a_change_of_relay() {
    let mut running = ready();
    let_use(&mut running);
    assert!(on_host(&running).replaces_another);
    studio(&running).relay().fails(true);
    running.wait(10);
    studio(&running).relay().fails(false);
    running.wait(10);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Waiting);
    assert!(!on_host(&running).code().is_empty());
}

#[test]
fn a_change_between_two_looks_is_noticed() {
    let mut running = ready();
    studio(&running).relay().is("not_configured");
    let_use(&mut running);
    studio(&running).relay().is("connected");
    running.wait(5);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
}
