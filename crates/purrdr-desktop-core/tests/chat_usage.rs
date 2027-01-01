use crate::support;

use purrdr_desktop_core::{
    Action, ChatContext, ChatPlan, ChatUsage, NoUsage, OldUsage, UsageAgent, UsageLevel, ViewAct,
    Viewer, told_tokens,
};
use purrdr_desktop_testing::{FakeChat, FakePlan};
use support::Running;
use support::writing::{open, talking};

const LATER: &str = "2999-01-01T00:00:00Z";
const MORNING: &str = "2025-12-05T01:00:00Z";
const CHAT: &str = "Refund retries";

fn plan(used: f64) -> FakePlan {
    FakePlan::of("demo@example.com", MORNING).used("five_hour", used, LATER)
}

fn beside_the_panel() -> Running {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.usage().is("claude", plan(41.));
    host.usage().context_is("t1", 124_000, Some(200_000));
    running.apply(Action::ToggleChatPanel);
    running.settle();
    running
}

fn usage(running: &Running) -> &ChatUsage {
    running.state().chat_usage().expect("用量")
}

fn tokens(running: &Running) -> Option<u64> {
    match &usage(running).context {
        ChatContext::Known(context) => Some(context.tokens),
        _ => None,
    }
}

fn used(running: &Running) -> Option<u8> {
    match &usage(running).plan {
        ChatPlan::Known(plan) => Some(plan.limits[0].used),
        _ => None,
    }
}

fn run_by(agent: &str) -> FakeChat {
    FakeChat {
        agent: agent.into(),
        ..FakeChat::new("t1", CHAT)
    }
}

fn reconnect(running: &mut Running) {
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.comes_back();
    running.finish_retries();
    running.settle();
}

fn works_then_stops(running: &mut Running) {
    let host = running.computer.host.clone();
    for status in ["working", "idle"] {
        host.shows([
            FakeChat::new("t1", CHAT).status(status),
            FakeChat::new("t2", "Release notes"),
        ]);
        running.settle();
    }
}

#[test]
fn the_panel_shows_the_context_and_the_plan_of_the_chat() {
    let running = beside_the_panel();
    let usage = usage(&running);
    assert_eq!(usage.agent, Some(UsageAgent::Claude));
    assert_eq!(usage.host_name, "Studio Mac");
    let ChatContext::Known(context) = &usage.context else {
        panic!("沒有 Context:{:?}", usage.context);
    };
    assert_eq!((context.tokens, context.limit), (124_000, Some(200_000)));
    assert_eq!(context.used(), Some(62));
    assert_eq!(context.level(), UsageLevel::Fine);
    assert!(context.read_at.is_some());
    assert!(!context.is_old && !usage.is_reading);
    assert_eq!(used(&running), Some(41));
}

#[test]
fn the_context_is_graded_like_the_plan() {
    let mut running = beside_the_panel();
    let host = running.computer.host.clone();
    for (tokens, share, level) in [
        (139_000, 70, UsageLevel::High),
        (170_000, 85, UsageLevel::VeryHigh),
        (400_000, 100, UsageLevel::VeryHigh),
    ] {
        host.usage().context_is("t1", tokens, Some(200_000));
        running.apply(Action::ReloadChatUsage);
        running.settle();
        let ChatContext::Known(context) = &usage(&running).context else {
            panic!("沒有 Context");
        };
        assert_eq!((context.used(), context.level()), (Some(share), level));
    }
    host.usage().context_is("t1", 90_000, None);
    running.apply(Action::ReloadChatUsage);
    running.settle();
    let ChatContext::Known(context) = &usage(&running).context else {
        panic!("沒有 Context");
    };
    assert_eq!((context.tokens, context.used()), (90_000, None));
}

#[test]
fn usage_is_read_only_while_the_panel_is_open() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.usage().is("claude", plan(41.));
    running.settle();
    works_then_stops(&mut running);
    assert!(running.state().chat_usage().is_none());
    assert!(host.usage().asked("claude").is_empty());
    assert_eq!(host.usage().times_context_asked(), 0);

    running.apply(Action::ToggleChatPanel);
    running.settle();
    assert_eq!(host.usage().asked("claude"), [false]);
    assert!(host.usage().asked("codex").is_empty());
    assert_eq!(host.usage().times_context_asked(), 1);
    for _ in 0..15 {
        running.wait(40);
        host.shows([
            FakeChat::new("t1", CHAT),
            FakeChat::new("t2", "Release notes"),
        ]);
        running.settle();
    }
    assert_eq!(host.usage().asked("claude"), [false]);
    assert_eq!(host.usage().times_context_asked(), 1);
}

#[test]
fn usage_is_read_again_when_the_agent_finishes_a_turn() {
    let mut running = beside_the_panel();
    let host = running.computer.host.clone();
    host.usage().context_is("t1", 150_000, Some(200_000));
    host.usage().is("claude", plan(55.));
    works_then_stops(&mut running);
    assert_eq!(host.usage().asked("claude"), [false, false]);
    assert_eq!(host.usage().times_context_asked(), 2);
    assert_eq!(
        (tokens(&running), used(&running)),
        (Some(150_000), Some(55))
    );
}

