use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop_core::Action;
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, FakeMessage, FakePlan};
use support::{Screen, add_host};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const READ: &str = "2025-11-05T04:00:00Z";
const LATER: &str = "2999-01-02T03:00:00Z";
const RELOAD: &str = "reload-chat-usage";

fn plan() -> FakePlan {
    FakePlan::of("demo@example.com", READ)
        .used("five_hour", 73., LATER)
        .used("week", 28., LATER)
}

fn talking<'a>(
    agent: &str,
    prepare: impl FnOnce(&FakeHost),
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    talking_on(Computer::new(), agent, prepare, cx)
}

fn talking_on<'a>(
    computer: Computer,
    agent: &str,
    prepare: impl FnOnce(&FakeHost),
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let mut screen = Screen::open_on(computer, cx);
    screen.resize(1180.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Why do refunds fail?")]);
    prepare(&host);
    host.shows([FakeChat {
        agent: agent.into(),
        ..FakeChat::new("t1", "Refund retries")
    }]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, CHAT);
    screen.click(main, "toggle-chat-panel");
    screen
}

fn label(screen: &mut Screen, id: &str) -> String {
    let main = screen.main;
    let found = screen.find(main, id.to_owned());
    found.label().expect("名稱").to_owned()
}

#[gpui_kit::test]
fn the_context_and_the_plan_are_three_rings_with_words(cx: &mut TestAppContext) {
    let mut screen = talking(
        "claude",
        |host| {
            host.usage().is("claude", plan());
            host.usage().context_is("t1", 124_000, Some(200_000));
        },
        cx,
    );
    let main = screen.main;
    let context = label(&mut screen, "chat-context");
    assert_eq!(context, "Context, Used 62%, 124K of 200K");
    let first = label(&mut screen, "chat-limit-0");
    assert_eq!(first, "Claude, 5 hours, Used 73%, Resets 1/2");
    let second = label(&mut screen, "chat-limit-1");
    assert_eq!(second, "Claude, 7 days, Used 28%, Resets 1/2");
    let rings = ["chat-context", "chat-limit-0", "chat-limit-1"];
    let rings = rings.map(|id| screen.find(main, id).bounds());
    assert_eq!(rings[0].top(), rings[1].top());
    assert_eq!(rings[0].top(), rings[2].top());
    assert!(label(&mut screen, "chat-usage-read").starts_with("Claude Code · Updated "));
}

#[gpui_kit::test]
fn what_is_left_follows_the_setting(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.open("en-US").apply(Action::ShowUsageLeft(true));
    let mut screen = talking_on(
        computer,
        "claude",
        |host| {
            host.usage().is("claude", plan());
            host.usage().context_is("t1", 124_000, Some(200_000));
        },
        cx,
    );
    let context = label(&mut screen, "chat-context");
    assert_eq!(context, "Context, Left 38%, 124K of 200K");
    let first = label(&mut screen, "chat-limit-0");
    assert_eq!(first, "Claude, 5 hours, Left 27%, Resets 1/2");
}

#[gpui_kit::test]
fn reading_again_asks_the_host(cx: &mut TestAppContext) {
    let mut screen = talking("claude", |host| host.usage().is("claude", plan()), cx);
    let main = screen.main;
    assert!(screen.shows(main, "This chat hasn’t reported context yet."));
    screen.click(main, RELOAD);
    let asked = screen.computer.host.usage().asked("claude");
    assert_eq!(asked, [false, true]);
}

#[gpui_kit::test]
fn a_failed_read_says_so_and_can_be_tried_again(cx: &mut TestAppContext) {
    let mut screen = talking(
        "claude",
        |host| {
            host.usage().fails("claude", "claude_usage_unavailable");
            host.usage().context_is("t1", 124_000, Some(200_000));
        },
        cx,
    );
    let main = screen.main;
    let told = label(&mut screen, "chat-usage-told");
    assert_eq!(
        told,
        "Can’t Read This Host’s Usage. Context isn’t affected."
    );
    screen.computer.host.usage().is("claude", plan());
    screen.click(main, "try-chat-usage-again");
    assert!(!screen.has(main, "chat-usage-told"));
    assert!(screen.has(main, "chat-limit-0"));
}

