use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::{MenuLine, System};
use purrdr_desktop_testing::{FakeChat, FakeHost, claude_offers};
use serde_json::{Value, json};
use support::{Screen, add_host};

const CODE: &str = "/home/ada/code";
const TOOLS: &str = "/home/ada/code/refund-tools";

fn filling(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    filling_on(system, |_| {}, cx)
}

fn filling_on(
    system: System,
    prepare: impl FnOnce(&FakeHost),
    cx: &mut TestAppContext,
) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    let host = screen.computer.host.clone();
    host.offers_for("claude", claude_offers());
    host.has_folders("/home/ada", ["code", "music"]);
    host.has_folders(CODE, ["ledger", "refund-tools"]);
    prepare(&host);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    click(&mut screen, "new-chat-from-sidebar");
    screen
}

fn picking(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = filling(System::Mac, cx);
    choose(&mut screen, "new-chat-workspace", "Choose Another Folder…");
    screen
}

fn click(screen: &mut Screen, id: impl Into<gpui_kit::ElementId>) {
    let main = screen.main;
    screen.click(main, id);
}

fn choose(screen: &mut Screen, id: &'static str, wanted: &str) {
    click(screen, id);
    let main = screen.main;
    screen.pick(main, wanted);
}

fn has(screen: &mut Screen, id: &'static str) -> bool {
    let main = screen.main;
    screen.has(main, id)
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn label(screen: &mut Screen, id: &'static str) -> String {
    let main = screen.main;
    let found = screen.find(main, id);
    found.label().unwrap_or_default().to_owned()
}

fn is_off(screen: &mut Screen, id: &'static str) -> bool {
    let main = screen.main;
    screen.find(main, id).disabled() == Some(true)
}

fn started(screen: &Screen, kind: &str) -> Value {
    screen.computer.host.asked_to(kind).remove(0)
}

fn menu(screen: &mut Screen, id: &'static str) -> Vec<(String, String, bool)> {
    click(screen, id);
    let lines = screen.panels.menu().expect("選單").into_iter();
    let lines = lines.map(|line| match line {
        MenuLine::Choice {
            name,
            detail,
            is_checked,
            ..
        } => (name, detail.unwrap_or_default(), is_checked),
        _ => ("—".to_owned(), String::new(), false),
    });
    lines.collect()
}

fn lines(expected: &[(&str, &str, bool)]) -> Vec<(String, String, bool)> {
    let lines = expected.iter();
    let lines = lines.map(|(name, detail, on)| ((*name).into(), (*detail).into(), *on));
    lines.collect()
}

#[gpui_kit::test]
fn a_folder_is_chosen_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = picking(cx);
    let main = screen.main;
    assert_eq!(screen.find(main, "folders").focused(), Some(true));
    assert!(screen.is_painted(main, "folders", 0xFF_FF_FF));
    assert_eq!(label(&mut screen, "folder-trail"), "Studio Mac › Home");
    screen.press("down");
    screen.press("right");
    let trail = "Studio Mac › Home › code";
    assert_eq!(label(&mut screen, "folder-trail"), trail);
    screen.press("left");
    assert_eq!(label(&mut screen, "folder-trail"), "Studio Mac › Home");
    screen.press("down");
    screen.press("right");
    screen.press("down");
    screen.press("down");
    assert_eq!(screen.find(main, TOOLS).selected(), Some(true));
    screen.press("enter");
    assert!(!has(&mut screen, "folders"));
    let chosen = label(&mut screen, "new-chat-workspace");
    assert_eq!(chosen, "Workspace: refund-tools");
    let told = "A new workspace opens in this folder.";
    assert!(shows(&mut screen, told));
    click(&mut screen, "start-chat");
    screen.settle();
    assert_eq!(started(&screen, "workspace.create")["cwd"], TOOLS);
}

