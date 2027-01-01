use crate::support;

use std::slice::from_ref;
use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, VisualTestContext, px, size};
use purrdr_desktop::System;
use purrdr_desktop_core::{NotificationKind, NotificationPermission, NotificationTag};
use purrdr_desktop_testing::{Computer, FakeChat, FakePlan, approval};
use support::{Notices, Screen, add_host, is_tall, pair, strike};

const REFUNDS: &str = "Refund retries, Working, Studio Mac";

fn open_page(screen: &mut Screen) -> AnyWindowHandle {
    screen.press(match screen.system {
        System::Mac => "cmd-,",
        System::Windows | System::Linux => "ctrl-,",
    });
    let settings = screen.other_window().expect("設定視窗已開啟");
    screen.click(settings, "category-notifications");
    is_tall(screen, settings);
    settings
}

fn close(screen: &mut Screen, window: AnyWindowHandle) {
    screen.step(window, |window, _| window.remove_window());
}

fn at_work(cx: &mut TestAppContext) -> Screen<'_> {
    at_work_on(System::CURRENT, cx)
}

fn at_work_on(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    screen.computer.host.shows([
        FakeChat::new("t1", "Refund retries").status("working"),
        FakeChat::new("t2", "Release notes").status("working"),
    ]);
    screen.settle();
    let settings = open_page(&mut screen);
    screen.click(settings, "notify");
    close(&mut screen, settings);
    let main = screen.main;
    screen.click_label(main, REFUNDS);
    bring_forward(&mut screen, main);
    screen
}

fn bring_forward(screen: &mut Screen, window: AnyWindowHandle) {
    screen.step(window, |window, _| window.activate_window());
}

fn send_back(screen: &mut Screen) {
    VisualTestContext::from_window(screen.main, screen.cx).deactivate_window();
    screen.settle();
}

fn asks(screen: &mut Screen, id: &str, tab: &str) {
    let request = approval(id, tab, "command", "ls");
    screen.computer.host.agent_requests().opens(request);
    screen.settle();
}

fn titles(screen: &Screen) -> Vec<String> {
    let shown = screen.notices.shown().into_iter();
    shown.map(|shown| shown.title).collect()
}

fn title(screen: &mut Screen) -> String {
    let main = screen.main;
    let title = screen.find(main, "chat-title");
    title.label().expect("聊天名稱").to_owned()
}

#[gpui_kit::test]
fn permission_is_asked_for_only_when_i_turn_notifications_on(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_page(&mut screen);
    assert_eq!(screen.notices.times_asked(), 0);
    screen.click(settings, "notify");
    assert_eq!(screen.notices.times_asked(), 1);
    assert!(screen.saved().state().notifies);
    screen.click(settings, "notify");
    assert_eq!(screen.notices.times_asked(), 1);
    assert!(!screen.saved().state().notifies);
}

#[gpui_kit::test]
fn a_request_goes_to_the_system_once(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    asks(&mut screen, "a", "t2");
    assert_eq!(titles(&screen), ["Release notes"]);
    screen.computer.finish_retries();
    screen.settle();
    assert_eq!(titles(&screen), ["Release notes"]);
}

#[gpui_kit::test]
fn the_chat_in_front_of_me_is_left_alone(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    asks(&mut screen, "a", "t1");
    assert_eq!(titles(&screen), [""; 0]);
}

#[gpui_kit::test]
fn the_open_chat_is_told_while_i_am_in_the_settings_window(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    let settings = open_page(&mut screen);
    bring_forward(&mut screen, settings);
    asks(&mut screen, "a", "t1");
    assert_eq!(titles(&screen), ["Refund retries"]);
}

#[gpui_kit::test]
fn the_open_chat_is_told_while_i_am_in_another_program(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    send_back(&mut screen);
    asks(&mut screen, "a", "t1");
    assert_eq!(titles(&screen), ["Refund retries"]);
}

#[gpui_kit::test]
fn the_open_chat_is_told_after_a_narrow_window_goes_back_to_the_list(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    screen.resize(560.);
    let main = screen.main;
    screen.click(main, "toggle-sidebar");
    asks(&mut screen, "a", "t1");
    assert_eq!(titles(&screen), ["Refund retries"]);
}

