mod support;

use std::sync::atomic::Ordering;

use purrdr_desktop_core::{
    Action, ConnectionDraft, ConnectionId, ConnectionKind, EditingStep, HostStatus, NotOnRelay,
    PairingFailure, RelayAct, RelayOnHost, RelayOnHostStage, RelayPage, RelayStanding, Typed,
    WhyNotChanged,
};
use purrdr_desktop_testing::{CLOUDFLARE_TOKEN, Certificate, Computer, FakeHost, PERSONAL};
use support::Running;

const HOME: &str = "https://studio.example";
const RELAY: &str = "https://relay.example";

fn act(running: &mut Running, act: RelayAct) {
    running.apply(Action::OnRelay(act));
}

fn ready() -> Running {
    let computer = Computer::new();
    computer.host.answers_at(HOME, Certificate::Trusted);
    with_a_relay(computer)
}

fn relay_sign_ins(running: &Running) -> Vec<String> {
    let names = running.computer.secrets.names().into_iter();
    let is_later = |name: &String| name.contains(':') && !name.starts_with("cloudflare-token:");
    names.filter(is_later).collect()
}

fn with_a_relay(computer: Computer) -> Running {
    let mut running = Running::on(computer);
    running.pair();
    running.computer.host.approve();
    running.wait(3);
    let name = "Studio Mac".into();
    running.apply(Action::FinishAddingHost { name });
    running.apply(Action::TurnNotifications(false));
    assert_eq!(ways(&running), [ConnectionKind::Https]);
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

fn joins(running: &Running, state: &'static str) {
    let relay = studio(running);
    relay.relay().moves_to(&on_host(running).relay);
    relay.relay().is(state);
}

fn gets_on_relay(running: &mut Running) {
    joins(running, "connected");
    running.wait(5);
    running.wait(5);
}

fn check_again(running: &mut Running) {
    act(running, RelayAct::CheckHost);
    running.wait(5);
    running.wait(5);
}

fn ways(running: &Running) -> Vec<ConnectionKind> {
    let ways = running.state().hosts[0].connections.all().iter();
    ways.map(|way| way.kind).collect()
}

fn times_given(running: &Running) -> usize {
    let asked = running.computer.asked();
    asked.get("relay.access").copied().unwrap_or_default()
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
    joins(&running, "connecting");
    running.wait(5);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Waiting);
    assert_eq!(times_given(&running), 0);
    gets_on_relay(&mut running);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
    assert!(!on_host(&running).is_unfinished());
    assert!(on_host(&running).is_newly_added);
    assert_eq!(on_host(&running).code(), "");
    assert_eq!(
        ways(&running),
        [ConnectionKind::Https, ConnectionKind::Relay]
    );
    let relay = on_host(&running).relay.clone();
    let hosts = &running.state().relays[0].hosts;
    assert_eq!(hosts, &[running.state().hosts[0].id.clone()]);
    assert_eq!(times_given(&running), 1);
    running.wait(60);
    assert_eq!(times_given(&running), 1);
    assert!(running.settings().contains(&relay));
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
    joins(&running, "connected");
    check_again(&mut running);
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
    joins(&running, "connecting");
    running.wait(5);
    gets_on_relay(&mut running);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
}

#[test]
fn a_host_that_only_went_back_to_its_old_relay_is_not_done() {
    let mut running = ready();
    let_use(&mut running);
    running.wait(5);
    studio(&running).relay().is("connecting");
    running.wait(5);
    studio(&running).relay().is("connected");
    running.wait(30);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Waiting);
    assert!(!on_host(&running).code().is_empty());
    assert_eq!(ways(&running), [ConnectionKind::Https]);
    assert_eq!(times_given(&running), 1);
}

#[test]
fn the_added_relay_can_be_used_to_connect() {
    let mut running = added();
    let host = running.state().hosts[0].id.clone();
    let relay = way(&running, ConnectionKind::Relay);
    running.apply(Action::UseConnection(host, relay));
    running.wait(5);
    assert_eq!(running.status(), HostStatus::Connected);
    let host = &running.state().hosts[0];
    assert_eq!(host.method_in_use().kind, ConnectionKind::Relay);
    assert_eq!(studio(&running).devices(), 1);
}

#[test]
fn removing_one_way_keeps_the_device_for_the_other() {
    for gone in [ConnectionKind::Relay, ConnectionKind::Https] {
        let mut running = added();
        let host = running.state().hosts[0].id.clone();
        let method = way(&running, gone);
        running.apply(Action::RemoveConnection(host, method));
        running.wait(5);
        assert_eq!(ways(&running).len(), 1);
        assert_eq!(studio(&running).devices(), 1);
        assert_eq!(running.status(), HostStatus::Connected);
        assert_eq!(running.state().left_on_host, None);
        running.remove_first();
        running.settle();
        assert_eq!(studio(&running).devices(), 0);
    }
}