#[gpui_kit::test]
fn a_folder_is_chosen_with_the_mouse(cx: &mut TestAppContext) {
    let mut screen = picking(cx);
    click(&mut screen, CODE);
    assert_eq!(label(&mut screen, "folder-trail"), "Studio Mac › Home");
    click(&mut screen, "use-folder");
    assert!(!has(&mut screen, "folders"));
    let chosen = label(&mut screen, "new-chat-workspace");
    assert_eq!(chosen, "Workspace: code");
}

#[gpui_kit::test]
fn escape_keeps_the_workspace(cx: &mut TestAppContext) {
    let mut screen = picking(cx);
    screen.press("down");
    screen.press("escape");
    assert!(!has(&mut screen, "folders"));
    let chosen = label(&mut screen, "new-chat-workspace");
    assert_eq!(chosen, "Workspace: payments");
    assert!(has(&mut screen, "start-chat"));
}

#[gpui_kit::test]
fn a_folder_that_cannot_be_opened_says_why(cx: &mut TestAppContext) {
    let mut screen = picking(cx);
    let refusal = json!({"type": "error", "code": "directory_unreadable", "message": "?"});
    let host = screen.computer.host.clone();
    host.refuses_to("directory.list", Some(refusal));
    screen.press("down");
    screen.press("right");
    assert!(shows(&mut screen, "Can’t Open This Folder"));
    let why = "You don’t have permission to open it on Studio Mac.";
    assert!(shows(&mut screen, why));
    assert!(is_off(&mut screen, "use-folder"));
    assert!(!is_off(&mut screen, "folder-above"));
    host.refuses_to("directory.list", None);
    click(&mut screen, "look-at-folder-again");
    assert!(shows(&mut screen, "ledger"));
    assert!(!is_off(&mut screen, "use-folder"));
}

#[gpui_kit::test]
fn the_choices_say_what_the_host_uses_by_default(cx: &mut TestAppContext) {
    let mut screen = filling(System::Mac, cx);
    let models = [
        ("Default (Sonnet)", "", true),
        ("—", "", false),
        ("Sonnet", "", false),
        ("Opus", "", false),
        ("Haiku", "", false),
    ];
    assert_eq!(menu(&mut screen, "new-chat-model"), lines(&models));
    let main = screen.main;
    screen.pick(main, "Opus");
    let efforts = [
        ("Default (High)", "", true),
        ("—", "", false),
        ("High", "", false),
        ("Max", "", false),
    ];
    assert_eq!(menu(&mut screen, "new-chat-effort"), lines(&efforts));
    screen.pick(main, "Max");
    let modes = [
        ("Default (Normal)", "Uses the setting on Studio Mac.", true),
        ("—", "", false),
        (
            "Normal",
            "Asks before it edits files or runs commands.",
            false,
        ),
        (
            "Accept Edits",
            "Edits files without asking. Still asks before commands.",
            false,
        ),
        ("Plan", "Only reads and plans. Doesn’t change files.", false),
        (
            "Auto",
            "Claude decides when to ask. Some commands may run without asking.",
            false,
        ),
    ];
    assert_eq!(menu(&mut screen, "new-chat-mode"), lines(&modes));
    screen.pick(main, "Plan");
    assert_eq!(label(&mut screen, "new-chat-model"), "Model: Opus");
    let effort = label(&mut screen, "new-chat-effort");
    assert_eq!(effort, "Reasoning Effort: Max");
    let mode = label(&mut screen, "new-chat-mode");
    assert_eq!(mode, "Permission Mode: Plan");
    click(&mut screen, "start-chat");
    screen.settle();
    let started = started(&screen, "agent.start");
    assert_eq!(started["model"], "opus");
    assert_eq!(started["effort"], "max");
    assert_eq!(started["permission_mode"], "plan");
}

#[gpui_kit::test]
fn an_agent_without_choices_shows_none(cx: &mut TestAppContext) {
    let mut screen = filling(System::Mac, cx);
    choose(&mut screen, "new-chat-agent", "Codex");
    for id in ["new-chat-model", "new-chat-effort", "new-chat-mode"] {
        assert!(!has(&mut screen, id), "{id}");
    }
    assert!(!shows(&mut screen, "Host default"));
}

