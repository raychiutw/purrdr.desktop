use crate::support;

use std::time::Duration;

#[cfg(unix)]
use gpui_kit::Role;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage};
#[cfg(unix)]
use support::misses;
use support::{Screen, add_host, in_chinese, pick_chat, says, strike, tab_until, type_text};

fn reading(cx: &mut TestAppContext) -> Screen<'_> {
    reading_on(System::CURRENT, cx)
}

fn reading_on(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = in_chinese(Computer::new(), system, cx);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("m1", "Refunds fail on Mondays.")]);
    host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes"),
    ]);
    screen.settle();
    pick_chat(&mut screen, "Refund retries");
    screen.computer.wait(Duration::from_secs(6));
    screen.settle();
    screen
}

fn goes_offline(screen: &mut Screen) {
    screen.computer.host.goes_offline();
    screen.settle();
}

fn general(screen: &mut Screen) -> AnyWindowHandle {
    screen.press(match screen.system {
        System::Mac => "cmd-,",
        System::Windows | System::Linux => "ctrl-,",
    });
    let settings = screen.other_window().expect("設定視窗已開啟");
    screen.click(settings, "category-general");
    support::is_tall(screen, settings);
    settings
}

#[gpui_kit::test]
fn trying_again_works_from_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    let main = screen.main;
    goes_offline(&mut screen);
    assert!(screen.has(main, "retry-chat-host"));
    let reached = tab_until(&mut screen, main, |window| {
        window.find("retry-chat-host").focused() == Some(true)
    });
    assert!(reached, "按 Tab 到不了「再試一次」");
    screen.computer.host.comes_back();
    screen.press_in(main, "enter");
    screen.computer.wait(Duration::from_millis(500));
    screen.settle();
    assert!(!screen.has(main, "retry-chat-host"));
}

#[gpui_kit::test]
fn a_chat_never_read_and_offline_reading_turned_off_each_say_why(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    let main = screen.main;
    goes_offline(&mut screen);
    pick_chat(&mut screen, "Release notes");
    let never_read = [
        "這台主機離線，這個聊天也沒有離線內容",
        "連上後打開一次，之後離線時就能看。",
        "再試一次",
    ];
    says(&mut screen, main, &never_read);
    screen.find(main, "without-copy-mark");
    assert!(screen.is_filled(main, "retry-chat-host"));

    let settings = general(&mut screen);
    screen.click(settings, "keep-offline");
    screen.answer(settings, true);
    screen.close(settings);
    let turned_off = [
        "主機離線",
        "離線內容已關閉，所以看不到讀過的對話。可以在設定的「一般」打開。",
        "打開設定",
        "再試一次",
    ];
    says(&mut screen, main, &turned_off);
    assert!(screen.is_filled(main, "retry-chat-host"));
    assert!(!screen.looks_the_same(main, "open-settings", "retry-chat-host"));
    screen.click(main, "open-settings");
    let settings = screen.other_window().expect("設定視窗已開啟");
    assert!(screen.has(settings, "keep-offline"));
}

#[gpui_kit::test]
fn settings_tell_what_is_kept_and_clearing_asks_first(cx: &mut TestAppContext) {
    let mut screen = reading_on(System::Mac, cx);
    let main = screen.main;
    goes_offline(&mut screen);
    type_text(&mut screen, "Try Monday again");
    let settings = general(&mut screen);
    let told = [
        "保留離線內容",
        "讀過的對話存在這台電腦，主機離線或重開 Purrdr 時也看得到。",
        "已使用",
        "1 個聊天",
        "沒有另外加密",
        "200 個聊天，最久沒看的先刪除",
    ];
    says(&mut screen, settings, &told);
    screen.click(settings, "clear-offline");
    assert!(screen.is_asked(settings, "要清除離線內容嗎？"));
    let asked = "1 個聊天的離線內容會從這台電腦刪除。主機上的對話不受影響，連上後可以再讀。";
    let question = screen.panels.question().expect("先問");
    assert!(question.told.starts_with(asked), "{}", question.told);
    assert_eq!(question.yes, "清除");
    assert!(question.is_destructive);
    screen.answer(settings, false);
    says(&mut screen, settings, &["1 個聊天"]);
    screen.click(settings, "clear-offline");
    screen.answer(settings, true);
    says(
        &mut screen,
        settings,
        &["離線內容已清除，釋出", "還沒有內容"],
    );
    assert_eq!(
        screen.find(settings, "clear-offline").disabled(),
        Some(true)
    );
    assert!(screen.is_open(main));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_chat_that_cannot_be_cleared_is_counted_and_can_be_tried_again(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    screen.computer.wait(Duration::from_secs(2));
    let folder = screen.computer.local_folder();
    let kept = lock(&folder, true);
    let settings = general(&mut screen);
    screen.click(settings, "clear-offline");
    screen.answer(settings, true);
    let told = [
        "有 1 個聊天的離線內容沒有刪除",
        "檔案可能正在被其他程式使用。請再試一次。",
        "再試一次",
    ];
    let missing = misses(&mut screen, settings, &told);
    lock(&folder, false);
    assert!(kept > 0 && missing.is_empty(), "{missing:?}");
    let told = screen.find(settings, "outcome 有 1 個聊天的離線內容沒有刪除");
    assert_eq!(told.role(), Some(Role::Status));
    let told = told.bounds();
    let again = screen.find(settings, "clear-offline-again").bounds();
    assert!(told.right() <= again.left(), "{told:?} {again:?}");
    screen.click(settings, "clear-offline-again");
    says(&mut screen, settings, &["離線內容已清除，釋出"]);
}

#[cfg(unix)]
fn lock(folder: &std::path::Path, is_locked: bool) -> usize {
    use std::os::unix::fs::PermissionsExt;
    let mode = |mode| std::fs::Permissions::from_mode(mode);
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    let folders: Vec<_> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir())
        .collect();
    let mut locked = 0;
    for inside in folders {
        if !is_locked {
            std::fs::set_permissions(&inside, mode(0o700)).expect("權限");
        }
        locked += 1 + lock(&inside, is_locked);
        if is_locked {
            std::fs::set_permissions(&inside, mode(0o500)).expect("權限");
        }
    }
    locked
}

fn one_control_each(system: System, cx: &mut TestAppContext) {
    let mut screen = reading_on(system, cx);
    let settings = general(&mut screen);
    assert_eq!(screen.times_read(settings, "保留離線內容"), 1);
    let read = screen.read_by_screen_reader(settings);
    let clears = read
        .iter()
        .filter(|label| label.starts_with("清除離線內容"));
    assert_eq!(clears.count(), 1);
    for control in ["keep-offline", "clear-offline"] {
        let reached = tab_until(&mut screen, settings, |window| {
            window.find(control).focused() == Some(true)
        });
        assert!(reached, "{control}");
    }
    strike(&mut screen, "enter");
    assert!(screen.is_asked(settings, "要清除離線內容嗎？"));
}

#[gpui_kit::test]
fn the_switch_and_the_button_are_one_control_each_on_a_mac(cx: &mut TestAppContext) {
    one_control_each(System::Mac, cx);
}

#[gpui_kit::test]
fn the_switch_and_the_button_are_one_control_each_on_windows(cx: &mut TestAppContext) {
    one_control_each(System::Windows, cx);
}
