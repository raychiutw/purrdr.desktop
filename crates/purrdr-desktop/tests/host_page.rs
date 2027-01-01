use crate::support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, ElementId, TestAppContext, px};
use purrdr_desktop::System;
use purrdr_desktop_core::{HostIcon, NotificationKind};
use purrdr_desktop_testing::{Computer, FakeChat, Herdr};
use support::{Notices, SELECT_ALL, Screen, add_host, open_host_page, open_tall_hosts, type_text};

const RELOAD: &str = if cfg!(target_os = "macos") {
    "cmd-r"
} else {
    "f5"
};

fn with_its_page(system: System, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = Screen::open_as(system, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    (screen, settings)
}

fn icon(screen: &Screen) -> HostIcon {
    screen.saved().state().hosts[0].icon
}

fn goes_offline(screen: &mut Screen) {
    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
}

fn wait(screen: &mut Screen, seconds: u64) {
    screen.computer.wait(Duration::from_secs(seconds));
    screen.settle();
}

#[gpui_kit::test]
fn each_host_is_one_row_that_opens_its_page(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, "Studio Mac");
    let office = screen.computer.another_host();
    office.terminal().is_read_only();
    let studio = std::mem::replace(&mut screen.computer.host, office);
    add_host(&mut screen, "Office PC");
    let settings = open_tall_hosts(&mut screen);
    assert!(screen.shows(
        settings,
        "Studio Mac, Connected · Through a relay service, Relay Service"
    ));
    assert!(screen.shows(settings, "Office PC, Connected · Read-Only, Relay Service"));
    screen.computer.host = studio;
    goes_offline(&mut screen);
    assert!(screen.shows(settings, "Studio Mac, Offline, Relay Service"));
    assert!(!screen.has(settings, "rename-host"));
    assert!(!screen.has(settings, "remove-host"));

    screen.click(settings, ("show-host", 1_usize));
    assert_eq!(
        screen.find(settings, "host-name").label(),
        Some("Office PC")
    );
    screen.click(settings, "leave-host");
    screen.click(settings, ("show-host", 0_usize));
    assert_eq!(
        screen.find(settings, "host-name").label(),
        Some("Studio Mac")
    );
}

#[gpui_kit::test]
fn the_name_is_changed_on_the_page_and_cannot_be_blank(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    let name = |screen: &Screen| screen.saved().state().hosts[0].name.clone();
    let rules =
        "Names can be up to 60 characters. With None, the chat list shows only the host name.";
    screen.click(settings, "rename-host");
    assert!(!screen.shows(settings, rules));
    screen.press(SELECT_ALL);
    screen.press("backspace");
    assert_eq!(
        screen.find(settings, "save-host-name").disabled(),
        Some(true)
    );
    screen.press("enter");
    assert!(screen.has(settings, "new-host-name"));
    assert_eq!(name(&screen), "Studio Mac");
    assert!(screen.shows(settings, rules));

    type_text(&mut screen, "Office PC");
    screen.click(settings, "save-host-name");
    assert_eq!(name(&screen), "Office PC");
    assert!(!screen.has(settings, "new-host-name"));
    assert_eq!(screen.find(settings, "rename-host").focused(), Some(true));

    screen.click(settings, "rename-host");
    type_text(&mut screen, "x");
    screen.click(settings, "cancel-renaming");
    assert_eq!(screen.find(settings, "rename-host").focused(), Some(true));
    assert_eq!(name(&screen), "Office PC");
    screen.click(settings, "rename-host");
    type_text(&mut screen, "x");
    screen.press("escape");
    assert!(!screen.has(settings, "new-host-name"));
    assert_eq!(name(&screen), "Office PC");
}

#[gpui_kit::test]
fn an_unfinished_name_is_dropped_when_the_page_is_left(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    screen.click(settings, "rename-host");
    screen.click(settings, "leave-host");
    screen.click(settings, ("show-host", 0_usize));
    assert!(!screen.has(settings, "new-host-name"));
}

fn picks_an_icon(system: System, cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(system, cx);
    assert!(screen.shows(settings, "Icon: Desktop"));
    screen.click(settings, "host-icon");
    let names = [
        "Desktop",
        "Laptop",
        "Mac mini",
        "Rack",
        "PC",
        "Display",
        "Dev Board",
        "Game Console",
        "Home",
        "Cloud",
        "Terminal",
        "None",
    ];
    for name in names {
        assert!(screen.shows(settings, name), "{name}");
    }
    screen.click(settings, "host-icon-macMini");
    assert_eq!(icon(&screen), HostIcon::MacMini);
    assert!(!screen.has(settings, "host-icon-macMini"));
    assert!(screen.shows(settings, "Icon: Mac mini"));
}

#[gpui_kit::test]
fn a_mac_picks_an_icon_from_a_panel(cx: &mut TestAppContext) {
    picks_an_icon(System::Mac, cx);
}

#[gpui_kit::test]
fn windows_picks_an_icon_from_a_panel(cx: &mut TestAppContext) {
    picks_an_icon(System::Windows, cx);
}

#[gpui_kit::test]
fn an_icon_is_picked_with_the_keyboard(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    for _ in 0..40 {
        if screen.find(settings, "host-icon").focused() == Some(true) {
            break;
        }
        screen.press("tab");
    }
    screen.press("enter");
    assert_eq!(
        screen.find(settings, "host-icon-desktop").focused(),
        Some(true)
    );
    screen.press("right");
    screen.press("right");
    assert_eq!(icon(&screen), HostIcon::MacMini);
    assert!(screen.has(settings, "host-icon-macMini"));
    screen.press("escape");
    assert!(!screen.has(settings, "host-icon-macMini"));
    assert_eq!(screen.find(settings, "host-icon").focused(), Some(true));
}