#[test]
fn removing_the_host_removes_its_device_once() {
    let mut running = added();
    running.remove_first();
    running.wait(5);
    assert!(running.state().hosts.is_empty());
    assert_eq!(studio(&running).devices(), 0);
    assert_eq!(running.state().left_on_host, None);
    assert_eq!(running.computer.asked()["device.revoke_self"], 1);
}

#[test]
fn a_relay_that_cannot_be_kept_is_told_and_tried_again() {
    let mut running = ready();
    studio(&running).relay().is("not_configured");
    let_use(&mut running);
    studio(&running).refuses("relay.access", "internal_error");
    joins(&running, "connected");
    running.wait(5);
    let failed = RelayOnHostStage::NotAdded(NotOnRelay::Unsettled);
    assert_eq!(on_host(&running).stage, failed);
    assert_eq!(ways(&running), [ConnectionKind::Https]);
    assert_eq!(times_given(&running), 1);
    studio(&running).accepts("relay.access");
    check_again(&mut running);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
}

#[test]
fn a_relay_it_already_has_gets_a_new_way_in() {
    let mut running = added();
    let relay = way(&running, ConnectionKind::Relay);
    let_use(&mut running);
    check_again(&mut running);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
    assert!(!on_host(&running).is_newly_added);
    assert_eq!(times_given(&running), 2);
    assert_eq!(ways(&running).len(), 2);
    assert_eq!(way(&running, ConnectionKind::Relay), relay);
    assert_eq!(studio(&running).devices(), 1);
    assert_eq!(running.state().left_on_host, None);
}

#[test]
fn a_host_reached_through_the_relay_needs_another_way_first() {
    let mut running = added();
    let host = running.state().hosts[0].id.clone();
    let relay = way(&running, ConnectionKind::Relay);
    running.apply(Action::UseConnection(host.clone(), relay));
    running.wait(5);
    let_use(&mut running);
    check_again(&mut running);
    let needs = RelayOnHostStage::NotAdded(NotOnRelay::ThroughRelay);
    assert_eq!(on_host(&running).stage, needs);
    assert_eq!(times_given(&running), 1);
    let direct = way(&running, ConnectionKind::Https);
    running.apply(Action::UseConnection(host, direct));
    running.wait(5);
    check_again(&mut running);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
}

#[test]
fn a_read_only_device_cannot_add_the_relay() {
    let computer = Computer::new();
    computer.host.answers_at(HOME, Certificate::Trusted);
    computer.host.terminal().is_read_only();
    let mut running = with_a_relay(computer);
    studio(&running).relay().is("not_configured");
    let_use(&mut running);
    gets_on_relay(&mut running);
    let refused = RelayOnHostStage::NotAdded(NotOnRelay::ReadOnly);
    assert_eq!(on_host(&running).stage, refused);
    assert_eq!(times_given(&running), 0);
    assert_eq!(ways(&running), [ConnectionKind::Https]);
}

#[test]
fn removing_the_relay_right_after_it_was_added_leaves_nothing() {
    let mut running = ready();
    studio(&running).relay().is("not_configured");
    let_use(&mut running);
    joins(&running, "connected");
    running.wait(5);
    let host = running.state().hosts[0].id.clone();
    let relay = way(&running, ConnectionKind::Relay);
    running.apply(Action::RemoveConnection(host, relay));
    running.wait(5);
    assert_eq!(ways(&running), [ConnectionKind::Https]);
    assert_eq!(relay_sign_ins(&running), [""; 0]);
    assert_eq!(running.state().left_on_host, None);
    assert_eq!(studio(&running).devices(), 1);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn leaving_the_page_halfway_does_not_ask_twice_at_once() {
    let mut running = ready();
    studio(&running).relay().is("not_configured");
    let_use(&mut running);
    joins(&running, "connected");
    running.wait(5);
    act(&mut running, RelayAct::GoBack);
    let_use(&mut running);
    act(&mut running, RelayAct::CheckHost);
    assert_eq!(times_given(&running), 1);
    running.wait(5);
    running.wait(5);
    running.wait(5);
    assert_eq!(times_given(&running), 2);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
    assert_eq!(ways(&running).len(), 2);
    assert_eq!(relay_sign_ins(&running).len(), 1);
}

#[test]
fn a_device_that_may_be_shared_is_kept_and_told() {
    let running = added();
    let names = relay_sign_ins(&running);
    running.computer.secrets.lock(&names[0]);
    let mut running = running.reopen();
    let host = running.state().hosts[0].id.clone();
    let direct = way(&running, ConnectionKind::Https);
    running.apply(Action::RemoveConnection(host, direct));
    running.wait(5);
    assert_eq!(ways(&running), [ConnectionKind::Relay]);
    assert_eq!(studio(&running).devices(), 1);
    assert!(running.state().left_on_host.is_some());
}

fn unread_after_reopening() -> Running {
    let running = added();
    let relay = relay_sign_ins(&running).remove(0);
    running.computer.secrets.lock(&relay);
    let running = running.reopen();
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.state().relays[0].hosts, []);
    running.computer.secrets.unlock(&relay);
    running
}

