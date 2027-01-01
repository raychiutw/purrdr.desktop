use crate::support;

use purrdr_desktop_core::{
    Action, RelayAct, RelayPage, RelayService, RelaySetupStage, RelayStanding, RelayStep,
    RelayTrouble, SettingsPage, Typed, relay_service_version,
};
use purrdr_desktop_testing::{CLOUDFLARE_TOKEN, FakeCloudflare, PERSONAL};
use support::Running;

const STUDIO: &str = "acc1studio";
const OLD: &str = "1.0.0";

fn act(running: &mut Running, act: RelayAct) {
    running.apply(Action::OnRelay(act));
}

fn asks_for_token() -> Running {
    let mut running = Running::new();
    act(&mut running, RelayAct::SetUp);
    running
}

fn submit(running: &mut Running) {
    let token = Typed::new(format!(" {CLOUDFLARE_TOKEN}\n"));
    act(running, RelayAct::Submit(token));
}

fn stage(running: &Running) -> &RelaySetupStage {
    match &running.state().relay_page {
        Some(RelayPage::SetUp(setup)) => &setup.stage,
        page => panic!("應該在設定中繼:{page:?}"),
    }
}

fn is_ready(running: &Running) -> &str {
    match stage(running) {
        RelaySetupStage::Ready { address, .. } => address,
        stage => panic!("應該設定好了:{stage:?}"),
    }
}

fn only(running: &Running) -> &RelayService {
    let relays = &running.state().relays;
    assert_eq!(relays.len(), 1);
    &relays[0]
}

fn cloudflare(running: &Running) -> FakeCloudflare {
    running.computer.cloudflare.clone()
}

#[test]
fn a_token_sets_up_my_own_relay() {
    let mut running = asks_for_token();
    assert_eq!(stage(&running), &RelaySetupStage::EnterToken(None));
    submit(&mut running);
    let address = is_ready(&running).to_owned();
    assert!(address.starts_with("https://purrdr-relay.purrdr-"));
    let RelaySetupStage::Ready { found, .. } = stage(&running) else {
        panic!("應該設定好了");
    };
    assert_eq!(*found, None);
    let relay = only(&running);
    assert_eq!(relay.address, address);
    assert_eq!(relay.version.as_deref(), Some(relay_service_version()));
    assert_eq!(relay.standing, RelayStanding::Current);
    assert_eq!(relay.account.as_ref().expect("帳號").name, "Personal");
    assert_eq!(
        cloudflare(&running).relay_version_in(PERSONAL).as_deref(),
        Some(relay_service_version())
    );
    let running = running.reopen();
    assert_eq!(only(&running).address, address);
}

#[test]
fn the_token_is_kept_only_where_secrets_are() {
    let mut running = asks_for_token();
    submit(&mut running);
    let name = format!("cloudflare-token:{PERSONAL}");
    assert_eq!(running.computer.secrets.names(), [name]);
    assert!(!running.settings().contains(CLOUDFLARE_TOKEN));
    assert!(!format!("{:?}", running.state()).contains(CLOUDFLARE_TOKEN));
    assert!(!format!("{:?}", running.state()).contains("Personal"));
    let typed = RelayAct::Submit(Typed::new(CLOUDFLARE_TOKEN));
    assert!(!format!("{typed:?}").contains(CLOUDFLARE_TOKEN));
}

#[test]
fn progress_is_shown_step_by_step() {
    for (part, step) in [
        ("/verify", RelayStep::CheckToken),
        ("/accounts?", RelayStep::FindAccount),
        ("/workers/subdomain", RelayStep::PrepareAddress),
        ("scripts/purrdr-relay", RelayStep::SetUp),
        ("POST ", RelayStep::TurnOn),
    ] {
        let mut running = asks_for_token();
        cloudflare(&running).holds(part);
        submit(&mut running);
        assert_eq!(stage(&running), &RelaySetupStage::Working(step), "{part}");
        cloudflare(&running).goes_on();
        running.settle();
        is_ready(&running);
    }
}

#[test]
fn i_choose_when_the_token_sees_several_accounts() {
    let mut running = asks_for_token();
    let cloudflare = cloudflare(&running);
    cloudflare.has_account(STUDIO, "Small Tools Studio");
    submit(&mut running);
    let RelaySetupStage::ChooseAccount(accounts) = stage(&running) else {
        panic!("應該選帳號");
    };
    let names: Vec<_> = accounts.iter().map(|account| &account.name).collect();
    assert_eq!(names, ["Personal", "Small Tools Studio"]);
    assert_eq!(cloudflare.changes(), [""; 0]);
    act(&mut running, RelayAct::ChooseAccount(STUDIO.into()));
    is_ready(&running);
    assert_eq!(cloudflare.relay_version_in(PERSONAL), None);
    let account = only(&running).account.as_ref().expect("帳號");
    assert_eq!(account.name, "Small Tools Studio");
}

#[test]
fn each_failure_says_whether_another_token_is_needed() {
    type Prepare = fn(&FakeCloudflare);
    let cases: [(Prepare, RelayTrouble); 6] = [
        (
            |it| it.revokes(CLOUDFLARE_TOKEN),
            RelayTrouble::TokenRejected,
        ),
        (
            |it| it.turns_off(CLOUDFLARE_TOKEN),
            RelayTrouble::TokenInactive,
        ),
        (|it| it.may_only_look(true), RelayTrouble::NoPermission),
        (FakeCloudflare::has_no_account, RelayTrouble::NoAccount),
        (|it| it.is_offline(true), RelayTrouble::Unreachable),
        (
            |it| it.refuses_changes(Some((400, 10021))),
            RelayTrouble::Refused,
        ),
    ];
    for (happens, trouble) in cases {
        let mut running = asks_for_token();
        happens(&cloudflare(&running));
        submit(&mut running);
        let needs_token = matches!(
            trouble,
            RelayTrouble::TokenRejected
                | RelayTrouble::TokenInactive
                | RelayTrouble::NoPermission
                | RelayTrouble::NoAccount
        );
        let expected = match needs_token {
            true => RelaySetupStage::EnterToken(Some(trouble)),
            false => RelaySetupStage::Failed(trouble),
        };
        assert_eq!(stage(&running), &expected);
        assert_eq!(running.state().relays, []);
        assert_eq!(running.computer.secrets.count(), 0);
    }
}

