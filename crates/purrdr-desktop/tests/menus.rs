#![cfg(target_os = "macos")]

use crate::support;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    ClipboardItem, Modifiers, MouseButton, OwnedMenuItem, TestAppContext, VisualTestContext, point,
    px,
};
use purrdr_desktop_core::{Action, Language, LanguageChoice, Viewer};
use purrdr_desktop_testing::{FakeChat, FakeMessage};
use support::{Screen, add_host, type_text};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const EDIT: [&str; 6] = ["Undo", "Redo", "Cut", "Copy", "Paste", "Select All"];

fn menus(screen: &mut Screen) -> Vec<(String, Vec<String>)> {
    screen.cx.run_until_parked();
    let menus = screen.cx.update(|cx| cx.get_menus()).expect("選單列");
    let menus = menus.into_iter().map(|menu| {
        let items = menu.items.into_iter().filter_map(|item| match item {
            OwnedMenuItem::Action { name, .. } => Some(name),
            _ => None,
        });
        (menu.name.to_string(), items.collect())
    });
    menus.collect()
}

fn names(screen: &mut Screen) -> Vec<String> {
    menus(screen).into_iter().map(|(name, _)| name).collect()
}

fn items(screen: &mut Screen, menu: &str) -> Vec<String> {
    let mut menus = menus(screen).into_iter();
    menus.find(|(name, _)| name == menu).expect("選單").1
}

fn chosen(screen: &mut Screen) -> Vec<&'static str> {
    let can = EDIT.into_iter().filter(|name| screen.can_choose(name));
    can.collect()
}

fn clipboard(screen: &Screen) -> Option<String> {
    screen.cx.read_from_clipboard()?.text()
}

fn written(screen: &mut Screen) -> String {
    screen.cx.update(|cx| {
        let input = purrdr_desktop::composer_input(&Viewer::Main, cx).expect("輸入框");
        input.read(cx).value().to_string()
    })
}

fn reading(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a1", "Shipped it today")]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, CHAT);
    screen
}

#[gpui_kit::test]
fn the_menus_are_in_the_usual_order(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    assert_eq!(
        names(&mut screen),
        [
            "Purrdr", "File", "Edit", "View", "Go", "Chat", "Window", "Help"
        ]
    );
    assert_eq!(items(&mut screen, "Edit"), EDIT);
    assert_eq!(
        items(&mut screen, "Help"),
        [
            "Purrdr Help",
            "Contact Support…",
            "Report a Problem…",
            "Export Diagnostic Log…"
        ]
    );
}

#[gpui_kit::test]
fn the_menus_follow_the_language(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let mut screen = Screen::open_after(Some(Action::ChooseLanguage(chinese)), cx);
    assert_eq!(
        names(&mut screen),
        [
            "Purrdr",
            "檔案",
            "編輯",
            "顯示方式",
            "前往",
            "聊天",
            "視窗",
            "輔助說明"
        ]
    );
    assert_eq!(
        items(&mut screen, "編輯"),
        ["復原", "重做", "剪下", "拷貝", "貼上", "全選"]
    );
    assert_eq!(
        items(&mut screen, "輔助說明"),
        ["Purrdr 輔助說明", "聯絡支援⋯", "回報問題⋯", "匯出診斷記錄⋯"]
    );
}

#[gpui_kit::test]
fn help_opens_the_project_pages(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen.choose("Purrdr Help");
    assert_eq!(
        screen.cx.opened_url().as_deref(),
        Some("https://github.com/raychiutw/purrdr.desktop#readme")
    );
    screen.choose("Report a Problem…");
    assert_eq!(
        screen.cx.opened_url().as_deref(),
        Some("https://github.com/raychiutw/purrdr.desktop/issues")
    );
}

#[gpui_kit::test]
fn help_opens_with_the_usual_keys(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen.press("cmd-?");
    assert_eq!(
        screen.cx.opened_url().as_deref(),
        Some("https://github.com/raychiutw/purrdr.desktop#readme")
    );
}

#[gpui_kit::test]
fn the_edit_menu_edits_what_i_am_writing(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    type_text(&mut screen, "retry");
    assert!(!screen.can_choose("Copy"));
    screen.choose("Select All");
    screen.choose("Copy");
    assert_eq!(clipboard(&screen).as_deref(), Some("retry"));
    screen.choose("Cut");
    assert_eq!(written(&mut screen), "");
    screen.choose("Paste");
    assert_eq!(written(&mut screen), "retry");
    screen.choose("Undo");
    assert_eq!(written(&mut screen), "");
    screen.choose("Redo");
    assert_eq!(written(&mut screen), "retry");
}

#[gpui_kit::test]
fn the_edit_menu_copies_what_is_selected_in_the_conversation(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    let main = screen.main;
    let bubble = screen.look_up("Claude Code: Shipped it today").bounds();
    let start = point(bubble.left() + px(13.), bubble.center().y);
    let end = point(bubble.right() - px(2.), bubble.center().y);
    let none = Modifiers::default();
    let mut pointer = VisualTestContext::from_window(main, screen.cx);
    pointer.simulate_mouse_down(start, MouseButton::Left, none);
    pointer.simulate_mouse_move(end, MouseButton::Left, none);
    pointer.simulate_mouse_up(end, MouseButton::Left, none);
    screen.settle();
    screen.choose("Copy");
    assert_eq!(clipboard(&screen).as_deref(), Some("Shipped it today"));
}

#[gpui_kit::test]
fn the_edit_menu_offers_only_what_the_terminal_can_do(cx: &mut TestAppContext) {
    let mut screen = reading(cx);
    let main = screen.main;
    screen.click(main, "show-terminal");
    let host = screen.computer.host.clone();
    host.terminal().shows("\x1b[1;1Hagain and again");
    screen.settle();
    screen.settle();
    assert_eq!(chosen(&mut screen), ["Paste"]);
    screen
        .cx
        .update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("pasted".into())));
    screen.choose("Paste");
    assert!(host.terminal().take_typed().contains("pasted"));

    let terminal = screen.find(main, "terminal").bounds();
    let from = terminal.origin + point(px(14.), px(18.));
    let to = from + point(px(300.), px(0.));
    screen.step(main, |window, cx| window.drag(from, to, cx));
    assert_eq!(chosen(&mut screen), ["Copy", "Paste"]);
    screen.choose("Copy");
    assert!(clipboard(&screen).unwrap_or_default().contains("again"));
    assert_eq!(host.terminal().typed(), "");
}

#[gpui_kit::test]
fn the_edit_menu_offers_nothing_where_nothing_can_be_edited(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    assert_eq!(chosen(&mut screen), [""; 0]);
}
