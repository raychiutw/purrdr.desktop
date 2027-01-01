use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{
    FakeHost, FakeMessage, FakeOtherChat, FakePlan, FakeSource, claude_controls, command,
};
use serde_json::{Value, json};
use support::{Screen, add_host, type_text};

const CHAT: &str = "nestor:a1";
const LATER: &str = "2999-01-02T03:00:00Z";
const READ: &str = "2025-11-05T04:00:00Z";
const NEXT: &str = "Check March too";

fn controls() -> Value {
    let mut controls = claude_controls();
    controls["model_options"] = json!([
        {"value": "opus", "display": "Opus"}, {"value": "sonnet", "display": "Sonnet"},
    ]);
    controls
}

fn chat() -> FakeOtherChat {
    let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
    chat.can(&["read", "send"])
}

fn talking_after<'a>(
    last_time: Option<Action>,
    prepare: impl FnOnce(&FakeHost),
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let is_chinese = last_time.is_some();
    let mut screen = Screen::open_after(last_time, cx);
    let host = screen.computer.host.clone();
    host.has_sources([FakeSource::new("nestor", "Nestor")]);
    host.shows_elsewhere([chat()]);
    host.writes(CHAT, [FakeMessage::agent("m1", "Adding them up")]);
    prepare(&host);
    screen.resize(1180.);
    add_host(&mut screen, "Studio Mac");
    screen.settle();
    let main = screen.main;
    let idle = if is_chinese { "閒置" } else { "Idle" };
    screen.click_label(main, &format!("Ledger totals, {idle}, Studio Mac"));
    screen
}

fn talking<'a>(prepare: impl FnOnce(&FakeHost), cx: &'a mut TestAppContext) -> Screen<'a> {
    talking_after(None, prepare, cx)
}

fn label(screen: &mut Screen, id: &str) -> String {
    let main = screen.main;
    let found = screen.find(main, id.to_owned());
    found.label().unwrap_or_default().to_owned()
}

fn choose(screen: &mut Screen, id: &'static str, wanted: &str) {
    let main = screen.main;
    screen.click(main, id);
    screen.pick(main, wanted);
}

#[gpui_kit::test]
fn only_the_settings_that_can_change_are_in_the_field(cx: &mut TestAppContext) {
    let mut only_the_model = controls();
    only_the_model["effort_options"] = json!([]);
    only_the_model["permission_mode_options"] = json!([]);
    let mut screen = talking(|host| host.is_set_elsewhere(CHAT, only_the_model), cx);
    let main = screen.main;
    assert_eq!(label(&mut screen, "model"), "Model: Opus");
    assert!(!screen.has(main, "effort"));
    assert!(!screen.has(main, "permission-mode"));
    choose(&mut screen, "model", "Sonnet");
    assert_eq!(label(&mut screen, "model"), "Model: Sonnet");
}

#[gpui_kit::test]
fn a_change_for_the_next_message_is_written_below_the_field(cx: &mut TestAppContext) {
    let next_turn = |host: &FakeHost| {
        host.is_set_elsewhere(CHAT, controls());
        host.switches_with("next_turn", None);
    };
    let mut screen = talking(next_turn, cx);
    choose(&mut screen, "model", "Sonnet");
    assert_eq!(label(&mut screen, "model"), "Model: Opus");
    let model = "Sonnet will be used from the next message.";
    assert_eq!(label(&mut screen, "settings-next-turn"), model);
    choose(&mut screen, "effort", "Low");
    let effort = "Reasoning effort will be Low from the next message.";
    let both = format!("{model} {effort}");
    assert_eq!(label(&mut screen, "settings-next-turn"), both);
}

#[gpui_kit::test]
fn a_change_for_the_next_message_is_told_in_chinese_too(cx: &mut TestAppContext) {
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    let next_turn = |host: &FakeHost| {
        host.is_set_elsewhere(CHAT, controls());
        host.switches_with("next_turn", None);
    };
    let mut screen = talking_after(Some(chinese), next_turn, cx);
    choose(&mut screen, "model", "Sonnet");
    let told = "從下一則訊息開始使用 Sonnet。";
    assert_eq!(label(&mut screen, "settings-next-turn"), told);
}

