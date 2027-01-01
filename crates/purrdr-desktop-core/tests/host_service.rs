mod support;

use purrdr_desktop_core::{
    Action, HostPart, HostServiceStatus, Interrupted, ServiceUpdate, ServiceUpkeep, SettingChange,
    UpdateChannel, UpdateStep, UpkeepAct, UpkeepTrouble,
};
use purrdr_desktop_testing::{FakeChat, FakeHost, Herdr};
use support::Running;

const STATUS: &str = "host_service.status";
const UPDATE: &str = "host_service.update";
const AUTO_UPDATE: &str = "host_service.set_auto_update";
const CHANNEL: &str = "host_service.set_channel";

fn opens_the_page(running: &mut Running) -> FakeHost {
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    running.computer.host.clone()
}

fn with_its_page() -> (Running, FakeHost) {
    let mut running = Running::with_a_host();
    running.computer.host.upkeep().latest_is("0.31.0");
    let studio = opens_the_page(&mut running);
    (running, studio)
}

fn act(running: &mut Running, act: UpkeepAct) {
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::OnHost(id, act));
}

fn service(running: &Running) -> &ServiceUpkeep {
    let upkeep = running.state().host_upkeep.as_ref();
    &upkeep.expect("主機頁開著").service
}

fn known(running: &Running) -> &HostServiceStatus {
    service(running).status.known.as_ref().expect("讀到了")
}

fn step(running: &Running) -> UpdateStep {
    match &service(running).update {
        Some(ServiceUpdate::UnderWay { step, .. }) => *step,
        other => panic!("應該在更新:{other:?}"),
    }
}

fn restarts_as(running: &mut Running, version: &'static str) {
    let studio = running.computer.host.clone();
    studio.goes_offline();
    running.settle();
    studio.is_version(version);
    studio.upkeep().is_updating(Some(false));
    studio.comes_back();
    running.finish_retries();
    running.wait(3);
}

#[test]
fn a_host_page_says_which_version_runs_and_whether_there_is_a_newer_one() {
    let (mut running, studio) = with_its_page();
    assert_eq!(known(&running).running, "0.30.0");
    assert_eq!(known(&running).latest.as_deref(), Some("0.31.0"));
    assert!(known(&running).has_update);
    assert_eq!(studio.upkeep().times_asked(STATUS), 1);
    running.apply(Action::LeaveHostPage);
    assert_eq!(running.state().host_upkeep, None);
    running.wait(600);
    assert_eq!(studio.upkeep().times_asked(STATUS), 1);
}

#[test]
fn a_host_that_cannot_look_up_the_newest_version_still_says_which_one_runs() {
    let mut running = Running::with_a_host();
    let upkeep = running.computer.host.clone();
    upkeep.upkeep().cannot_look_up_latest("offline");
    opens_the_page(&mut running);
    assert_eq!(known(&running).running, "0.30.0");
    assert_eq!(known(&running).latest, None);
    assert!(!known(&running).has_update);
}

#[test]
fn the_version_is_known_without_herdr_too() {
    let mut running = Running::with_a_host();
    running.computer.host.herdr(Herdr::NotInstalled);
    running.finish_retries();
    opens_the_page(&mut running);
    assert_eq!(known(&running).running, "0.30.0");
}

#[test]
fn reloading_reads_the_version_again_and_keeps_what_is_known_until_then() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().latest_is("0.32.0");
    studio.upkeep().holds(STATUS);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ReloadHost(id));
    assert_eq!(known(&running).latest.as_deref(), Some("0.31.0"));
    studio.upkeep().answers();
    running.settle();
    assert_eq!(known(&running).latest.as_deref(), Some("0.32.0"));
}

#[test]
fn what_is_known_stays_while_the_host_is_offline_and_is_read_again_when_it_is_back() {
    let (mut running, studio) = with_its_page();
    studio.goes_offline();
    running.finish_retries();
    assert_eq!(known(&running).running, "0.30.0");
    studio.is_version("0.31.0");
    studio.comes_back();
    running.finish_retries();
    assert_eq!(known(&running).running, "0.31.0");
}

#[test]
fn an_update_is_followed_through_the_restart_and_asked_for_only_once() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().holds(UPDATE);
    act(&mut running, UpkeepAct::Update);
    assert_eq!(step(&running), UpdateStep::Starting);
    studio.upkeep().answers();
    running.settle();
    assert_eq!(step(&running), UpdateStep::Restarting);
    studio.goes_offline();
    running.settle();
    assert_eq!(step(&running), UpdateStep::Reconnecting);
    studio.upkeep().holds(STATUS);
    studio.is_version("0.31.0");
    studio.comes_back();
    running.finish_retries();
    assert_eq!(step(&running), UpdateStep::Checking);
    studio.upkeep().answers();
    running.settle();
    let updated = ServiceUpdate::Updated("0.31.0".into());
    assert_eq!(service(&running).update, Some(updated));
    assert_eq!(known(&running).running, "0.31.0");
    assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
}

