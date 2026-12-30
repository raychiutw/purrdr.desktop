mod support;

use std::time::Duration;

use gpui_kit::{TestAppContext, px};
use purrdr_desktop::{COMMANDS, System, reopen};
use purrdr_desktop_core::{Action, Language, LanguageChoice, Viewer};
use purrdr_desktop_testing::{Computer, FakeChat, FakeRelease};
use support::{Notices, Screen, add_host, strike, type_text};

fn check(screen: &mut Screen) {
    screen.choose("Check for Updates…");
}

#[gpui_kit::test]
fn a_mac_checks_from_the_purrdr_menu_once_at_a_time(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let github = screen.computer.github.clone();
    github.is_silent(true);
    check(&mut screen);
    assert!(!screen.can_choose("Checking for Updates…"));
    assert_eq!(github.asked().len(), 2);
}

fn checks_from_help_with_the_keyboard(system: System, cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(system, cx);
    let main = screen.main;
    let github = screen.computer.github.clone();
    github.is_silent(true);
    for _ in 0..20 {
        screen.press("tab");
        if screen.find(main, "menu").focused() == Some(true) {
            break;
        }
    }
    strike(&mut screen, "enter");
    screen.press("up up up up right");
    assert!(screen.shows(main, "Purrdr Help"));
    screen.press("down down down down enter");
    assert_eq!(github.asked().len(), 2);
}

#[gpui_kit::test]
fn windows_checks_from_help(cx: &mut TestAppContext) {
    checks_from_help_with_the_keyboard(System::Windows, cx);
}

#[gpui_kit::test]
fn linux_checks_from_help(cx: &mut TestAppContext) {
    checks_from_help_with_the_keyboard(System::Linux, cx);
}

const PAGE: &str = "https://github.com/raychiutw/purrdr.desktop/releases/tag/v0.2.0";
const OFFER: &str = "Version 0.2.0 Is Available";

fn with_an_offer(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.resize(1080.);
    let github = screen.computer.github.clone();
    github.publishes([FakeRelease::new("0.2.0")]);
    check(&mut screen);
    screen
}

#[gpui_kit::test]
fn a_new_version_is_told_beside_the_chats(cx: &mut TestAppContext) {
    let mut screen = with_an_offer(cx);
    let main = screen.main;
    assert_eq!(screen.times_read(main, OFFER), 1);
    assert_eq!(screen.times_read(main, "You have 0.1.0."), 1);
    for button in ["whats-new", "download-new-version"] {
        screen.cx.update(|cx| cx.open_url("about:blank"));
        screen.click(main, button);
        assert_eq!(screen.cx.opened_url().as_deref(), Some(PAGE), "{button}");
    }
    assert_eq!(screen.times_read(main, OFFER), 1);
    screen.click(main, "put-off-new-version");
    assert_eq!(screen.times_read(main, OFFER), 0);
    check(&mut screen);
    assert_eq!(screen.times_read(main, OFFER), 1);
}

#[gpui_kit::test]
fn the_offer_is_reached_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = with_an_offer(cx);
    let main = screen.main;
    let mut reached = Vec::new();
    for _ in 0..20 {
        screen.press("tab");
        for button in ["whats-new", "put-off-new-version", "download-new-version"] {
            if screen.find(main, button).focused() == Some(true) && !reached.contains(&button) {
                reached.push(button);
            }
        }
        if reached.len() == 3 {
            break;
        }
    }
    assert_eq!(
        reached,
        ["whats-new", "put-off-new-version", "download-new-version"]
    );
    strike(&mut screen, "enter");
    assert_eq!(screen.cx.opened_url().as_deref(), Some(PAGE));
}

#[gpui_kit::test]
fn i_am_told_when_there_is_nothing_newer(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let main = screen.main;
    for _ in 0..2 {
        check(&mut screen);
        assert!(screen.is_asked(main, "You're Up to Date"));
        assert!(screen.is_asked(main, "Purrdr 0.1.0 is the latest version."));
        screen.answer(main, true);
        assert!(!screen.is_asked(main, "You're Up to Date"));
    }
    assert_eq!(screen.computer.github.asked().len(), 3);
}

#[gpui_kit::test]
fn a_mac_only_told_something_is_closed_with_ok(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let button = |screen: &Screen| {
        let asked = screen.panels.question().expect("系統的提示");
        assert_eq!(asked.no, None);
        asked.yes
    };
    let main = screen.main;
    check(&mut screen);
    assert_eq!(button(&screen), "OK");
    screen.answer(main, true);
    screen.press("cmd-,");
    let settings = screen.other_window().expect("設定視窗已開啟");
    screen.click(settings, "language");
    screen.pick(settings, "繁體中文");
    screen.press("cmd-w");
    screen.come_back(main);
    screen.choose("檢查更新⋯");
    assert_eq!(button(&screen), "好");
}

#[gpui_kit::test]
fn a_failed_check_on_a_mac_can_be_tried_again(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let main = screen.main;
    let github = screen.computer.github.clone();
    let offline = "Can't reach GitHub. Make sure this computer is online, then try again.";
    github.is_offline(true);
    check(&mut screen);
    assert!(screen.is_asked(main, "Couldn't Check for Updates"));
    assert!(screen.is_asked(main, offline));
    github.is_offline(false);
    github.answers(403, "");
    screen.answer(main, true);
    assert!(!screen.is_asked(main, offline));
    let busy = "GitHub has had too many requests from this network. Try again in an hour.";
    assert!(screen.is_asked(main, busy));
    screen.answer(main, false);
    assert!(!screen.is_asked(main, "Couldn't Check for Updates"));
    assert_eq!(github.asked().len(), 3);
    assert!(screen.can_choose("Check for Updates…"));
}

