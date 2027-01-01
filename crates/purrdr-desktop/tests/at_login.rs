use crate::support;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext, VisualTestContext};
use purrdr_desktop::{LoginItem as _, Opening, System, TrayPresence, reopen, start_as};
use purrdr_desktop_core::LoginItemStatus;
use purrdr_desktop_testing::Computer;
use support::{Notices, Screen, Startup, TrayArea, is_tall, pair, strike};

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

fn close_all(screen: &mut Screen) {
    for window in screen.cx.windows() {
        screen.step(window, |window, _| window.remove_window());
    }
}

fn is_on(screen: &mut Screen, window: AnyWindowHandle, id: &'static str) -> bool {
    screen.find(window, id).checked() == Some(true)
}

#[gpui_kit::test]
fn opening_at_login_is_off_until_i_turn_it_on(cx: &mut TestAppContext) {
    for system in System::ALL {
        let mut screen = Screen::open_as(system, cx);
        let settings = open_page(&mut screen);
        assert!(!is_on(&mut screen, settings, "open-at-login"));
        assert!(screen.startup.changes().is_empty());
        screen.click(settings, "open-at-login");
        assert!(is_on(&mut screen, settings, "open-at-login"));
        screen.click(settings, "open-at-login");
        assert!(!is_on(&mut screen, settings, "open-at-login"));
        assert_eq!(screen.startup.changes(), [true, false]);
        close_all(&mut screen);
    }
}

#[gpui_kit::test]
fn the_page_says_where_purrdr_will_be_after_i_log_in(cx: &mut TestAppContext) {
    let in_menu_bar = "Starts in the menu bar without opening the main window.";
    let in_tray = "Starts in the system tray without opening the main window.";
    let in_window = "Opens the main window, because there is no system tray here.";
    for (system, tray, told) in [
        (System::Mac, TrayArea::default(), in_menu_bar),
        (System::Windows, TrayArea::default(), in_tray),
        (System::Linux, TrayArea::default(), in_tray),
        (System::Linux, TrayArea::missing(), in_window),
    ] {
        let mut screen = Screen::open_beside(tray, Computer::new(), system, Notices::default(), cx);
        let settings = open_page(&mut screen);
        for label in [in_menu_bar, in_tray, in_window] {
            assert_eq!(screen.shows(settings, label), label == told, "{label}");
        }
        close_all(&mut screen);
    }
}

#[gpui_kit::test]
fn without_its_menu_bar_icon_purrdr_starts_in_the_dock(cx: &mut TestAppContext) {
    let in_menu_bar = "Starts in the menu bar without opening the main window.";
    let in_dock = "Starts without opening the main window. Open it from the Dock.";
    let mut screen = Screen::open_as(System::Mac, cx);
    let settings = open_page(&mut screen);
    screen.click(settings, "show-in-menu-bar");
    assert!(screen.shows(settings, in_dock));
    assert!(!screen.shows(settings, in_menu_bar));
    screen.click(settings, "show-in-menu-bar");
    assert!(screen.shows(settings, in_menu_bar));
    screen.click(settings, "show-in-menu-bar");
    screen.step(settings, |window, _| window.remove_window());

    pair(&mut screen);
    screen.computer.host.approve();
    screen.settle();
    screen.press("enter");
    let main = screen.main;
    let will_run = "After you log in, Purrdr runs without opening a window. Open it from the Dock.";
    assert!(screen.shows(main, will_run));
}

fn joined(system: System, tray: TrayArea, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_beside(tray, Computer::new(), system, Notices::default(), cx);
    pair(&mut screen);
    screen.computer.host.approve();
    screen.settle();
    screen.press("enter");
    screen
}

#[gpui_kit::test]
fn the_question_also_offers_to_open_at_login(cx: &mut TestAppContext) {
    let in_menu_bar = "After you log in, Purrdr runs in the menu bar without opening a window.";
    let in_tray = "After you log in, Purrdr runs in the system tray without opening a window.";
    let in_window =
        "After you log in, Purrdr opens its main window, because there is no system tray here.";
    for (system, tray, told) in [
        (System::Mac, TrayArea::default(), in_menu_bar),
        (System::Windows, TrayArea::default(), in_tray),
        (System::Linux, TrayArea::missing(), in_window),
    ] {
        let mut screen = joined(system, tray, cx);
        let main = screen.main;
        assert_eq!(screen.times_read(main, "Open Purrdr at login"), 1);
        assert!(screen.shows(main, told));
        assert!(!is_on(&mut screen, main, "open-at-login"));
        screen.click(main, "not-now");
        assert!(screen.startup.changes().is_empty());
        close_all(&mut screen);
    }
}