#[gpui_kit::test]
fn a_click_opens_the_chat_in_the_main_window(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    asks(&mut screen, "a", "t2");
    let settings = open_page(&mut screen);
    let tag = screen.notices.shown()[0].tag.clone();
    screen.notices.click(&tag);
    screen.settle();
    assert_eq!(title(&mut screen), "Release notes");
    let front = screen.cx.update(|cx| cx.active_window());
    assert_eq!(front, Some(screen.main));
    assert_ne!(front, Some(settings));
}

#[gpui_kit::test]
fn a_click_about_a_closed_chat_only_shows_the_main_window(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    screen.notices.click(&NotificationTag::new("gone/t9"));
    screen.settle();
    assert_eq!(title(&mut screen), "Refund retries");
}

#[gpui_kit::test]
fn a_click_opens_the_main_window_again_after_it_was_closed(cx: &mut TestAppContext) {
    let mut screen = at_work_on(System::Mac, cx);
    let main = screen.main;
    close(&mut screen, main);
    asks(&mut screen, "a", "t1");
    let tag = screen.notices.shown()[0].tag.clone();
    screen.notices.click(&tag);
    screen.settle();
    let [main] = screen.cx.windows()[..] else {
        panic!("只有主視窗");
    };
    screen.main = main;
    screen.resize(1080.);
    assert_eq!(title(&mut screen), "Refund retries");
}

#[gpui_kit::test]
fn a_click_that_started_purrdr_opens_one_window(cx: &mut TestAppContext) {
    let notices = Notices::clicked_before(NotificationTag::new("gone/t9"));
    let screen = Screen::open_with(Computer::new(), System::CURRENT, notices, cx);
    assert_eq!(screen.cx.windows().len(), 1);
}

#[gpui_kit::test]
fn notifications_can_be_turned_on_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_page(&mut screen);
    for _ in 0..20 {
        screen.press("tab");
        if screen.find(settings, "notify").focused() == Some(true) {
            break;
        }
    }
    assert_eq!(screen.find(settings, "notify").focused(), Some(true));
    strike(&mut screen, "space");
    assert!(screen.saved().state().notifies);
}

#[gpui_kit::test]
fn an_answered_request_is_withdrawn_from_the_system_once(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    asks(&mut screen, "a", "t2");
    let tag = screen.notices.shown()[0].tag.clone();
    assert_eq!(screen.notices.withdrawn(), []);
    let requests = screen.computer.host.agent_requests();
    requests.closes("a", "answered");
    screen.settle();
    assert_eq!(screen.notices.withdrawn(), from_ref(&tag));
    screen.computer.finish_retries();
    screen.settle();
    assert_eq!(screen.notices.withdrawn(), [tag]);
}

#[gpui_kit::test]
fn a_clicked_notification_is_withdrawn_and_the_others_stay(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    send_back(&mut screen);
    asks(&mut screen, "a", "t1");
    asks(&mut screen, "b", "t2");
    let [refunds, notes] = &screen.notices.shown()[..] else {
        panic!("兩則通知");
    };
    screen.notices.click(&notes.tag);
    screen.settle();
    assert_eq!(title(&mut screen), "Release notes");
    assert_eq!(screen.notices.withdrawn(), from_ref(&notes.tag));
    let settings = open_page(&mut screen);
    screen.click(settings, "notify");
    assert_eq!(
        screen.notices.withdrawn(),
        [notes.tag.clone(), refunds.tag.clone()]
    );
}

#[gpui_kit::test]
fn coming_back_to_the_main_window_withdraws_the_open_chat(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    send_back(&mut screen);
    asks(&mut screen, "a", "t1");
    let tag = screen.notices.shown()[0].tag.clone();
    assert_eq!(screen.notices.withdrawn(), []);
    let main = screen.main;
    bring_forward(&mut screen, main);
    assert_eq!(screen.notices.withdrawn(), [tag]);
}

fn joined(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    screen
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries").status("working")]);
    pair(&mut screen);
    screen.computer.host.approve();
    screen.settle();
    screen.press("enter");
    screen
}

const TITLE: &str = "Turn On Notifications?";

fn is_focused(screen: &mut Screen, id: &'static str) -> bool {
    let main = screen.main;
    screen.find(main, id).focused() == Some(true)
}

