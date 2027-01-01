use crate::support;

use std::fs;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Role, TestAppContext};
use purrdr_desktop::{MenuLine, System};
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage};
use serde_json::json;
use support::{Notices, OpenedBy, Screen, add_host, menu_item, there};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const CHAT_IN_CHINESE: &str = "Refund retries, 閒置, Studio Mac";
const MB: usize = 1024 * 1024;

fn with_file<'a>(
    system: System,
    path: &str,
    content: impl Into<Vec<u8>>,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    on_a_computer(Computer::new(), (system, CHAT), path, content, cx)
}

fn on_a_computer<'a>(
    computer: Computer,
    (system, chat): (System, &str),
    path: &str,
    content: impl Into<Vec<u8>>,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.files().has(path, content);
    let made = json!({"type": "agentFile", "origin": "created", "path": path});
    host.writes("t1", [FakeMessage::new("a1", "assistant").part(made)]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, chat);
    screen.settle();
    screen
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn copied(screen: &mut Screen) -> Option<String> {
    screen.cx.read_from_clipboard()?.text()
}

#[gpui_kit::test]
fn a_file_the_agent_made_opens_in_its_app(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/report.pdf", "a report", cx);
    let main = screen.main;
    assert!(shows(&mut screen, "report.pdf, PDF · 8 bytes"));
    screen.click_label(main, "Open report.pdf");
    let opened = screen.opened.take();
    assert_eq!(opened[0].0, OpenedBy::App);
    assert_eq!(fs::read(&opened[0].1).expect("檔案"), b"a report");
}

#[gpui_kit::test]
fn a_drawing_the_agent_made_says_it_cannot_be_previewed(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/cat.svg", "a picture", cx);
    let told = "cat.svg, Web page · 9 bytes · This format can’t be previewed here";
    assert!(shows(&mut screen, told));
}

#[gpui_kit::test]
fn space_shows_a_file_quickly_on_a_mac(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/report.pdf", "a report", cx);
    let main = screen.main;
    screen.click_label(main, "report.pdf, PDF · 8 bytes");
    screen.press("space");
    let opened = screen.opened.take();
    assert_eq!(opened[0].0, OpenedBy::QuickLook);
}

#[gpui_kit::test]
fn space_on_a_button_presses_that_button(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/report.pdf", "a report", cx);
    let main = screen.main;
    screen.click_label(main, "report.pdf, PDF · 8 bytes");
    screen.press("tab");
    support::strike(&mut screen, "space");
    assert_eq!(screen.opened.take()[0].0, OpenedBy::App);
}

#[gpui_kit::test]
fn looking_quickly_at_a_web_page_asks_first(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/report.html", "<p>hi", cx);
    let main = screen.main;
    screen.click_label(main, "report.html, Web page · 5 bytes");
    screen.press("space");
    assert!(screen.is_asked(main, "Show “report.html” in Quick Look?"));
    assert!(screen.opened.take().is_empty());
    screen.answer(main, true);
    assert_eq!(screen.opened.take()[0].0, OpenedBy::QuickLook);
}

#[gpui_kit::test]
fn space_opens_a_file_elsewhere(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Linux, "/work/report.pdf", "a report", cx);
    let main = screen.main;
    screen.click_label(main, "report.pdf, PDF · 8 bytes");
    screen.press("space");
    assert_eq!(screen.opened.take()[0].0, OpenedBy::App);
}

#[gpui_kit::test]
fn a_web_page_asks_every_time(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/report.html", "<p>hi", cx);
    let main = screen.main;
    let asked = "Open “report.html” in Your Browser?";
    screen.click_label(main, "Open report.html");
    assert!(screen.is_asked(main, asked));
    screen.answer(main, false);
    assert!(screen.opened.take().is_empty());
    for _ in 0..2 {
        screen.click_label(main, "Open report.html");
        assert!(screen.is_asked(main, asked));
        screen.answer(main, true);
        assert_eq!(screen.opened.take().len(), 1);
    }
}

#[gpui_kit::test]
fn a_program_can_only_be_saved(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/setup.pkg", "x", cx);
    assert!(shows(
        &mut screen,
        "setup.pkg, Program · 1 byte · Can be saved, not opened"
    ));
    assert!(!shows(&mut screen, "Open setup.pkg"));
    assert!(shows(&mut screen, "Save setup.pkg"));
}

