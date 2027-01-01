use crate::support;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, Error, SIGN_IN_PAGE};
use support::{ADD_HOST, Screen, open_host_page, type_text};

const STUDIO: &str = "me@studio.example.ts.net";
const TITLE: &str = "Sign In to Tailscale";
const WAITING: &str = "Waiting for Tailscale Sign-In";
const UNFINISHED: &str = "Tailscale Sign-In Didn’t Finish";

fn reachable() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.ssh().leads_to(STUDIO, &computer.host);
    computer
}

fn joining(computer: Computer, asks: bool, cx: &mut TestAppContext) -> Screen<'_> {
    if asks {
        computer.ssh().asks_to_sign_in_to_tailscale();
    }
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    screen.click(main, "use-ssh");
    type_text(&mut screen, STUDIO);
    screen.press("enter");
    screen
}

fn added(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = joining(reachable(), false, cx);
    let main = screen.main;
    screen.click(main, "show-chats");
    if screen.has(main, "not-now") {
        screen.click(main, "not-now");
    }
    screen
}

const JUMP_HOST: &str = "If your SSH settings go through a jump host, the jump host may be the one asking. Sign in only if you trust these hosts.";

fn testing(cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = added(cx);
    let settings = open_host_page(&mut screen);
    screen.come_back(settings);
    screen.computer.ssh().asks_to_sign_in_to_tailscale();
    screen.click(settings, "test-connection");
    (screen, settings)
}

fn connects_again(screen: &mut Screen) {
    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.ssh().asks_to_sign_in_to_tailscale();
    screen.computer.host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
}

fn ends(screen: &mut Screen, result: Result<(), Error>) {
    screen.computer.ssh().tailscale_sign_in_ends(result);
    screen.settle();
}

fn opened(screen: &Screen) -> Option<String> {
    screen.cx.opened_url()
}

fn copied(screen: &mut Screen) -> Option<String> {
    let item = screen.cx.update(|cx| cx.read_from_clipboard());
    item.and_then(|item| item.text())
}

#[gpui_kit::test]
fn who_asks_is_shown_and_the_page_opens_only_when_pressed(cx: &mut TestAppContext) {
    let mut screen = joining(reachable(), true, cx);
    let main = screen.main;
    assert!(screen.shows(main, TITLE));
    let asking = screen.find(main, "host-asking").label().map(str::to_owned);
    assert_eq!(asking.as_deref(), Some(STUDIO));
    assert!(screen.shows(main, JUMP_HOST));
    let page = screen.find(main, "sign-in-page").label().map(str::to_owned);
    let told = format!("Tailscale sign-in page, {SIGN_IN_PAGE}");
    assert_eq!(page, Some(told));
    screen.press("enter");
    screen.press("space");
    assert_eq!(opened(&screen), None);

    screen.click(main, "copy-sign-in-page");
    assert_eq!(copied(&mut screen).as_deref(), Some(SIGN_IN_PAGE));
    assert_eq!(opened(&screen), None);

    screen.click(main, "open-sign-in-page");
    assert_eq!(opened(&screen).as_deref(), Some(SIGN_IN_PAGE));
    assert!(screen.shows(main, WAITING));
    assert!(screen.shows(main, JUMP_HOST));
    assert!(!screen.has(main, "sign-in-page"));
    ends(&mut screen, Ok(()));
    assert!(!screen.has(main, "host-asking"));
    assert!(screen.shows(main, "Host Added"));
}

#[gpui_kit::test]
fn the_page_can_be_opened_again_while_waiting(cx: &mut TestAppContext) {
    let mut screen = joining(reachable(), true, cx);
    let main = screen.main;
    screen.click(main, "open-sign-in-page");
    screen.cx.update(|cx| cx.open_url("about:blank"));
    screen.click(main, "open-sign-in-page");
    assert_eq!(opened(&screen).as_deref(), Some(SIGN_IN_PAGE));
    assert!(screen.shows(main, WAITING));
}

#[gpui_kit::test]
fn escape_gives_up(cx: &mut TestAppContext) {
    let mut screen = joining(reachable(), true, cx);
    let main = screen.main;
    screen.press("escape");
    assert!(!screen.has(main, "host-asking"));
    assert!(screen.shows(main, "Sign In to Tailscale First"));
    assert_eq!(opened(&screen), None);
}

#[gpui_kit::test]
fn the_buttons_are_reached_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = joining(reachable(), true, cx);
    let main = screen.main;
    let buttons = ["cancel-sign-in", "copy-sign-in-page", "open-sign-in-page"];
    for button in buttons {
        screen.press("tab");
        assert_eq!(screen.find(main, button).focused(), Some(true), "{button}");
    }
    support::strike(&mut screen, "space");
    assert_eq!(opened(&screen).as_deref(), Some(SIGN_IN_PAGE));
}

#[gpui_kit::test]
fn a_test_asks_over_the_settings_and_goes_on(cx: &mut TestAppContext) {
    let (mut screen, settings) = testing(cx);
    let main = screen.main;
    assert!(!screen.has(main, "host-asking"));
    let asking = screen.find(settings, "host-asking");
    let asking = asking.label().map(str::to_owned);
    assert_eq!(asking, Some(format!("Host, {STUDIO}")));
    screen.click(settings, "open-sign-in-page");
    ends(&mut screen, Ok(()));
    assert!(!screen.has(settings, "host-asking"));
    assert!(screen.times_read(settings, "Everything Works") > 0);
}

#[gpui_kit::test]
fn closing_the_settings_moves_the_question_to_the_main_window(cx: &mut TestAppContext) {
    let mut screen = added(cx);
    let settings = open_host_page(&mut screen);
    screen.come_back(settings);
    connects_again(&mut screen);
    assert!(screen.has(settings, "host-asking"));
    screen.step(settings, |window, _| window.remove_window());
    screen.settle();
    let main = screen.main;
    assert!(screen.has(main, "host-asking"));
}

#[gpui_kit::test]
fn a_sign_in_that_took_too_long_can_be_tried_again(cx: &mut TestAppContext) {
    let mut screen = added(cx);
    let main = screen.main;
    connects_again(&mut screen);
    screen.click(main, "open-sign-in-page");
    ends(&mut screen, Err(Error::TailscaleSignInTimedOut));
    assert!(screen.is_asked(main, UNFINISHED));
    screen.answer(main, true);
    assert!(screen.shows(main, TITLE));
    screen.click(main, "open-sign-in-page");
    ends(&mut screen, Err(Error::TailscaleSignInTimedOut));
    screen.answer(main, false);
    assert!(!screen.is_asked(main, UNFINISHED));
    assert!(!screen.has(main, "host-asking"));
}

#[gpui_kit::test]
fn it_is_told_in_traditional_chinese(cx: &mut TestAppContext) {
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    let computer = reachable();
    computer.open("en-US").apply(chinese);
    let mut screen = joining(computer, true, cx);
    let main = screen.main;
    assert!(screen.shows(main, "登入 Tailscale"));
    assert!(screen.shows(
        main,
        "這台主機要求你重新登入 Tailscale。登入後 Purrdr 會自動繼續。"
    ));
    screen.click(main, "open-sign-in-page");
    assert!(screen.shows(main, "等你登入 Tailscale"));
}