#[test]
fn a_relay_that_could_not_be_read_is_read_again() {
    let mut running = unread_after_reopening();
    running.wait(60);
    let host = running.state().hosts[0].id.clone();
    assert_eq!(running.state().relays[0].hosts, [host]);
}

#[test]
fn a_new_way_in_is_kept_though_the_old_relay_is_not_known() {
    let mut running = unread_after_reopening();
    let old = running.state().relays[0].address.clone();
    let elsewhere = "https://elsewhere.example";
    studio(&running).relay().moves_to(elsewhere);
    act(&mut running, RelayAct::Show(old));
    let_use(&mut running);
    check_again(&mut running);
    assert_eq!(times_given(&running), 2);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Waiting);
    assert!(on_host(&running).replaces_another);
    let methods = running.state().hosts[0].connections.all();
    assert_eq!(methods.len(), 2);
    assert_eq!(methods[1].relay.as_deref(), Some(elsewhere));
}

#[test]
fn an_old_sign_in_that_cannot_be_read_may_stay_on_the_host() {
    let mut running = added();
    let_use(&mut running);
    let relay = relay_sign_ins(&running).remove(0);
    running.computer.secrets.is_busy_once(&relay);
    check_again(&mut running);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
    assert!(running.state().left_on_host.is_some());
}

#[test]
fn removing_an_offline_host_says_its_device_may_remain() {
    let mut running = added();
    let secrets = &running.computer.secrets;
    secrets.is_slow_to_delete.store(true, Ordering::SeqCst);
    studio(&running).goes_offline();
    running.finish_retries();
    running.remove_first();
    running.finish_retries();
    assert!(running.state().hosts.is_empty());
    assert_eq!(running.computer.secrets.count(), 1);
    assert_eq!(studio(&running).devices(), 1);
    assert!(running.state().left_on_host.is_some());
}

#[test]
fn a_new_way_in_that_did_not_arrive_may_stop_the_old_one() {
    let mut running = added();
    let_use(&mut running);
    studio(&running).refuses("relay.access", "internal_error");
    check_again(&mut running);
    let failed = RelayOnHostStage::NotAdded(NotOnRelay::OldMayHaveStopped);
    assert_eq!(on_host(&running).stage, failed);
    assert_eq!(ways(&running).len(), 2);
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
    assert!(!running.settings().contains(RELAY));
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
    gets_on_relay(&mut running);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
}

fn added() -> Running {
    let mut running = ready();
    studio(&running).relay().is("not_configured");
    let_use(&mut running);
    gets_on_relay(&mut running);
    assert_eq!(on_host(&running).stage, RelayOnHostStage::Done);
    running
}

fn way(running: &Running, kind: ConnectionKind) -> ConnectionId {
    let mut ways = running.state().hosts[0].connections.all().iter();
    ways.find(|way| way.kind == kind)
        .expect("連線方式")
        .id
        .clone()
}

const ELSEWHERE: &str = "https://elsewhere.example";

fn relay_of(running: &Running) -> Option<&str> {
    let mut ways = running.state().hosts[0].connections.all().iter();
    let relay = ways.find(|way| way.kind == ConnectionKind::Relay);
    relay.and_then(|way| way.relay.as_deref())
}

fn step(running: &Running) -> Option<&EditingStep> {
    let editing = running.state().editing_connection.as_ref();
    editing.map(|editing| &editing.step)
}

fn change_relay(running: &mut Running, address: &str) {
    let host = running.state().hosts[0].id.clone();
    let relay = way(running, ConnectionKind::Relay);
    running.apply(Action::EditConnection(host, relay));
    assert_eq!(step(running), Some(&EditingStep::Filling));
    let address = Typed::new(address);
    running.apply(Action::SaveConnection(ConnectionDraft::Relay { address }));
    running.settle();
}

fn is_not_changed(running: &Running, why: WhyNotChanged) {
    assert_eq!(step(running), Some(&EditingStep::NotChanged(why)));
    let editing = running.state().editing_connection.as_ref();
    assert!(!editing.expect("對話框開著").may_save_anyway);
}

fn uses(running: &mut Running, kind: ConnectionKind) {
    let host = running.state().hosts[0].id.clone();
    let method = way(running, kind);
    running.apply(Action::UseConnection(host, method));
    running.wait(5);
}

