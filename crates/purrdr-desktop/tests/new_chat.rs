use crate::support;

use gpui_kit::test::{ElementSnapshot, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, ScrollDelta, TestAppContext, point, px};
use purrdr_desktop::{MenuLine, System};
use purrdr_desktop_testing::{FakeChat, FakeHost, herdr_error, may_have_reached_herdr};
use serde_json::Value;
use support::{Screen, add_host, type_text};

const COMPOSER: &str = "Message Claude Code";
const START_BUTTON: &str = "start-chat";
const NEW_CHAT: &str = if cfg!(target_os = "macos") {
    "cmd-n"
} else {
    "ctrl-n"
};
const START: &str = if cfg!(target_os = "macos") {
    "cmd-enter"
} else {
    "ctrl-enter"
};

fn with_chats(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    with_a_host(system, |_| {}, cx)
}

fn with_a_host(
    system: System,
    prepare: impl FnOnce(&FakeHost),
    cx: &mut TestAppContext,
) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    prepare(&screen.computer.host);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Notes").workspace("notes"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen
}

fn filling(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = with_chats(System::CURRENT, cx);
    screen.press(NEW_CHAT);
    type_text(&mut screen, "Check the refunds");
    screen
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn click(screen: &mut Screen, id: &'static str) {
    let main = screen.main;
    screen.click(main, id);
}

fn is_off(screen: &mut Screen, id: &'static str) -> bool {
    let main = screen.main;
    screen.find(main, id).disabled() == Some(true)
}

fn is_filling(screen: &mut Screen) -> bool {
    let main = screen.main;
    screen.has(main, START_BUTTON)
}

fn label(screen: &mut Screen, id: &'static str) -> String {
    let main = screen.main;
    let found = screen.find(main, id);
    found.label().unwrap_or_default().to_owned()
}

fn first_message(screen: &mut Screen) -> ElementSnapshot {
    let main = screen.main;
    let label = "First Message (Optional)";
    let found = screen.step(main, |window, _| window.find_all_by_label(label));
    let mut found = found.into_iter();
    let field = found.find(|found| found.role() != Some(Role::Heading));
    field.expect("第一則訊息")
}

fn written(screen: &mut Screen) -> String {
    let found = first_message(screen);
    found.value().unwrap_or_default().to_owned()
}

fn refuses(screen: &Screen, asked: &'static str, refusal: Value) {
    screen.computer.host.refuses_to(asked, Some(refusal));
}

fn line(name: &str, detail: Option<&str>, is_checked: bool, is_disabled: bool) -> MenuLine {
    MenuLine::Choice {
        name: name.to_owned(),
        detail: detail.map(str::to_owned),
        mark: None,
        is_checked,
        is_disabled,
    }
}

#[gpui_kit::test]
fn a_chat_is_started_with_the_keyboard_and_opens_ready_to_write(cx: &mut TestAppContext) {
    let mut screen = filling(cx);
    assert_eq!(label(&mut screen, "new-chat-host"), "Host: Studio Mac");
    assert_eq!(label(&mut screen, "new-chat-agent"), "Agent: Claude Code");
    assert!(shows(&mut screen, "A new tab opens in this workspace."));
    screen.press("enter");
    type_text(&mut screen, "today");
    assert!(is_filling(&mut screen));
    screen.press(START);
    screen.settle();
    assert!(!is_filling(&mut screen));
    assert_eq!(screen.look_up(COMPOSER).focused(), Some(true));
    let agent = screen.computer.host.agent();
    assert_eq!(agent.prompts(), ["Check the refunds\ntoday"]);
}

#[gpui_kit::test]
fn tab_reaches_every_choice_and_leaves_the_message(cx: &mut TestAppContext) {
    let mut screen = filling(cx);
    let main = screen.main;
    let reached = |screen: &mut Screen, keys: &str, id: &'static str| {
        for _ in 0..12 {
            if screen.find(main, id).focused() == Some(true) {
                return;
            }
            screen.press(keys);
        }
        panic!("走不到 {id}");
    };
    reached(&mut screen, "tab", "leave-new-chat");
    reached(&mut screen, "tab", START_BUTTON);
    for _ in 0..4 {
        screen.press("shift-tab");
        if first_message(&mut screen).focused() == Some(true) {
            break;
        }
    }
    assert_eq!(first_message(&mut screen).focused(), Some(true));
    reached(&mut screen, "shift-tab", "new-chat-workspace");
    reached(&mut screen, "shift-tab", "new-chat-agent");
    reached(&mut screen, "shift-tab", "new-chat-host");
    assert_eq!(written(&mut screen), "Check the refunds");
}

