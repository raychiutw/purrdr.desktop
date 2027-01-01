use crate::support;

use std::time::Duration;

use purrdr_desktop_core::{
    Action, HostPart, Language, LanguageChoice, NotificationKind, SettingsPage, UpkeepAct,
};
use purrdr_desktop_testing::Timers;
use support::Running;

const HAS_UPDATE: NotificationKind = NotificationKind::HostServiceUpdate;
const STATUS: &str = "host_service.status";
const DAY: Duration = Duration::from_hours(24);

fn choose(running: &mut Running, is_chosen: bool) {
    let host = running.state().hosts[0].id.clone();
    running.apply(Action::TurnNotificationKind(host, HAS_UPDATE, is_chosen));
    running.settle();
}

fn days_pass(running: &mut Running, days: u32) {
    for _ in 0..days {
        running.computer.sleeps(DAY, Timers::Stop);
        running.wait(2 * 60);
    }
}

fn with_an_older_version() -> Running {
    let mut running = Running::with_a_host();
    let upkeep = running.computer.host.clone();
    upkeep.upkeep().latest_is("0.31.0");
    upkeep.upkeep().updates_by_itself(false);
    running.apply(Action::TurnNotifications(true));
    running
}

fn told(running: &Running) -> Vec<(&str, &str)> {
    let told = running.state().notifications().iter();
    told.map(|told| (told.title.as_str(), told.body.as_str()))
        .collect()
}

fn reconnects(running: &mut Running) {
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.comes_back();
    running.finish_retries();
    running.wait(10);
}

const NEW_VERSION: (&str, &str) = (
    "Update Available for Studio Mac",
    "Host service 0.30.0 can be updated to 0.31.0.",
);
const NEWER_VERSION: (&str, &str) = (
    "Update Available for Studio Mac",
    "Host service 0.30.0 can be updated to 0.32.0.",
);
const NOT_UPDATED: (&str, &str) = (
    "Host Service on Studio Mac Wasn’t Updated",
    "It’s still 0.30.0 and keeps working.",
);

#[test]
fn a_new_version_is_told_only_for_a_host_i_choose() {
    let mut running = with_an_older_version();
    assert!(!running.state().hosts[0].notifications.chooses(HAS_UPDATE));
    days_pass(&mut running, 2);
    assert_eq!(told(&running), []);
    assert_eq!(running.computer.host.upkeep().times_asked(STATUS), 0);
    choose(&mut running, true);
    assert_eq!(told(&running), [NEW_VERSION]);
    assert!(!running.state().notifications()[0].has_sound);
    choose(&mut running, false);
    assert_eq!(told(&running), []);
    choose(&mut running, true);
    assert_eq!(told(&running), []);
}

#[test]
fn each_new_version_is_told_once_even_after_reopening() {
    let mut running = with_an_older_version();
    choose(&mut running, true);
    let first = running.state().notifications()[0].clone();
    days_pass(&mut running, 3);
    reconnects(&mut running);
    assert_eq!(running.state().notifications(), [first]);
    let mut running = running.reopen();
    days_pass(&mut running, 2);
    assert_eq!(told(&running), []);
    running.computer.host.upkeep().latest_is("0.32.0");
    days_pass(&mut running, 1);
    assert_eq!(told(&running), [NEWER_VERSION]);
}

#[test]
fn a_host_that_updates_itself_is_told_only_when_that_fails() {
    let mut running = with_an_older_version();
    let studio = running.computer.host.clone();
    studio.upkeep().updates_by_itself(true);
    choose(&mut running, true);
    assert_eq!(told(&running), []);
    studio.upkeep().rolled_back("0.31.0");
    reconnects(&mut running);
    assert_eq!(told(&running), [NOT_UPDATED]);
    let mut running = running.reopen();
    days_pass(&mut running, 1);
    assert_eq!(told(&running), []);
}

#[test]
fn a_version_that_failed_is_not_offered_again() {
    let mut running = with_an_older_version();
    running.computer.host.upkeep().rolled_back("0.31.0");
    choose(&mut running, true);
    assert_eq!(told(&running), [NOT_UPDATED]);
    running.computer.host.upkeep().latest_is("0.32.0");
    days_pass(&mut running, 1);
    assert_eq!(told(&running), [NOT_UPDATED, NEWER_VERSION]);
}

