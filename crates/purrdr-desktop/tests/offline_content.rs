use crate::support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::{QuitAskedBy, QuitRequests, System};
use purrdr_desktop_core::Viewer;
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage};
use support::{Notices, Screen, TrayArea, add_host, drawn, type_text};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const REPLY: &str = "Claude Code: Retries work now.";
const LONG_ENOUGH_TO_KEEP: u64 = 6;

fn with_two_chats(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    with_two_chats_beside(TrayArea::default(), system, cx)
}

fn with_two_chats_beside(tray: TrayArea, system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_beside(tray, Computer::new(), system, Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a1", "Retries work now.")]);
    host.writes("t2", [FakeMessage::agent("b1", "Notes are ready.")]);
    host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, CHAT);
    wait(&mut screen, LONG_ENOUGH_TO_KEEP);
    screen
}

fn wait(screen: &mut Screen, seconds: u64) {
    screen.computer.wait(Duration::from_secs(seconds));
    screen.settle();
}

fn goes_offline(screen: &mut Screen) {
    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
}

fn banner(screen: &mut Screen) -> Option<String> {
    let main = screen.main;
    screen.has(main, "conversation-banner").then(|| {
        let banner = screen.find(main, "conversation-banner");
        banner.label().unwrap_or_default().to_owned()
    })
}

fn open_general(screen: &mut Screen) -> AnyWindowHandle {
    screen.press(match screen.system {
        System::Mac => "cmd-,",
        System::Windows | System::Linux => "ctrl-,",
    });
    screen.other_window().expect("設定視窗")
}

fn told(screen: &mut Screen, window: AnyWindowHandle, start: &str) -> bool {
    let read = screen.read_by_screen_reader(window);
    read.iter().any(|text| text.starts_with(start))
}

#[gpui_kit::test]
fn the_banner_says_since_when_the_copy_is_and_can_try_again(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::CURRENT, cx);
    let main = screen.main;
    assert_eq!(banner(&mut screen), None);
    goes_offline(&mut screen);
    assert!(screen.shows(main, REPLY));
    let told = banner(&mut screen).expect("離線內容的橫條");
    assert!(told.starts_with("Offline Copy. Read "), "{told}");
    assert!(screen.is_filled(main, "retry-chat-host"));
    screen.computer.host.comes_back();
    screen.click(main, "retry-chat-host");
    screen.settle();
    assert_eq!(banner(&mut screen).as_deref(), Some("Up to Date"));
    wait(&mut screen, 3);
    assert_eq!(banner(&mut screen), None);
}

#[gpui_kit::test]
fn a_chat_that_was_never_opened_says_there_is_no_copy(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::CURRENT, cx);
    let main = screen.main;
    goes_offline(&mut screen);
    let listed = screen.read_by_screen_reader(main);
    let other = listed.iter().find(|text| text.starts_with("Release notes"));
    let other = other.expect("另一個聊天").clone();
    screen.click_label(main, &other);
    screen.settle();
    assert!(screen.shows(
        main,
        "The Host Is Offline and This Chat Has No Offline Copy"
    ));
    assert_eq!(banner(&mut screen), None);
    assert!(screen.has(main, "retry-chat-host"));
    assert!(!screen.has(main, "open-settings"));
}

fn tells_space_used(screen: &mut Screen, settings: AnyWindowHandle) -> bool {
    let read = screen.read_by_screen_reader(settings);
    let mut used = read
        .iter()
        .filter_map(|line| line.strip_suffix(" of 32 MB · 1 chat"));
    used.any(|used| used.ends_with(" bytes") || used.ends_with(" KB"))
}

#[gpui_kit::test]
fn the_space_used_is_told_and_can_be_cleared(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::Windows, cx);
    let settings = open_general(&mut screen);
    assert!(tells_space_used(&mut screen, settings));
    screen.click(settings, "clear-offline");
    assert!(screen.is_asked(settings, "Clear Offline Content?"));
    screen.answer(settings, false);
    assert!(tells_space_used(&mut screen, settings));
    screen.click(settings, "clear-offline");
    screen.answer(settings, true);
    screen.settle();
    assert!(screen.shows(settings, "Nothing yet"));
    assert!(told(&mut screen, settings, "Offline content cleared. "));
    let main = screen.main;
    assert!(screen.shows(main, REPLY));
}

