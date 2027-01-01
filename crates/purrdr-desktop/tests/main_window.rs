use crate::support;

use gpui_kit::OwnedMenuItem;
use gpui_kit::TestAppContext;
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Area, Columns, WindowPlacement};
use support::{Screen, open_hosts_page};

const NO_CHATS: &str = "Your chats will appear here after you add a host";
const WELCOME: &str = "Watch Your Agents Work from Your Computer";

const NO_CHAT_ITEMS: [&str; 26] = [
    "New Chat",
    "Copy",
    "Show Chat Panel",
    "Reload",
    "Make Text Bigger",
    "Make Text Smaller",
    "Default Size",
    "Back",
    "Forward",
    "Enclosing Folder",
    "Allowed Folders…",
    "Next Chat",
    "Previous Chat",
    "Next Chat That Needs You",
    "Attach Files…",
    "Open in New Window",
    "Show Terminal",
    "Show Layout",
    "Pin Chat",
    "Mute Chat",
    "Mark as Unread",
    "Rename Tab…",
    "New Worktree…",
    "Close Tab…",
    "Rename Workspace…",
    "Close Workspace…",
];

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
    assert!(screen.shows(main, NO_CHATS));
    assert!(screen.shows(main, WELCOME));
    screen.resize(500.);
    assert!(!screen.shows(main, NO_CHATS));
    assert!(screen.shows(main, WELCOME));
    screen.click(main, "toggle-sidebar");
    assert!(screen.shows(main, NO_CHATS));
    assert!(!screen.shows(main, WELCOME));
}

#[gpui_kit::test]
fn sidebar_buttons_sit_at_its_top_right(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.resize(1080.);
    let new_chat = screen.find(main, "new-chat-from-sidebar");
    let toggle = screen.find(main, "toggle-sidebar").bounds();
    assert_eq!(new_chat.label(), Some("New Chat"));
    assert_eq!(new_chat.disabled(), Some(true));
    let new_chat = new_chat.bounds();
    assert_eq!(new_chat.origin.y, toggle.origin.y);
    assert!(new_chat.right() <= toggle.left());
    assert!((270. ..=290.).contains(&toggle.right().as_f32()));
    assert!(toggle.bottom().as_f32() < 60.);
}

#[gpui_kit::test]
fn a_mac_has_no_hosts_button_and_opens_them_in_settings(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let main = screen.main;
    screen.resize(1080.);
    assert!(!screen.has(main, "hosts"));
    assert!(screen.has(main, "new-chat-from-sidebar"));
    let settings = open_hosts_page(&mut screen);
    assert!(screen.shows(settings, "No hosts yet."));
}

#[gpui_kit::test]
fn other_systems_keep_the_hosts_button_beside_the_one_that_adds(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Windows, cx);
    let main = screen.main;
    screen.resize(1080.);
    let hosts = screen.find(main, "hosts").bounds();
    let new_chat = screen.find(main, "new-chat-from-sidebar").bounds();
    assert_eq!(hosts.origin.y, new_chat.origin.y);
    assert!(hosts.right() <= new_chat.left());
    screen.click(main, "hosts");
    let settings = screen.other_window().expect("設定視窗已開啟");
    assert!(screen.shows(settings, "No hosts yet."));
}

#[gpui_kit::test]
fn the_sidebar_can_be_hidden(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.resize(1080.);
    screen.click(main, "toggle-sidebar");
    assert!(!screen.shows(main, NO_CHATS));
    assert!(!screen.saved().state().panes(Columns::Two).sidebar);
    screen.click(main, "toggle-sidebar");
    assert!(screen.shows(main, NO_CHATS));
}

#[gpui_kit::test]
fn shortcuts_hide_the_sidebar_and_close_the_window_in_front(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.resize(1080.);
    screen.press(keys("ctrl-cmd-s", "ctrl-shift-b"));
    assert!(!screen.shows(main, NO_CHATS));

    screen.press(keys("cmd-,", "ctrl-,"));
    assert!(screen.other_window().is_some());
    screen.press(keys("cmd-w", "ctrl-shift-w"));
    assert!(screen.other_window().is_none());
    assert_eq!(screen.cx.windows(), [main]);
}

