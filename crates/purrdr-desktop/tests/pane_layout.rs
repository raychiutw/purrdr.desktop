use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeChat};
use support::{Notices, Screen, add_host};

const REFUNDS: &str = "Refund retries, Needs You, May I update the database?, Studio Mac";
const CLAUDE: &str = "Claude Code, Needs You, May I update the database?, left, 1 of 3";
const CODEX: &str = "Codex, Working, top right, 2 of 3";
const FIELD: &str = "Message Claude Code";
const TERMINAL: &str = "Terminal, bottom right, 3 of 3";

fn with_panes(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    showing_panes(Screen::open_as(system, cx))
}

fn showing_panes(mut screen: Screen<'_>) -> Screen<'_> {
    screen.resize(1180.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([
        FakeChat::new("t1", "Refund retries")
            .status("blocked")
            .said("May I update the database?", "2026-12-28T08:00:00Z"),
        FakeChat::new("t2", "Weekly report").workspace("notes"),
    ]);
    host.has_an_agent_beside("t1", "codex", "working");
    host.has_a_terminal_beside("t1");
    host.arranges(
        "t1",
        &[
            ("t1-pane", [0, 0, 120, 50]),
            ("beside-0", [120, 0, 80, 30]),
            ("beside-1", [120, 30, 80, 20]),
        ],
    );
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen
}

fn showing(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = with_panes(System::Mac, cx);
    show(&mut screen);
    screen
}

fn show(screen: &mut Screen) {
    let main = screen.main;
    screen.right_click_label(main, REFUNDS);
    screen.pick(main, "Show Layout");
    screen.settle();
}

fn label(screen: &mut Screen, id: &'static str) -> String {
    let main = screen.main;
    let found = screen.find(main, id);
    found.label().unwrap_or_default().to_owned()
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

#[gpui_kit::test]
fn the_layout_says_what_runs_in_every_pane(cx: &mut TestAppContext) {
    let mut screen = showing(cx);
    assert_eq!(label(&mut screen, "chat-title"), "Refund retries");
    let place = label(&mut screen, "chat-place");
    assert_eq!(place, "Studio Mac · payments · 3 panes");
    for pane in [CLAUDE, CODEX, TERMINAL] {
        assert!(shows(&mut screen, pane), "{pane}");
    }
    screen
        .computer
        .host
        .titles_the_terminal("beside-1", "vim notes.md");
    screen.settle();
    assert!(shows(
        &mut screen,
        "Terminal, vim notes.md, bottom right, 3 of 3"
    ));
    let main = screen.main;
    let bounds = |screen: &mut Screen, pane: &'static str| screen.find(main, pane).bounds();
    let claude = bounds(&mut screen, "t1-pane");
    let codex = bounds(&mut screen, "beside-0");
    let ratio = claude.size.width.as_f32() / codex.size.width.as_f32();
    assert!((ratio - 1.5).abs() < 0.02, "{ratio}");
    assert!(codex.size.height < claude.size.height);
}

#[gpui_kit::test]
fn a_pane_is_chosen_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = showing(cx);
    let main = screen.main;
    assert_eq!(screen.find(main, "panes").focused(), Some(true));
    assert_eq!(screen.find(main, "t1-pane").selected(), Some(true));
    screen.press("right");
    assert_eq!(screen.find(main, "beside-0").selected(), Some(true));
    screen.press("down");
    screen.press("enter");
    screen.settle();
    assert_eq!(label(&mut screen, "chat-title"), "Terminal");
    assert_eq!(screen.find(main, "terminal").focused(), Some(true));
}

#[gpui_kit::test]
fn a_pane_with_an_agent_opens_its_chat(cx: &mut TestAppContext) {
    let mut screen = showing(cx);
    let main = screen.main;
    screen.click(main, "beside-0");
    screen.settle();
    let place = label(&mut screen, "chat-place");
    assert_eq!(place, "Studio Mac · payments · Codex");
    assert_eq!(screen.look_up("Message Codex").focused(), Some(true));
}

#[gpui_kit::test]
fn escape_goes_back_to_the_chat(cx: &mut TestAppContext) {
    let mut screen = showing(cx);
    let main = screen.main;
    screen.press("escape");
    assert!(!screen.has(main, "panes"));
    let place = label(&mut screen, "chat-place");
    assert_eq!(place, "Studio Mac · payments · Claude Code");
    assert_eq!(screen.look_up(FIELD).focused(), Some(true));
}

#[gpui_kit::test]
fn other_systems_show_the_layout_from_their_own_menus(cx: &mut TestAppContext) {
    let mut screen = with_panes(System::Linux, cx);
    show(&mut screen);
    assert!(shows(&mut screen, CODEX));
}

#[gpui_kit::test]
fn a_layout_that_cannot_be_read_can_be_read_again(cx: &mut TestAppContext) {
    let mut screen = showing(cx);
    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    assert!(shows(&mut screen, "Can’t Load This Tab’s Layout"));
    screen.computer.host.comes_back();
    let main = screen.main;
    screen.click(main, "read-layout-again");
    screen.settle();
    assert!(shows(&mut screen, CODEX));
}

#[gpui_kit::test]
fn an_old_host_says_how_to_update(cx: &mut TestAppContext) {
    let mut screen = with_panes(System::Mac, cx);
    screen.computer.host.does_not_say_layouts();
    show(&mut screen);
    let told = "Update the Host Service to Show the Layout";
    assert!(shows(&mut screen, told));
    let main = screen.main;
    assert!(screen.has(main, "update-command"));
    assert!(shows(&mut screen, "Run this on Studio Mac:"));
    screen.press("escape");
    assert!(!shows(&mut screen, told));
}

#[gpui_kit::test]
fn a_tab_with_only_a_terminal_is_opened_from_the_menu(cx: &mut TestAppContext) {
    let mut screen = with_panes(System::Mac, cx);
    let host = screen.computer.host.clone();
    host.has_workspace("tools", "/home/ada/tools");
    screen.settle();
    screen.choose("tools · tools-shell");
    screen.settle();
    assert_eq!(label(&mut screen, "chat-title"), "Terminal");
    assert_eq!(label(&mut screen, "chat-place"), "Studio Mac · tools");
}

#[gpui_kit::test]
fn a_tab_with_only_a_terminal_says_where_it_is_renamed_and_closed(cx: &mut TestAppContext) {
    const WHY: &str = "Rename or Close Terminal-Only Tabs on the Host";
    let mut screen = with_panes(System::Mac, cx);
    let host = screen.computer.host.clone();
    host.has_workspace("tools", "/home/ada/tools");
    screen.settle();
    assert!(!screen.is_in_menus(WHY));
    screen.choose("tools · tools-shell");
    screen.settle();
    assert!(screen.is_in_menus(WHY));
    assert!(!screen.can_choose(WHY));
    assert!(!screen.can_choose("Rename Tab…"));
    assert!(!screen.can_choose("Close Tab…"));
}

#[gpui_kit::test]
fn the_keyboard_goes_on_after_the_chosen_pane_closed(cx: &mut TestAppContext) {
    let mut screen = showing(cx);
    for key in ["right", "down"] {
        screen.press(key);
    }
    let host = screen.computer.host.clone();
    host.leaves_only_the_agent_beside("t1", "All tests pass.");
    host.arranges("t1", &[("beside-0", [0, 0, 200, 50])]);
    screen.settle();
    let left = "Codex, Done, All tests pass., whole tab, 1 of 1";
    assert!(shows(&mut screen, left));
    screen.press("enter");
    screen.settle();
    assert!(!shows(&mut screen, left));
    assert_eq!(screen.look_up("Message Codex").focused(), Some(true));
}

#[gpui_kit::test]
fn the_layout_is_read_in_chinese(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let computer = Computer::new();
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    let screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    let mut screen = showing_panes(screen);
    let main = screen.main;
    screen.right_click_label(
        main,
        "Refund retries, 需要你, May I update the database?, Studio Mac",
    );
    screen.pick(main, "顯示版面");
    screen.settle();
    let read = screen.read_by_screen_reader(main);
    for (place, runs) in [
        ("第 1 個，共 3 個", "Claude Code"),
        ("第 2 個，共 3 個", "Codex"),
        ("第 3 個，共 3 個", "終端機"),
    ] {
        let pane = read.iter().find(|label| label.contains(place));
        assert!(pane.is_some_and(|pane| pane.starts_with(runs)), "{read:?}");
    }
}