#[gpui_kit::test]
fn turning_it_off_asks_first_and_the_chat_says_where_to_turn_it_on(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::Windows, cx);
    let main = screen.main;
    let settings = open_general(&mut screen);
    screen.click(settings, "keep-offline");
    assert!(screen.is_asked(settings, "Turn Off Offline Content?"));
    screen.answer(settings, false);
    assert!(screen.saved().state().offline_content.is_on);
    screen.click(settings, "keep-offline");
    screen.answer(settings, true);
    screen.settle();
    assert!(!screen.saved().state().offline_content.is_on);
    screen.step(settings, |window, _| window.remove_window());
    goes_offline(&mut screen);
    let listed = screen.read_by_screen_reader(main);
    let other = listed.iter().find(|text| text.starts_with("Release notes"));
    let other = other.expect("另一個聊天").clone();
    screen.click_label(main, &other);
    screen.settle();
    assert!(screen.shows(main, "The Host Is Offline"));
    screen.click(main, "open-settings");
    screen.settle();
    let settings = screen.other_window().expect("設定視窗");
    screen.find(settings, "keep-offline");
}

fn says_later(screen: &mut Screen) {
    let input = screen
        .cx
        .update(|cx| purrdr_desktop::composer_input(&Viewer::Main, cx));
    let id = ("input", input.expect("輸入框").entity_id());
    let main = screen.main;
    screen.click(main, id);
    type_text(screen, "Later");
    screen.press("enter");
}

fn turns_off(screen: &mut Screen) {
    let settings = open_general(screen);
    screen.click(settings, "keep-offline");
    screen.answer(settings, true);
    screen.settle();
    let told =
        "Messages waiting to send are kept in memory only and are lost when you quit Purrdr.";
    assert!(screen.shows(settings, told));
    screen.step(settings, |window, _| window.remove_window());
}

fn quits_from_the_tray(screen: &mut Screen) {
    let quit = screen.tray.choice("Quit Purrdr");
    screen.tray.pick(quit);
    screen.settle();
}

#[gpui_kit::test]
fn quitting_asks_first_when_messages_would_be_lost(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::Windows, cx);
    let main = screen.main;
    turns_off(&mut screen);
    goes_offline(&mut screen);
    says_later(&mut screen);
    assert!(screen.shows(main, "Queued · Lost when you quit Purrdr"));
    quits_from_the_tray(&mut screen);
    assert!(screen.is_asked(main, "1 Message Hasn’t Been Sent"));
    screen.answer(main, false);
    assert!(screen.tray.look().is_some());
    quits_from_the_tray(&mut screen);
    screen.answer(main, true);
    assert!(screen.tray.look().is_none());
}

fn waits_in_memory_only(cx: &mut TestAppContext) -> (Screen<'_>, QuitRequests) {
    let mut screen = with_two_chats(System::Mac, cx);
    let requests = screen.cx.update(QuitRequests::new);
    turns_off(&mut screen);
    goes_offline(&mut screen);
    says_later(&mut screen);
    (screen, requests)
}

#[gpui_kit::test]
fn quitting_from_the_dock_asks_first(cx: &mut TestAppContext) {
    let (mut screen, requests) = waits_in_memory_only(cx);
    let main = screen.main;
    assert!(!requests.may_quit(QuitAskedBy::Person));
    screen.settle();
    assert!(screen.is_asked(main, "1 Message Hasn’t Been Sent"));
    screen.answer(main, false);
    assert!(screen.shows(main, "Queued · Lost when you quit Purrdr"));
    assert!(!requests.may_quit(QuitAskedBy::Person));
    screen.settle();
    screen.answer(main, true);
    assert!(requests.may_quit(QuitAskedBy::Person));
}

#[gpui_kit::test]
fn quitting_from_the_dock_asks_after_every_window_is_closed(cx: &mut TestAppContext) {
    let (mut screen, requests) = waits_in_memory_only(cx);
    let main = screen.main;
    screen.step(main, |window, _| window.remove_window());
    assert!(!requests.may_quit(QuitAskedBy::Person));
    screen.settle();
    let main = screen.cx.windows()[0];
    assert!(screen.is_asked(main, "1 Message Hasn’t Been Sent"));
}