#[gpui_kit::test]
fn turning_on_from_the_question_asks_for_permission(cx: &mut TestAppContext) {
    let mut screen = joined(System::CURRENT, cx);
    let main = screen.main;
    assert!(screen.shows(main, TITLE));
    assert_eq!(screen.notices.times_asked(), 0);
    screen.click(main, "turn-on");
    assert_eq!(screen.notices.times_asked(), 1);
    assert!(!screen.shows(main, TITLE));
    assert!(screen.saved().state().notifies);
}

#[gpui_kit::test]
fn the_question_can_be_answered_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = joined(System::CURRENT, cx);
    let main = screen.main;
    screen.press("down");
    assert!(screen.shows(main, TITLE));
    screen.press("tab");
    assert!(is_focused(&mut screen, "open-at-login"));
    screen.press("tab");
    assert!(is_focused(&mut screen, "not-now"));
    screen.press("tab");
    assert!(is_focused(&mut screen, "turn-on"));
    screen.press("shift-tab");
    strike(&mut screen, "space");
    assert!(!screen.shows(main, TITLE));
    assert_eq!(screen.notices.times_asked(), 0);
    screen.press("down");
    screen.press("enter");
    assert_eq!(title(&mut screen), "Refund retries");
}

#[gpui_kit::test]
fn only_macos_says_that_the_system_will_ask(cx: &mut TestAppContext) {
    let why = "This computer notifies you when an agent needs your approval or answer. Click a notification to open that chat.";
    for system in System::ALL {
        let mut screen = joined(system, cx);
        let main = screen.main;
        assert_eq!(screen.shows(main, why), system != System::Mac);
        close(&mut screen, main);
    }
}

const BLOCKED: &str = "Your System Is Blocking Purrdr Notifications";
const MAY_BE_BLOCKED: &str = "Not Getting Notifications?";

#[gpui_kit::test]
fn a_blocked_permission_is_explained_until_it_is_allowed(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let settings = open_page(&mut screen);
    assert!(!screen.shows(settings, BLOCKED));
    screen
        .notices
        .permission_is(NotificationPermission::Blocked);
    screen.click(settings, "notify");
    assert!(screen.shows(settings, BLOCKED));
    assert_eq!(screen.find(settings, TEST).disabled(), Some(true));
    screen.click(settings, "open-system-settings");
    assert_eq!(screen.notices.times_settings_opened(), 1);
    screen
        .notices
        .permission_is(NotificationPermission::NotBlocked);
    VisualTestContext::from_window(settings, screen.cx).deactivate_window();
    bring_forward(&mut screen, settings);
    assert!(!screen.shows(settings, BLOCKED));
    assert_ne!(screen.find(settings, TEST).disabled(), Some(true));
}

#[gpui_kit::test]
fn each_system_names_its_own_settings(cx: &mut TestAppContext) {
    for (system, permission, told, button) in [
        (
            System::Mac,
            NotificationPermission::Blocked,
            BLOCKED,
            "Open System Settings…",
        ),
        (
            System::Windows,
            NotificationPermission::Blocked,
            BLOCKED,
            "Open Windows Settings",
        ),
        (
            System::Linux,
            NotificationPermission::Unknown,
            MAY_BE_BLOCKED,
            "Open System Settings",
        ),
    ] {
        let mut screen = Screen::open_as(system, cx);
        screen.notices.permission_is(permission);
        let settings = open_page(&mut screen);
        assert!(screen.shows(settings, told));
        assert!(screen.shows(settings, button));
        assert_eq!(screen.notices.times_asked(), 0);
        let main = screen.main;
        close(&mut screen, settings);
        close(&mut screen, main);
    }
}

#[gpui_kit::test]
fn only_the_main_switch_is_large(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let settings = open_page(&mut screen);
    let mut width = |id: &'static str| screen.find(settings, id).bounds().size.width;
    let small = width("notify-sound");
    assert!(width("notify") > small);
    for id in [
        "notify-with-message",
        "open-at-login",
        "show-in-menu-bar",
        "show-dock-number",
    ] {
        assert_eq!(width(id), small, "{id}");
    }
}