#[gpui_kit::test]
fn the_menus_say_what_the_host_offers(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    let office = screen.computer.another_host();
    screen.computer.host = office.clone();
    add_host(&mut screen, "Office PC");
    office.goes_offline();
    screen.settle();
    click(&mut screen, "new-chat-from-sidebar");
    click(&mut screen, "new-chat-host");
    let hosts = [
        line("Studio Mac", None, true, false),
        line("Office PC", Some("Offline"), false, true),
    ];
    assert_eq!(screen.panels.menu(), Some(hosts.to_vec()));
    screen.pick(main, "Studio Mac");
    click(&mut screen, "new-chat-workspace");
    let workspaces = [
        line("payments", Some("~/payments"), true, false),
        line("notes", Some("~/notes"), false, false),
        MenuLine::Separator,
        line("Choose Another Folder…", None, false, false),
    ];
    assert_eq!(screen.panels.menu(), Some(workspaces.to_vec()));
    screen.pick(main, "notes");
    let chosen = label(&mut screen, "new-chat-workspace");
    assert_eq!(chosen, "Workspace: notes");
}

#[gpui_kit::test]
fn other_systems_choose_from_their_own_menus(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Windows, cx);
    click(&mut screen, "new-chat-from-sidebar");
    let main = screen.main;
    click(&mut screen, "new-chat-workspace");
    screen.pick(main, "notes, ~/notes");
    let chosen = label(&mut screen, "new-chat-workspace");
    assert_eq!(chosen, "Workspace: notes");
}

#[gpui_kit::test]
fn nothing_can_be_changed_while_the_chat_starts(cx: &mut TestAppContext) {
    let mut screen = filling(cx);
    screen.computer.host.does_not_answer("tab.create");
    click(&mut screen, START_BUTTON);
    assert_eq!(label(&mut screen, START_BUTTON), "Starting…");
    for id in [
        START_BUTTON,
        "new-chat-host",
        "new-chat-agent",
        "new-chat-workspace",
        "leave-new-chat",
    ] {
        assert!(is_off(&mut screen, id), "{id}");
    }
    type_text(&mut screen, " and more");
    assert_eq!(written(&mut screen), "Check the refunds");
}

#[gpui_kit::test]
fn a_list_that_cannot_be_read_after_an_unsure_start_can_be_read_again(cx: &mut TestAppContext) {
    let mut screen = filling(cx);
    let host = screen.computer.host.clone();
    refuses(&screen, "agent.start", may_have_reached_herdr());
    refuses(&screen, "agents.installed", herdr_error("something_else"));
    click(&mut screen, START_BUTTON);
    screen.settle();
    assert!(shows(&mut screen, "The Chat May or May Not Have Started"));
    assert!(is_off(&mut screen, START_BUTTON));
    host.refuses_to("agents.installed", None);
    let main = screen.main;
    let down = ScrollDelta::Pixels(point(px(0.), px(-400.)));
    screen.step(main, |window, cx| {
        window.scroll("new-chat-kinds", down, cx);
    });
    click(&mut screen, "look-again");
    screen.settle();
    assert!(!is_off(&mut screen, START_BUTTON));
    let told = "The chat isn’t on Studio Mac, but there’s a new tab in payments that may be empty. You can start the chat again.";
    assert!(shows(&mut screen, told));
}