#[test]
fn an_update_goes_on_while_the_page_is_closed() {
    let (mut running, studio) = with_its_page();
    act(&mut running, UpkeepAct::Update);
    running.apply(Action::LeaveHostPage);
    restarts_as(&mut running, "0.31.0");
    opens_the_page(&mut running);
    let updated = ServiceUpdate::Updated("0.31.0".into());
    assert_eq!(service(&running).update, Some(updated));
    running.apply(Action::LeaveHostPage);
    opens_the_page(&mut running);
    assert_eq!(service(&running).update, None);
    assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
}

#[test]
fn an_answer_that_got_lost_is_never_asked_for_again() {
    let (mut running, studio) = with_its_page();
    studio.is_cut_off_answering(UPDATE);
    act(&mut running, UpkeepAct::Update);
    restarts_as(&mut running, "0.31.0");
    let updated = ServiceUpdate::Updated("0.31.0".into());
    assert_eq!(service(&running).update, Some(updated));
    assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
}

#[test]
fn an_update_nobody_can_confirm_is_told_as_unsure_and_checking_again_only_looks() {
    let (mut running, studio) = with_its_page();
    studio.is_cut_off_answering(UPDATE);
    act(&mut running, UpkeepAct::Update);
    restarts_as(&mut running, "0.30.0");
    let unsure = ServiceUpdate::Unsure(Some("0.31.0".into()));
    assert_eq!(service(&running).update, Some(unsure.clone()));
    act(&mut running, UpkeepAct::CheckAgain);
    assert_eq!(service(&running).update, Some(unsure));
    studio.is_version("0.31.0");
    studio.goes_offline();
    running.settle();
    studio.comes_back();
    running.finish_retries();
    let updated = ServiceUpdate::Updated("0.31.0".into());
    assert_eq!(service(&running).update, Some(updated));
    assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
}

#[test]
fn an_update_that_never_ends_is_given_up_on_after_three_minutes() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().is_updating(None);
    act(&mut running, UpkeepAct::Update);
    for _ in 0..50 {
        running.wait(3);
    }
    assert!(service(&running).is_updating());
    for _ in 0..15 {
        running.wait(3);
    }
    let unsure = ServiceUpdate::Unsure(Some("0.31.0".into()));
    assert_eq!(service(&running).update, Some(unsure));
}

#[test]
fn an_update_the_host_is_still_doing_is_not_given_up_on() {
    let (mut running, studio) = with_its_page();
    act(&mut running, UpkeepAct::Update);
    for _ in 0..100 {
        running.wait(3);
    }
    assert!(service(&running).is_updating());
    restarts_as(&mut running, "0.31.0");
    let updated = ServiceUpdate::Updated("0.31.0".into());
    assert_eq!(service(&running).update, Some(updated));
    assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
}

#[test]
fn an_update_that_turns_out_to_go_on_is_followed_again() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().is_updating(None);
    act(&mut running, UpkeepAct::Update);
    for _ in 0..70 {
        running.wait(3);
    }
    let unsure = ServiceUpdate::Unsure(Some("0.31.0".into()));
    assert_eq!(service(&running).update, Some(unsure));
    studio.upkeep().is_updating(Some(true));
    act(&mut running, UpkeepAct::CheckAgain);
    assert!(service(&running).is_updating());
    act(&mut running, UpkeepAct::Update);
    assert_eq!(studio.upkeep().times_asked(UPDATE), 1);
    restarts_as(&mut running, "0.31.0");
    let updated = ServiceUpdate::Updated("0.31.0".into());
    assert_eq!(service(&running).update, Some(updated));
}

#[test]
fn what_was_read_before_the_update_started_does_not_call_it_failed() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().holds(STATUS);
    act(&mut running, UpkeepAct::CheckAgain);
    act(&mut running, UpkeepAct::Update);
    assert_eq!(step(&running), UpdateStep::Restarting);
    studio.upkeep().answers();
    running.settle();
    assert!(service(&running).is_updating());
}

#[test]
fn a_version_that_does_not_start_is_told_with_the_one_that_was_put_back() {
    let (mut running, studio) = with_its_page();
    act(&mut running, UpkeepAct::Update);
    let upkeep = studio.upkeep();
    upkeep.rolled_back("0.31.0");
    upkeep.last_update_was("2026-12-30T01:00:00Z", "rolled back");
    restarts_as(&mut running, "0.30.0");
    let rolled_back = ServiceUpdate::RolledBack {
        from: "0.31.0".into(),
        to: "0.30.0".into(),
    };
    assert_eq!(service(&running).update, Some(rolled_back));
}