#[gpui_kit::test]
fn a_change_that_was_not_taken_names_the_tool(cx: &mut TestAppContext) {
    let refuses = |host: &FakeHost| {
        host.is_set_elsewhere(CHAT, controls());
        host.switches_with("not_applied", Some("refused"));
    };
    let mut screen = talking(refuses, cx);
    let main = screen.main;
    choose(&mut screen, "model", "Sonnet");
    let why = "Nestor didn’t accept the change this time. Nothing was changed.";
    assert!(screen.shows(main, why));
    screen.computer.host.switches_when_asked();
    screen.click(main, "switch-again");
    assert_eq!(label(&mut screen, "model"), "Model: Sonnet");
}

#[gpui_kit::test]
fn the_usage_of_a_chat_elsewhere_is_in_the_panel(cx: &mut TestAppContext) {
    let used = |host: &FakeHost| {
        let plan = FakePlan::of("demo@example.com", READ).used("five_hour", 41., LATER);
        host.has_plan_elsewhere(CHAT, plan);
        host.has_context_elsewhere(CHAT, 124_000, Some(200_000));
    };
    let mut screen = talking(used, cx);
    let main = screen.main;
    screen.click(main, "toggle-chat-panel");
    screen.settle();
    assert!(screen.has(main, "chat-context"));
    assert!(screen.has(main, "chat-limit-0"));
    assert!(screen.has(main, "reload-chat-usage"));
}

#[gpui_kit::test]
fn a_chat_elsewhere_without_usage_says_only_that(cx: &mut TestAppContext) {
    let mut screen = talking(|host| host.tells_usage_elsewhere(), cx);
    let main = screen.main;
    screen.click(main, "toggle-chat-panel");
    screen.settle();
    assert!(screen.shows(main, "No Usage or To-Dos for This Chat"));
    assert!(!screen.has(main, "reload-chat-usage"));
    screen
        .computer
        .host
        .lists_todos(CHAT, [("Check March", "in_progress")]);
    screen.settle();
    assert!(!screen.shows(main, "No Usage or To-Dos for This Chat"));
}

#[gpui_kit::test]
fn a_skill_of_a_chat_elsewhere_is_chosen_with_the_keyboard(cx: &mut TestAppContext) {
    let report = command("refund-report", "project", "Summarize refunds");
    let mut screen = talking(|host| host.has_commands_elsewhere(CHAT, [report]), cx);
    type_text(&mut screen, "/refund");
    screen.press("tab");
    type_text(&mut screen, "May");
    screen.press("enter");
    let host = screen.computer.host.clone();
    assert_eq!(host.agent().prompts(), ["/refund-report May"]);
}

#[gpui_kit::test]
fn a_chat_whose_skills_are_unknown_says_so(cx: &mut TestAppContext) {
    let unnamed = |host: &FakeHost| {
        host.lists_commands_elsewhere();
        let mut chat = chat();
        chat.agent = "something-new".into();
        host.shows_elsewhere([chat]);
    };
    let mut screen = talking(unnamed, cx);
    type_text(&mut screen, "/deploy");
    let told =
        "The host can’t tell which commands this chat has. You can still type one and send it.";
    assert_eq!(label(&mut screen, "slash-told"), told);
    screen.press("enter");
    let host = screen.computer.host.clone();
    assert_eq!(host.agent().prompts(), ["/deploy"]);
}

#[gpui_kit::test]
fn tab_fills_in_what_an_agent_elsewhere_suggests(cx: &mut TestAppContext) {
    let mut screen = talking(|host| host.suggests_elsewhere(CHAT, Some(NEXT)), cx);
    let main = screen.main;
    assert!(screen.shows(main, "Suggestion: Check March too, Fill In"));
    screen.press("tab");
    let host = screen.computer.host.clone();
    assert!(host.agent().prompts().is_empty());
    screen.press("enter");
    assert_eq!(host.agent().prompts(), [NEXT]);
}
