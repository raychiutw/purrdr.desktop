use crate::support;

use std::time::{Duration, Instant};

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, KeyUpEvent, Keystroke, PlatformInput, TestAppContext,
    VisualTestContext, Window,
};
use purrdr_desktop::{System, TrayPresence, reopen};
use purrdr_desktop_testing::{Computer, FakeChat, Timers, approval};
use support::{Notices, Screen, TrayArea, add_host};

fn has_quit(screen: &Screen) -> bool {
    screen.tray.look().is_none()
}

fn remove(screen: &mut Screen, window: AnyWindowHandle) {
    screen.step(window, |window, _| window.remove_window());
}

fn open_in(tray: TrayArea, cx: &mut TestAppContext) -> Screen<'_> {
    Screen::open_beside(tray, Computer::new(), System::Linux, Notices::default(), cx)
}

fn open_notifications(screen: &mut Screen) -> AnyWindowHandle {
    screen.press(match screen.system {
        System::Mac => "cmd-,",
        System::Windows | System::Linux => "ctrl-,",
    });
    let settings = screen.other_window().expect("設定視窗已開啟");
    screen.click(settings, "category-notifications");
    settings
}

#[gpui_kit::test]
fn quitting_from_the_tray_takes_the_icon_away_at_once(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Windows, cx);
    let quit = screen.tray.choice("Quit Purrdr");
    screen.tray.pick(quit);
    screen.settle();
    assert!(has_quit(&screen));
}

fn waits_for_me(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    add_host(&mut screen, "Studio Mac");
    let chat = FakeChat::new("t1", "Refund retries").status("working");
    screen.computer.host.shows([chat]);
    screen.settle();
    let settings = open_notifications(&mut screen);
    screen.click(settings, "notify");
    remove(&mut screen, settings);
    let main = screen.main;
    remove(&mut screen, main);
    asks_me(&mut screen, "a");
    assert_eq!(screen.notices.shown().len(), 1);
    assert_eq!(screen.notices.times_all_withdrawn(), 0);
    screen
}

fn asks_me(screen: &mut Screen, id: &str) {
    let request = approval(id, "t1", "command", "ls");
    screen.computer.host.agent_requests().opens(request);
    screen.settle();
}

#[gpui_kit::test]
fn quitting_takes_every_notification_away_and_shows_no_more(cx: &mut TestAppContext) {
    let mut screen = waits_for_me(System::Windows, cx);
    let quit = screen.tray.choice("Quit Purrdr");
    screen.tray.pick(quit);
    screen.settle();
    asks_me(&mut screen, "b");
    assert_eq!(screen.notices.shown().len(), 1);
    screen.cx.update(|cx| cx.shutdown());
    assert_eq!(screen.notices.times_all_withdrawn(), 1);
    assert_eq!(screen.notices.shown().len(), 1);
}

#[gpui_kit::test]
fn the_system_quitting_purrdr_takes_every_notification_away(cx: &mut TestAppContext) {
    let screen = waits_for_me(System::Mac, cx);
    screen.cx.update(|cx| cx.shutdown());
    assert_eq!(screen.notices.times_all_withdrawn(), 1);
}

#[gpui_kit::test]
fn notifications_that_cannot_be_taken_away_do_not_hold_up_quitting(cx: &mut TestAppContext) {
    let screen = waits_for_me(System::Linux, cx);
    screen.notices.never_withdraws();
    let started = Instant::now();
    screen.cx.update(|cx| cx.shutdown());
    assert_eq!(screen.notices.times_all_withdrawn(), 1);
    assert!(started.elapsed() < Duration::from_secs(3));
}

fn keeps_running_and_telling_me(system: System, cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let chat = FakeChat::new("t1", "Refund retries").status("working");
    screen.computer.host.shows([chat]);
    screen.settle();
    let settings = open_notifications(&mut screen);
    screen.click(settings, "notify");
    remove(&mut screen, settings);
    let main = screen.main;
    remove(&mut screen, main);
    assert!(screen.cx.windows().is_empty());
    assert!(!has_quit(&screen));

    let request = approval("a", "t1", "command", "ls");
    screen.computer.host.agent_requests().opens(request);
    screen.settle();
    let told = screen.notices.shown();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].title, "Refund retries");
    assert!(screen.tray.has_dot());
}

#[gpui_kit::test]
fn windows_keeps_running_without_its_main_window(cx: &mut TestAppContext) {
    keeps_running_and_telling_me(System::Windows, cx);
}

#[gpui_kit::test]
fn linux_keeps_running_without_its_main_window(cx: &mut TestAppContext) {
    keeps_running_and_telling_me(System::Linux, cx);
}

