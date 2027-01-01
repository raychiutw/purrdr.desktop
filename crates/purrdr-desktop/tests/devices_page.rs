use crate::support;

use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use jiff::ZonedDateTime;
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice, told_moment};
use purrdr_desktop_testing::Computer;
use support::{Notices, Screen, add_host, open_host_page};

const REVOKE: &str = "devices.revoke";

fn on(
    computer: Computer,
    system: System,
    cx: &mut TestAppContext,
) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    (screen, settings)
}

fn with_its_part(system: System, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let (mut screen, settings) = on(Computer::new(), system, cx);
    let door = screen.find(settings, "open-devices");
    assert_eq!(door.label(), Some("Paired Devices, 3"));
    screen.click(settings, "open-devices");
    (screen, settings)
}

fn last_time(language: Language) -> String {
    let at = "2025-10-03T13:40:00Z".parse().expect("時間");
    told_moment(at, &ZonedDateTime::now(), language)
}

fn clears_one(system: System, cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_part(system, cx);
    let studio = screen.computer.host.clone();
    let heading = screen.find(settings, "host-name");
    assert_eq!(heading.label(), Some("Paired Devices"));
    assert!(screen.shows(
        settings,
        "MacBook Air · Purrdr, This computer · Paired 2025/12/2, Connected now: HTTPS"
    ));
    assert!(screen.shows(
        settings,
        "iPhone · Purrdr, Paired 2025/11/20, Connected now: Relay Service"
    ));
    let last = last_time(Language::English);
    let ipad = format!("iPad · Purrdr, Read-only · Paired 2025/9/8, Last connected {last}");
    assert!(screen.shows(settings, &ipad));
    let ids = screen.step(settings, |window, _| {
        [0_usize, 1, 2].map(|place| window.try_find(("clear-device", place)).is_some())
    });
    assert_eq!(ids, [false, true, true]);

    screen.click(settings, ("clear-device", 1_usize));
    assert!(screen.is_asked(settings, "Clear the Authorization for “iPhone · Purrdr”?"));
    assert!(screen.is_asked(settings, "This device is connected right now and will be disconnected. It can’t connect to this host until it’s paired again."));
    screen.answer(settings, false);
    assert_eq!(studio.upkeep().times_asked(REVOKE), 0);

    studio.upkeep().holds(REVOKE);
    screen.click(settings, ("clear-device", 2_usize));
    assert!(screen.is_asked(
        settings,
        &format!(
            "Last connected {last}. This device can’t connect to this host until it’s paired again."
        )
    ));
    screen.answer(settings, true);
    assert!(screen.shows(settings, "Clearing…"));
    assert!(screen.shows(settings, &ipad));
    studio.upkeep().answers();
    screen.settle();
    assert!(!screen.shows(settings, &ipad));
    assert!(screen.shows(settings, "Cleared 1 Device iPad · Purrdr"));
    assert_eq!(studio.upkeep().paired(), ["d-iphone", "d-this"]);
}

#[gpui_kit::test]
fn a_device_is_cleared_after_agreeing_on_a_mac(cx: &mut TestAppContext) {
    clears_one(System::Mac, cx);
}

#[gpui_kit::test]
fn a_device_is_cleared_after_agreeing_on_windows(cx: &mut TestAppContext) {
    clears_one(System::Windows, cx);
}

#[gpui_kit::test]
fn several_devices_are_selected_and_each_result_is_told(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_part(System::CURRENT, cx);
    let studio = screen.computer.host.clone();
    screen.click(settings, "select-devices");
    assert!(screen.shows(settings, "Select the devices to clear"));
    let clear = screen.find(settings, "clear-selected-devices");
    assert_eq!(clear.disabled(), Some(true));
    let this = screen.find(settings, ("pick-device", 0_usize));
    assert_eq!(this.disabled(), Some(true));
    let icon = screen.find(settings, ("device-icon", 0_usize));
    assert!(this.bounds().left() < icon.bounds().left());
    screen.click(settings, "stop-selecting-devices");
    assert!(screen.has(settings, "select-devices"));

    screen.click(settings, "select-devices");
    screen.click(settings, ("pick-device", 1_usize));
    screen.click(settings, ("pick-device", 2_usize));
    assert!(screen.shows(settings, "2 selected"));
    studio.upkeep().does_not_clear("d-ipad", true);
    screen.click(settings, "clear-selected-devices");
    assert!(screen.is_asked(settings, "Clear the Authorizations for 2 Devices?"));
    assert!(screen.is_asked(settings, "iPhone · Purrdr and iPad · Purrdr. These devices can’t connect to this host until they’re paired again. Some of them are connected right now and will be disconnected."));
    screen.answer(settings, true);
    assert!(screen.shows(settings, "1 Cleared, 1 Not Cleared Cleared: iPhone · Purrdr. Not cleared: iPad · Purrdr. The host couldn’t do it. Try again."));
    assert!(screen.shows(settings, "1 selected"));
    screen.click(settings, "clear-devices-again");
    assert!(screen.shows(settings, "Not cleared. The host couldn’t do it. Try again."));
    studio.upkeep().does_not_clear("d-ipad", false);
    screen.click(settings, "clear-selected-devices");
    screen.answer(settings, true);
    assert!(screen.shows(settings, "Cleared 1 Device iPad · Purrdr"));
    assert!(!screen.has(settings, "select-devices"));
}

