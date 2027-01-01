use crate::support;

use purrdr_desktop_core::{
    Action, HerdrByCommand, HerdrNeed, HerdrOnHost, HerdrSetupFailure, HerdrSetupPhase,
    HerdrStanding, HerdrUpdateFailure, HerdrUpdateNews, HerdrUpkeep, HostPart, HostStatus,
    NewestHerdr, SettingChange, UpkeepAct, UpkeepTrouble,
};
use purrdr_desktop_testing::{FakeHost, Herdr};
use serde_json::json;
use support::Running;

const SET_UP: &str = "herdr.setup";
const STATUS: &str = "herdr.setup.status";
const VERSIONS: &str = "herdr.update.check";
const PROGRESS: &str = "herdr.update.status";
const UPDATE: &str = "herdr.update";

fn act(running: &mut Running, act: UpkeepAct) {
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::OnHost(id, act));
}

fn opens_its_part(running: &mut Running) {
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    act(running, UpkeepAct::Show(HostPart::Herdr));
}

fn with(herdr: Herdr) -> (Running, FakeHost) {
    let mut running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.herdr(herdr);
    running.finish_retries();
    opens_its_part(&mut running);
    (running, studio)
}

fn upkeep(running: &Running) -> &HerdrUpkeep {
    let upkeep = running.state().host_upkeep.as_ref();
    &upkeep.expect("主機頁開著").herdr
}

fn known(running: &Running) -> &HerdrOnHost {
    upkeep(running).now.known.as_ref().expect("讀到了")
}

#[test]
fn a_host_page_says_whether_herdr_runs_and_which_version() {
    let (running, _) = with(Herdr::Running);
    assert_eq!(known(&running).standing, HerdrStanding::Ready);
    assert_eq!(known(&running).version.as_deref(), Some("0.9.5"));
    let (running, _) = with(Herdr::NotRunning);
    assert_eq!(known(&running).standing, HerdrStanding::NotRunning);
    let (running, _) = with(Herdr::NotInstalled);
    assert_eq!(known(&running).standing, HerdrStanding::NotInstalled);
    assert_eq!(known(&running).version, None);
}

#[test]
fn installing_shows_its_progress_and_the_chats_come_back_by_themselves() {
    let (mut running, studio) = with(Herdr::NotInstalled);
    assert_ne!(running.status(), HostStatus::Connected);
    act(&mut running, UpkeepAct::SetUpHerdr);
    assert_eq!(known(&running).phase, HerdrSetupPhase::Installing);
    assert!(upkeep(&running).is_being_set_up());
    studio.upkeep().setup_is(json!({"phase": "starting"}));
    running.wait(2);
    assert_eq!(known(&running).phase, HerdrSetupPhase::Starting);
    studio.upkeep().setup_is(json!({"phase": "done"}));
    studio.herdr(Herdr::Running);
    running.wait(2);
    running.settle();
    assert_eq!(known(&running).standing, HerdrStanding::Ready);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(studio.upkeep().times_asked(SET_UP), 1);
}

#[test]
fn coming_back_to_the_page_goes_on_with_the_progress() {
    let (mut running, studio) = with(Herdr::NotInstalled);
    act(&mut running, UpkeepAct::SetUpHerdr);
    running.apply(Action::LeaveHostPage);
    studio.upkeep().setup_is(json!({"phase": "starting"}));
    running.wait(30);
    opens_its_part(&mut running);
    assert_eq!(known(&running).phase, HerdrSetupPhase::Starting);
    studio.upkeep().setup_is(json!({"phase": "done"}));
    studio.herdr(Herdr::Running);
    running.wait(2);
    assert_eq!(known(&running).standing, HerdrStanding::Ready);
    assert_eq!(studio.upkeep().times_asked(SET_UP), 1);
}

#[test]
fn a_failed_installation_says_why_and_can_be_tried_again() {
    let (mut running, studio) = with(Herdr::NotInstalled);
    act(&mut running, UpkeepAct::SetUpHerdr);
    studio.upkeep().setup_is(json!({
        "phase": "failed", "failure": "network", "detail": "curl: (6)\ncould not resolve",
    }));
    running.wait(2);
    let failed = HerdrSetupPhase::Failed {
        reason: HerdrSetupFailure::Network,
        detail: Some("curl: (6)\ncould not resolve".into()),
    };
    assert_eq!(known(&running).phase, failed);
    assert!(known(&running).host_can_set_up);
    act(&mut running, UpkeepAct::SetUpHerdr);
    assert_eq!(known(&running).phase, HerdrSetupPhase::Installing);
    assert_eq!(studio.upkeep().times_asked(SET_UP), 2);
}