#[gpui_kit::test]
fn windows_may_have_turned_off_more_than_purrdr(cx: &mut TestAppContext) {
    let told = "Either Purrdr’s notifications or all notifications are turned off in Windows, so you won’t get any. Check both in Windows Settings. If you can’t change them, they’re managed by your organization.";
    let mut screen = Screen::open_as(System::Windows, cx);
    screen
        .notices
        .permission_is(NotificationPermission::Blocked);
    let settings = open_page(&mut screen);
    assert!(screen.shows(settings, told));
}

#[gpui_kit::test]
fn without_a_way_to_open_the_settings_there_is_only_text(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Linux, cx);
    screen
        .notices
        .permission_is(NotificationPermission::Unknown);
    screen.notices.has_no_settings();
    let settings = open_page(&mut screen);
    assert!(screen.shows(settings, MAY_BE_BLOCKED));
    assert!(!screen.shows(settings, "Open System Settings"));
}

#[gpui_kit::test]
fn the_system_settings_open_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen
        .notices
        .permission_is(NotificationPermission::Unknown);
    let settings = open_page(&mut screen);
    for _ in 0..20 {
        screen.press("tab");
        if screen.find(settings, "open-system-settings").focused() == Some(true) {
            break;
        }
    }
    strike(&mut screen, "space");
    assert_eq!(screen.notices.times_settings_opened(), 1);
}

#[gpui_kit::test]
fn coming_back_to_the_main_window_also_looks_the_permission_up(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen
        .notices
        .permission_is(NotificationPermission::Blocked);
    let settings = open_page(&mut screen);
    bring_forward(&mut screen, settings);
    assert!(screen.shows(settings, BLOCKED));
    screen
        .notices
        .permission_is(NotificationPermission::NotBlocked);
    let main = screen.main;
    bring_forward(&mut screen, main);
    assert!(!screen.shows(settings, BLOCKED));
}

fn finishes(screen: &mut Screen) {
    for status in ["working", "done"] {
        screen.computer.host.shows([
            FakeChat::new("t1", "Refund retries").status("working"),
            FakeChat::new("t2", "Release notes").status(status),
        ]);
        screen.settle();
    }
}

#[gpui_kit::test]
fn a_finished_chat_is_told_after_i_choose_so_for_its_host(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    finishes(&mut screen);
    assert_eq!(titles(&screen), [""; 0]);
    let settings = open_page(&mut screen);
    screen.click(settings, ("notify-when-done", 0_usize));
    finishes(&mut screen);
    assert_eq!(titles(&screen), ["Release notes"]);
    screen.click(settings, ("notify-when-done", 0_usize));
    let tag = screen.notices.shown()[0].tag.clone();
    assert_eq!(screen.notices.withdrawn(), [tag]);
}

fn has(screen: &mut Screen, window: AnyWindowHandle, id: (&'static str, usize)) -> bool {
    screen.step(window, |window, _| window.try_find(id).is_some())
}

#[gpui_kit::test]
fn each_host_has_its_own_switch_and_kinds(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    let settings = open_page(&mut screen);
    let read = screen.read_by_screen_reader(settings);
    let start = read.iter().position(|label| label == "Each Host");
    let shown = &read[start.expect("每台主機")..];
    for label in [
        "Needs You",
        "An agent is waiting for your approval or answer",
        "Done",
        "An agent finished its work",
    ] {
        let times = shown.iter().filter(|read| *read == label).count();
        assert_eq!(times, 1, "{label}: {shown:?}");
    }
    assert!(shown.iter().any(|label| label == "Studio Mac"));
    let mut checked = |id| screen.find(settings, (id, 0_usize)).checked();
    assert_eq!(checked("notify-host"), Some(true));
    assert_eq!(checked("notify-when-needed"), Some(true));
    assert_eq!(checked("notify-when-done"), Some(false));

    screen.click(settings, ("notify-host", 0_usize));
    assert!(!has(&mut screen, settings, ("notify-when-needed", 0)));
    assert!(!screen.saved().state().hosts[0].notifications.is_on());
    screen.click(settings, ("notify-host", 0_usize));
    assert!(has(&mut screen, settings, ("notify-when-needed", 0)));

    screen.click(settings, "notify");
    assert!(!has(&mut screen, settings, ("notify-when-needed", 0)));
    let host = screen.find(settings, ("notify-host", 0_usize));
    assert_eq!(host.disabled(), Some(true));
}

#[gpui_kit::test]
fn the_choices_of_a_host_can_be_made_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    let settings = open_page(&mut screen);
    for id in ["notify-host", "notify-when-needed", "notify-when-done"] {
        let is_there =
            |screen: &mut Screen| screen.find(settings, (id, 0_usize)).focused() == Some(true);
        for _ in 0..20 {
            if is_there(&mut screen) {
                break;
            }
            screen.press("tab");
        }
        assert!(is_there(&mut screen), "{id}");
    }
    strike(&mut screen, "space");
    let saved = screen.saved();
    let chosen = &saved.state().hosts[0].notifications;
    assert!(chosen.chooses(NotificationKind::Done));
}