#[test]
fn an_updated_host_takes_its_notification_back() {
    let mut running = with_an_older_version();
    choose(&mut running, true);
    running.computer.host.is_version("0.31.0");
    reconnects(&mut running);
    assert_eq!(told(&running), []);
}

#[test]
fn nothing_is_told_without_a_line_or_a_version() {
    let mut running = with_an_older_version();
    let studio = running.computer.host.clone();
    studio.upkeep().cannot_look_up_latest("offline");
    choose(&mut running, true);
    assert_eq!(told(&running), []);
    studio.goes_offline();
    running.settle();
    studio.upkeep().latest_is("0.31.0");
    days_pass(&mut running, 1);
    assert_eq!(told(&running), []);
    studio.comes_back();
    running.finish_retries();
    running.wait(10);
    assert_eq!(told(&running), [NEW_VERSION]);
}

#[test]
fn a_host_that_is_too_old_is_not_asked() {
    let mut running = with_an_older_version();
    running.computer.host.is_version("0.6.0");
    reconnects(&mut running);
    choose(&mut running, true);
    assert!(running.state().hosts[0].service_is_too_old);
    assert_eq!(told(&running), []);
    assert_eq!(running.computer.host.upkeep().times_asked(STATUS), 0);
}

#[test]
fn a_click_opens_the_host_service_of_that_host() {
    let mut running = with_an_older_version();
    choose(&mut running, true);
    let tag = running.state().notifications()[0].tag.clone();
    let id = running.state().hosts[0].id.clone();
    assert_eq!(running.state().host_of(&tag), Some(&id));
    running.apply(Action::OpenNotification(tag));
    running.settle();
    let state = running.state();
    assert_eq!(state.settings_page, SettingsPage::Hosts);
    assert_eq!(state.host_page.as_ref(), Some(&id));
    let upkeep = state.host_upkeep.as_ref().expect("主機頁開著");
    assert_eq!(upkeep.part, Some(HostPart::HostService));
    assert_eq!(told(&running), []);
}

#[test]
fn what_i_already_see_on_the_page_is_not_told() {
    let mut running = with_an_older_version();
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id.clone()));
    let show = UpkeepAct::Show(HostPart::HostService);
    running.apply(Action::OnHost(id, show));
    running.apply(Action::LookAtSettings(true));
    choose(&mut running, true);
    assert_eq!(told(&running), []);
    running.apply(Action::LookAtSettings(false));
    days_pass(&mut running, 1);
    assert_eq!(told(&running), []);
    running.computer.host.upkeep().latest_is("0.32.0");
    days_pass(&mut running, 1);
    assert_eq!(told(&running), [NEWER_VERSION]);
}

#[test]
fn a_new_version_is_told_in_my_language() {
    let mut running = with_an_older_version();
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    running.apply(Action::ChooseLanguage(chinese));
    choose(&mut running, true);
    let title = "Studio Mac 的主機服務有新版";
    assert_eq!(told(&running), [(title, "可以從 0.30.0 更新到 0.31.0。")]);
}

fn updating_by_itself() -> Running {
    let mut running = with_an_older_version();
    running.computer.host.upkeep().updates_by_itself(true);
    choose(&mut running, true);
    running
}

fn fails(running: &mut Running, id: &str, step: Option<&str>, to: Option<&str>) {
    running.computer.host.upkeep().update_failed(id, step, to);
    reconnects(running);
}

const NOT_DOWNLOADED: (&str, &str) = (
    "Host Service on Studio Mac Wasn’t Updated",
    "The download failed. It’s still 0.30.0 and keeps working.",
);

#[test]
fn an_update_that_failed_by_itself_is_told_once_with_the_step() {
    let mut running = updating_by_itself();
    assert_eq!(told(&running), []);
    fails(&mut running, "u-1", Some("download_failed"), Some("0.31.0"));
    assert_eq!(told(&running), [NOT_DOWNLOADED]);
    let first = running.state().notifications()[0].clone();
    days_pass(&mut running, 2);
    reconnects(&mut running);
    assert_eq!(running.state().notifications(), [first]);
    let mut running = running.reopen();
    days_pass(&mut running, 2);
    assert_eq!(told(&running), []);
}