#[test]
fn a_host_whose_system_is_not_supported_cannot_set_herdr_up() {
    let (mut running, studio) = with(Herdr::NotInstalled);
    let unsupported = json!({"phase": "failed", "failure": "unsupported_system"});
    act(&mut running, UpkeepAct::SetUpHerdr);
    studio.upkeep().setup_is(unsupported);
    running.wait(2);
    assert!(!known(&running).host_can_set_up);
    studio.herdr(Herdr::NotRunning);
    running.wait(5);
    assert_eq!(known(&running).standing.need(), Some(HerdrNeed::Start));
    assert!(known(&running).host_can_set_up);
    assert_eq!(known(&running).failure(), None);
}

#[test]
fn a_host_that_cannot_set_herdr_up_yet_still_says_how_it_is() {
    let running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.upkeep().lacks(["herdr_setup"]);
    studio.herdr(Herdr::NotRunning);
    let mut running = running.reopen();
    opens_its_part(&mut running);
    assert_eq!(known(&running).standing, HerdrStanding::NotRunning);
    assert!(!known(&running).host_can_set_up);
    studio.upkeep().lacks(["ade_status"]);
    let mut running = running.reopen();
    opens_its_part(&mut running);
    assert_eq!(upkeep(&running).now.known, None);
    let trouble = Some(UpkeepTrouble::HostTooOld);
    assert_eq!(upkeep(&running).now.trouble, trouble);
}

#[test]
fn a_herdr_that_is_too_old_is_not_called_ready() {
    let mut running = Running::with_a_host();
    running.computer.host.upkeep().herdr_is_too_old("0.8.2");
    opens_its_part(&mut running);
    assert_eq!(known(&running).standing, HerdrStanding::TooOld);
    assert_eq!(known(&running).version.as_deref(), Some("0.8.2"));
}

#[test]
fn herdr_started_on_the_host_is_noticed_while_its_part_is_open() {
    let (mut running, studio) = with(Herdr::NotRunning);
    studio.herdr(Herdr::Running);
    running.wait(5);
    assert_eq!(known(&running).standing, HerdrStanding::Ready);
    let asked = studio.upkeep().times_asked(STATUS);
    running.wait(30);
    assert_eq!(studio.upkeep().times_asked(STATUS), asked);
}

#[test]
fn an_answer_that_got_lost_is_read_again_and_not_sent_again() {
    let (mut running, studio) = with(Herdr::NotInstalled);
    studio.is_cut_off_answering(SET_UP);
    act(&mut running, UpkeepAct::SetUpHerdr);
    running.finish_retries();
    assert_eq!(known(&running).phase, HerdrSetupPhase::Installing);
    assert_eq!(upkeep(&running).asked, None);
    assert_eq!(studio.upkeep().times_asked(SET_UP), 1);
}

#[test]
fn a_read_only_device_cannot_set_herdr_up() {
    let running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.terminal().is_read_only();
    studio.herdr(Herdr::NotRunning);
    let mut running = running.reopen();
    opens_its_part(&mut running);
    assert_eq!(known(&running).standing, HerdrStanding::NotRunning);
    act(&mut running, UpkeepAct::SetUpHerdr);
    let refused = Some(SettingChange::NotChanged(UpkeepTrouble::ReadOnly));
    assert_eq!(upkeep(&running).asked, refused);
    assert_eq!(studio.upkeep().times_asked(SET_UP), 0);
}

#[test]
fn a_request_that_never_arrived_can_be_made_again() {
    let (mut running, studio) = with(Herdr::NotInstalled);
    studio.is_cut_off_answering(SET_UP);
    act(&mut running, UpkeepAct::SetUpHerdr);
    studio.upkeep().setup_is(json!({"phase": "idle"}));
    running.finish_retries();
    assert_eq!(upkeep(&running).asked, None);
    act(&mut running, UpkeepAct::SetUpHerdr);
    assert_eq!(studio.upkeep().times_asked(SET_UP), 2);
}