#[gpui_kit::test]
fn opening_at_login_can_be_chosen_in_the_question_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = joined(System::CURRENT, TrayArea::default(), cx);
    let main = screen.main;
    screen.press("tab");
    strike(&mut screen, "space");
    assert!(is_on(&mut screen, main, "open-at-login"));
    screen.press("tab");
    strike(&mut screen, "space");
    assert_eq!(screen.startup.changes(), [true]);
    assert_eq!(screen.notices.times_asked(), 0);
}

fn look_again(screen: &mut Screen, window: AnyWindowHandle) {
    VisualTestContext::from_window(window, screen.cx).deactivate_window();
    screen.settle();
    screen.step(window, |window, _| window.activate_window());
}

#[gpui_kit::test]
fn a_change_made_in_the_system_settings_is_shown(cx: &mut TestAppContext) {
    let mut screen = joined(System::CURRENT, TrayArea::default(), cx);
    let main = screen.main;
    screen.startup.becomes(LoginItemStatus::On);
    look_again(&mut screen, main);
    assert!(is_on(&mut screen, main, "open-at-login"));

    let settings = open_page(&mut screen);
    screen.startup.becomes(LoginItemStatus::Off);
    look_again(&mut screen, settings);
    assert!(!is_on(&mut screen, settings, "open-at-login"));
    assert!(screen.startup.changes().is_empty());

    screen.step(settings, |window, _| window.remove_window());
    screen.startup.becomes(LoginItemStatus::On);
    let settings = open_page(&mut screen);
    assert!(is_on(&mut screen, settings, "open-at-login"));
}

const NOT_ADDED: &str = "Couldn’t turn this on. Try again.";
const NOT_REMOVED: &str = "Couldn’t turn this off. Try again.";
const NEEDS_APPROVAL: &str =
    "Not on yet. In System Settings, go to General > Login Items and allow Purrdr.";
const MUST_MOVE: &str =
    "To use this, move Purrdr to the Applications folder, then open it from there.";

#[gpui_kit::test]
fn a_refused_login_item_is_explained_and_not_shown_as_on(cx: &mut TestAppContext) {
    let mut screen = joined(System::CURRENT, TrayArea::default(), cx);
    let main = screen.main;
    screen.startup.refuses_with(Some(LoginItemStatus::NotAdded));
    screen.click(main, "open-at-login");
    assert!(!is_on(&mut screen, main, "open-at-login"));
    assert!(screen.shows(main, NOT_ADDED));

    let settings = open_page(&mut screen);
    assert!(screen.shows(settings, NOT_ADDED));
    assert!(!is_on(&mut screen, settings, "open-at-login"));
    look_again(&mut screen, settings);
    assert!(screen.shows(settings, NOT_ADDED));

    screen.startup.refuses_with(None);
    screen.click(settings, "open-at-login");
    assert!(is_on(&mut screen, settings, "open-at-login"));
    assert!(!screen.shows(settings, NOT_ADDED));

    screen
        .startup
        .refuses_with(Some(LoginItemStatus::NotRemoved));
    screen.click(settings, "open-at-login");
    assert!(is_on(&mut screen, settings, "open-at-login"));
    assert!(screen.shows(settings, NOT_REMOVED));
}

#[gpui_kit::test]
fn what_i_have_to_do_first_is_explained(cx: &mut TestAppContext) {
    for (status, told) in [
        (LoginItemStatus::NeedsApproval, NEEDS_APPROVAL),
        (LoginItemStatus::MustMove, MUST_MOVE),
    ] {
        let mut screen = joined(System::Mac, TrayArea::default(), cx);
        let main = screen.main;
        screen.startup.becomes(status);
        look_again(&mut screen, main);
        assert!(screen.shows(main, told));
        assert!(!is_on(&mut screen, main, "open-at-login"));
        let settings = open_page(&mut screen);
        assert!(screen.shows(settings, told));
        assert!(!is_on(&mut screen, settings, "open-at-login"));
        close_all(&mut screen);
    }
}