#[gpui_kit::test]
fn each_reason_is_told_with_its_own_devices(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let studio = computer.host.clone();
    studio
        .upkeep()
        .pairs("d-new", "New iPhone", "2025-12-05T12:00:00Z");
    studio.upkeep().does_not_clear("d-iphone", true);
    let (mut screen, settings) = on(computer, System::CURRENT, cx);
    screen.click(settings, "open-devices");
    screen.click(settings, "select-devices");
    for place in [1_usize, 2, 3] {
        screen.click(settings, ("pick-device", place));
    }
    studio.upkeep().holds(REVOKE);
    screen.click(settings, "clear-selected-devices");
    screen.answer(settings, true);
    studio.upkeep().answers();
    studio.upkeep().holds(REVOKE);
    screen.settle();
    studio.goes_offline();
    screen.computer.wait(Duration::from_secs(20));
    screen.settle();
    assert!(screen.shows(settings, "Not Sure Whether 1 Device Was Cleared Not cleared: iPhone · Purrdr. The host couldn’t do it. Try again.\nNot cleared: New iPhone. The connection dropped before it was cleared. Try again.\nThe list reloads once connected. It won’t clear them again."));
}

#[gpui_kit::test]
fn a_lost_answer_is_told_as_unsure_until_the_list_is_read(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_part(System::CURRENT, cx);
    let studio = screen.computer.host.clone();
    studio.upkeep().holds(REVOKE);
    screen.click(settings, ("clear-device", 2_usize));
    screen.answer(settings, true);
    studio.goes_offline();
    screen.computer.wait(Duration::from_secs(20));
    screen.settle();
    assert!(screen.shows(
        settings,
        "Not sure whether it was cleared. The list reloads once connected."
    ));
    studio.upkeep().answers();
    studio.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    assert!(screen.shows(settings, "Cleared 1 Device iPad · Purrdr"));
    assert_eq!(studio.upkeep().times_asked(REVOKE), 1);
}

#[gpui_kit::test]
fn a_read_only_device_sees_the_list_and_why_it_cannot_clear(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let (mut screen, settings) = on(computer, System::CURRENT, cx);
    let door = screen.find(settings, "open-devices");
    assert_eq!(door.label(), Some("Paired Devices, View only"));
    screen.click(settings, "open-devices");
    let why = "This computer is paired read-only and can’t clear device authorizations.";
    assert!(screen.shows(settings, why));
    assert!(screen.shows(
        settings,
        "iPhone · Purrdr, Paired 2025/11/20, Connected now: Relay Service"
    ));
    assert!(!screen.has(settings, "select-devices"));
    let clears = screen.step(settings, |window, _| {
        window.try_find(("clear-device", 1_usize)).is_some()
    });
    assert!(!clears);
}

#[gpui_kit::test]
fn an_older_host_says_what_updating_it_adds(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.upkeep().lacks(["paired_device_details"]);
    let (mut screen, settings) = on(computer, System::CURRENT, cx);
    screen.click(settings, "open-devices");
    assert!(screen.shows(
        settings,
        "Update the host service to see when each device last connected."
    ));
}

#[gpui_kit::test]
fn a_host_without_the_list_leads_to_updating_its_host_service(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.is_version("0.6.0");
    let (mut screen, settings) = on(computer, System::CURRENT, cx);
    screen.click(settings, "open-devices");
    assert!(screen.shows(settings, "Update the host service to see paired devices."));
    assert!(screen.has(settings, "go-to-host-service"));
}

#[gpui_kit::test]
fn the_devices_are_written_in_chinese_too(cx: &mut TestAppContext) {
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    let mut screen = Screen::open_after(Some(chinese), cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    assert!(screen.shows(settings, "已配對裝置, 3"));
    screen.click(settings, "open-devices");
    assert!(screen.shows(
        settings,
        "iPhone · Purrdr, 配對於 2025/11/20, 現在連線中：中繼服務"
    ));
    screen.click(settings, "select-devices");
    screen.click(settings, ("pick-device", 1_usize));
    screen.click(settings, ("pick-device", 2_usize));
    assert!(screen.shows(settings, "已選 2 台"));
    screen.click(settings, "clear-selected-devices");
    assert!(screen.is_asked(settings, "要清除 2 台裝置的授權嗎？"));
    assert!(screen.is_asked(settings, "iPhone · Purrdr、iPad · Purrdr。清除後，這些裝置要重新配對才能再連上這台主機。其中有裝置現在正在連線，清除後會斷線。"));
}
