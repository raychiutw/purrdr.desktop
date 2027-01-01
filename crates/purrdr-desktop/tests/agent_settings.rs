use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::{MenuLine, System};
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, claude_controls, claude_offers};
use support::{Notices, Screen, add_host};

const SWITCH: &str = "agent.controls.switch";

fn talking_when(
    system: System,
    prepare: impl FnOnce(&FakeHost),
    cx: &mut TestAppContext,
) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    let host = screen.computer.host.clone();
    host.offers_for("claude", claude_offers());
    host.is_set_to(claude_controls());
    prepare(&host);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Refund retries, Idle, Studio Mac");
    screen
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

fn choose(screen: &mut Screen, id: &'static str, wanted: &str) {
    let main = screen.main;
    screen.click(main, id);
    screen.pick(main, wanted);
}

fn menu(screen: &mut Screen, id: &'static str) -> Vec<String> {
    let main = screen.main;
    screen.click(main, id);
    let lines = screen.panels.menu().expect("選單").into_iter();
    let lines = lines.map(|line| match line {
        MenuLine::Choice {
            name,
            detail,
            mark,
            is_checked,
            is_disabled,
        } => {
            let checked = if is_checked { "✓ " } else { "" };
            let off = if is_disabled { " (off)" } else { "" };
            let beside = detail.or(mark).map(|told| format!(" | {told}"));
            format!("{checked}{name}{}{off}", beside.unwrap_or_default())
        }
        MenuLine::Heading(name) | MenuLine::Pictured { name, .. } => name,
        MenuLine::Separator => "—".to_owned(),
    });
    lines.collect()
}

#[gpui_kit::test]
fn the_settings_are_shown_and_switched_in_the_field(cx: &mut TestAppContext) {
    let mut screen = talking_when(System::Mac, |_| {}, cx);
    assert_eq!(label(&mut screen, "model"), "Model: Opus");
    assert_eq!(label(&mut screen, "effort"), "Reasoning Effort: High");
    let mode = "Permission Mode: Normal";
    assert_eq!(label(&mut screen, "permission-mode"), mode);
    let models = menu(&mut screen, "model");
    assert_eq!(models, ["Sonnet | Recommended", "✓ Opus", "Haiku"]);
    assert!(screen.panels.menu_place().opens_above);
    choose(&mut screen, "model", "Sonnet");
    assert_eq!(label(&mut screen, "model"), "Model: Sonnet");
}

#[gpui_kit::test]
fn every_permission_mode_says_what_it_does(cx: &mut TestAppContext) {
    let mut screen = talking_when(System::Mac, |_| {}, cx);
    let modes = menu(&mut screen, "permission-mode");
    assert_eq!(
        modes,
        [
            "✓ Normal | Asks before it edits files or runs commands.",
            "Accept Edits | Edits files without asking. Still asks before commands.",
            "Plan | Only reads and plans. Doesn’t change files.",
            "Auto | Claude decides when to ask. Some commands may run without asking.",
        ]
    );
}

#[gpui_kit::test]
fn ultracode_is_the_last_line_of_the_effort_menu(cx: &mut TestAppContext) {
    let mut screen = talking_when(System::Mac, |_| {}, cx);
    let efforts = [
        "Low",
        "Medium",
        "✓ High | Recommended",
        "Extra High",
        "Max",
        "—",
    ];
    let shown = menu(&mut screen, "effort");
    assert_eq!(shown[..6], efforts);
    assert_eq!(shown[6..], ["Ultracode | Changes only apply to this chat."]);
    choose(&mut screen, "effort", "Ultracode");
    let on = "Reasoning Effort: High · Ultracode";
    assert_eq!(label(&mut screen, "effort"), on);
    let shown = menu(&mut screen, "effort");
    assert_eq!(
        shown[6..],
        ["✓ Ultracode | Changes only apply to this chat."]
    );
}

#[gpui_kit::test]
fn a_switch_under_way_holds_the_others_back(cx: &mut TestAppContext) {
    let quiet = |host: &FakeHost| host.does_not_answer(SWITCH);
    let mut screen = talking_when(System::Mac, quiet, cx);
    choose(&mut screen, "model", "Sonnet");
    assert_eq!(label(&mut screen, "model"), "Model: Switching to Sonnet…");
    let main = screen.main;
    for id in ["model", "effort", "permission-mode"] {
        assert_eq!(screen.find(main, id).disabled(), Some(true), "{id}");
    }
}

#[gpui_kit::test]
fn a_switch_that_failed_is_explained_and_can_be_tried_again(cx: &mut TestAppContext) {
    let busy = |host: &FakeHost| host.switches_with("busy", Some("working"));
    let mut screen = talking_when(System::Mac, busy, cx);
    choose(&mut screen, "model", "Sonnet");
    assert!(shows(&mut screen, "Still Using Opus, Not Sonnet"));
    let why = "The agent is working. Change the model once it’s done.";
    assert!(shows(&mut screen, why));
    screen.computer.host.switches_when_asked();
    let main = screen.main;
    screen.click(main, "switch-again");
    assert_eq!(label(&mut screen, "model"), "Model: Sonnet");
    assert!(!shows(&mut screen, why));
}

#[gpui_kit::test]
fn a_mode_that_is_not_turned_on_is_not_tried_again(cx: &mut TestAppContext) {
    let refuses = |host: &FakeHost| {
        host.switches_with("unsupported", Some("value_not_offered"));
    };
    let mut screen = talking_when(System::Mac, refuses, cx);
    choose(&mut screen, "permission-mode", "Auto");
    assert!(shows(&mut screen, "Still Normal, Not Auto"));
    let main = screen.main;
    assert!(!screen.has(main, "switch-again"));
}

#[gpui_kit::test]
fn an_old_host_says_how_to_update(cx: &mut TestAppContext) {
    let is_old = |host: &FakeHost| host.lacks("agent_controls");
    let mut screen = talking_when(System::Mac, is_old, cx);
    let title = "Update the Host Service to See and Change the Model";
    assert!(shows(&mut screen, title));
    assert!(shows(&mut screen, "Run this on Studio Mac:"));
    assert!(shows(&mut screen, "purrdr update"));
    let main = screen.main;
    assert!(!screen.has(main, "model"));
}

#[gpui_kit::test]
fn the_settings_are_reached_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = talking_when(System::Windows, |_| {}, cx);
    screen.press("tab tab");
    let main = screen.main;
    assert_eq!(screen.find(main, "model").focused(), Some(true));
    screen.press("enter");
    screen.press("down");
    screen.press("enter");
    assert_eq!(label(&mut screen, "model"), "Model: Sonnet");
    let label = "Reasoning Effort: High";
    assert_eq!(screen.times_read(main, label), 1);
}

#[gpui_kit::test]
fn plan_is_written_in_the_language_of_the_window(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    computer.open("en-US").apply(chinese);
    let mut screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    let host = screen.computer.host.clone();
    host.is_set_to(claude_controls());
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Refund retries, 閒置, Studio Mac");
    choose(&mut screen, "permission-mode", "規劃");
    assert_eq!(label(&mut screen, "permission-mode"), "權限模式: 規劃");
    let asked = host.asked_to(SWITCH).remove(0);
    assert_eq!(asked["value"], "plan");
}