fn check_from_command(screen: &mut Screen) {
    let main = screen.main;
    let mut actions = COMMANDS.iter().filter_map(|command| command.action());
    let check = actions.find(|action| action.name() == "purrdr::CheckForUpdates");
    screen.step(main, |window, cx| {
        window.dispatch_action(check.expect("檢查更新"), cx);
    });
}

#[gpui_kit::test]
fn a_failed_check_can_be_tried_again(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Linux, cx);
    let main = screen.main;
    let github = screen.computer.github.clone();
    let offline = "Can't reach GitHub. Make sure this computer is online, then try again.";
    github.is_offline(true);
    check_from_command(&mut screen);
    assert!(screen.shows(main, "Couldn't Check for Updates"));
    assert!(screen.shows(main, offline));
    github.is_offline(false);
    github.answers(403, "");
    screen.press("tab");
    strike(&mut screen, "enter");
    assert!(!screen.shows(main, offline));
    let busy = "GitHub has had too many requests from this network. Try again in an hour.";
    assert!(screen.shows(main, busy));
    screen.press("escape");
    assert!(!screen.is_asked(main, "Couldn't Check for Updates"));
    assert_eq!(github.asked().len(), 3);
}

#[gpui_kit::test]
fn an_offer_is_told_above_the_content_when_the_list_is_hidden(cx: &mut TestAppContext) {
    let mut screen = with_an_offer(cx);
    let main = screen.main;
    screen.click(main, "put-off-new-version");
    screen.click(main, "toggle-sidebar");
    check(&mut screen);
    assert_eq!(screen.times_read(main, "Chat"), 0);
    assert_eq!(screen.times_read(main, OFFER), 1);
    screen.click(main, "toggle-sidebar");
    assert_eq!(screen.times_read(main, "Chat"), 1);
    assert_eq!(screen.times_read(main, OFFER), 1);
}

#[gpui_kit::test]
fn an_offer_does_not_interrupt_writing_in_a_narrow_window(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let main = screen.main;
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    screen.click_label(main, "Refund retries, Idle, Studio Mac");
    screen.resize(500.);
    let input = screen
        .cx
        .update(|cx| purrdr_desktop::composer_input(&Viewer::Main, cx));
    let id = ("input", input.expect("有輸入框").entity_id());
    screen.click(main, id);
    type_text(&mut screen, "Ship ");
    screen
        .computer
        .github
        .publishes([FakeRelease::new("0.2.0")]);
    check(&mut screen);
    type_text(&mut screen, "it");
    let written = screen.look_up("Message Claude Code");
    assert_eq!(written.value(), Some("Ship it"));
    assert_eq!(screen.times_read(main, OFFER), 1);
    let offer = screen.find(main, "download-new-version").bounds();
    assert!(offer.top() > px(50.) && offer.bottom() < written.bounds().top());
    screen.click(main, "put-off-new-version");
    assert_eq!(screen.times_read(main, OFFER), 0);
}

#[gpui_kit::test]
fn the_result_waits_for_the_main_window(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let main = screen.main;
    let github = screen.computer.github.clone();
    github.is_silent(true);
    check(&mut screen);
    screen.press("cmd-w");
    assert!(!screen.cx.windows().contains(&main));
    screen.computer.wait(Duration::from_secs(60));
    screen.settle();
    screen.cx.update(reopen);
    screen.settle();
    let main = screen.cx.windows()[0];
    assert!(screen.is_asked(main, "Couldn't Check for Updates"));
}

#[gpui_kit::test]
fn everything_is_written_in_chinese_too(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let computer = Computer::new();
    let language = Action::ChooseLanguage(chinese);
    computer.open("en-US").apply(language);
    let notices = Notices::default();
    let mut screen = Screen::open_with(computer, System::Mac, notices, cx);
    let main = screen.main;
    let github = screen.computer.github.clone();
    screen.choose("檢查更新⋯");
    assert!(screen.is_asked(main, "已是最新版本"));
    assert!(screen.is_asked(main, "Purrdr 0.1.0 是目前最新的版本。"));
    screen.answer(main, true);
    github.publishes([FakeRelease::new("0.2.0")]);
    screen.choose("檢查更新⋯");
    assert_eq!(screen.times_read(main, "有新版 0.2.0"), 1);
    assert_eq!(screen.times_read(main, "你目前使用 0.1.0。"), 1);
    for name in ["更新內容", "稍後", "下載"] {
        assert!(screen.shows(main, name), "{name}");
    }
}

#[gpui_kit::test]
fn a_new_version_is_told_without_asking(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let github = computer.github.clone();
    github.publishes([FakeRelease::new("0.2.0")]);
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    assert_eq!(screen.times_read(main, OFFER), 1);
    screen.click(main, "put-off-new-version");
    screen.computer.wait(Duration::from_hours(25));
    screen.settle();
    assert_eq!(github.asked().len(), 2);
    assert_eq!(screen.times_read(main, OFFER), 0);
    github.publishes([FakeRelease::new("0.3.0")]);
    screen.computer.wait(Duration::from_hours(25));
    screen.settle();
    assert_eq!(screen.times_read(main, "Version 0.3.0 Is Available"), 1);
}

#[gpui_kit::test]
fn a_daily_check_that_finds_nothing_or_fails_stays_quiet(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    for is_offline in [false, true] {
        screen.computer.github.is_offline(is_offline);
        screen.computer.wait(Duration::from_hours(25));
        screen.settle();
        assert!(!screen.is_asked(main, "You're Up to Date"));
        assert!(!screen.is_asked(main, "Couldn't Check for Updates"));
    }
    assert_eq!(screen.computer.github.asked().len(), 3);
}
