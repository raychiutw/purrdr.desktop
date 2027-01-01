use crate::support;

use std::time::Duration;

use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, MouseDownEvent, MouseUpEvent, OwnedMenuItem, PlatformInput, TestAppContext,
    px, size,
};
use purrdr_desktop::{COMMANDS, System, composer_input};
use purrdr_desktop_core::{Action, Language, LanguageChoice, Viewer};
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage, approval, claude_controls, command};
use support::{Notices, Screen, TrayArea, add_host, open_host_page};

const REFUNDS: &str = "Refund retries, Working, Studio Mac";
const NOTES: &str = "Release notes, Idle, Studio Mac";
const FIELD: &str = "Message Claude Code";
const TITLE: &str = "Refund retries · Studio Mac";
const OPEN: &str = "Open in New Window";

fn with_chats(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    showing_chats(Screen::open_as(system, cx))
}

fn showing_chats(mut screen: Screen<'_>) -> Screen<'_> {
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a1", "Retries work now.")]);
    host.writes("t2", [FakeMessage::agent("n1", "Notes are ready.")]);
    host.shows([
        FakeChat::new("t1", "Refund retries").status("working"),
        FakeChat::new("t2", "Release notes").workspace("docs"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, NOTES);
    screen
}

fn pick(screen: &mut Screen, chat: &str, wanted: &str) {
    let main = screen.main;
    screen.right_click_label(main, chat);
    screen.pick(main, wanted);
    screen.settle();
}

fn with_a_window(system: System, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = with_chats(system, cx);
    pick(&mut screen, REFUNDS, OPEN);
    let window = screen.other_window().expect("聊天視窗");
    (screen, window)
}

fn is_in_front(screen: &Screen, window: AnyWindowHandle) -> bool {
    screen.cx.read(gpui_kit::App::active_window) == Some(window)
}

fn chat_label(screen: &mut Screen, window: AnyWindowHandle, id: &'static str) -> String {
    let shown = screen.find(window, id);
    shown.label().expect("有文字").to_owned()
}

fn listed(screen: &mut Screen) -> Vec<(String, bool)> {
    screen.cx.run_until_parked();
    let menus = screen.cx.update(|cx| cx.get_menus()).expect("選單列");
    let menu = menus.into_iter().find(|menu| menu.name == "Window");
    let items = menu.expect("視窗選單").items.into_iter();
    items
        .filter_map(|item| match item {
            OwnedMenuItem::Action {
                name,
                action,
                checked,
                ..
            } if action.name() == "purrdr::ShowWindow" => Some((name, checked)),
            _ => None,
        })
        .collect()
}

fn remove(screen: &mut Screen, window: AnyWindowHandle) {
    screen.step(window, |window, _| window.remove_window());
}

fn opens_beside(system: System, cx: &mut TestAppContext) {
    let (mut screen, window) = with_a_window(system, cx);
    let main = screen.main;
    assert!(is_in_front(&screen, window));
    assert_eq!(chat_label(&mut screen, window, "chat-title"), TITLE);
    assert_eq!(
        chat_label(&mut screen, window, "chat-place"),
        "payments · Claude Code"
    );
    assert_eq!(chat_label(&mut screen, main, "chat-title"), "Release notes");
    assert!(screen.shows(window, "Claude Code: Retries work now."));
    assert!(screen.shows(main, "Claude Code: Notes are ready."));
}

#[gpui_kit::test]
fn a_chat_opens_beside_the_main_window_on_a_mac(cx: &mut TestAppContext) {
    opens_beside(System::Mac, cx);
}

#[gpui_kit::test]
fn a_chat_opens_beside_the_main_window_on_windows(cx: &mut TestAppContext) {
    opens_beside(System::Windows, cx);
}

#[gpui_kit::test]
fn a_double_click_opens_the_chat_once(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    for _ in 0..2 {
        screen.step(main, |window, cx| {
            let found = window.find_by_label(REFUNDS);
            let id = found.path().last().expect("元件有識別碼").clone();
            window.double_click(id, cx);
        });
    }
    assert_eq!(screen.cx.windows().len(), 2);
    let window = screen.other_window().expect("聊天視窗");
    assert!(is_in_front(&screen, window));
}

#[gpui_kit::test]
fn a_double_click_in_a_narrow_window_opens_the_chat_too(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    screen.resize(500.);
    screen.click(main, "toggle-sidebar");
    let place = screen.step(main, |window, _| {
        window.find_by_label(REFUNDS).bounds().center()
    });
    for click_count in [1, 2] {
        screen.step(main, |window, cx| {
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    position: place,
                    click_count,
                    ..MouseDownEvent::default()
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    position: place,
                    click_count,
                    ..MouseUpEvent::default()
                }),
                cx,
            );
        });
        screen.settle();
    }
    let window = screen.other_window().expect("聊天視窗");
    assert!(is_in_front(&screen, window));
}