#[gpui_kit::test]
fn signing_out_does_not_wait_for_an_answer(cx: &mut TestAppContext) {
    let (mut screen, requests) = waits_in_memory_only(cx);
    let main = screen.main;
    assert!(requests.may_quit(QuitAskedBy::System));
    screen.settle();
    assert!(!screen.is_asked(main, "1 Message Hasn’t Been Sent"));
}

#[gpui_kit::test]
fn quitting_from_the_dock_does_not_ask_when_nothing_is_lost(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::Mac, cx);
    let requests = screen.cx.update(QuitRequests::new);
    goes_offline(&mut screen);
    says_later(&mut screen);
    let main = screen.main;
    assert!(requests.may_quit(QuitAskedBy::Person));
    screen.settle();
    assert!(!screen.is_asked(main, "1 Message Hasn’t Been Sent"));
}

#[gpui_kit::test]
fn quitting_asks_in_the_main_window_when_about_is_in_front(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::Mac, cx);
    let main = screen.main;
    turns_off(&mut screen);
    goes_offline(&mut screen);
    says_later(&mut screen);
    screen.choose("About Purrdr");
    let about = screen.other_window().expect("「關於」已開啟");
    screen.come_back(about);
    screen.choose("Quit Purrdr");
    let front = screen.cx.update(|cx| cx.active_window());
    assert_eq!(front, Some(main));
    assert!(screen.is_asked(main, "1 Message Hasn’t Been Sent"));
    screen.answer(main, false);
}

#[gpui_kit::test]
fn quitting_does_not_ask_in_a_window_that_is_closed(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::Windows, cx);
    let main = screen.main;
    turns_off(&mut screen);
    goes_offline(&mut screen);
    says_later(&mut screen);
    let settings = open_general(&mut screen);
    screen.come_back(settings);
    screen.step(settings, |window, _| window.remove_window());
    assert!(!screen.is_open(settings));
    quits_from_the_tray(&mut screen);
    assert!(screen.is_asked(main, "1 Message Hasn’t Been Sent"));
    screen.answer(main, false);
}

#[gpui_kit::test]
fn clearing_says_that_unsent_messages_are_kept(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::Windows, cx);
    goes_offline(&mut screen);
    says_later(&mut screen);
    let settings = open_general(&mut screen);
    screen.click(settings, "clear-offline");
    let told = "The offline copies of 1 chat are deleted from this computer. Chats on your hosts aren’t affected, and you can read them again once connected. Your unsent message is kept.";
    assert!(screen.is_asked(settings, told));
}

#[gpui_kit::test]
fn images_and_attachments_are_not_kept_and_load_after_reconnecting(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::CURRENT, cx);
    let host = screen.computer.host.clone();
    host.files().has("/tmp/sheet.png", drawn(400, 200));
    host.files().has("/work/photo.heic", "a picture");
    host.files().has("/work/chart.png", drawn(400, 200));
    let uploads = [("image", "/tmp/sheet.png")];
    host.writes(
        "t2",
        [
            FakeMessage::user("u1", "Fix it like this").uploads(1, &uploads),
            FakeMessage::agent(
                "b2",
                "![Sales chart](/work/chart.png)\n\n![Team photo](/work/photo.heic)",
            ),
        ],
    );
    screen.settle();
    let main = screen.main;
    let loaded = ["Image: sheet.png", "Image: Sales chart"];
    let not_kept = [
        "Image, Not available offline",
        "Sales chart, Not available offline",
        "Team photo, Not available offline",
    ];
    screen.click_label(main, "Release notes, Idle, Studio Mac");
    wait(&mut screen, LONG_ENOUGH_TO_KEEP);
    assert!(loaded.iter().all(|label| screen.shows(main, label)));

    screen.computer.host.goes_offline();
    screen.step(main, |window, _| window.remove_window());
    let Screen { cx, computer, .. } = screen;
    let mut screen = Screen::open_on(computer, cx);
    screen.resize(1080.);
    wait(&mut screen, 20);
    let main = screen.main;
    assert!(screen.shows(main, "You: Fix it like this"));
    for label in not_kept {
        assert!(screen.shows(main, label), "{label}");
    }
    assert!(!loaded.iter().any(|label| screen.shows(main, label)));

    screen.computer.host.comes_back();
    screen.click(main, "retry-chat-host");
    screen.settle();
    for label in loaded {
        assert!(screen.shows(main, label), "{label}");
    }
    assert!(!not_kept.iter().any(|label| screen.shows(main, label)));
}