fn with_an_update() -> (Running, FakeHost) {
    let mut running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.upkeep().newest_herdr_is(Some("0.10.1"));
    opens_its_part(&mut running);
    (running, studio)
}

fn news(running: &Running) -> Option<HerdrUpdateNews> {
    upkeep(running).update.news()
}

#[test]
fn the_newest_herdr_is_looked_up_only_when_its_part_is_open() {
    let mut running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.upkeep().newest_herdr_is(Some("0.10.1"));
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    assert_eq!(studio.upkeep().times_asked(VERSIONS), 0);
    act(&mut running, UpkeepAct::Show(HostPart::Herdr));
    assert_eq!(studio.upkeep().times_asked(VERSIONS), 1);
    assert_eq!(upkeep(&running).update.newer(), Some("0.10.1"));
    assert!(upkeep(&running).update.may_be_asked());
    running.wait(30);
    assert_eq!(studio.upkeep().times_asked(VERSIONS), 1);
}

#[test]
fn an_unknown_newest_herdr_is_not_called_up_to_date() {
    for (newest, told) in [
        (Some("0.9.5"), NewestHerdr::UpToDate),
        (None, NewestHerdr::Unknown),
    ] {
        let mut running = Running::with_a_host();
        running.computer.host.upkeep().newest_herdr_is(newest);
        opens_its_part(&mut running);
        let versions = upkeep(&running).update.versions.known.as_ref();
        assert_eq!(versions.expect("讀到了").newest, told);
        assert!(!upkeep(&running).update.may_be_asked());
    }
}

#[test]
fn updating_herdr_is_followed_until_it_only_needs_a_restart() {
    let (mut running, studio) = with_an_update();
    act(&mut running, UpkeepAct::UpdateHerdr);
    assert_eq!(news(&running), Some(HerdrUpdateNews::Updating));
    act(&mut running, UpkeepAct::UpdateHerdr);
    act(&mut running, UpkeepAct::SetUpHerdr);
    running.wait(2);
    assert_eq!(news(&running), Some(HerdrUpdateNews::Updating));
    studio.upkeep().herdr_was_updated("0.10.1");
    running.wait(2);
    assert_eq!(news(&running), Some(HerdrUpdateNews::NeedsRestart));
    assert_eq!(known(&running).version.as_deref(), Some("0.10.1"));
    assert_eq!(upkeep(&running).update.newer(), None);
    studio.upkeep().herdr_restarts();
    act(&mut running, UpkeepAct::CheckAgain);
    assert_eq!(news(&running), Some(HerdrUpdateNews::Updated));
    assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
    assert_eq!(studio.upkeep().times_asked(SET_UP), 0);
    let asked = studio.upkeep().times_asked(PROGRESS);
    running.wait(30);
    assert_eq!(studio.upkeep().times_asked(PROGRESS), asked);
}

#[test]
fn coming_back_while_herdr_is_updated_goes_on_with_the_progress() {
    let (mut running, studio) = with_an_update();
    act(&mut running, UpkeepAct::UpdateHerdr);
    running.apply(Action::LeaveHostPage);
    running.wait(20);
    opens_its_part(&mut running);
    assert_eq!(news(&running), Some(HerdrUpdateNews::Updating));
    studio.upkeep().herdr_was_updated("0.10.1");
    running.wait(2);
    assert_eq!(news(&running), Some(HerdrUpdateNews::NeedsRestart));
    assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
}

#[test]
fn a_herdr_that_was_not_updated_says_why_and_can_be_updated_again() {
    let (mut running, studio) = with_an_update();
    act(&mut running, UpkeepAct::UpdateHerdr);
    studio.upkeep().herdr_update_is(json!({
        "phase": "failed", "failure": "network", "detail": "download failed",
        "command": "herdr update",
    }));
    running.wait(2);
    let failed = HerdrUpdateNews::NotUpdated {
        reason: HerdrUpdateFailure::Network,
        detail: Some("download failed".into()),
        command: Some("herdr update".into()),
    };
    assert_eq!(news(&running), Some(failed));
    act(&mut running, UpkeepAct::UpdateHerdr);
    assert_eq!(studio.upkeep().times_asked(UPDATE), 2);
}