#[gpui_kit::test]
fn the_chat_menu_opens_a_window_and_then_acts_on_it(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    screen.come_back(main);
    screen.choose(OPEN);
    let window = screen.other_window().expect("聊天視窗");
    assert!(!screen.can_choose(OPEN));
    assert!(!screen.can_choose("Next Chat"));
    screen.choose("Show Terminal");
    assert!(screen.has(window, "terminal"));
    assert!(!screen.has(main, "terminal"));
    screen.choose("Show Conversation");
    assert!(!screen.has(window, "terminal"));
    screen.choose("Pin Chat");
    assert!(screen.can_choose("Unpin Chat"));
}

#[gpui_kit::test]
fn both_windows_share_what_i_write_and_it_goes_once(cx: &mut TestAppContext) {
    let (mut screen, window) = with_a_window(System::Mac, cx);
    let main = screen.main;
    screen.click_label(main, REFUNDS);
    screen.come_back(window);
    screen.cx.simulate_input(window, "Also update the docs");
    screen.settle();
    let written = |screen: &mut Screen| {
        screen.cx.update(|cx| {
            let input = composer_input(&Viewer::Main, cx).expect("輸入框");
            input.read(cx).value().to_string()
        })
    };
    assert_eq!(written(&mut screen), "Also update the docs");
    screen.press("enter");
    assert_eq!(written(&mut screen), "");
    assert!(screen.shows(main, "You: Also update the docs"));
    assert!(screen.shows(window, "You: Also update the docs"));
    assert!(screen.shows(window, FIELD));
}

#[gpui_kit::test]
fn a_chat_window_has_the_whole_input(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    screen.computer.host.is_set_to(claude_controls());
    pick(&mut screen, REFUNDS, OPEN);
    let window = screen.other_window().expect("聊天視窗");
    let main = screen.main;
    let model = chat_label(&mut screen, window, "model");
    assert!(model.starts_with("Model: "), "{model}");
    let token = ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat();
    screen.cx.simulate_input(window, &token);
    screen.settle();
    screen.press("enter");
    assert!(screen.has(window, "back-to-editing"));
    assert!(!screen.has(main, "back-to-editing"));
    let host = screen.computer.host.clone();
    assert!(host.agent().prompts().is_empty());
    screen.click(window, "send-anyway");
    screen.settle();
    assert_eq!(host.agent().prompts(), [token]);
    screen.choose("Attach Files…");
    assert!(screen.cx.did_prompt_for_paths());
}