#[gpui_kit::test]
fn turning_it_off_with_only_a_queued_message_asks_first(cx: &mut TestAppContext) {
    let mut screen = with_two_chats(System::Windows, cx);
    goes_offline(&mut screen);
    says_later(&mut screen);
    let settings = open_general(&mut screen);
    screen.click(settings, "clear-offline");
    screen.answer(settings, true);
    screen.settle();
    assert!(screen.shows(settings, "Nothing yet"));
    screen.click(settings, "keep-offline");
    assert!(screen.is_asked(settings, "Turn Off Offline Content?"));
    screen.answer(settings, false);
    assert!(screen.saved().state().offline_content.is_on);
}

const UNSENT: &str = "1 Message Hasn’t Been Sent";

fn with_a_message_to_lose(tray: TrayArea, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = with_two_chats_beside(tray, System::Windows, cx);
    turns_off(&mut screen);
    goes_offline(&mut screen);
    says_later(&mut screen);
    screen
}

#[gpui_kit::test]
fn closing_the_window_that_asks_counts_as_not_quitting(cx: &mut TestAppContext) {
    let mut screen = with_a_message_to_lose(TrayArea::default(), cx);
    let main = screen.main;
    quits_from_the_tray(&mut screen);
    assert!(screen.is_asked(main, UNSENT));
    screen.step(main, |window, _| window.remove_window());
    screen.settle();
    assert!(screen.cx.windows().is_empty());
    assert!(screen.tray.look().is_some());
    quits_from_the_tray(&mut screen);
    let main = screen.cx.windows()[0];
    assert!(screen.is_asked(main, UNSENT));
    screen.answer(main, true);
    assert!(screen.tray.look().is_none());
}

#[gpui_kit::test]
fn without_a_tray_closing_the_window_that_asks_asks_again(cx: &mut TestAppContext) {
    let mut screen = with_a_message_to_lose(TrayArea::missing(), cx);
    let mut asking = screen.main;
    screen.step(asking, |window, _| window.remove_window());
    for _ in 0..2 {
        screen.settle();
        let windows = screen.cx.windows();
        assert_eq!(windows.len(), 1);
        assert_ne!(windows[0], asking);
        asking = windows[0];
        assert!(screen.is_asked(asking, UNSENT));
        screen.step(asking, |window, _| window.remove_window());
    }
    screen.settle();
    asking = screen.cx.windows()[0];
    screen.answer(asking, true);
    assert!(screen.tray.look().is_none());
}

#[gpui_kit::test]
fn without_a_tray_closing_settings_that_ask_brings_the_main_window_back(cx: &mut TestAppContext) {
    let mut screen = with_a_message_to_lose(TrayArea::missing(), cx);
    let settings = open_general(&mut screen);
    let main = screen.main;
    screen.step(main, |window, _| window.remove_window());
    screen.settle();
    assert!(screen.is_asked(settings, UNSENT));
    screen.step(settings, |window, _| window.remove_window());
    screen.settle();
    let main = screen.cx.windows()[0];
    assert!(screen.is_asked(main, UNSENT));
}

#[gpui_kit::test]
fn without_a_tray_purrdr_does_not_stay_behind_the_last_window(cx: &mut TestAppContext) {
    let mut screen = with_a_message_to_lose(TrayArea::missing(), cx);
    let settings = open_general(&mut screen);
    let main = screen.main;
    screen.step(main, |window, _| window.remove_window());
    screen.settle();
    screen.answer(settings, false);
    screen.step(settings, |window, _| window.remove_window());
    screen.settle();
    let main = screen.cx.windows()[0];
    assert!(screen.is_asked(main, UNSENT));
}
