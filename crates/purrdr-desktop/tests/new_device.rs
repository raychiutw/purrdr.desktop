use crate::support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, ClipboardItem, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeNewDevices};
use support::{Notices, PASTE, Screen, add_host, open_host_page};

const IPAD: &str = "iPad · Purrdr";
const TITLE: &str = "A New Device Wants to Join Your Host";
const RIGHT: &str = "482913";
const WRONG: &str = "482931";

fn at_the_door<'a>(screen: &'a Screen) -> &'a FakeNewDevices {
    screen.computer.host.new_devices()
}

fn arrives(screen: &mut Screen, id: &'static str, name: &str) {
    at_the_door(screen).asks(id, name, RIGHT);
    screen.settle();
}

fn a_moment_passes(screen: &mut Screen) {
    screen.computer.wait(Duration::from_millis(1100));
    screen.settle();
}

fn on(system: System, notices: Notices, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_with(Computer::new(), system, notices, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    screen
}

fn asked(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = on(System::CURRENT, Notices::default(), cx);
    arrives(&mut screen, "ipad", IPAD);
    screen
}

fn types(screen: &mut Screen, code: &str) {
    let main = screen.main;
    screen.cx.simulate_input(main, code);
    screen.settle();
}

fn is_off(screen: &mut Screen, id: &'static str) -> bool {
    let main = screen.main;
    screen.find(main, id).disabled() == Some(true)
}

fn asks(screen: &mut Screen) -> bool {
    let main = screen.main;
    screen.has(main, "new-device-code")
}

fn stroke(screen: &mut Screen, window: AnyWindowHandle, key: &str) {
    screen.cx.simulate_keystrokes(window, key);
    screen.settle();
}

#[gpui_kit::test]
fn a_new_device_is_allowed_with_the_code_it_shows(cx: &mut TestAppContext) {
    let mut screen = asked(cx);
    let main = screen.main;
    assert!(screen.shows(main, TITLE));
    assert!(screen.shows(main, "iPad · Purrdr, Host: Studio Mac"));
    let field = screen.find(main, "new-device-code");
    assert_eq!(field.label(), Some("6-digit code on the new device"));
    assert_eq!(field.focused(), Some(true));
    assert!(is_off(&mut screen, "allow-new-device"));
    assert!(is_off(&mut screen, "refuse-new-device"));
    types(&mut screen, RIGHT);
    assert!(is_off(&mut screen, "allow-new-device"));
    a_moment_passes(&mut screen);
    assert!(!is_off(&mut screen, "allow-new-device"));
    screen.click(main, "allow-new-device");
    assert_eq!(at_the_door(&screen).let_in(), ["ipad"]);
    assert!(!asks(&mut screen));
}

#[gpui_kit::test]
fn enter_never_allows(cx: &mut TestAppContext) {
    let mut screen = asked(cx);
    let main = screen.main;
    a_moment_passes(&mut screen);
    types(&mut screen, "48291");
    assert!(is_off(&mut screen, "allow-new-device"));
    stroke(&mut screen, main, "ctrl-3");
    assert!(is_off(&mut screen, "allow-new-device"));
    stroke(&mut screen, main, "shift-3");
    support::strike(&mut screen, "enter");
    stroke(&mut screen, main, "tab");
    stroke(&mut screen, main, "tab");
    let allow = screen.find(main, "allow-new-device");
    assert_eq!(allow.focused(), Some(true));
    support::strike(&mut screen, "enter");
    assert_eq!(at_the_door(&screen).asked(), []);
    assert!(asks(&mut screen));
    support::strike(&mut screen, "space");
    assert_eq!(at_the_door(&screen).let_in(), ["ipad"]);
}

#[gpui_kit::test]
fn a_wrong_code_is_explained_and_typed_over(cx: &mut TestAppContext) {
    let mut screen = asked(cx);
    let main = screen.main;
    a_moment_passes(&mut screen);
    types(&mut screen, WRONG);
    screen.click(main, "allow-new-device");
    assert!(screen.shows(
        main,
        "That number doesn’t match. Check the new device and try again."
    ));
    let field = screen.find(main, "new-device-code");
    assert_eq!(field.focused(), Some(true));
    types(&mut screen, "4");
    assert!(is_off(&mut screen, "allow-new-device"));
    stroke(&mut screen, main, "backspace");
    let copied = ClipboardItem::new_string("482 913".to_owned());
    screen.cx.update(|cx| cx.write_to_clipboard(copied));
    stroke(&mut screen, main, PASTE);
    screen.click(main, "allow-new-device");
    assert_eq!(at_the_door(&screen).let_in(), ["ipad"]);
}

fn ends(system: System, cx: &mut TestAppContext) {
    let mut screen = on(system, Notices::default(), cx);
    let main = screen.main;
    arrives(&mut screen, "ipad", IPAD);
    a_moment_passes(&mut screen);
    at_the_door(&screen).ends("ipad", "expired");
    screen.settle();
    assert!(!asks(&mut screen));
    assert!(screen.is_asked(main, "This Request Timed Out"));
    assert!(screen.is_asked(main, "No one answered within 10 minutes, so “iPad · Purrdr” wasn’t added. It can try again with a new pairing code."));
    screen.answer(main, true);
    arrives(&mut screen, "phone", "iPhone");
    assert!(screen.shows(main, "iPhone, Host: Studio Mac"));
    at_the_door(&screen).ends("phone", "denied");
    screen.settle();
    assert!(screen.is_asked(main, "Not Added"));
}

#[gpui_kit::test]
fn a_request_that_ends_closes_and_says_why_on_a_mac(cx: &mut TestAppContext) {
    ends(System::Mac, cx);
}

#[gpui_kit::test]
fn a_request_that_ends_closes_and_says_why_on_windows(cx: &mut TestAppContext) {
    ends(System::Windows, cx);
}

#[gpui_kit::test]
fn a_lost_answer_is_not_called_a_success(cx: &mut TestAppContext) {
    let mut screen = asked(cx);
    let main = screen.main;
    a_moment_passes(&mut screen);
    at_the_door(&screen).ignores_answers();
    types(&mut screen, RIGHT);
    screen.click(main, "allow-new-device");
    assert_eq!(
        screen.find(main, "allow-new-device").label(),
        Some("Allowing…")
    );
    screen.computer.host.goes_offline();
    screen.computer.wait(Duration::from_secs(20));
    screen.settle();
    assert!(!asks(&mut screen));
    assert!(screen.is_asked(main, "Not Sure It Was Allowed"));
    screen.answer(main, true);
    assert!(!asks(&mut screen));
}

#[gpui_kit::test]
fn escape_only_puts_the_request_away(cx: &mut TestAppContext) {
    let mut screen = asked(cx);
    let main = screen.main;
    stroke(&mut screen, main, "escape");
    assert!(!asks(&mut screen));
    assert_eq!(at_the_door(&screen).asked(), []);
    let settings = open_host_page(&mut screen);
    let door = screen.find(settings, "open-devices");
    assert_eq!(
        door.label(),
        Some("Paired Devices, 3, A new device is waiting")
    );
    screen.click(settings, "open-devices");
    assert!(screen.shows(settings, "“iPad · Purrdr” wants to join this host"));
    let answer = screen.find(settings, ("answer-new-device", 0_usize));
    let expected = "“iPad · Purrdr” wants to join this host, Answer…";
    assert_eq!(answer.label(), Some(expected));
    screen.click(settings, ("answer-new-device", 0_usize));
    assert!(asks(&mut screen));
}

#[gpui_kit::test]
fn escape_puts_away_only_the_device_in_front(cx: &mut TestAppContext) {
    let mut screen = asked(cx);
    let main = screen.main;
    arrives(&mut screen, "phone", "iPhone");
    stroke(&mut screen, main, "escape");
    assert!(screen.shows(main, "iPhone, Host: Studio Mac"));
    stroke(&mut screen, main, "escape");
    assert!(!asks(&mut screen));
}

#[gpui_kit::test]
fn several_devices_come_one_after_the_other(cx: &mut TestAppContext) {
    let mut screen = asked(cx);
    let main = screen.main;
    arrives(&mut screen, "phone", "iPhone");
    assert!(screen.shows(main, "1 of 2"));
    a_moment_passes(&mut screen);
    types(&mut screen, RIGHT);
    screen.click(main, "allow-new-device");
    assert!(screen.shows(main, "iPhone, Host: Studio Mac"));
    assert!(!screen.shows(main, "1 of 2"));
    assert!(is_off(&mut screen, "refuse-new-device"));
    a_moment_passes(&mut screen);
    assert!(is_off(&mut screen, "allow-new-device"));
    screen.click(main, "refuse-new-device");
    let asked = [("ipad".to_owned(), true), ("phone".to_owned(), false)];
    assert_eq!(at_the_door(&screen).asked(), asked);
}

#[gpui_kit::test]
fn the_notification_brings_the_request_back(cx: &mut TestAppContext) {
    let notices = Notices::default();
    let mut screen = on(System::CURRENT, notices.clone(), cx);
    let main = screen.main;
    let settings = support::open_hosts_page(&mut screen);
    screen.click(settings, "category-notifications");
    screen.click(settings, "notify");
    screen.step(settings, |window, _| window.remove_window());
    arrives(&mut screen, "ipad", IPAD);
    let shown = notices.shown();
    let shown = shown.last().expect("通知");
    assert_eq!(shown.title, "New Device");
    assert_eq!(
        shown.body,
        "Studio Mac\nA new device wants to join your host."
    );
    stroke(&mut screen, main, "escape");
    assert!(!asks(&mut screen));
    notices.click(&shown.tag);
    screen.settle();
    assert!(asks(&mut screen));
    assert!(screen.other_window().is_none());
}

#[gpui_kit::test]
fn a_read_only_computer_says_why_it_cannot_allow(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-devices");
    assert!(screen.shows(settings, "This computer is paired read-only, so it can’t approve new devices. Use another paired device, or do it on the host."));
}

#[gpui_kit::test]
fn an_older_host_leads_to_updating_its_host_service(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.new_devices().are_not_supported();
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    screen.click(settings, "open-devices");
    assert!(screen.shows(
        settings,
        "Update the host service to approve new devices here."
    ));
    assert!(screen.has(settings, "go-to-host-service"));
}

#[gpui_kit::test]
fn the_request_is_written_in_chinese_too(cx: &mut TestAppContext) {
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    let mut screen = Screen::open_after(Some(chinese), cx);
    add_host(&mut screen, "Studio Mac");
    arrives(&mut screen, "ipad", IPAD);
    let main = screen.main;
    assert!(screen.shows(main, "有新裝置想加入你的主機"));
    assert!(screen.shows(main, "iPad · Purrdr, 主機：Studio Mac"));
    let field = screen.find(main, "new-device-code");
    assert_eq!(field.label(), Some("新裝置上的 6 位數驗證碼"));
    let refuse = screen.find(main, "refuse-new-device");
    assert_eq!(refuse.label(), Some("不允許"));
    let allow = screen.find(main, "allow-new-device");
    assert_eq!(allow.label(), Some("允許"));
}