#[gpui_kit::test]
fn an_agent_that_is_off_leads_to_its_switch(cx: &mut TestAppContext) {
    let off = FakePlan::of_antigravity(None, false);
    let mut screen = talking("agy", |host| host.usage().is("antigravity", off), cx);
    let main = screen.main;
    let told = label(&mut screen, "chat-usage-told");
    assert!(told.starts_with("Antigravity Usage Isn’t Available Yet."));
    screen.click(main, "go-to-agent-integration");
    let settings = screen.other_window().expect("設定視窗");
    assert!(screen.shows(settings, "Agent Integration"));
}

#[gpui_kit::test]
fn a_read_only_computer_is_told_to_use_another_device(cx: &mut TestAppContext) {
    let off = FakePlan::of_antigravity(None, false);
    let mut screen = talking("agy", |host| host.usage().is("antigravity", off), cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.terminal().is_read_only();
    host.goes_offline();
    screen.settle();
    host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    assert!(!screen.has(main, "go-to-agent-integration"));
    let told = label(&mut screen, "chat-usage-told");
    assert!(told.contains("This computer can only watch Studio Mac."));
}

#[gpui_kit::test]
fn an_agent_without_a_plan_has_only_the_context(cx: &mut TestAppContext) {
    let mut screen = talking("pi", |host| host.usage().context_is("t1", 90_000, None), cx);
    let main = screen.main;
    assert!(screen.shows(main, "90K tokens used"));
    assert!(screen.shows(main, "Plan usage isn’t available for this agent."));
    assert!(!screen.has(main, "chat-context"));
}

#[gpui_kit::test]
fn context_from_before_says_so_beside_a_newer_plan(cx: &mut TestAppContext) {
    let mut screen = talking(
        "claude",
        |host| {
            host.usage().is("claude", plan());
            host.usage().context_is("t1", 124_000, Some(200_000));
        },
        cx,
    );
    let main = screen.main;
    assert!(!screen.has(main, "chat-context-old"));
    screen
        .computer
        .host
        .usage()
        .context_fails("t1", "internal_error");
    screen.click(main, RELOAD);
    let told = label(&mut screen, "chat-context-old");
    assert!(told.starts_with("Context Hasn’t Updated. From "), "{told}");
    assert!(label(&mut screen, "chat-usage-read").starts_with("Claude Code · Updated "));
}

#[gpui_kit::test]
fn an_agent_without_a_plan_says_its_context_is_from_before(cx: &mut TestAppContext) {
    let mut screen = talking("pi", |host| host.usage().context_is("t1", 90_000, None), cx);
    let main = screen.main;
    screen.computer.host.goes_offline();
    screen.settle();
    assert!(screen.shows(main, "90K tokens used"));
    assert!(screen.has(main, "chat-context-old"));
}

#[gpui_kit::test]
fn an_older_host_is_said_to_need_an_update_without_a_plan(cx: &mut TestAppContext) {
    let mut screen = talking("pi", |_| {}, cx);
    let host = screen.computer.host.clone();
    host.is_version("0.18.0");
    host.goes_offline();
    screen.settle();
    host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    let told = label(&mut screen, "chat-usage-told");
    assert_eq!(
        told,
        "Update the Host Service to See Context. Run this on Studio Mac:"
    );
    let main = screen.main;
    assert!(screen.has(main, "update-for-chat-usage"));
}

#[gpui_kit::test]
fn context_that_was_not_read_either_is_not_called_unaffected(cx: &mut TestAppContext) {
    let mut screen = talking(
        "claude",
        |host| {
            host.usage().fails("claude", "claude_usage_unavailable");
            host.usage().context_fails("t1", "internal_error");
        },
        cx,
    );
    let told = label(&mut screen, "chat-usage-told");
    assert_eq!(told, "Can’t Read This Host’s Usage.");
}