#[gpui_kit::test]
fn closing_quits_where_there_is_no_tray(cx: &mut TestAppContext) {
    let mut screen = open_in(TrayArea::missing(), cx);
    let main = screen.main;
    remove(&mut screen, main);
    assert!(has_quit(&screen));
}

#[gpui_kit::test]
fn purrdr_waits_to_hear_about_the_tray_before_it_quits(cx: &mut TestAppContext) {
    let mut screen = open_in(TrayArea::unknown(), cx);
    let main = screen.main;
    remove(&mut screen, main);
    assert!(!has_quit(&screen));
    screen.tray.becomes(TrayPresence::Missing);
    screen.settle();
    assert!(has_quit(&screen));
    assert!(screen.cx.windows().is_empty());
}

#[gpui_kit::test]
fn a_tray_found_after_closing_keeps_purrdr_running(cx: &mut TestAppContext) {
    let mut screen = open_in(TrayArea::unknown(), cx);
    let main = screen.main;
    remove(&mut screen, main);
    screen.tray.becomes(TrayPresence::There);
    screen.settle();
    assert!(!has_quit(&screen));
    assert!(screen.cx.windows().is_empty());
}

#[gpui_kit::test]
fn losing_the_tray_brings_the_main_window_back(cx: &mut TestAppContext) {
    let mut screen = open_in(TrayArea::default(), cx);
    let main = screen.main;
    remove(&mut screen, main);
    screen.tray.becomes(TrayPresence::Missing);
    screen.settle();
    assert_eq!(screen.cx.windows().len(), 1);
    assert!(!has_quit(&screen));
}

#[gpui_kit::test]
fn losing_the_tray_leaves_an_open_main_window_alone(cx: &mut TestAppContext) {
    let mut screen = open_in(TrayArea::default(), cx);
    screen.tray.becomes(TrayPresence::Missing);
    screen.settle();
    assert_eq!(screen.cx.windows(), [screen.main]);
    assert!(!has_quit(&screen));
}

#[gpui_kit::test]
fn nothing_comes_back_while_purrdr_quits(cx: &mut TestAppContext) {
    let mut screen = open_in(TrayArea::default(), cx);
    let main = screen.main;
    remove(&mut screen, main);
    let quit = screen.tray.choice("Quit Purrdr");
    screen.tray.pick(quit);
    screen.tray.becomes(TrayPresence::Missing);
    screen.settle();
    assert!(has_quit(&screen));
    assert!(screen.cx.windows().is_empty());
}

#[gpui_kit::test]
fn a_mac_keeps_running_with_its_icon_hidden(cx: &mut TestAppContext) {
    let tray = TrayArea::missing();
    let (computer, notices) = (Computer::new(), Notices::default());
    let mut screen = Screen::open_beside(tray, computer, System::Mac, notices, cx);
    let main = screen.main;
    remove(&mut screen, main);
    screen.tray.ask_again();
    screen.settle();
    assert!(!has_quit(&screen));
    assert!(screen.cx.windows().is_empty());
    screen.cx.update(reopen);
    screen.settle();
    assert_eq!(screen.cx.windows().len(), 1);
}

const TITLE: &str = "Purrdr Is Still Running";
const HOW_TO_QUIT: &str = "Purrdr stays in the system tray after you close the window. To quit, right-click the Purrdr icon in the system tray and choose Quit Purrdr.";
const WHERE_THE_ICON_IS: &str =
    "If you don’t see the icon, click ^ on the taskbar, then drag the icon onto the taskbar.";

fn close_main(screen: &mut Screen) {
    let main = screen.main;
    let has_agreed = VisualTestContext::from_window(main, screen.cx).simulate_close();
    if has_agreed {
        remove(screen, main);
    }
    screen.settle();
}

fn is_open(screen: &Screen) -> bool {
    screen.cx.windows().contains(&screen.main)
}

fn is_told_once(system: System, says_where: bool, cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(system, cx);
    close_main(&mut screen);
    assert!(is_open(&screen));
    let main = screen.main;
    assert_eq!(screen.times_read(main, TITLE), 1);
    assert_eq!(screen.times_read(main, HOW_TO_QUIT), 1);
    assert_eq!(screen.shows(main, WHERE_THE_ICON_IS), says_where);
    screen.click(main, "ok");
    assert!(!is_open(&screen));
    assert!(!has_quit(&screen));

    screen.cx.update(reopen);
    screen.settle();
    screen.main = screen.cx.windows()[0];
    close_main(&mut screen);
    assert!(!is_open(&screen));

    let Screen { cx, computer, .. } = screen;
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    close_main(&mut screen);
    assert!(!is_open(&screen));
}

#[gpui_kit::test]
fn windows_is_told_once_how_to_quit_and_where_the_icon_is(cx: &mut TestAppContext) {
    is_told_once(System::Windows, true, cx);
}

