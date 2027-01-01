use crate::support;

use purrdr_desktop_core::{
    Action, Blocked, Caret, ChatContext, ChatPlan, CommandSource, SlashList, SourceTrouble, Typed,
    Wanted,
};
use purrdr_desktop_testing::{
    Computer, FakeMessage, FakeOtherChat, FakePlan, FakeSource, Herdr, claude_controls, command,
};
use serde_json::{Value, json};
use support::Running;
use support::writing::{open, opened};

const ALL: [&str; 5] = ["read", "send", "stop", "answer", "suggestion"];
const SWITCH: &str = "agent.controls.switch";
const PLAN: &str = "usage.claude";

fn controls() -> Value {
    let mut controls = claude_controls();
    controls["model_options"] = json!([
        {"value": "opus", "display": "Opus"},
        {"value": "haiku", "display": "Haiku"},
    ]);
    controls
}

fn computer(source: &str, abilities: &[&'static str]) -> Computer {
    let computer = Computer::new();
    let host = &computer.host;
    host.herdr(Herdr::NotInstalled);
    host.has_sources([FakeSource::new(source, "Nestor")]);
    let chats = ["refunds", "notes"].map(|chat| {
        host.writes(
            &format!("{source}:{chat}"),
            [FakeMessage::agent("m1", "Ready")],
        );
        FakeOtherChat::new(source, chat, chat).can(abilities)
    });
    host.shows_elsewhere(chats);
    host.switches_elsewhere();
    host.lists_commands_elsewhere();
    host.tells_usage_elsewhere();
    for chat in ["refunds", "notes"] {
        host.suggests_elsewhere(&format!("{source}:{chat}"), None);
    }
    computer
}

fn on(computer: Computer) -> Running {
    let mut running = Running::with_the_host_of(computer);
    running.finish_retries();
    open(&mut running, "refunds");
    running.settle();
    running
}

fn commands() -> [Value; 3] {
    let mut deploy = command("deploy", "project", "Ship it");
    deploy["prefix"] = "$".into();
    [
        command("check-refunds", "project", "Review the changes"),
        command("tidy", "user", "Tidy up"),
        deploy,
    ]
}

fn with_commands(source: &str) -> Running {
    let computer = computer(source, &ALL);
    let host = &computer.host;
    host.has_commands_elsewhere(&format!("{source}:refunds"), commands());
    host.has_commands_elsewhere(
        &format!("{source}:notes"),
        [command("minutes", "project", "Write the minutes")],
    );
    on(computer)
}

fn write_at_end(running: &mut Running, text: &str) {
    let chat = opened(running);
    let caret = Caret::At(text.len());
    running.apply(Action::WriteAt(chat, Typed::new(text), caret));
    running.settle();
}

fn list(running: &Running) -> &SlashList {
    let menu = running.state().composer().slash_menu.as_ref();
    &menu.expect("清單").list
}

fn listed(running: &Running) -> Vec<String> {
    match list(running) {
        SlashList::Commands { commands, .. } => commands
            .iter()
            .filter(|command| command.source != CommandSource::BuiltIn)
            .map(|command| format!("{}{}", command.prefix, command.name))
            .collect(),
        _ => panic!("不是預期的內容"),
    }
}

fn can_still_send(running: &mut Running, text: &str) {
    let chat = opened(running);
    running.apply(Action::Send(chat));
    let prompts = running.computer.host.agent().prompts();
    assert_eq!(prompts.last().map(String::as_str), Some(text));
}

#[test]
fn another_conversation_has_its_own_skills() {
    let mut running = with_commands("nestor");
    write_at_end(&mut running, "/");
    open(&mut running, "notes");
    write_at_end(&mut running, "/");
    assert_eq!(listed(&running), ["/minutes"]);
}

#[test]
fn a_shell_mark_is_sent_as_plain_text() {
    let mut running = on(computer("nestor", &ALL));
    write_at_end(&mut running, "!ls");
    assert!(!running.state().composer().runs_on_host);
    can_still_send(&mut running, "!ls");
}

#[test]
fn skills_can_be_read_after_the_line_comes_back() {
    let mut running = with_commands("nestor");
    running.computer.host.goes_offline();
    running.wait(5);
    write_at_end(&mut running, "/");
    running.computer.host.comes_back();
    running.finish_retries();
    write_at_end(&mut running, "");
    write_at_end(&mut running, "/");
    assert_eq!(listed(&running), ["/check-refunds", "/tidy"]);
}

fn switchable(source: &str) -> Running {
    let computer = computer(source, &ALL);
    let host = &computer.host;
    host.is_set_elsewhere(&format!("{source}:refunds"), controls());
    host.is_set_elsewhere(&format!("{source}:notes"), controls());
    on(computer)
}

fn switch(running: &mut Running, wanted: Wanted) {
    let chat = opened(running);
    running.apply(Action::Switch(chat, wanted));
    running.settle();
}

fn effort_now(running: &Running) -> Option<&str> {
    let effort = running.state().agent_settings().effort.as_ref()?;
    effort.now.as_deref()
}

#[test]
fn nothing_is_switched_while_offline_or_the_tool_is_away() {
    let mut running = switchable("nestor");
    running.computer.host.goes_offline();
    running.wait(5);
    switch(&mut running, Wanted::Effort("max".into()));
    running.computer.host.comes_back();
    running.finish_retries();
    assert!(running.computer.host.asked_to(SWITCH).is_empty());
    assert_eq!(effort_now(&running), Some("high"));

    running.computer.host.source_is("nestor", "not_running");
    running.finish_retries();
    switch(&mut running, Wanted::Effort("max".into()));
    assert!(running.computer.host.asked_to(SWITCH).is_empty());
    let away = Blocked::Source(SourceTrouble::NotRunning);
    assert_eq!(running.state().composer().blocked, Some(away));
}

#[test]
fn a_late_answer_does_not_land_in_another_chat() {
    let mut running = switchable("nestor");
    running.computer.host.holds(SWITCH);
    switch(&mut running, Wanted::Effort("max".into()));
    open(&mut running, "notes");
    running.computer.host.answers_again(SWITCH);
    running.settle();
    assert_eq!(effort_now(&running), Some("high"));
    assert_eq!(running.state().agent_settings().not_switched, None);
    open(&mut running, "refunds");
    assert_eq!(effort_now(&running), Some("max"));
}

fn usage(running: &Running) -> &purrdr_desktop_core::ChatUsage {
    running.state().chat_usage().expect("用量")
}

fn show_panel(running: &mut Running) {
    if !running.state().panel_is_open() {
        running.apply(Action::ToggleChatPanel);
    }
    running.settle();
}

fn plan() -> FakePlan {
    let plan = FakePlan::of("ada@example.com", "2026-12-05T06:32:00Z");
    let plan = plan.used("five_hour", 38.0, "2026-12-05T09:00:00Z");
    plan.used("week", 21.0, "2026-12-09T00:00:00Z")
}

fn used(running: &Running) -> Option<Vec<u8>> {
    match &usage(running).plan {
        ChatPlan::Known(plan) => Some(plan.limits.iter().map(|limit| limit.used).collect()),
        _ => None,
    }
}

#[test]
fn a_plan_that_fails_to_reload_keeps_the_last_numbers() {
    let computer = computer("nestor", &ALL);
    computer.host.has_plan_elsewhere("nestor:refunds", plan());
    let mut running = on(computer);
    show_panel(&mut running);
    running.computer.host.refuses(PLAN, "internal");
    running.apply(Action::ReloadChatUsage);
    running.settle();
    assert_eq!(used(&running), Some(vec![38, 21]));
    let ChatPlan::Known(plan) = &usage(&running).plan else {
        unreachable!()
    };
    assert!(plan.old.is_some());
    assert!(plan.read_at.is_some());
}

#[test]
fn numbers_kept_while_offline_say_when_they_are_from() {
    let computer = computer("nestor", &ALL);
    computer
        .host
        .has_context_elsewhere("nestor:refunds", 124_000, Some(200_000));
    let mut running = on(computer);
    show_panel(&mut running);
    running.computer.host.goes_offline();
    running.wait(5);
    assert!(usage(&running).is_offline);
    let ChatContext::Known(share) = &usage(&running).context else {
        panic!("數字不見了")
    };
    assert!(share.read_at.is_some());
}

#[test]
fn a_closed_panel_reads_no_plan_and_a_finished_turn_reads_it_again() {
    let computer = computer("nestor", &ALL);
    computer.host.has_plan_elsewhere("nestor:refunds", plan());
    let mut running = on(computer);
    show_panel(&mut running);
    let turn = |running: &mut Running| {
        for status in ["working", "idle"] {
            let refunds = FakeOtherChat::new("nestor", "refunds", "refunds");
            running
                .computer
                .host
                .shows_elsewhere([refunds.can(&ALL).status(status)]);
            running.finish_retries();
        }
    };
    let before = running.computer.host.asked_to(PLAN).len();
    turn(&mut running);
    let after = running.computer.host.asked_to(PLAN).len();
    assert!(after > before);
    running.apply(Action::ToggleChatPanel);
    turn(&mut running);
    assert_eq!(running.computer.host.asked_to(PLAN).len(), after);
}

fn suggest(computer: &Computer, source: &str, chat: &str, text: Option<&str>) {
    computer
        .host
        .suggests_elsewhere(&format!("{source}:{chat}"), text);
}

fn suggestion(running: &Running) -> Option<&str> {
    running.state().composer().suggestion.as_deref()
}

#[test]
fn a_conversation_that_takes_no_messages_from_here_has_no_suggestion_or_list() {
    for abilities in [&["read"][..], &["read", "post_to_group"][..]] {
        let computer = computer("nestor", abilities);
        suggest(&computer, "nestor", "refunds", Some("Run the tests"));
        computer
            .host
            .has_commands_elsewhere("nestor:refunds", commands());
        let mut running = on(computer);
        assert_eq!(suggestion(&running), None, "{abilities:?}");
        write_at_end(&mut running, "/");
        let menu = running.state().composer().slash_menu.as_ref();
        let has_others = menu.is_some_and(|menu| matches!(menu.list, SlashList::Commands { .. }));
        assert!(!has_others);
    }
}