#[gpui_kit::test]
fn the_chat_list_shows_the_icon_before_the_host_name(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    assert!(screen.has(main, "chat-host-icon"));
    assert!(screen.shows(main, "Refund retries, Idle, Studio Mac"));
    let settings = open_host_page(&mut screen);
    screen.click(settings, "host-icon");
    screen.click(settings, "host-icon-none");
    assert!(!screen.has(main, "chat-host-icon"));
    assert!(screen.shows(main, "Refund retries, Idle, Studio Mac"));
}

#[gpui_kit::test]
fn notifications_for_one_host_are_chosen_on_its_page(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    let notify: ElementId = ("notify-host", 0_usize).into();
    let done: ElementId = ("notify-when-done", 0_usize).into();
    assert_eq!(screen.find(settings, notify.clone()).disabled(), Some(true));
    assert!(screen.shows(
        settings,
        "Notifications are off on this computer. Turn them on in Notifications first."
    ));
    screen.click(settings, "category-notifications");
    screen.click(settings, "notify");
    screen.click(settings, "category-hosts");
    screen.click(settings, ("show-host", 0_usize));
    assert_eq!(
        screen.find(settings, notify.clone()).label(),
        Some("Notifications from this host")
    );
    screen.click(settings, done);
    let saved = screen.saved();
    let kept = &saved.state().hosts[0].notifications;
    assert!(kept.chooses(NotificationKind::Done));
    screen.click(settings, notify);
    assert!(!screen.shows(settings, "Done"));
    assert!(!screen.saved().state().hosts[0].notifications.is_on());
}

#[gpui_kit::test]
fn a_host_that_is_offline_says_since_when_why_and_what_still_works(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    assert!(!screen.shows(settings, "Can’t Connect to This Host"));
    goes_offline(&mut screen);
    let read = screen.read_by_screen_reader(settings);
    let status = read
        .iter()
        .find(|text| text.starts_with("Offline · Last connected "));
    assert!(status.is_some(), "{read:?}");
    assert!(screen.shows(settings, "Can’t Connect to This Host"));
    assert!(screen.shows(
        settings,
        "Connect to the host to see or change Host Service, ADE, Agent Integration, File Management, Login Shell, and Paired Devices. You can change connections, notifications, the name, and the icon now."
    ));
    let why = "Offline. Make sure the host is on, awake, and online.";
    assert_eq!(screen.times_read(settings, why), 1);

    screen.press(RELOAD);
    assert!(screen.shows(settings, "Can’t Connect to This Host"));
    assert_eq!(screen.times_read(settings, why), 1);
    screen.settle();

    screen.computer.host.comes_back();
    screen.click(settings, "try-shown-host");
    assert!(screen.shows(settings, "Connected · Through a relay service"));
    assert!(!screen.shows(settings, "Can’t Connect to This Host"));
    assert!(!screen.shows(settings, why));
}

#[gpui_kit::test]
fn what_a_host_offers_is_one_group_in_one_order(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    let doors = [
        "open-agents",
        "open-files-page",
        "open-shells",
        "open-devices",
    ];
    let doors = doors.map(|door| screen.find(settings, door).bounds());
    for pair in doors.windows(2) {
        let between = pair[1].top() - pair[0].bottom();
        assert!((px(0.)..=px(2.)).contains(&between), "{doors:?}");
    }
}

#[gpui_kit::test]
fn a_host_without_herdr_is_connected_and_says_what_is_missing(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    screen.computer.host.herdr(Herdr::NotRunning);
    screen.settle();
    assert!(screen.shows(settings, "herdr isn’t running"));
    assert!(screen.shows(
        settings,
        "Open herdr on the host, and your chats will appear here."
    ));
    assert!(!screen.shows(settings, "Can’t Connect to This Host"));
}

#[gpui_kit::test]
fn a_read_only_device_is_told_why_it_cannot_change_the_host(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let mut screen = Screen::open_with(computer, System::CURRENT, Notices::default(), cx);
    add_host(&mut screen, "Home Server");
    let settings = open_host_page(&mut screen);
    assert!(screen.shows(settings, "Read-Only"));
    assert!(screen.shows(settings, "Read-Only Device"));
    assert!(screen.shows(
        settings,
        "This computer is paired read-only. It can look at this host but can’t change it. To make changes, create a new pairing code on the host without choosing read-only, then pair again."
    ));
    let files = screen.find(settings, "open-files-page");
    assert_eq!(files.label(), Some("File Management, View only"));
    let shells = screen.find(settings, "open-shells");
    assert_eq!(
        shells.label(),
        Some(
            "Login Shell, Unavailable, Paired as read-only. To use it, pair again without choosing read-only."
        )
    );
    assert_eq!(shells.disabled(), Some(true));
    screen.click(settings, "host-icon");
    screen.click(settings, "host-icon-home");
    assert_eq!(icon(&screen), HostIcon::Home);
}

#[gpui_kit::test]
fn the_page_turns_a_spinner_only_when_reloading_takes_long(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    screen.computer.host.holds_lists();
    screen.press(RELOAD);
    screen.settle();
    assert!(!screen.shows(settings, "Reloading"));
    wait(&mut screen, 1);
    assert!(screen.shows(settings, "Reloading"));
    assert!(screen.shows(settings, "Connected · Through a relay service"));
    screen.computer.host.answers_lists();
    screen.settle();
    assert!(!screen.shows(settings, "Reloading"));
}