#[gpui_kit::test]
fn the_second_host_has_its_own_choices(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    screen.computer.host = screen.computer.another_host();
    add_host(&mut screen, "Office PC");
    let settings = open_page(&mut screen);
    screen
        .cx
        .simulate_window_resize(settings, size(px(720.), px(1000.)));
    screen.click(settings, ("notify-when-needed", 1_usize));
    screen.click(settings, ("notify-host", 0_usize));
    let saved = screen.saved();
    let [studio, office] = &saved.state().hosts[..] else {
        panic!("兩台主機");
    };
    assert_eq!(office.name, "Office PC");
    let needs_you = NotificationKind::NeedsYou;
    assert!(!studio.notifications.is_on());
    assert!(studio.notifications.chooses(needs_you));
    assert!(office.notifications.is_on());
    assert!(!office.notifications.chooses(needs_you));
}

#[gpui_kit::test]
fn there_is_nothing_to_choose_without_a_host(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_page(&mut screen);
    assert!(!screen.shows(settings, "Each Host"));
}

#[gpui_kit::test]
fn muting_a_chat_withdraws_its_notification_from_the_system(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    asks(&mut screen, "a", "t2");
    let tag = screen.notices.shown()[0].tag.clone();
    let main = screen.main;
    screen.right_click_label(main, "Release notes, Needs You, Studio Mac");
    screen.pick(main, "Mute");
    assert_eq!(screen.notices.withdrawn(), from_ref(&tag));
    asks(&mut screen, "b", "t2");
    assert_eq!(titles(&screen), ["Release notes"]);
}

const WHEN_OFFLINE: (&str, usize) = ("notify-when-offline", 0);

fn told_offline(screen: &mut Screen) -> NotificationTag {
    let settings = open_page(screen);
    screen.click(settings, WHEN_OFFLINE);
    close(screen, settings);
    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.wait(Duration::from_secs(16 * 60));
    screen.settle();
    assert_eq!(titles(screen), ["Studio Mac Is Offline"]);
    screen.notices.shown()[0].tag.clone()
}

#[gpui_kit::test]
fn each_host_can_tell_me_when_it_is_offline(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    let settings = open_page(&mut screen);
    assert_eq!(screen.find(settings, WHEN_OFFLINE).checked(), Some(false));
    let read = screen.read_by_screen_reader(settings);
    for label in [
        "Host offline and back online",
        "After 15 minutes offline, and when it reconnects",
    ] {
        assert!(read.iter().any(|read| read == label), "{label}: {read:?}");
    }
    for _ in 0..20 {
        screen.press("tab");
        if screen.find(settings, WHEN_OFFLINE).focused() == Some(true) {
            break;
        }
    }
    assert_eq!(screen.find(settings, WHEN_OFFLINE).focused(), Some(true));
    strike(&mut screen, "space");
    let saved = screen.saved();
    let chosen = &saved.state().hosts[0].notifications;
    assert!(chosen.chooses(NotificationKind::HostOffline));
}

#[gpui_kit::test]
fn a_host_that_comes_back_takes_the_place_of_its_offline_notification(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    let tag = told_offline(&mut screen);
    screen.computer.host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    screen.computer.wait(Duration::from_secs(10));
    screen.settle();
    let [_, back] = &screen.notices.shown()[..] else {
        panic!("離線與恢復各一則");
    };
    assert_eq!(back.title, "Studio Mac Is Back Online");
    assert_eq!(back.tag, tag);
    assert_eq!(screen.notices.withdrawn(), []);
}

