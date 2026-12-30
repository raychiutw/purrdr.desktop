mod support;

use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_core::Action;
use purrdr_desktop_testing::{Computer, FailureReason, Reply};
use support::{
    ADD_HOST, SELECT_ALL, Screen, add_host, open_host_page, open_hosts_page, open_tall_hosts, pair,
    paste_link, type_text,
};

fn open_hosts(screen: &mut Screen) -> AnyWindowHandle {
    screen.resize(1080.);
    open_hosts_page(screen)
}

fn names(screen: &Screen) -> Vec<String> {
    let desktop = screen.saved();
    let hosts = desktop.state().hosts.iter();
    hosts.map(|host| host.name.clone()).collect()
}

fn with_two_hosts<'a>(names: [&str; 2], cx: &'a mut TestAppContext) -> Screen<'a> {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, names[0]);
    screen.computer.host = screen.computer.another_host();
    add_host(&mut screen, names[1]);
    screen
}

fn only<'a>(read: &'a [String], wanted: &[&str]) -> Vec<&'a str> {
    let read = read.iter().map(String::as_str);
    read.filter(|label| wanted.contains(label)).collect()
}

#[gpui_kit::test]
fn a_host_is_added_with_a_link_and_a_code(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.click(main, "add-host");
    assert!(screen.shows(main, "purrdr pair --computer"));
    screen.click(main, "pair-command");
    assert_eq!(screen.find(main, "pair-command").label(), Some("Copied"));
    let copied = screen.cx.update(|cx| cx.read_from_clipboard());
    assert_eq!(
        copied.and_then(|copied| copied.text()).as_deref(),
        Some("purrdr pair --computer")
    );
    assert_eq!(screen.find(main, "pair-host").disabled(), Some(true));
    paste_link(&mut screen);
    screen.click(main, "pair-host");

    let code = screen.computer.host.code().expect("驗證碼");
    assert!(screen.shows(main, &format!("Verification code: {code}")));
    screen.computer.host.approve();
    screen.settle();
    assert!(screen.shows(main, "Host Added"));
    screen.press(SELECT_ALL);
    type_text(&mut screen, "Studio Mac");
    screen.click(main, "show-chats");
    assert!(screen.shows(
        main,
        "No chats yet. Start an agent in herdr on the host, and it will appear here."
    ));
    assert_eq!(names(&screen), ["Studio Mac"]);
}

#[gpui_kit::test]
fn a_copied_command_can_be_copied_again_after_a_moment(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.click(main, "add-host");
    screen.click(main, "pair-command");
    assert_eq!(screen.find(main, "pair-command").label(), Some("Copied"));
    screen.cx.executor().advance_clock(Duration::from_secs(3));
    assert_eq!(screen.find(main, "pair-command").label(), Some("Copy"));
}

#[gpui_kit::test]
fn buttons_say_when_more_is_asked(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    let add = screen.find(main, "add-host");
    assert_eq!(add.label(), Some("Add Host…"));
    screen.press(ADD_HOST);
    let link = screen.find(main, "pairing-link");
    assert_eq!(link.label(), Some("Paste Link"));
    screen.click(main, "cancel-adding-host");
    add_host(&mut screen, "Studio Mac");
    let settings = open_tall_hosts(&mut screen);
    assert!(screen.shows(settings, "Add Host…"));
    screen.click(settings, ("show-host", 0_usize));
    assert!(screen.shows(settings, "Rename Studio Mac"));
    assert!(screen.shows(settings, "Remove Studio Mac…"));
}

#[gpui_kit::test]
fn a_mac_in_chinese_reads_out_the_same_ellipsis_it_shows(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_tall_hosts(&mut screen);
    screen.click(settings, "category-general");
    screen.click(settings, "language");
    screen.pick(settings, "繁體中文");
    screen.click(settings, "category-hosts");
    screen.click(settings, ("show-host", 0_usize));
    assert!(screen.shows(settings, "移除 Studio Mac⋯"));
}

#[gpui_kit::test]
fn cancelling_goes_back_and_withdraws_the_request(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    pair(&mut screen);
    assert!(screen.computer.host.is_waiting());
    screen.click(main, "cancel-adding-host");
    assert!(!screen.computer.host.is_waiting());
    assert!(screen.shows(main, "Watch Your Agents Work from Your Computer"));
}

#[gpui_kit::test]
fn a_failure_says_what_to_do_and_takes_a_new_link(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    let refused = Reply::Refuse(FailureReason::NoApproverAvailable);
    screen.computer.host.replies(refused);
    pair(&mut screen);
    assert!(screen.shows(main, "No One Can Approve This Computer"));
    assert!(screen.shows(main, "purrdr pair --computer"));
    screen.click(main, "paste-new-link");
    assert_eq!(screen.find(main, "pair-host").disabled(), Some(true));

    screen.computer.host.replies(Reply::OldVersion);
    paste_link(&mut screen);
    screen.press("enter");
    assert!(screen.shows(main, "Purrdr on the Host Needs an Update"));
    assert!(screen.shows(main, "purrdr update"));
}

#[gpui_kit::test]
fn text_that_is_not_a_link_is_pointed_out(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    type_text(&mut screen, "hello");
    screen.press("enter");
    assert!(screen.shows(
        main,
        "This isn't a complete pairing link. On the host, copy the whole line that starts with purrdr, then paste it again."
    ));
    screen.find(main, "pairing-link");
}

#[gpui_kit::test]
fn a_narrow_window_brings_the_guide_to_the_front(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.resize(500.);
    screen.click(main, "toggle-sidebar");
    screen.press(ADD_HOST);
    assert!(screen.shows(main, "purrdr pair --computer"));
}