#[gpui_kit::test]
fn an_old_host_uses_its_own_permission_mode(cx: &mut TestAppContext) {
    let is_old = |host: &FakeHost| host.lacks("launch_permission_modes");
    let mut screen = filling_on(System::CURRENT, is_old, cx);
    assert!(has(&mut screen, "new-chat-model"));
    assert!(!has(&mut screen, "new-chat-mode"));
    assert!(shows(&mut screen, "Host default"));
    let update = "Update the host service to choose one here.";
    assert!(shows(&mut screen, update));
    assert!(!is_off(&mut screen, "start-chat"));
}

#[gpui_kit::test]
fn a_refused_choice_can_be_taken_back_while_the_choices_cannot_be_read(cx: &mut TestAppContext) {
    let mut screen = filling(System::Mac, cx);
    choose(&mut screen, "new-chat-mode", "Plan");
    let refusal = |code: &str| Some(json!({"type": "error", "code": code, "message": "?"}));
    let host = screen.computer.host.clone();
    host.refuses_to("agent.start", refusal("value_not_offered"));
    host.refuses_to("agent.launch_options", refusal("internal_error"));
    click(&mut screen, "start-chat");
    screen.settle();
    let mode = label(&mut screen, "new-chat-mode");
    assert_eq!(mode, "Permission Mode: Plan");
    let modes = [
        ("Host default", "Uses the setting on Studio Mac.", false),
        ("—", "", false),
        ("Plan", "", true),
    ];
    assert_eq!(menu(&mut screen, "new-chat-mode"), lines(&modes));
    let main = screen.main;
    screen.pick(main, "Host default");
    assert!(!has(&mut screen, "new-chat-mode"));
    assert!(shows(&mut screen, "Host default"));
}

#[gpui_kit::test]
fn a_terminal_alone_opens_ready_to_type(cx: &mut TestAppContext) {
    let mut screen = filling(System::Mac, cx);
    choose(&mut screen, "new-chat-agent", "Terminal Only");
    assert_eq!(label(&mut screen, "new-chat-agent"), "Agent: Terminal Only");
    assert!(!has(&mut screen, "first-message"));
    assert!(!has(&mut screen, "new-chat-model"));
    assert_eq!(label(&mut screen, "start-chat"), "Open Terminal");
    click(&mut screen, "start-chat");
    screen.settle();
    let main = screen.main;
    assert_eq!(screen.find(main, "terminal").focused(), Some(true));
    assert_eq!(label(&mut screen, "chat-title"), "Terminal");
    assert_eq!(label(&mut screen, "chat-place"), "Studio Mac · payments");
    assert!(!has(&mut screen, "show-conversation"));
    screen.press("l");
    screen.press("s");
    assert_eq!(screen.computer.host.terminal().typed(), "ls");
    screen.click_label(main, "Refund retries, Idle, Studio Mac");
    assert!(!has(&mut screen, "terminal"));
    assert_eq!(label(&mut screen, "chat-title"), "Refund retries");
}

#[gpui_kit::test]
fn a_mode_that_was_not_applied_is_told_above_the_composer(cx: &mut TestAppContext) {
    let reads_normal = |host: &FakeHost| host.reads_modes([Some("normal")]);
    let mut screen = filling_on(System::Mac, reads_normal, cx);
    choose(&mut screen, "new-chat-mode", "Plan");
    click(&mut screen, "start-chat");
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    let told = "The Chat Started, but the Permission Mode Is Still Normal";
    assert!(shows(&mut screen, told));
    let next = "You can change it again in the message box.";
    assert!(shows(&mut screen, next));
    click(&mut screen, "show-terminal");
    click(&mut screen, "show-conversation");
    assert!(!shows(&mut screen, told));
}