#[gpui_kit::test]
fn a_click_about_a_host_opens_the_hosts_in_the_settings_window(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    let tag = told_offline(&mut screen);
    screen.notices.click(&tag);
    screen.settle();
    let settings = screen.other_window().expect("設定視窗已開啟");
    assert!(screen.shows(settings, "Studio Mac, Offline, Relay Service"));
    assert_eq!(screen.notices.withdrawn(), [tag]);
    assert_eq!(title(&mut screen), "Refund retries");
}

#[gpui_kit::test]
fn a_click_about_a_host_opens_the_main_window_too_after_it_was_closed(cx: &mut TestAppContext) {
    let mut screen = at_work_on(System::Mac, cx);
    let tag = told_offline(&mut screen);
    let main = screen.main;
    close(&mut screen, main);
    screen.notices.click(&tag);
    screen.settle();
    let windows = screen.cx.windows();
    assert_eq!(windows.len(), 2);
    let mut windows = windows.into_iter();
    assert!(windows.any(|window| screen.shows(window, "Studio Mac, Offline, Relay Service")));
}

#[gpui_kit::test]
fn a_click_about_a_host_leaves_open_settings_in_front_of_a_new_main_window(
    cx: &mut TestAppContext,
) {
    let mut screen = at_work_on(System::Mac, cx);
    let tag = told_offline(&mut screen);
    let settings = open_page(&mut screen);
    let main = screen.main;
    close(&mut screen, main);
    screen.notices.click(&tag);
    screen.settle();
    assert_eq!(screen.cx.windows().len(), 2);
    let front = screen.cx.update(|cx| cx.active_window());
    assert_eq!(front, Some(settings));
    assert!(screen.shows(settings, "Studio Mac, Offline, Relay Service"));
}

const NO_SOUND_HERE: &str =
    "Notifications on this system don’t support sounds, so there’s no sound.";

#[gpui_kit::test]
fn the_sound_is_on_until_i_turn_it_off_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    asks(&mut screen, "a", "t2");
    assert!(screen.notices.shown()[0].has_sound);
    let settings = open_page(&mut screen);
    assert_eq!(screen.find(settings, "notify-sound").checked(), Some(true));
    let read = screen.read_by_screen_reader(settings);
    for label in ["Sound", "Only Needs You notifications make a sound"] {
        assert!(read.iter().any(|read| read == label), "{label}: {read:?}");
    }
    assert!(!read.iter().any(|read| read == NO_SOUND_HERE));
    for _ in 0..20 {
        screen.press("tab");
        if screen.find(settings, "notify-sound").focused() == Some(true) {
            break;
        }
    }
    strike(&mut screen, "space");
    assert_eq!(screen.find(settings, "notify-sound").checked(), Some(false));
    assert!(screen.saved().state().notifies_silently);
    screen.computer.wait(Duration::from_secs(10));
    asks(&mut screen, "b", "t2");
    let shown = screen.notices.shown();
    assert_eq!(shown.len(), 2);
    assert!(!shown[1].has_sound);
}

#[gpui_kit::test]
fn the_sound_cannot_be_chosen_while_notifications_are_off(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_page(&mut screen);
    let sound = screen.find(settings, "notify-sound");
    assert_eq!(sound.disabled(), Some(true));
    assert_eq!(sound.checked(), Some(true));
    screen.click(settings, "notify");
    let sound = screen.find(settings, "notify-sound");
    assert_ne!(sound.disabled(), Some(true));
}

#[gpui_kit::test]
fn a_system_without_sounds_says_so_and_keeps_my_choice(cx: &mut TestAppContext) {
    let mut screen = at_work_on(System::Linux, cx);
    screen.notices.sound_is(false);
    let settings = open_page(&mut screen);
    let sound = screen.find(settings, "notify-sound");
    assert_eq!(sound.disabled(), Some(true));
    assert_eq!(sound.checked(), Some(false));
    assert!(screen.shows(settings, NO_SOUND_HERE));
    assert!(!screen.shows(settings, "Only Needs You notifications make a sound"));
    assert!(!screen.saved().state().notifies_silently);

    screen.notices.sound_is(true);
    VisualTestContext::from_window(settings, screen.cx).deactivate_window();
    bring_forward(&mut screen, settings);
    let sound = screen.find(settings, "notify-sound");
    assert_ne!(sound.disabled(), Some(true));
    assert_eq!(sound.checked(), Some(true));
    assert!(!screen.shows(settings, NO_SOUND_HERE));
}