#[gpui_kit::test]
fn the_command_menu_follows_the_cursor_of_the_window_in_front(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let host = screen.computer.host.clone();
    host.has_commands([command("refund-report", "project", "Summarize refunds")]);
    pick(&mut screen, REFUNDS, OPEN);
    let window = screen.other_window().expect("聊天視窗");
    let main = screen.main;
    screen.cx.simulate_input(window, "Hi /re");
    screen.settle();
    assert!(screen.has(window, "slash-menu"));
    for _ in 0..3 {
        screen.press("left");
    }
    assert!(!screen.has(window, "slash-menu"));

    screen.come_back(main);
    screen.click_label(main, REFUNDS);
    let input = screen.cx.update(|cx| composer_input(&Viewer::Main, cx));
    let id = ("input", input.expect("輸入框").entity_id());
    screen.click(main, id);
    screen.cx.simulate_keystrokes(main, "end");
    screen.settle();
    assert!(screen.has(main, "slash-menu"));

    screen.come_back(window);
    assert!(!screen.has(window, "slash-menu"));
}

#[gpui_kit::test]
fn the_window_menu_lists_every_window(cx: &mut TestAppContext) {
    let (mut screen, window) = with_a_window(System::Mac, cx);
    let main = screen.main;
    let names = |main, chat| [("Purrdr".to_owned(), main), (TITLE.to_owned(), chat)];
    assert_eq!(listed(&mut screen), names(false, true));
    screen.choose("Purrdr");
    assert!(is_in_front(&screen, main));
    assert_eq!(listed(&mut screen), names(true, false));
    screen.choose(TITLE);
    assert!(is_in_front(&screen, window));
    screen.choose("Bring All to Front");
    assert!(is_in_front(&screen, window));
    remove(&mut screen, window);
    assert_eq!(listed(&mut screen).len(), 1);
}

#[gpui_kit::test]
fn closing_a_chat_window_asks_nothing_and_leaves_the_agent_alone(cx: &mut TestAppContext) {
    let (mut screen, window) = with_a_window(System::Mac, cx);
    screen.come_back(window);
    screen.choose("Close Window");
    assert_eq!(screen.cx.windows(), [screen.main]);
    assert!(screen.panels.question().is_none());
    assert!(screen.computer.host.asked_to("tab.close").is_empty());
    assert_eq!(screen.computer.host.open_conversations(), 1);
}

#[gpui_kit::test]
fn a_chat_window_stays_when_the_main_window_closes(cx: &mut TestAppContext) {
    let tray = TrayArea::missing();
    let computer = Computer::new();
    let screen = Screen::open_beside(tray, computer, System::Linux, Notices::default(), cx);
    let mut screen = showing_chats(screen);
    pick(&mut screen, REFUNDS, OPEN);
    let window = screen.other_window().expect("聊天視窗");
    let main = screen.main;
    remove(&mut screen, main);
    assert_eq!(screen.cx.windows(), [window]);
    assert!(screen.shows(window, "Claude Code: Retries work now."));
    assert!(screen.tray.look().is_some());
    remove(&mut screen, window);
    assert!(screen.tray.look().is_none());
}

#[gpui_kit::test]
fn a_notification_brings_the_open_window_forward(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    screen.press("cmd-,");
    let settings = screen.other_window().expect("設定視窗");
    screen.click(settings, "category-notifications");
    screen.click(settings, "notify");
    remove(&mut screen, settings);
    pick(&mut screen, REFUNDS, OPEN);
    let window = screen.other_window().expect("聊天視窗");
    let main = screen.main;
    screen.come_back(main);
    let request = approval("a", "t1", "command", "ls");
    screen.computer.host.agent_requests().opens(request);
    screen.settle();
    let shown = screen.notices.shown();
    let tag = &shown.last().expect("通知").tag;
    screen.notices.click(tag);
    screen.settle();
    assert!(is_in_front(&screen, window));
    assert_eq!(chat_label(&mut screen, main, "chat-title"), "Release notes");
}

#[gpui_kit::test]
fn a_question_is_asked_in_the_window_it_came_from(cx: &mut TestAppContext) {
    let (mut screen, window) = with_a_window(System::Mac, cx);
    let main = screen.main;
    screen.choose("Rename Tab…");
    assert!(screen.has(window, "tab-name"));
    assert!(!screen.has(main, "tab-name"));
    remove(&mut screen, window);
    pick(&mut screen, NOTES, "Rename Tab…");
    assert!(screen.has(main, "tab-name"));
}