#[gpui_kit::test]
fn settings_rename_a_host_and_add_another(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    add_host(&mut screen, "Studio Mac");
    let first = screen.computer.host.clone();
    screen.computer.host = screen.computer.another_host();
    add_host(&mut screen, "Build Box");
    assert!(screen.shows(
        main,
        "No chats yet. Start an agent in herdr on the host, and it will appear here."
    ));
    let settings = open_tall_hosts(&mut screen);
    assert!(screen.shows(settings, "Studio Mac"));
    assert!(screen.shows(settings, "Build Box"));
    screen.click(settings, ("show-host", 0_usize));
    first.goes_offline();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    assert!(screen.shows(
        settings,
        "Offline. Make sure the host is on, awake, and online."
    ));
    first.comes_back();
    screen.click_label(settings, "Try Studio Mac again");
    assert!(!screen.shows(settings, "Try Studio Mac again"));
    screen.click(settings, "rename-host");
    screen.press(SELECT_ALL);
    type_text(&mut screen, "Office PC");
    screen.press("enter");
    assert!(screen.shows(settings, "Office PC"));
    assert_eq!(names(&screen), ["Office PC", "Build Box"]);
    screen.click(settings, "leave-host");
    screen.click(settings, "add-host-from-settings");
    assert!(screen.shows(main, "purrdr pair --computer"));
}

#[gpui_kit::test]
fn removing_a_host_asks_first(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    screen.click(settings, "remove-host");
    screen.answer(settings, false);
    assert_eq!(names(&screen), ["Studio Mac"]);

    screen.computer.host.replies(Reply::Offline);
    screen.click(settings, "remove-host");
    screen.answer(settings, true);
    assert!(screen.shows(settings, "Removing…"));
    screen.computer.finish_retries();
    screen.settle();
    assert!(screen.shows(settings, "No hosts yet."));
    assert!(screen.shows(settings, "purrdr devices"));
    screen.click(settings, "dismiss-left-on-host");
    assert!(!screen.shows(settings, "purrdr devices"));
    assert!(names(&screen).is_empty());
}

#[gpui_kit::test]
fn a_locked_password_storage_is_explained(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.secrets.cannot_load.store(true, SeqCst);
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    pair(&mut screen);
    assert!(screen.shows(main, "This Computer Can't Store the Sign-In Safely"));
    assert!(!screen.shows(main, "purrdr pair --computer"));
}

#[gpui_kit::test]
fn the_guide_is_still_there_when_the_window_is_opened_again(cx: &mut TestAppContext) {
    let mut screen = Screen::open_after(Some(Action::ChooseLanguage(Default::default())), cx);
    pair(&mut screen);
    let code = screen.computer.host.code().expect("驗證碼");
    if !cfg!(target_os = "macos") {
        return;
    }
    screen.press("cmd-w");
    screen.cx.update(purrdr_desktop::reopen);
    screen.settle();
    let main = *screen.cx.windows().first().expect("主視窗");
    screen.main = main;
    assert!(screen.shows(main, &format!("Verification code: {code}")));
}

#[gpui_kit::test]
fn losing_the_host_while_it_decides_says_it_may_still_list_this_computer(cx: &mut TestAppContext) {
    const MAY_REMAIN: &str = "The host may still list this computer.";
    let mut screen = Screen::open(cx);
    let main = screen.main;
    pair(&mut screen);
    screen.computer.host.deny();
    screen.settle();
    assert!(!screen.shows(main, MAY_REMAIN));
    screen.click(main, "paste-new-link");
    paste_link(&mut screen);
    screen.press("enter");
    screen.computer.host.hangs_up_while_waiting();
    screen.settle();
    assert!(screen.shows(main, MAY_REMAIN));
}

#[gpui_kit::test]
fn adding_the_same_host_again_says_it_is_already_here(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    add_host(&mut screen, "Studio Mac");
    pair(&mut screen);
    screen.computer.host.approve();
    screen.settle();
    assert!(screen.shows(main, "This Host Is Already Here"));
    screen.click(main, "show-chats");
    assert_eq!(names(&screen), ["Studio Mac"]);
}

#[gpui_kit::test]
fn a_screen_reader_reads_the_status_of_every_host(cx: &mut TestAppContext) {
    let mut screen = with_two_hosts(["Studio Mac", "Build Box"], cx);
    let settings = open_hosts(&mut screen);
    let read = screen.read_by_screen_reader(settings);
    let connected = "Connected · Through a relay service";
    let hosts = ["Studio Mac", connected, "Build Box", connected];
    assert_eq!(only(&read, &hosts), hosts);
}

#[gpui_kit::test]
fn a_screen_reader_tells_two_hosts_with_the_same_name_apart(cx: &mut TestAppContext) {
    let mut screen = with_two_hosts(["Studio Mac", "Studio Mac"], cx);
    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    let settings = open_hosts(&mut screen);
    let read = screen.read_by_screen_reader(settings);
    let connected = "Connected · Through a relay service";
    let offline = "Offline";
    let hosts = ["Studio Mac", connected, "Studio Mac", offline];
    assert_eq!(only(&read, &hosts), hosts);
}

#[gpui_kit::test]
fn a_screen_reader_reads_a_host_named_like_its_status(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let connected = "Connected · Through a relay service";
    add_host(&mut screen, connected);
    let settings = open_hosts(&mut screen);
    assert_eq!(screen.times_read(settings, connected), 2);
}