const WITH_MESSAGE: &str = "notify-with-message";

#[gpui_kit::test]
fn notifications_show_the_last_message_after_i_choose_so(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    let settings = open_page(&mut screen);
    assert_eq!(screen.find(settings, WITH_MESSAGE).checked(), Some(false));
    let read = screen.read_by_screen_reader(settings);
    for label in [
        "Show message in notifications",
        "Adds the start of the last message. Hidden if it may have a password or key.",
    ] {
        assert!(read.iter().any(|read| read == label), "{label}: {read:?}");
    }
    for _ in 0..20 {
        screen.press("tab");
        if screen.find(settings, WITH_MESSAGE).focused() == Some(true) {
            break;
        }
    }
    assert_eq!(screen.find(settings, WITH_MESSAGE).focused(), Some(true));
    strike(&mut screen, "space");
    assert!(screen.saved().state().notifies_with_message);

    asks(&mut screen, "a", "t2");
    let notes = FakeChat::new("t2", "Release notes").status("blocked");
    let notes = notes.said("May I?", "2026-12-28T01:05:00.000Z");
    screen.computer.host.shows([notes]);
    screen.settle();
    let shown = screen.notices.shown();
    let bodies: Vec<_> = shown.iter().map(|shown| shown.body.as_str()).collect();
    assert_eq!(
        bodies,
        ["Studio Mac · payments\nClaude Code needs you: May I?"]
    );
}

#[gpui_kit::test]
fn the_message_cannot_be_chosen_while_notifications_are_off(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_page(&mut screen);
    assert_eq!(screen.find(settings, WITH_MESSAGE).disabled(), Some(true));
    screen.click(settings, "notify");
    assert_ne!(screen.find(settings, WITH_MESSAGE).disabled(), Some(true));
}

const TEST: &str = "send-test-notification";

#[gpui_kit::test]
fn a_test_goes_to_the_system_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_page(&mut screen);
    assert_eq!(screen.find(settings, TEST).disabled(), Some(true));
    screen.click(settings, "notify");
    assert_ne!(screen.find(settings, TEST).disabled(), Some(true));
    for _ in 0..20 {
        if screen.find(settings, TEST).focused() == Some(true) {
            break;
        }
        screen.press("tab");
    }
    strike(&mut screen, "enter");
    assert_eq!(titles(&screen), ["Test Notification"]);
    let tag = screen.notices.shown()[0].tag.clone();
    screen.notices.click(&tag);
    screen.settle();
    assert_eq!(screen.notices.withdrawn(), [tag]);
}

const UPDATE_FIRST: &str = "Update the host service to use these.";
const REMIND: (&str, usize) = ("notify-when-still-waiting", 0);
const NEW_SERVICE: (&str, usize) = ("notify-when-service-has-update", 0);

fn with_version<'a>(version: &'static str, cx: &'a mut TestAppContext) -> Screen<'a> {
    let computer = Computer::new();
    computer.host.is_version(version);
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    screen
}

#[gpui_kit::test]
fn a_host_can_remind_me(cx: &mut TestAppContext) {
    let mut screen = with_version("0.30.0", cx);
    let settings = open_page(&mut screen);
    screen.click(settings, "notify");
    assert!(screen.shows(settings, "Still Waiting for You"));
    assert!(screen.shows(settings, "A reminder when an agent has waited a while"));
    assert!(!screen.shows(settings, UPDATE_FIRST));
    assert_eq!(screen.find(settings, REMIND).checked(), Some(false));
    screen.click(settings, "category-hosts");
    screen.click(settings, ("show-host", 0_usize));
    assert!(!screen.shows(settings, UPDATE_FIRST));
    screen.click(settings, REMIND);
    let saved = screen.saved();
    let chosen = &saved.state().hosts[0].notifications;
    assert!(chosen.chooses(NotificationKind::StillWaiting));
}