#[test]
fn an_update_that_fails_says_why_in_the_words_of_the_host() {
    let (mut running, studio) = with_its_page();
    act(&mut running, UpkeepAct::Update);
    let why = "update failed: no space left";
    studio.upkeep().last_update_was("2026-12-30T01:00:00Z", why);
    studio.upkeep().is_updating(Some(false));
    running.wait(3);
    let failed = ServiceUpdate::Failed(Some(why.into()));
    assert_eq!(service(&running).update, Some(failed));
}

#[test]
fn an_update_that_does_not_start_says_so() {
    for (code, trouble) in [
        ("update_failed", UpkeepTrouble::Failed),
        ("host_service_not_installed", UpkeepTrouble::NotManaged),
        ("internal_error", UpkeepTrouble::HostBusy),
    ] {
        let (mut running, studio) = with_its_page();
        studio.refuses(UPDATE, code);
        act(&mut running, UpkeepAct::Update);
        let refused = ServiceUpdate::NotStarted(trouble);
        assert_eq!(service(&running).update, Some(refused), "{code}");
    }
}

#[test]
fn an_update_someone_else_started_is_followed_too() {
    let (mut running, studio) = with_its_page();
    studio.refuses(UPDATE, "update_in_progress");
    studio.upkeep().is_updating(Some(true));
    act(&mut running, UpkeepAct::Update);
    let is_theirs = |running: &Running| {
        let update = service(running).update.as_ref();
        matches!(update, Some(ServiceUpdate::UnderWay { is_ours: false, .. }))
    };
    assert!(is_theirs(&running));
    restarts_as(&mut running, "0.31.0");
    let updated = ServiceUpdate::Updated("0.31.0".into());
    assert_eq!(service(&running).update, Some(updated));

    let mut running = Running::with_a_host();
    running.computer.host.upkeep().is_updating(Some(true));
    opens_the_page(&mut running);
    assert!(is_theirs(&running));
}

#[test]
fn a_host_that_is_up_to_date_after_all_says_so() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().latest_is("0.30.0");
    act(&mut running, UpkeepAct::Update);
    assert_eq!(service(&running).update, Some(ServiceUpdate::UpToDate));
    assert!(!known(&running).has_update);
}

#[test]
fn updating_itself_changes_only_after_the_host_says_so() {
    let (mut running, studio) = with_its_page();
    assert!(known(&running).auto_update);
    studio.upkeep().holds(AUTO_UPDATE);
    act(&mut running, UpkeepAct::TurnAutoUpdate(false));
    assert!(known(&running).auto_update);
    let under_way = Some(SettingChange::UnderWay);
    assert_eq!(service(&running).auto_update, under_way);
    act(&mut running, UpkeepAct::ChooseChannel(UpdateChannel::Beta));
    act(&mut running, UpkeepAct::Update);
    studio.upkeep().answers();
    running.settle();
    assert!(!known(&running).auto_update);
    assert_eq!(service(&running).auto_update, None);
    assert!(!studio.upkeep().updates_itself());
    assert_eq!(studio.upkeep().times_asked(CHANNEL), 0);
    assert_eq!(studio.upkeep().times_asked(UPDATE), 0);
}

#[test]
fn a_setting_that_is_not_changed_stays_as_it_was_and_says_so() {
    let (mut running, studio) = with_its_page();
    studio.refuses(AUTO_UPDATE, "update_failed");
    act(&mut running, UpkeepAct::TurnAutoUpdate(false));
    let failed = Some(SettingChange::NotChanged(UpkeepTrouble::Failed));
    assert_eq!(service(&running).auto_update, failed);
    assert!(known(&running).auto_update);
    studio.accepts(AUTO_UPDATE);
    act(&mut running, UpkeepAct::TurnAutoUpdate(false));
    assert_eq!(service(&running).auto_update, None);
    assert!(!known(&running).auto_update);
}

#[test]
fn a_setting_whose_answer_got_lost_is_read_again_and_not_sent_again() {
    let (mut running, studio) = with_its_page();
    studio.is_cut_off_answering(AUTO_UPDATE);
    act(&mut running, UpkeepAct::TurnAutoUpdate(false));
    running.finish_retries();
    assert_eq!(service(&running).auto_update, None);
    assert!(!known(&running).auto_update);
    assert_eq!(studio.upkeep().times_asked(AUTO_UPDATE), 1);
}

