mod support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_testing::{FakeChat, FakeHost, FakeMessage};
use support::{Screen, add_host, open_tall_hosts};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const REPLY: &str = "Claude Code: Retries work now.";
const LONGER_THAN_THE_HOST_MAY_TAKE: u64 = 25;

fn with_a_chat(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a1", "Retries work now.")]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, CHAT);
    screen
}

fn wait(screen: &mut Screen, seconds: u64) {
    screen.computer.wait(Duration::from_secs(seconds));
    screen.settle();
}

fn is_silent(host: &FakeHost) {
    host.holds("agents.list");
    host.holds("conversation.open");
}

fn answers(screen: &mut Screen) {
    screen.computer.host.answers_again("agents.list");
    screen.computer.host.answers_again("conversation.open");
    screen.settle();
}

fn told_of(screen: &mut Screen, window: AnyWindowHandle, start: &str) -> Option<String> {
    let read = screen.read_by_screen_reader(window);
    read.into_iter().find(|text| text.starts_with(start))
}

#[gpui_kit::test]
fn each_system_has_its_keys_to_reload(cx: &mut TestAppContext) {
    let keys: &[&str] = if cfg!(target_os = "macos") {
        &["cmd-r"]
    } else {
        &["f5", "ctrl-r"]
    };
    let mut screen = with_a_chat(System::CURRENT, cx);
    let host = screen.computer.host.clone();
    for key in keys {
        let (listed, read) = (host.times_listed(), host.times_read());
        screen.press(key);
        screen.settle();
        assert!(host.times_listed() > listed, "{key}");
        assert!(host.times_read() > read, "{key}");
    }
    let main = screen.main;
    assert!(screen.shows(main, REPLY));
    assert!(!screen.has(main, "conversation-banner"));
}

#[gpui_kit::test]
fn progress_is_shown_after_a_second_where_there_is_room(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(System::Mac, cx);
    let main = screen.main;
    is_silent(&screen.computer.host);
    screen.choose("Reload");
    screen.settle();
    assert!(screen.has(main, "chat-place"));
    assert!(!screen.has(main, "reloading"));
    wait(&mut screen, 1);
    assert!(screen.has(main, "reloading"));
    let place = screen.find(main, "chat-reloading");
    assert_eq!(place.label(), Some("Reloading…"));
    assert!(screen.shows(main, REPLY));
    assert!(screen.can_choose("Reload"));
    answers(&mut screen);
    assert!(!screen.has(main, "reloading"));
    assert!(screen.has(main, "chat-place"));
}

#[gpui_kit::test]
fn what_could_not_be_updated_is_told_and_can_be_tried_again(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(System::Windows, cx);
    let main = screen.main;
    is_silent(&screen.computer.host);
    screen.click(main, "menu");
    screen.pick(main, "Reload");
    screen.settle();
    wait(&mut screen, LONGER_THAN_THE_HOST_MAY_TAKE);
    let banner = told_of(&mut screen, main, "Couldn't Update the Chat");
    let banner = banner.expect("對話沒有更新的橫條");
    assert!(banner.contains("Showing what was read "), "{banner}");
    assert!(screen.shows(main, "Couldn't update Studio Mac chats"));
    assert!(screen.shows(main, REPLY));
    assert!(!screen.has(main, "reloading"));

    for (button, kind, times) in [
        ("reload-conversation", "conversation.open", 1),
        ("reload-chats", "agents.list", 2),
    ] {
        let asked = screen.computer.asked();
        screen.click(main, button);
        screen.settle();
        assert_eq!(
            screen.computer.asked()[kind],
            asked[kind] + times,
            "{button}"
        );
    }
    answers(&mut screen);
    assert_eq!(told_of(&mut screen, main, "Couldn't Update the Chat"), None);
    assert!(!screen.shows(main, "Couldn't update Studio Mac chats"));
}

#[gpui_kit::test]
fn the_list_of_hosts_says_which_one_could_not_be_read(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_tall_hosts(&mut screen);
    screen.step(settings, |window, _| window.activate_window());
    let key = if cfg!(target_os = "macos") {
        "cmd-r"
    } else {
        "f5"
    };
    screen.computer.host.holds("agents.list");
    screen.press(key);
    screen.settle();
    assert!(!screen.has(settings, "reloading"));
    wait(&mut screen, 1);
    assert!(screen.has(settings, "reloading"));
    wait(&mut screen, LONGER_THAN_THE_HOST_MAY_TAKE);
    assert!(!screen.has(settings, "reloading"));
    assert!(screen.shows(settings, "Couldn't Read the Status of Studio Mac"));
    let why = told_of(&mut screen, settings, "Studio Mac is connected but didn't");
    assert!(why.is_some_and(|why| why.contains("so this shows its status from ")));

    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    screen.computer.host.answers_again("agents.list");
    screen.click(settings, "reload-hosts");
    screen.settle();
    assert!(screen.shows(settings, "Couldn't connect to Studio Mac."));
    screen.computer.host.comes_back();
    screen.click(settings, "reload-hosts");
    screen.settle();
    assert!(!screen.has(settings, "reload-hosts"));
}

#[gpui_kit::test]
fn nothing_can_be_reloaded_on_a_page_without_hosts(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(System::Mac, cx);
    assert!(screen.can_choose("Reload"));
    screen.press("cmd-,");
    let settings = screen.other_window().expect("設定視窗");
    screen.step(settings, |window, _| window.activate_window());
    assert!(!screen.can_choose("Reload"));
    screen.click(settings, "category-hosts");
    assert!(screen.can_choose("Reload"));
}