#[test]
fn a_herdr_the_host_cannot_update_comes_with_the_command_and_is_never_asked_for() {
    for (method, reason) in [
        ("homebrew", HerdrByCommand::Homebrew),
        ("sessions_must_stop", HerdrByCommand::SessionsMustStop),
        ("needs_permission", HerdrByCommand::NeedsPermission),
    ] {
        let (mut running, studio) = with_an_update();
        let way = json!({"method": method, "command": "brew upgrade herdr"});
        studio.upkeep().updates_herdr_by(way);
        act(&mut running, UpkeepAct::CheckAgain);
        let update = &upkeep(&running).update;
        assert_eq!(update.by_command(), Some(("brew upgrade herdr", reason)));
        act(&mut running, UpkeepAct::UpdateHerdr);
        assert_eq!(studio.upkeep().times_asked(UPDATE), 0);
    }
}

#[test]
fn a_lost_answer_about_updating_herdr_is_read_again_and_not_sent_again() {
    let (mut running, studio) = with_an_update();
    studio.upkeep().holds(UPDATE);
    act(&mut running, UpkeepAct::UpdateHerdr);
    studio.goes_offline();
    running.wait(40);
    let unsure = HerdrUpdateNews::NotAsked(UpkeepTrouble::Unsure);
    assert_eq!(news(&running), Some(unsure));
    assert!(!upkeep(&running).update.may_be_asked());
    studio.upkeep().answers();
    studio.comes_back();
    running.finish_retries();
    assert_eq!(news(&running), Some(HerdrUpdateNews::Updating));
    assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
}

#[test]
fn an_update_that_ended_before_it_was_heard_of_shows_the_new_version() {
    let (mut running, studio) = with_an_update();
    studio.upkeep().holds(UPDATE);
    act(&mut running, UpkeepAct::UpdateHerdr);
    studio.goes_offline();
    running.settle();
    studio.upkeep().herdr_was_updated("0.10.1");
    studio.upkeep().answers();
    studio.comes_back();
    running.finish_retries();
    assert_eq!(known(&running).version.as_deref(), Some("0.10.1"));
    assert_eq!(upkeep(&running).update.newer(), None);
    assert_eq!(news(&running), Some(HerdrUpdateNews::NeedsRestart));
}

#[test]
fn an_update_the_host_forgot_about_is_told_by_what_is_installed() {
    for (installed, told) in [
        (None, HerdrUpdateNews::NotSure),
        (Some("0.10.1"), HerdrUpdateNews::Updated),
    ] {
        let (mut running, studio) = with_an_update();
        act(&mut running, UpkeepAct::UpdateHerdr);
        if let Some(version) = installed {
            studio.upkeep().herdr_was_updated(version);
            studio.upkeep().herdr_restarts();
        }
        studio.upkeep().herdr_update_is(json!({"phase": "idle"}));
        running.wait(2);
        assert_eq!(news(&running), Some(told));
        assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
    }
}

#[test]
fn a_host_that_cannot_update_herdr_yet_says_so_and_still_says_how_it_is() {
    let running = Running::with_a_host();
    running.computer.host.upkeep().lacks(["herdr_update"]);
    let mut running = running.reopen();
    opens_its_part(&mut running);
    assert_eq!(known(&running).standing, HerdrStanding::Ready);
    let trouble = Some(UpkeepTrouble::HostTooOld);
    assert_eq!(upkeep(&running).update.versions.trouble, trouble);
    assert_eq!(news(&running), None);
}

#[test]
fn a_read_only_device_sees_the_newest_herdr_but_cannot_update_it() {
    let running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.terminal().is_read_only();
    studio.upkeep().newest_herdr_is(Some("0.10.1"));
    let mut running = running.reopen();
    opens_its_part(&mut running);
    assert_eq!(upkeep(&running).update.newer(), Some("0.10.1"));
    act(&mut running, UpkeepAct::UpdateHerdr);
    let refused = HerdrUpdateNews::NotAsked(UpkeepTrouble::ReadOnly);
    assert_eq!(news(&running), Some(refused));
    assert_eq!(studio.upkeep().times_asked(UPDATE), 0);
}
