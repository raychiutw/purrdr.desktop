mod support;

use std::fs;

use gpui_kit::TestAppContext;
use purrdr_desktop_testing::{Computer, FakeChat};
use support::{Screen, add_host};

const CHOOSE: &str = "Choose a chat on the left";
const CHAT: &str = "Refund retries, Idle, Studio Mac · payments";
const OFFLINE: &str = "Offline. Make sure the host is on, awake, and online.";
const DAMAGED: &str = "Some of your settings couldn't be read, so Purrdr is using its defaults for them. The original file was kept in the settings folder as settings.damaged.json. If a host is missing, add it again.";

#[gpui_kit::test]
fn a_damaged_settings_file_is_explained_until_i_have_read_it(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let file = computer.settings_file();
    fs::create_dir_all(file.parent().expect("設定資料夾")).expect("設定資料夾");
    fs::write(&file, "{").expect("設定檔");
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    assert!(screen.shows(main, DAMAGED));
    screen.click(main, "dismiss-settings-trouble");
    assert!(!screen.shows(main, DAMAGED));
}

#[gpui_kit::test]
fn a_chat_left_open_says_why_it_cannot_be_shown_yet(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, CHAT);
    screen.step(main, |window, _| window.remove_window());

    host.goes_offline();
    let Screen { cx, computer, .. } = screen;
    let mut screen = Screen::open_on(computer, cx);
    screen.resize(1080.);
    screen.computer.finish_retries();
    screen.settle();
    let main = screen.main;
    assert!(!screen.shows(main, CHOOSE));
    assert_eq!(screen.find(main, "waiting-for-host").label(), Some(OFFLINE));

    host.comes_back();
    screen.click(main, "try-waited-host");
    screen.computer.finish_retries();
    screen.settle();
    assert_eq!(
        screen.find(main, "chat-title").label(),
        Some("Refund retries")
    );
}