#[test]
fn trying_again_uses_the_same_token() {
    let mut running = asks_for_token();
    let cloudflare = cloudflare(&running);
    cloudflare.is_offline(true);
    submit(&mut running);
    cloudflare.is_offline(false);
    act(&mut running, RelayAct::TryAgain);
    is_ready(&running);
}

#[test]
fn a_relay_set_up_elsewhere_is_found_and_not_made_twice() {
    let mut running = asks_for_token();
    let cloudflare = cloudflare(&running);
    let address = cloudflare.has_relay(PERSONAL, "demo", relay_service_version());
    submit(&mut running);
    assert_eq!(
        stage(&running),
        &RelaySetupStage::Ready {
            address,
            found: Some(relay_service_version().into()),
        }
    );
    assert_eq!(cloudflare.changes(), [""; 0]);
}

#[test]
fn a_lost_answer_is_looked_up_before_anything_is_done_again() {
    let mut running = asks_for_token();
    let cloudflare = cloudflare(&running);
    cloudflare.loses_answers(1);
    submit(&mut running);
    is_ready(&running);
    let uploads = cloudflare.changes();
    let uploads = uploads
        .iter()
        .filter(|change| change.starts_with("PUT") && change.contains("/scripts/"));
    assert_eq!(uploads.count(), 1);
}

#[test]
fn after_an_interruption_it_looks_first() {
    let mut running = asks_for_token();
    let cloudflare = cloudflare(&running);
    cloudflare.holds("POST ");
    submit(&mut running);
    assert_eq!(
        stage(&running),
        &RelaySetupStage::Working(RelayStep::TurnOn)
    );
    let mut running = running.reopen();
    assert_eq!(running.state().relay_page, None);
    cloudflare.goes_on();
    cloudflare.holds("/version");
    act(&mut running, RelayAct::SetUp);
    submit(&mut running);
    assert_eq!(stage(&running), &RelaySetupStage::Looking);
    cloudflare.goes_on();
    running.finish_retries();
    is_ready(&running);
    let made = cloudflare.changes();
    let made = made
        .iter()
        .filter(|change| change.contains("subdomain") && change.starts_with("PUT"));
    assert_eq!(made.count(), 1);
}

#[test]
fn leaving_stops_and_forgets_the_token() {
    let mut running = asks_for_token();
    let cloudflare = cloudflare(&running);
    cloudflare.holds("/accounts?");
    submit(&mut running);
    act(&mut running, RelayAct::GoBack);
    assert_eq!(running.state().relay_page, None);
    cloudflare.goes_on();
    running.settle();
    assert_eq!(cloudflare.changes(), [""; 0]);
    act(&mut running, RelayAct::SetUp);
    act(&mut running, RelayAct::TryAgain);
    assert_eq!(stage(&running), &RelaySetupStage::EnterToken(None));

    submit(&mut running);
    running.apply(Action::ShowSettingsPage(SettingsPage::General));
    assert_eq!(running.state().relay_page, None);
}

#[test]
fn a_token_that_cannot_be_kept_can_be_kept_later() {
    use std::sync::atomic::Ordering;
    let mut running = asks_for_token();
    running
        .computer
        .secrets
        .cannot_save
        .store(true, Ordering::SeqCst);
    submit(&mut running);
    assert_eq!(
        stage(&running),
        &RelaySetupStage::Failed(RelayTrouble::TokenNotSaved)
    );
    assert_eq!(running.state().relays, []);
    let asked = cloudflare(&running).asked().len();
    running
        .computer
        .secrets
        .cannot_save
        .store(false, Ordering::SeqCst);
    act(&mut running, RelayAct::TryAgain);
    is_ready(&running);
    assert_eq!(cloudflare(&running).asked().len(), asked);
    assert_eq!(running.computer.secrets.count(), 1);
}

#[test]
fn an_older_relay_set_up_elsewhere_is_added_and_not_updated_unasked() {
    let mut running = asks_for_token();
    let cloudflare = cloudflare(&running);
    let address = cloudflare.has_relay(PERSONAL, "demo", OLD);
    submit(&mut running);
    let found = Some(OLD.to_owned());
    assert_eq!(stage(&running), &RelaySetupStage::Ready { address, found });
    assert_eq!(cloudflare.changes(), [""; 0]);
    assert_eq!(cloudflare.relay_version_in(PERSONAL).as_deref(), Some(OLD));
    assert_eq!(only(&running).standing, RelayStanding::HasUpdate);
}

#[test]
fn an_older_relay_that_does_not_tell_its_version_at_once_is_not_updated() {
    let mut running = asks_for_token();
    let cloudflare = cloudflare(&running);
    cloudflare.has_relay(PERSONAL, "demo", OLD);
    cloudflare.misses_versions(1);
    submit(&mut running);
    is_ready(&running);
    assert_eq!(cloudflare.changes(), [""; 0]);
    assert_eq!(cloudflare.relay_version_in(PERSONAL).as_deref(), Some(OLD));
}