#[gpui_kit::test]
fn a_host_whose_service_is_too_old_says_what_to_do_first(cx: &mut TestAppContext) {
    let mut screen = with_version("0.6.0", cx);
    let settings = open_page(&mut screen);
    screen.click(settings, "notify");
    assert_eq!(screen.times_read(settings, UPDATE_FIRST), 1);
    assert_eq!(screen.find(settings, REMIND).disabled(), Some(true));
    assert_eq!(screen.find(settings, NEW_SERVICE).disabled(), Some(true));
    screen.click(settings, "category-hosts");
    screen.click(settings, ("show-host", 0_usize));
    assert_eq!(screen.times_read(settings, UPDATE_FIRST), 1);
    assert_eq!(screen.find(settings, REMIND).disabled(), Some(true));
    assert_eq!(screen.find(settings, NEW_SERVICE).disabled(), Some(true));
}

#[gpui_kit::test]
fn a_click_about_a_new_version_opens_host_service(cx: &mut TestAppContext) {
    let mut screen = at_work(cx);
    screen.computer.host.upkeep().latest_is("0.31.0");
    screen.computer.host.upkeep().updates_by_itself(false);
    let settings = open_page(&mut screen);
    assert!(screen.shows(settings, "Click it to open Host Service"));
    screen.click(settings, NEW_SERVICE);
    close(&mut screen, settings);
    assert_eq!(titles(&screen), ["Update Available for Studio Mac"]);
    let tag = screen.notices.shown()[0].tag.clone();
    screen.notices.click(&tag);
    screen.settle();
    let settings = screen.other_window().expect("設定視窗已開啟");
    assert!(screen.has(settings, "update-host-service"));
    assert_eq!(screen.notices.withdrawn(), [tag]);
}

const ABOUT_USAGE: &str = "notify-about-usage";

#[gpui_kit::test]
fn running_low_can_be_told_and_a_click_opens_usage(cx: &mut TestAppContext) {
    let mut screen = with_version("0.30.0", cx);
    let plan = FakePlan::of("demo@example.com", "2025-12-05T01:00:00Z");
    let plan = plan.used("five_hour", 85., "2999-01-01T00:00:00Z");
    screen.computer.host.usage().is("claude", plan);
    let settings = open_page(&mut screen);
    let choice = screen.find(settings, ABOUT_USAGE);
    assert_eq!(choice.disabled(), Some(true));
    screen.click(settings, "notify");
    assert_eq!(screen.find(settings, ABOUT_USAGE).checked(), Some(false));
    assert!(screen.shows(
        settings,
        "At 80% and at 95%. Checked every 15 minutes, only while Purrdr is open."
    ));
    screen.click(settings, ABOUT_USAGE);
    assert!(screen.saved().state().notifies_about_usage);
    screen.click(settings, "category-usage");
    screen.settle();
    assert_eq!(titles(&screen), ["Claude Usage Is at 80%"]);
    screen.click(settings, "category-general");
    let tag = screen.notices.shown()[0].tag.clone();
    screen.notices.click(&tag);
    screen.settle();
    assert!(screen.shows(settings, "Plan Usage"));
    assert_eq!(screen.notices.withdrawn(), [tag]);
}

#[gpui_kit::test]
fn running_low_is_told_while_every_window_is_closed(cx: &mut TestAppContext) {
    let mut screen = at_work_on(System::Mac, cx);
    let plan = FakePlan::of("demo@example.com", "2025-12-05T01:00:00Z");
    let plan = plan.used("five_hour", 41., "2999-01-01T00:00:00Z");
    screen.computer.host.usage().is("claude", plan);
    let settings = open_page(&mut screen);
    screen.click(settings, ABOUT_USAGE);
    close(&mut screen, settings);
    let main = screen.main;
    close(&mut screen, main);
    assert!(screen.cx.windows().is_empty());
    let plan = FakePlan::of("demo@example.com", "2025-12-05T01:00:00Z");
    let plan = plan.used("five_hour", 85., "2999-01-01T00:00:00Z");
    screen.computer.host.usage().is("claude", plan);
    screen.computer.wait(Duration::from_secs(16 * 60));
    screen.settle();
    assert_eq!(titles(&screen), ["Claude Usage Is at 80%"]);
}

#[gpui_kit::test]
fn a_host_too_old_to_report_usage_is_named(cx: &mut TestAppContext) {
    let mut screen = with_version("0.18.2", cx);
    let settings = open_page(&mut screen);
    let told = "At 80% and at 95%. Checked every 15 minutes, only while Purrdr is open. The host service on Studio Mac is too old to report usage.";
    assert!(screen.shows(settings, told));
}