fn log_in(system: System, tray: &TrayArea, cx: &mut TestAppContext) -> Computer {
    let computer = Computer::new();
    let desktop = computer.open("en-US");
    let (notices, startup) = (Rc::default(), Rc::default());
    let (notices, startup): (Rc<Notices>, Rc<Startup>) = (notices, startup);
    let tray = Rc::new(tray.clone());
    cx.update(|cx| {
        start_as(
            system,
            Opening::AtLogin,
            desktop,
            notices,
            tray,
            startup,
            cx,
        );
    });
    cx.run_until_parked();
    computer
}

fn after(seconds: f32, cx: &mut TestAppContext) {
    cx.executor()
        .advance_clock(Duration::from_secs_f32(seconds));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn after_i_log_in_there_is_only_the_icon(cx: &mut TestAppContext) {
    for system in System::ALL {
        let tray = TrayArea::default();
        let _computer = log_in(system, &tray, cx);
        after(60., cx);
        assert!(cx.windows().is_empty());
        assert!(tray.look().is_some());
        cx.update(reopen);
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1);
        cx.windows()[0]
            .update(cx, |_, window, _| window.remove_window())
            .expect("主視窗");
    }
}

#[gpui_kit::test]
fn a_tray_that_comes_late_is_waited_for(cx: &mut TestAppContext) {
    let tray = TrayArea::missing();
    let _computer = log_in(System::Linux, &tray, cx);
    tray.ask_again();
    after(7., cx);
    assert!(cx.windows().is_empty());
    tray.becomes(TrayPresence::There);
    after(60., cx);
    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn the_main_window_opens_when_no_tray_comes(cx: &mut TestAppContext) {
    let tray = TrayArea::missing();
    let _computer = log_in(System::Linux, &tray, cx);
    after(60., cx);
    assert_eq!(cx.windows().len(), 1);
}

#[gpui_kit::test]
fn the_main_window_opens_when_the_answer_about_the_tray_comes_late(cx: &mut TestAppContext) {
    let tray = TrayArea::unknown();
    let _computer = log_in(System::Linux, &tray, cx);
    after(60., cx);
    assert!(cx.windows().is_empty());
    tray.becomes(TrayPresence::Missing);
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
}

#[gpui_kit::test]
fn a_window_i_opened_while_waiting_stays_the_only_one(cx: &mut TestAppContext) {
    let tray = TrayArea::missing();
    let _computer = log_in(System::Linux, &tray, cx);
    cx.update(reopen);
    cx.run_until_parked();
    let opened = cx.windows();
    assert_eq!(opened.len(), 1);
    after(60., cx);
    assert_eq!(cx.windows(), opened);
}

#[gpui_kit::test]
fn a_slow_system_does_not_hold_the_switch_back(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen.startup.is_slow();
    let settings = open_page(&mut screen);
    for on in [true, false] {
        screen.click(settings, "open-at-login");
        assert_eq!(is_on(&mut screen, settings, "open-at-login"), on);
    }
    assert_eq!(screen.startup.changes(), [true, false]);
}

#[gpui_kit::test]
fn an_older_answer_does_not_undo_my_choice(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen.startup.is_slow();
    let settings = open_page(&mut screen);
    screen.startup.refuses_with(Some(LoginItemStatus::NotAdded));
    screen.click(settings, "open-at-login");
    screen.startup.look_up();
    screen.settle();
    assert!(is_on(&mut screen, settings, "open-at-login"));

    screen.startup.answers();
    screen.settle();
    assert!(!is_on(&mut screen, settings, "open-at-login"));
    assert!(screen.shows(settings, NOT_ADDED));

    screen.startup.refuses_with(None);
    screen.click(settings, "open-at-login");
    screen.click(settings, "open-at-login");
    screen.startup.becomes(LoginItemStatus::On);
    screen.startup.answers();
    screen.settle();
    assert!(!is_on(&mut screen, settings, "open-at-login"));
    screen.startup.becomes(LoginItemStatus::Off);
    screen.startup.answers();
    screen.startup.becomes(LoginItemStatus::On);
    look_again(&mut screen, settings);
    assert!(is_on(&mut screen, settings, "open-at-login"));
}