#[test]
fn reading_again_asks_the_host_to_look_anew_and_keeps_the_numbers() {
    let mut running = beside_the_panel();
    let host = running.computer.host.clone();
    host.usage().holds();
    host.usage().is("claude", plan(60.));
    running.apply(Action::ReloadChatUsage);
    running.settle();
    assert_eq!(host.usage().asked("claude"), [false, true]);
    assert!(usage(&running).is_reading);
    assert_eq!(used(&running), Some(41));
    host.usage().answers();
    running.settle();
    assert!(!usage(&running).is_reading);
    assert_eq!(used(&running), Some(60));

    running.apply(Action::Reload(Viewer::Main));
    running.settle();
    assert_eq!(host.usage().asked("claude"), [false, true, true]);
    assert_eq!(host.usage().times_context_asked(), 3);
}

#[test]
fn another_chat_has_its_own_context() {
    let mut running = beside_the_panel();
    let host = running.computer.host.clone();
    host.usage().context_is("t2", 20_000, Some(200_000));
    open(&mut running, "Release notes");
    assert_ne!(tokens(&running), Some(124_000));
    running.settle();
    assert_eq!(tokens(&running), Some(20_000));
}

#[test]
fn a_chat_that_has_not_reported_context_says_so() {
    let mut running = talking();
    running.computer.host.usage().is("claude", plan(41.));
    running.apply(Action::ToggleChatPanel);
    running.settle();
    assert_eq!(usage(&running).context, ChatContext::NoneYet);
    assert_eq!(used(&running), Some(41));
}

#[test]
fn a_failed_read_leaves_the_other_one_alone() {
    let mut running = beside_the_panel();
    let host = running.computer.host.clone();
    host.usage().fails("claude", "claude_usage_unavailable");
    running.apply(Action::ReloadChatUsage);
    running.settle();
    let ChatPlan::Known(plan) = &usage(&running).plan else {
        panic!("上次的數字不見了");
    };
    assert_eq!(plan.old, Some(OldUsage::NotUpdated));
    assert_eq!(tokens(&running), Some(124_000));

    let mut running = talking();
    let host = running.computer.host.clone();
    host.usage().fails("claude", "claude_usage_unavailable");
    host.usage().context_is("t1", 124_000, Some(200_000));
    running.apply(Action::ToggleChatPanel);
    running.settle();
    assert_eq!(usage(&running).plan, ChatPlan::Nothing(NoUsage::NotRead));
    assert_eq!(tokens(&running), Some(124_000));
}

#[test]
fn a_host_that_is_offline_keeps_what_was_read() {
    let mut running = beside_the_panel();
    running.computer.host.goes_offline();
    running.settle();
    let usage = usage(&running);
    assert!(usage.is_offline);
    let ChatContext::Known(context) = &usage.context else {
        panic!("Context 不見了");
    };
    assert!(context.is_old);
    let ChatPlan::Known(plan) = &usage.plan else {
        panic!("方案用量不見了");
    };
    assert_eq!(plan.old, Some(OldUsage::Offline("Studio Mac".into())));
}

#[test]
fn an_agent_without_a_plan_shows_only_the_context() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.usage().context_is("t1", 124_000, Some(200_000));
    host.shows([run_by("pi")]);
    running.settle();
    running.apply(Action::ToggleChatPanel);
    running.settle();
    assert_eq!(usage(&running).agent, None);
    assert_eq!(usage(&running).plan, ChatPlan::NoneForAgent);
    assert_eq!(tokens(&running), Some(124_000));
}

#[test]
fn an_agent_that_is_off_and_a_read_only_device_are_told_apart() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.usage()
        .is("antigravity", FakePlan::of_antigravity(None, false));
    host.shows([run_by("agy")]);
    running.settle();
    running.apply(Action::ToggleChatPanel);
    running.settle();
    assert_eq!(usage(&running).plan, ChatPlan::Nothing(NoUsage::NotEnabled));
    assert!(!usage(&running).read_only);
    host.terminal().is_read_only();
    reconnect(&mut running);
    assert!(usage(&running).read_only);
}

#[test]
fn an_old_host_service_needs_an_update() {
    let mut running = talking();
    running.computer.host.is_version("0.18.0");
    reconnect(&mut running);
    running.apply(Action::ToggleChatPanel);
    running.settle();
    assert_eq!(usage(&running).plan, ChatPlan::HostTooOld);
    assert_eq!(usage(&running).context, ChatContext::HostTooOld);
}

#[test]
fn a_terminal_has_no_usage() {
    let mut running = beside_the_panel();
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    assert!(running.state().chat_usage().is_none());
}

#[test]
fn tokens_are_told_in_short() {
    for (tokens, told) in [
        (0, "0"),
        (999, "999"),
        (1_000, "1K"),
        (124_499, "124K"),
        (999_999, "1M"),
        (1_000_000, "1M"),
        (1_250_000, "1.3M"),
    ] {
        assert_eq!(told_tokens(tokens), told);
    }
}