#[gpui_kit::test]
fn a_chat_that_did_not_start_says_why_and_keeps_what_is_written(cx: &mut TestAppContext) {
    let mut screen = filling(cx);
    refuses(&screen, "tab.create", herdr_error("workspace_not_found"));
    click(&mut screen, START_BUTTON);
    assert!(shows(&mut screen, "The Chat Didn’t Start"));
    let why = "That workspace was closed. Choose another one, then try again.";
    assert!(shows(&mut screen, why));
    assert_eq!(written(&mut screen), "Check the refunds");
    assert!(!is_off(&mut screen, START_BUTTON));
}

fn asks_before_what_is_written_is_lost(system: System, cx: &mut TestAppContext) {
    let mut screen = with_chats(system, cx);
    let main = screen.main;
    click(&mut screen, "new-chat-from-sidebar");
    type_text(&mut screen, "Check the refunds");
    let chat = "Refund retries, Idle, Studio Mac";
    for _ in 0..2 {
        screen.click_label(main, chat);
        assert!(screen.is_asked(main, "Discard This New Chat?"));
        screen.answer(main, false);
        assert_eq!(written(&mut screen), "Check the refunds");
    }
    screen.click_label(main, chat);
    screen.answer(main, true);
    assert!(!is_filling(&mut screen));
    assert_eq!(screen.look_up(COMPOSER).focused(), Some(true));

    click(&mut screen, "new-chat-from-sidebar");
    assert_eq!(written(&mut screen), "");
    click(&mut screen, "leave-new-chat");
    assert!(!is_filling(&mut screen));
    assert!(shows(&mut screen, COMPOSER));
}

#[gpui_kit::test]
fn a_mac_asks_before_what_is_written_is_lost(cx: &mut TestAppContext) {
    asks_before_what_is_written_is_lost(System::Mac, cx);
}

#[gpui_kit::test]
fn other_systems_ask_before_what_is_written_is_lost(cx: &mut TestAppContext) {
    asks_before_what_is_written_is_lost(System::Windows, cx);
}

#[gpui_kit::test]
fn a_computer_that_only_watches_says_how_to_change_that(cx: &mut TestAppContext) {
    let only_watches = |host: &FakeHost| host.terminal().is_read_only();
    let mut screen = with_a_host(System::CURRENT, only_watches, cx);
    screen.press(NEW_CHAT);
    assert!(shows(
        &mut screen,
        "This Computer Can Only Watch Studio Mac"
    ));
    let how = "To start chats, pair again on Studio Mac without choosing read-only, or choose another host.";
    assert!(shows(&mut screen, how));
    assert!(is_off(&mut screen, START_BUTTON));
    assert!(!is_off(&mut screen, "new-chat-host"));
}

#[gpui_kit::test]
fn an_old_host_is_to_be_updated_first(cx: &mut TestAppContext) {
    let is_old = |host: &FakeHost| host.is_version("0.21.0");
    let mut screen = with_a_host(System::CURRENT, is_old, cx);
    screen.press(NEW_CHAT);
    let update = "Update the Host Service to Start Chats from Here";
    assert!(shows(&mut screen, update));
    assert!(shows(&mut screen, "purrdr update"));
    assert!(is_off(&mut screen, START_BUTTON));
}

#[gpui_kit::test]
fn the_terminal_keeps_ctrl_n(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Linux, cx);
    let main = screen.main;
    screen.click_label(main, "Refund retries, Idle, Studio Mac");
    screen.click_label(main, "Terminal");
    screen.press("ctrl-n");
    assert!(!is_filling(&mut screen));
}

#[gpui_kit::test]
fn a_narrow_window_goes_back_to_the_list_after_leaving(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::CURRENT, cx);
    screen.resize(500.);
    screen.press(NEW_CHAT);
    assert!(is_filling(&mut screen));
    click(&mut screen, "leave-new-chat");
    assert!(shows(&mut screen, "Refund retries, Idle, Studio Mac"));
}