#[test]
fn every_step_that_can_fail_is_named_in_both_languages() {
    let still = "It’s still 0.30.0 and keeps working.";
    let cases = [
        (
            Some("check_failed"),
            "It couldn’t look for a new version. ",
            "查不到新版。",
        ),
        (
            Some("rate_limited"),
            "GitHub limits how often it can look for a new version. ",
            "GitHub 限制了查詢新版的次數。",
        ),
        (
            Some("download_failed"),
            "The download failed. ",
            "下載失敗。",
        ),
        (
            Some("verify_failed"),
            "The download wasn’t right, so it wasn’t installed. ",
            "下載的檔案不對，所以沒有安裝。",
        ),
        (
            Some("install_failed"),
            "The installation failed. ",
            "安裝失敗。",
        ),
        (
            Some("start_failed"),
            "The new version didn’t start. ",
            "新版沒有啟動成功。",
        ),
        (Some("moon_phase"), "", ""),
        (None, "", ""),
    ];
    for (step, english, chinese) in cases {
        let mut running = updating_by_itself();
        fails(&mut running, "u-1", step, Some("0.31.0"));
        assert_eq!(told(&running)[0].1, format!("{english}{still}"));
        let mut running = updating_by_itself();
        let language = LanguageChoice::Fixed(Language::TraditionalChinese);
        running.apply(Action::ChooseLanguage(language));
        fails(&mut running, "u-1", step, Some("0.31.0"));
        let still = "還是 0.30.0，可以繼續使用。";
        assert_eq!(told(&running)[0].1, format!("{chinese}{still}"));
    }
}

#[test]
fn the_same_failure_again_is_not_told_until_an_update_went_well() {
    let mut running = updating_by_itself();
    fails(&mut running, "u-1", Some("check_failed"), None);
    assert_eq!(told(&running).len(), 1);
    let first = running.state().notifications()[0].clone();
    fails(&mut running, "u-2", Some("check_failed"), None);
    assert_eq!(running.state().notifications(), [first]);
    let mut running = running.reopen();
    fails(&mut running, "u-3", Some("check_failed"), None);
    assert_eq!(told(&running), []);
    fails(&mut running, "u-4", Some("install_failed"), Some("0.31.0"));
    assert_eq!(told(&running).len(), 1);
    let upkeep = running.computer.host.clone();
    upkeep.upkeep().update_ended("u-5", "up_to_date");
    reconnects(&mut running);
    assert_eq!(told(&running), []);
    fails(&mut running, "u-6", Some("check_failed"), None);
    assert_eq!(told(&running).len(), 1);
}

#[test]
fn what_a_newer_host_says_is_not_told_a_second_time_from_the_version_it_went_back_to() {
    let mut running = updating_by_itself();
    running.computer.host.upkeep().rolled_back("0.31.0");
    fails(&mut running, "u-1", Some("start_failed"), Some("0.31.0"));
    assert_eq!(told(&running).len(), 1);
    let upkeep = running.computer.host.clone();
    upkeep.upkeep().update_ended("u-2", "skipped");
    reconnects(&mut running);
    let mut running = running.reopen();
    days_pass(&mut running, 1);
    assert_eq!(told(&running), []);
}

#[test]
fn a_version_that_just_failed_is_not_also_told_as_new() {
    let mut running = with_an_older_version();
    let upkeep = running.computer.host.clone();
    upkeep
        .upkeep()
        .update_failed("u-1", Some("download_failed"), Some("0.31.0"));
    choose(&mut running, true);
    assert_eq!(told(&running), [NOT_DOWNLOADED]);
}

#[test]
fn a_version_that_did_not_start_is_told_even_when_only_the_skip_was_seen() {
    let mut running = updating_by_itself();
    let upkeep = running.computer.host.clone();
    upkeep.upkeep().rolled_back("0.31.0");
    upkeep.upkeep().update_ended("u-2", "skipped");
    reconnects(&mut running);
    let body = "The new version didn’t start. It’s still 0.30.0 and keeps working.";
    assert_eq!(told(&running)[0].1, body);
    fails(&mut running, "u-3", Some("start_failed"), Some("0.31.0"));
    assert_eq!(told(&running).len(), 1);
}

#[test]
fn a_failure_is_over_once_that_version_runs() {
    let mut running = updating_by_itself();
    fails(&mut running, "u-1", Some("download_failed"), Some("0.30.0"));
    assert_eq!(told(&running), []);
}