#[gpui_kit::test]
fn a_large_file_asks_before_it_uses_the_quota(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/film.mp4", vec![0; 12 * MB], cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    assert!(shows(
        &mut screen,
        "film.mp4, Video · 13 MB · Uses Cloudflare quota"
    ));
    host.files().pauses_after(Some(6 * MB as u64));
    screen.click_label(main, "Open film.mp4");
    assert!(screen.is_asked(main, "Download “film.mp4” (13 MB)?"));
    assert!(host.files().read().is_empty());
    screen.answer(main, true);
    assert!(shows(&mut screen, "film.mp4, 50% of 13 MB"));
    screen.click_label(main, "Cancel");
    assert!(shows(
        &mut screen,
        "film.mp4, Video · 13 MB · Uses Cloudflare quota"
    ));
    assert!(screen.opened.take().is_empty());
}

#[gpui_kit::test]
fn the_menu_copies_the_path_or_what_is_inside(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/notes.md", "第一行", cx);
    let main = screen.main;
    let card = screen.step(main, |window, _| {
        let cards = window.find_all_by_role(Role::Group).into_iter();
        let mut labels = cards.filter_map(|card| card.label().map(str::to_owned));
        labels.find(|label| label.starts_with("notes.md"))
    });
    let card = card.expect("檔案卡片");
    screen.right_click_label(main, &card);
    screen.pick(main, "Copy Path");
    assert_eq!(copied(&mut screen).as_deref(), Some("/work/notes.md"));
    screen.right_click_label(main, &card);
    screen.pick(main, "Copy Content");
    assert_eq!(copied(&mut screen).as_deref(), Some("第一行"));
}

#[gpui_kit::test]
fn a_file_can_be_shown_in_the_files_window(cx: &mut TestAppContext) {
    let path = there("report.pdf");
    let mut screen = with_file(System::Mac, &path, "a report", cx);
    let host = screen.computer.host.clone();
    host.managed_files().has_file(&path, "a report");
    let main = screen.main;
    let known = screen.cx.windows();
    screen.right_click_label(main, "report.pdf, PDF · 8 bytes");
    screen.pick(main, "Show in Files Window");
    let files = screen.opened_since(&known).expect("檔案視窗已開啟");
    screen.click(files, "allow-files");
    screen.settle();
    assert_eq!(screen.find(files, path).selected(), Some(true));
}

#[gpui_kit::test]
fn a_file_that_cannot_be_opened_says_why(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/report.pdf", "a report", cx);
    let host = screen.computer.host.clone();
    let main = screen.main;
    host.files().says("/work/report.pdf", "denied");
    screen.click_label(main, "Open report.pdf");
    assert!(shows(
        &mut screen,
        "report.pdf, The host doesn’t allow Purrdr to read this location."
    ));
    assert!(!shows(&mut screen, "Open report.pdf"));
}

#[gpui_kit::test]
fn a_file_too_large_to_download_tells_its_size(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/report.pdf", "a report", cx);
    let host = screen.computer.host.clone();
    let main = screen.main;
    host.files().is_too_large("/work/report.pdf", 41_943_040);
    screen.click_label(main, "Open report.pdf");
    let told = "report.pdf, This file is 42 MB, too large to download here (over 26 MB).";
    assert!(shows(&mut screen, told));
}

#[gpui_kit::test]
fn an_old_host_service_is_asked_to_be_updated(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.is_version("0.3.0");
    let mut screen = Screen::open_on(computer, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    let made = json!({"type": "agentFile", "origin": "created", "path": "/work/report.pdf"});
    host.writes("t1", [FakeMessage::new("a1", "assistant").part(made)]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, CHAT);
    screen.settle();
    assert!(shows(
        &mut screen,
        "report.pdf, Update the host service to open it. Run purrdr update on the host."
    ));
}

#[gpui_kit::test]
fn a_program_cannot_be_looked_at_quickly(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/setup.pkg", "x", cx);
    let main = screen.main;
    let card = "setup.pkg, Program · 1 byte · Can be saved, not opened";
    screen.right_click_label(main, card);
    let names = |line: MenuLine| match line {
        MenuLine::Choice { name, .. } => Some(name),
        _ => None,
    };
    let lines = screen.panels.menu().expect("系統選單");
    let lines: Vec<_> = lines.into_iter().filter_map(names).collect();
    assert!(!lines.contains(&"Quick Look".to_owned()), "{lines:?}");
    assert!(!lines.contains(&"Open".to_owned()), "{lines:?}");
    screen.click_label(main, card);
    screen.press("space");
    assert!(screen.opened.take().is_empty());
    assert!(shows(
        &mut screen,
        "setup.pkg, This is a program, so it can only be saved."
    ));
}

#[gpui_kit::test]
fn a_page_with_another_name_asks_before_it_opens(cx: &mut TestAppContext) {
    let page = "<html xmlns='http://www.w3.org/1999/xhtml'/>";
    let mut screen = with_file(System::Mac, "/work/report.pdf", page, cx);
    let main = screen.main;
    let asked = "Open “report.pdf” in Your Browser?";
    screen.click_label(main, "Open report.pdf");
    assert!(screen.opened.take().is_empty());
    assert!(screen.is_asked(main, asked));
    screen.answer(main, false);
    assert!(screen.opened.take().is_empty());
    assert!(shows(&mut screen, "report.pdf, Web page · 44 bytes"));
    screen.click_label(main, "Open report.pdf");
    assert!(screen.is_asked(main, asked));
    screen.answer(main, true);
    assert_eq!(screen.opened.take()[0].0, OpenedBy::App);
}

fn in_chinese<'a>(system: System, path: &str, cx: &'a mut TestAppContext) -> Screen<'a> {
    let computer = Computer::new();
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    computer.open("en-US").apply(chinese);
    on_a_computer(computer, (system, CHAT_IN_CHINESE), path, "a report", cx)
}

