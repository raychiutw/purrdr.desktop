mod support;

use gpui_kit::TestAppContext;
use purrdr_desktop_core::{Action, Area, Columns, WindowPlacement};
use support::Screen;

const fn keys(macos: &'static str, others: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        macos
    } else {
        others
    }
}

#[gpui_kit::test]
fn a_wide_window_shows_two_columns_and_a_narrow_one_shows_one(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.resize(1080.);
    assert!(screen.shows(main, "Chats"));
    assert!(screen.shows(main, "No Hosts Yet"));
    screen.resize(500.);
    assert!(!screen.shows(main, "Chats"));
    assert!(screen.shows(main, "No Hosts Yet"));
    screen.click(main, "toggle-sidebar");
    assert!(screen.shows(main, "Chats"));
    assert!(!screen.shows(main, "No Hosts Yet"));
}

#[gpui_kit::test]
fn the_sidebar_can_be_hidden(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.resize(1080.);
    screen.click(main, "toggle-sidebar");
    assert!(!screen.shows(main, "Chats"));
    assert!(!screen.saved().state().panes(Columns::Two).sidebar);
    screen.click(main, "toggle-sidebar");
    assert!(screen.shows(main, "Chats"));
}

#[gpui_kit::test]
fn adding_a_host_is_turned_off_and_says_why(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    let add_host = screen.find(main, "add-host");
    assert_eq!(add_host.label(), Some("Add Host"));
    assert_eq!(add_host.disabled(), Some(true));
    assert!(screen.shows(
        main,
        "You can't add a host in this version yet. This will come in a later version."
    ));
}

#[gpui_kit::test]
fn shortcuts_hide_the_sidebar_and_close_the_window_in_front(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.resize(1080.);
    screen.press(keys("ctrl-cmd-s", "ctrl-shift-b"));
    assert!(!screen.shows(main, "Chats"));

    screen.press(keys("cmd-,", "ctrl-,"));
    assert!(screen.other_window().is_some());
    screen.press(keys("cmd-w", "ctrl-shift-w"));
    assert!(screen.other_window().is_none());
    assert_eq!(screen.cx.windows(), [main]);
}

#[gpui_kit::test]
fn the_window_size_is_kept_when_it_closes(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen.resize(910.);
    screen.press(keys("cmd-w", "ctrl-shift-w"));
    assert!(screen.cx.windows().is_empty());
    let window = screen.saved().state().window.clone().expect("視窗位置");
    assert_eq!((window.area.width, window.area.height), (910., 600.));
}

#[gpui_kit::test]
fn the_window_opens_with_its_last_size(cx: &mut TestAppContext) {
    let last_time = Action::PlaceWindow(WindowPlacement {
        display: None,
        area: Area::new(40., 50., 930., 610.),
        maximized: false,
    });
    let mut screen = Screen::open_after(Some(last_time), cx);
    let main = screen.main;
    let size = screen.step(main, |window, _| window.viewport_size());
    assert_eq!((size.width.as_f32(), size.height.as_f32()), (930., 610.));
}