#[gpui_kit::test]
fn only_the_main_window_can_fill_the_screen(cx: &mut TestAppContext) {
    let full_screen = keys("ctrl-cmd-f", "f11");
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.press(full_screen);
    assert!(screen.step(main, |window, _| window.is_fullscreen()));
    screen.press(full_screen);
    assert!(!screen.step(main, |window, _| window.is_fullscreen()));

    screen.press(keys("cmd-,", "ctrl-,"));
    let settings = screen.other_window().expect("設定視窗已開啟");
    screen.press(full_screen);
    assert!(!screen.step(settings, |window, _| window.is_fullscreen()));
}

#[gpui_kit::test]
fn alt_f4_closes_the_window_in_front_on_windows(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Windows, cx);
    let main = screen.main;
    screen.press("ctrl-,");
    screen.press("alt-f4");
    assert_eq!(screen.cx.windows(), [main]);
}

#[gpui_kit::test]
fn the_window_size_is_kept_when_it_closes(cx: &mut TestAppContext) {
    let mut screen = Screen::open_after(Some(Action::LearnAboutTray), cx);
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

#[gpui_kit::test]
fn the_menu_turns_off_what_the_window_in_front_cannot_do(cx: &mut TestAppContext) {
    let turned_off = |screen: &mut Screen| {
        screen.cx.run_until_parked();
        let menus = screen.cx.update(|cx| cx.get_menus()).expect("選單列已設定");
        menus
            .into_iter()
            .flat_map(|menu| menu.items)
            .filter_map(|item| match item {
                OwnedMenuItem::Action {
                    name,
                    disabled: true,
                    ..
                } => Some(name.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let mut screen = Screen::open_as(System::Mac, cx);
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    assert_eq!(turned_off(&mut screen), NO_CHAT_ITEMS);
    screen.press("cmd-,");
    let settings = screen.other_window().expect("設定視窗已開啟");
    screen.step(settings, |window, _| window.activate_window());
    assert_eq!(
        turned_off(&mut screen),
        [
            "New Chat",
            "Copy",
            "Show Chat Panel",
            "Reload",
            "Make Text Bigger",
            "Make Text Smaller",
            "Default Size",
            "Enter Full Screen",
            "Back",
            "Forward",
            "Enclosing Folder",
            "Allowed Folders…",
            "Next Chat",
            "Previous Chat",
            "Next Chat That Needs You",
            "Attach Files…",
            "Open in New Window",
            "Show Terminal",
            "Show Layout",
            "Pin Chat",
            "Mute Chat",
            "Mark as Unread",
            "Rename Tab…",
            "New Worktree…",
            "Close Tab…",
            "Rename Workspace…",
            "Close Workspace…",
            "Minimize",
            "Zoom"
        ]
    );
    screen.press("cmd-w");
    screen.step(main, |window, _| window.activate_window());
    assert_eq!(turned_off(&mut screen), NO_CHAT_ITEMS);
    screen.press("cmd-w");
    assert_eq!(
        turned_off(&mut screen),
        [
            "New Chat",
            "Close Window",
            "Copy",
            "Hide Sidebar",
            "Show Chat Panel",
            "Reload",
            "Make Text Bigger",
            "Make Text Smaller",
            "Default Size",
            "Enter Full Screen",
            "Back",
            "Forward",
            "Enclosing Folder",
            "Allowed Folders…",
            "Next Chat",
            "Previous Chat",
            "Next Chat That Needs You",
            "Attach Files…",
            "Open in New Window",
            "Show Terminal",
            "Show Layout",
            "Pin Chat",
            "Mute Chat",
            "Mark as Unread",
            "Rename Tab…",
            "New Worktree…",
            "Close Tab…",
            "Rename Workspace…",
            "Close Workspace…",
            "Minimize",
            "Zoom"
        ]
    );
}