#[test]
fn the_relay_of_a_connection_changes_when_the_host_is_on_the_new_one() {
    let mut running = added();
    let relay = way(&running, ConnectionKind::Relay);
    studio(&running).relay().moves_to(ELSEWHERE);
    change_relay(&mut running, ELSEWHERE);
    assert_eq!(step(&running), Some(&EditingStep::Saving));
    running.wait(5);
    assert_eq!(step(&running), None);
    assert_eq!(relay_of(&running), Some(ELSEWHERE));
    assert_eq!(way(&running, ConnectionKind::Relay), relay);
    assert_eq!(ways(&running).len(), 2);
    assert_eq!(studio(&running).devices(), 1);
    assert_eq!(running.state().left_on_host, None);
    uses(&mut running, ConnectionKind::Relay);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_connection_keeps_its_relay_when_the_host_is_on_that_one() {
    let mut running = added();
    let before = relay_of(&running).map(str::to_owned);
    change_relay(&mut running, ELSEWHERE);
    running.wait(5);
    is_not_changed(&running, WhyNotChanged::NotOnThatRelay);
    assert_eq!(relay_of(&running), before.as_deref());
    running.apply(Action::CancelEditing);
    uses(&mut running, ConnectionKind::Relay);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_host_not_connected_to_its_relay_keeps_the_old_way_in() {
    let mut running = added();
    studio(&running).relay().moves_to(ELSEWHERE);
    studio(&running).relay().is("connecting");
    change_relay(&mut running, ELSEWHERE);
    is_not_changed(&running, WhyNotChanged::NotOnThatRelay);
    assert_eq!(times_given(&running), 1);
}

#[test]
fn keeping_the_same_relay_changes_nothing() {
    let mut running = added();
    let address = relay_of(&running).expect("中繼").to_owned();
    change_relay(&mut running, &address);
    assert_eq!(step(&running), None);
    assert_eq!(times_given(&running), 1);
}

#[test]
fn the_relay_is_not_changed_without_a_direct_line() {
    let mut running = added();
    uses(&mut running, ConnectionKind::Relay);
    change_relay(&mut running, ELSEWHERE);
    let through = WhyNotChanged::RelayNotReady(NotOnRelay::ThroughRelay);
    is_not_changed(&running, through);
    uses(&mut running, ConnectionKind::Https);
    studio(&running).goes_offline();
    running.settle();
    change_relay(&mut running, ELSEWHERE);
    is_not_changed(&running, WhyNotChanged::Failed(PairingFailure::HostOffline));
    assert_eq!(times_given(&running), 1);
}

#[test]
fn a_read_only_device_cannot_change_the_relay() {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let mut running = Running::on(computer);
    let host = running.computer.host.clone();
    running.add(&host, "Studio Mac");
    change_relay(&mut running, ELSEWHERE);
    let refused = WhyNotChanged::RelayNotReady(NotOnRelay::ReadOnly);
    is_not_changed(&running, refused);
    assert_eq!(times_given(&running), 0);
}

#[test]
fn what_the_host_already_gave_cannot_be_cancelled() {
    let mut running = added();
    studio(&running).relay().moves_to(ELSEWHERE);
    change_relay(&mut running, ELSEWHERE);
    assert_eq!(step(&running), Some(&EditingStep::Saving));
    running.apply(Action::CancelEditing);
    assert_eq!(step(&running), Some(&EditingStep::Saving));
    running.wait(5);
    assert_eq!(step(&running), None);
    assert_eq!(relay_of(&running), Some(ELSEWHERE));
}

#[test]
fn cancelling_before_the_host_answers_keeps_the_relay() {
    let mut running = added();
    let before = relay_of(&running).map(str::to_owned);
    studio(&running).relay().moves_to(ELSEWHERE);
    studio(&running).relay().is_silent();
    change_relay(&mut running, ELSEWHERE);
    assert_eq!(step(&running), Some(&EditingStep::Testing));
    running.apply(Action::CancelEditing);
    running.wait(60);
    assert_eq!(step(&running), None);
    assert_eq!(relay_of(&running), before.as_deref());
    assert_eq!(times_given(&running), 1);
}

#[test]
fn cancelling_just_before_the_host_gives_a_new_way_in_keeps_the_relay() {
    let mut running = added();
    let before = relay_of(&running).map(str::to_owned);
    studio(&running).relay().moves_to(ELSEWHERE);
    let host = running.state().hosts[0].id.clone();
    let relay = way(&running, ConnectionKind::Relay);
    running.apply(Action::EditConnection(host, relay));
    let address = Typed::new(ELSEWHERE);
    let save = Action::SaveConnection(ConnectionDraft::Relay { address });
    running.desktop.apply(save);
    running.computer.settle();
    assert_eq!(step(&running), Some(&EditingStep::Testing));
    running.apply(Action::CancelEditing);
    running.wait(60);
    assert_eq!(step(&running), None);
    assert_eq!(relay_of(&running), before.as_deref());
    assert_eq!(times_given(&running), 1);
}