#[gpui_kit::test]
fn linux_is_told_once_how_to_quit(cx: &mut TestAppContext) {
    is_told_once(System::Linux, false, cx);
}

#[gpui_kit::test]
fn the_keyboard_closes_and_puts_the_words_away(cx: &mut TestAppContext) {
    for key in ["enter", "escape", "ctrl-shift-w"] {
        let mut screen = Screen::open_as(System::Windows, cx);
        screen.press("ctrl-shift-w");
        let main = screen.main;
        assert!(screen.shows(main, TITLE), "{key}");
        screen.press(key);
        let let_go = PlatformInput::KeyUp(KeyUpEvent {
            keystroke: Keystroke::parse(key).expect("按鍵"),
        });
        let dispatch = |_, window: &mut Window, cx: &mut App| window.dispatch_event(let_go, cx);
        screen.cx.update_window(main, dispatch).ok();
        screen.settle();
        assert!(!is_open(&screen), "{key}");
        assert!(!has_quit(&screen), "{key}");
    }
}

#[gpui_kit::test]
fn nothing_is_promised_without_a_tray(cx: &mut TestAppContext) {
    for tray in [TrayArea::missing(), TrayArea::unknown()] {
        let mut screen = open_in(tray, cx);
        close_main(&mut screen);
        assert!(!is_open(&screen));
        assert!(!screen.saved().state().knows_about_tray);
    }
}

#[gpui_kit::test]
fn a_mac_closes_without_a_word(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    close_main(&mut screen);
    assert!(!is_open(&screen));
    assert!(!has_quit(&screen));
}

const NO_TRAY: &str = "This Desktop Has No System Tray";
const CLOSING_QUITS: &str = "Closing the main window quits Purrdr, and notifications stop. To keep getting them, minimize the window instead of closing it.";

#[gpui_kit::test]
fn the_notifications_page_says_why_closing_quits(cx: &mut TestAppContext) {
    let mut screen = open_in(TrayArea::unknown(), cx);
    let settings = open_notifications(&mut screen);
    assert!(!screen.shows(settings, NO_TRAY));
    screen.tray.becomes(TrayPresence::Missing);
    screen.settle();
    assert_eq!(screen.times_read(settings, NO_TRAY), 1);
    assert_eq!(screen.times_read(settings, CLOSING_QUITS), 1);
    screen.tray.becomes(TrayPresence::There);
    screen.settle();
    assert!(!screen.shows(settings, NO_TRAY));
}

#[gpui_kit::test]
fn a_mac_with_its_icon_hidden_is_not_told_about_a_tray(cx: &mut TestAppContext) {
    let (tray, computer) = (TrayArea::missing(), Computer::new());
    let mut screen = Screen::open_beside(tray, computer, System::Mac, Notices::default(), cx);
    let settings = open_notifications(&mut screen);
    assert!(!screen.shows(settings, NO_TRAY));
}

#[gpui_kit::test]
fn closing_on_windows_lets_the_terminal_go_and_remembers_the_place(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Windows, cx);
    screen.resize(900.);
    add_host(&mut screen, "Studio Mac");
    screen
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Refund retries, Idle, Studio Mac");
    screen.click(main, "show-terminal");
    let host = screen.computer.host.clone();
    let terminal = host.terminal();
    assert!(terminal.is_open());
    close_main(&mut screen);
    assert!(terminal.is_open());
    screen.click(main, "ok");
    assert!(!terminal.is_open());
    assert!(!has_quit(&screen));
    let saved = screen.saved();
    let window = saved.state().window.as_ref().expect("記住位置");
    assert_eq!(window.area.width, 900.);
}

#[gpui_kit::test]
fn the_words_count_as_read_only_once_the_window_closes(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Linux, cx);
    close_main(&mut screen);
    assert!(is_open(&screen));
    assert!(!screen.saved().state().knows_about_tray);
    close_main(&mut screen);
    assert!(!is_open(&screen));
    assert!(screen.saved().state().knows_about_tray);
}

#[gpui_kit::test]
fn quitting_keeps_when_the_chat_was_last_looked_at(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.come_back(main);
    screen.click_label(main, "Refund retries, Idle, Studio Mac");
    let last_open = |screen: &Screen| {
        let kept = std::fs::read(screen.computer.settings_file()).expect("設定檔");
        let kept: serde_json::Value = serde_json::from_slice(&kept).expect("設定");
        let at = kept["chats_last_open"][0]["at"].as_str().expect("時間");
        at.parse::<jiff::Timestamp>().expect("時間")
    };
    screen.computer.wait(Duration::from_secs(1));
    let opened = last_open(&screen);
    let two_hours = Duration::from_hours(2);
    screen.computer.sleeps(two_hours, Timers::Stop);
    screen.cx.update(|cx| cx.shutdown());
    assert!(last_open(&screen) >= opened + two_hours);
}