#[gpui_kit::test]
fn closing_is_asked_in_the_window_it_came_from(cx: &mut TestAppContext) {
    let (mut screen, window) = with_a_window(System::Linux, cx);
    let main = screen.main;
    screen.come_back(window);
    let mut actions = COMMANDS.iter().filter_map(|command| command.action());
    let close = actions.find(|action| action.name() == "purrdr::CloseTab");
    let close = close.expect("關閉 Tab");
    screen.cx.update(|cx| cx.dispatch_action(&*close));
    screen.settle();
    assert!(screen.has(window, "cancel"));
    assert!(!screen.has(main, "cancel"));
    remove(&mut screen, window);
    assert!(!screen.has(main, "cancel"));
    pick(&mut screen, NOTES, "Rename Tab…");
    assert!(screen.has(main, "tab-name"));
}

#[gpui_kit::test]
fn a_name_that_failed_after_its_window_closed_is_told_in_the_main_window(cx: &mut TestAppContext) {
    let (mut screen, window) = with_a_window(System::Mac, cx);
    let main = screen.main;
    screen.choose("Rename Tab…");
    screen.step(window, |window, cx| window.input("Refunds", cx));
    screen.computer.host.does_not_answer("tab.rename");
    screen.click(window, "rename-tab");
    remove(&mut screen, window);
    assert!(screen.has(main, "tab-name"));
    screen.computer.host.goes_offline();
    screen.computer.wait(Duration::from_secs(25));
    screen.settle();
    screen.click(main, "cancel-tab-name");
    assert!(!screen.has(main, "tab-name"));
}

#[gpui_kit::test]
fn a_window_says_its_tab_closed_and_closes(cx: &mut TestAppContext) {
    let (mut screen, window) = with_a_window(System::Mac, cx);
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t2", "Release notes").workspace("docs")]);
    screen.settle();
    assert!(screen.shows(window, "This Chat’s Tab Was Closed"));
    assert!(screen.shows(window, "Chat history stays on Studio Mac."));
    assert!(!screen.has(window, "chat-title"));
    screen.click(window, "close-window");
    assert_eq!(screen.cx.windows(), [screen.main]);
}

#[gpui_kit::test]
fn a_window_says_its_host_was_removed(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    let settings = open_host_page(&mut screen);
    screen.click(settings, "remove-host");
    screen.come_back(main);
    screen.choose(OPEN);
    let windows = screen.cx.windows().into_iter();
    let mut windows = windows.filter(|window| *window != main && *window != settings);
    let window = windows.next().expect("聊天視窗");
    screen.answer(settings, true);
    assert!(screen.shows(window, "Studio Mac Was Removed from This Computer"));
    screen.click(window, "add-host");
    assert!(is_in_front(&screen, main));
    assert!(screen.has(main, "pairing-link"));
}

#[gpui_kit::test]
fn a_chat_window_comes_back_where_it_was(cx: &mut TestAppContext) {
    let (mut screen, window) = with_a_window(System::Mac, cx);
    screen
        .cx
        .simulate_window_resize(window, size(px(500.), px(430.)));
    screen.settle();
    screen.cx.update(|cx| cx.shutdown());
    let saved = screen.saved();
    let saved = saved.state().windows().first().expect("聊天視窗");
    let area = saved.placement.as_ref().expect("位置").area;
    assert_eq!((area.width, area.height), (500., 430.));
}

#[gpui_kit::test]
fn opening_a_window_is_named_as_each_system_does_in_chinese(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let computer = Computer::new();
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    let mut screen = Screen::open_with(computer, System::Windows, Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let chat = "Refund retries, 閒置, Studio Mac";
    pick(&mut screen, chat, "在新視窗中開啟");
    let window = screen.other_window().expect("聊天視窗");
    assert_eq!(screen.title_of(window).as_deref(), Some(TITLE));
}