#[gpui_kit::test]
fn a_card_is_written_the_way_windows_writes_it(cx: &mut TestAppContext) {
    let mut screen = in_chinese(System::Windows, "/work/report.pdf", cx);
    let main = screen.main;
    assert!(shows(&mut screen, "開啟 report.pdf"));
    assert!(shows(&mut screen, "另存 report.pdf"));
    screen.right_click_label(main, "report.pdf, PDF 文件 · 8 bytes");
    let has = |screen: &mut Screen, name: &str| {
        screen.step(main, |window, _| menu_item(window, name).is_some())
    };
    assert!(has(&mut screen, "開啟"));
    assert!(has(&mut screen, "另存新檔…"));
    assert!(!has(&mut screen, "打開"));
}

#[gpui_kit::test]
fn a_card_is_written_the_way_a_mac_writes_it(cx: &mut TestAppContext) {
    let mut screen = in_chinese(System::Mac, "/work/report.pdf", cx);
    assert!(shows(&mut screen, "打開 report.pdf"));
    assert!(shows(&mut screen, "儲存 report.pdf"));
}

#[gpui_kit::test]
fn a_program_is_told_the_way_windows_writes_it(cx: &mut TestAppContext) {
    let mut screen = in_chinese(System::Windows, "/work/setup.exe", cx);
    assert!(shows(
        &mut screen,
        "setup.exe, 程式 · 8 bytes · 只能存檔，不能直接開啟"
    ));
}

#[gpui_kit::test]
fn what_cannot_be_copied_says_why_in_the_menu(cx: &mut TestAppContext) {
    let content = vec![b'a'; 2_000_000];
    let mut screen = with_file(System::Mac, "/work/notes.md", content, cx);
    let main = screen.main;
    screen.right_click_label(main, "notes.md, Text · 2 MB");
    let lines = screen.panels.menu().expect("系統選單");
    let copies = lines.into_iter().find_map(|line| match line {
        MenuLine::Choice {
            name,
            detail,
            is_disabled,
            ..
        } if name == "Copy Content" => Some((detail, is_disabled)),
        _ => None,
    });
    let told = "Too large (2 MB). Save it instead".to_owned();
    assert_eq!(copies, Some((Some(told), true)));
}

#[gpui_kit::test]
fn a_file_the_host_refuses_still_gives_its_path(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/notes.md", "one", cx);
    let main = screen.main;
    screen
        .computer
        .host
        .files()
        .says("/work/notes.md", "denied");
    screen.click_label(main, "Open notes.md");
    let refused = "notes.md, The host doesn’t allow Purrdr to read this location.";
    screen.right_click_label(main, refused);
    screen.pick(main, "Copy Path");
    assert_eq!(copied(&mut screen).as_deref(), Some("/work/notes.md"));
}

#[gpui_kit::test]
fn a_copy_that_failed_says_nothing_was_copied(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/notes.md", "one", cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    screen.right_click_label(main, "notes.md, Text · 3 bytes");
    host.files().says("/work/notes.md", "missing");
    screen.pick(main, "Copy Content");
    let told = "notes.md: Nothing Was Copied, This file is no longer on the host.";
    assert!(shows(&mut screen, told));
    assert_ne!(copied(&mut screen).as_deref(), Some("one"));
}

#[gpui_kit::test]
fn a_file_too_large_to_open_can_still_be_saved(cx: &mut TestAppContext) {
    let mut screen = with_file(System::Mac, "/work/report.pdf", "a report", cx);
    let host = screen.computer.host.clone();
    let main = screen.main;
    host.files().is_too_large("/work/report.pdf", 41_943_040);
    host.files().can_be_saved("/work/report.pdf", true);
    screen.click_label(main, "Open report.pdf");
    let told = "report.pdf, Too large to preview here (42 MB).";
    assert!(shows(&mut screen, told));
    assert!(!shows(&mut screen, "Open report.pdf"));
    assert!(shows(&mut screen, "Save report.pdf"));
}