#[test]
fn choosing_a_channel_asks_what_is_newest_there() {
    let (mut running, studio) = with_its_page();
    assert_eq!(known(&running).channel, Some(UpdateChannel::Stable));
    studio.upkeep().latest_is("0.32.0-beta.1");
    act(&mut running, UpkeepAct::ChooseChannel(UpdateChannel::Beta));
    assert_eq!(known(&running).channel, Some(UpdateChannel::Beta));
    assert_eq!(studio.upkeep().channel(), "beta");
    assert_eq!(known(&running).latest.as_deref(), Some("0.32.0-beta.1"));
    act(&mut running, UpkeepAct::ChooseChannel(UpdateChannel::Beta));
    assert_eq!(studio.upkeep().times_asked(CHANNEL), 1);
}

#[test]
fn a_read_only_device_can_look_but_changes_nothing() {
    let running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.terminal().is_read_only();
    studio.upkeep().latest_is("0.31.0");
    let mut running = running.reopen();
    opens_the_page(&mut running);
    assert!(known(&running).has_update);
    act(&mut running, UpkeepAct::Update);
    let refused = ServiceUpdate::NotStarted(UpkeepTrouble::ReadOnly);
    assert_eq!(service(&running).update, Some(refused));
    act(&mut running, UpkeepAct::TurnAutoUpdate(false));
    act(&mut running, UpkeepAct::ChooseChannel(UpdateChannel::Beta));
    for kind in [UPDATE, AUTO_UPDATE, CHANNEL] {
        assert_eq!(studio.upkeep().times_asked(kind), 0, "{kind}");
    }
}

#[test]
fn a_host_that_is_too_old_says_so() {
    let running = Running::with_a_host();
    running.computer.host.is_version("0.6.0");
    let mut running = running.reopen();
    opens_the_page(&mut running);
    assert_eq!(service(&running).status.known, None);
    let trouble = Some(UpkeepTrouble::HostTooOld);
    assert_eq!(service(&running).status.trouble, trouble);
}

#[test]
fn the_chats_an_update_may_interrupt_are_known_by_name() {
    let (mut running, studio) = with_its_page();
    studio.shows([
        FakeChat::new("t1", "Refund retries").status("working"),
        FakeChat::new("t2", "Export CSV"),
    ]);
    running.settle();
    let state = running.state();
    let interrupted = state.interrupted_by_updating(&state.hosts[0].id);
    let Interrupted::Chats(working) = interrupted else {
        panic!("有聊天在工作:{interrupted:?}");
    };
    let names: Vec<_> = working.iter().map(|chat| chat.name.as_str()).collect();
    assert_eq!(names, ["Refund retries"]);
}

#[test]
fn a_host_that_does_not_know_who_is_working_may_interrupt_someone() {
    for (are_working, interrupted) in [
        (Some(false), Interrupted::NoOne),
        (Some(true), Interrupted::MaybeSomeone),
        (None, Interrupted::MaybeSomeone),
    ] {
        let mut running = Running::with_a_host();
        let studio = running.computer.host.clone();
        studio.upkeep().agents_are_working(are_working);
        opens_the_page(&mut running);
        let state = running.state();
        let told = state.interrupted_by_updating(&state.hosts[0].id);
        assert_eq!(told, interrupted);
    }
}

#[test]
fn a_part_of_the_page_is_left_before_the_page_is() {
    let (mut running, _) = with_its_page();
    let part = |running: &Running| {
        let upkeep = running.state().host_upkeep.as_ref();
        upkeep.map(|it| it.part.clone())
    };
    assert_eq!(part(&running), Some(None));
    act(&mut running, UpkeepAct::Show(HostPart::HostService));
    assert_eq!(part(&running), Some(Some(HostPart::HostService)));
    opens_the_page(&mut running);
    assert_eq!(part(&running), Some(None));
    running.apply(Action::LeaveHostPage);
    assert_eq!(part(&running), None);
}

#[test]
fn nothing_of_a_removed_host_is_shown() {
    let (mut running, _) = with_its_page();
    act(&mut running, UpkeepAct::Update);
    running.remove_first();
    assert_eq!(running.state().host_upkeep, None);
}

#[test]
fn reloading_again_before_the_answer_does_not_ask_twice() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().holds(STATUS);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ReloadHost(id.clone()));
    running.apply(Action::ReloadHost(id));
    studio.upkeep().latest_is("0.32.0");
    studio.upkeep().answers();
    running.settle();
    assert_eq!(studio.upkeep().times_asked(STATUS), 2);
    assert_eq!(known(&running).latest.as_deref(), Some("0.32.0"));
}
