use crate::support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::Computer;
use serde_json::json;
use support::{Notices, Screen, add_host, open_host_page};

const ENABLE: &str = "agent_activation.enable";
const DISABLE: &str = "agent_activation.disable";

fn with_its_page(system: System, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    on(Computer::new(), system, cx)
}

fn on(
    computer: Computer,
    system: System,
    cx: &mut TestAppContext,
) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    (screen, settings)
}

fn turns_an_agent_on(system: System, cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(system, cx);
    let studio = screen.computer.host.clone();
    let door = screen.find(settings, "open-agents");
    assert_eq!(door.label(), Some("Agent Integration, None on"));
    screen.click(settings, "open-agents");
    let heading = screen.find(settings, "host-name");
    assert_eq!(heading.label(), Some("Agent Integration"));
    assert!(screen.shows(settings, "Claude Code, Found on the host"));
    assert!(screen.shows(settings, "Antigravity, Not found on the host"));
    assert!(screen.shows(settings, "Turning one on sets up that agent on this host so chats, approvals, and usage work. Turning it off puts things back, unless another device still uses it. Reading plan usage goes on and off with it. There’s no separate switch."));
    studio.upkeep().holds(ENABLE);
    studio.upkeep().needs_agent_restarted("codex");
    screen.click(settings, "turn-agent-codex");
    assert!(screen.shows(settings, "Codex, Setting up…"));
    let switch = screen.find(settings, "turn-agent-codex");
    assert_eq!(switch.disabled(), Some(true));
    studio.upkeep().answers();
    screen.settle();
    assert!(studio.upkeep().agent_is_on("codex"));
    assert!(screen.shows(
        settings,
        "Codex, Quit Codex on the host, then open it again."
    ));
    screen.click(settings, "leave-host");
    let door = screen.find(settings, "open-agents");
    assert_eq!(door.label(), Some("Agent Integration, 1 on"));
}

#[gpui_kit::test]
fn an_agent_is_turned_on_from_the_host_page_on_a_mac(cx: &mut TestAppContext) {
    turns_an_agent_on(System::Mac, cx);
}

#[gpui_kit::test]
fn an_agent_is_turned_on_from_the_host_page_on_windows(cx: &mut TestAppContext) {
    turns_an_agent_on(System::Windows, cx);
}

#[gpui_kit::test]
fn what_needs_attention_is_told_with_how_to_fix_it(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    let studio = screen.computer.host.clone();
    let upkeep = studio.upkeep();
    upkeep.sets_agent_up_as(
        "codex",
        json!([{"item": "agent_integration", "state": "failed", "reason": "agent_integration_herdr_too_old"}]),
    );
    upkeep.sets_agent_up_as(
        "claude",
        json!([{
            "item": "claude_hook", "state": "locked", "reason": "claude_settings_locked",
            "message": "disableAllHooks is on",
        }]),
    );
    upkeep.sets_agent_up_as(
        "agy",
        json!([{
            "item": "antigravity_usage", "state": "locked",
            "reason": "antigravity_usage_settings_locked",
        }]),
    );
    screen.click(settings, "open-agents");
    for agent in ["codex", "claude", "agy"] {
        screen.click(settings, format!("turn-agent-{agent}"));
    }
    assert!(screen.shows(
        settings,
        "Codex, Setup didn’t finish.\nherdr on the host is too old. Update it first."
    ));
    assert!(screen.shows(settings, "herdr integration install codex"));
    let command = screen.find(settings, "set-up-codex-command").bounds();
    for agent in ["codex", "claude", "agy"] {
        let row = screen.find(settings, format!("agent-{agent}")).bounds();
        assert!(command.top() > row.bottom(), "{agent}");
    }
    assert!(screen.shows(settings, "Claude Code, A setting on the host blocks this.\nA Claude Code setting on the host blocks this, and Purrdr can’t change it. Change that setting, then turn this off and on again.\nThe host says: disableAllHooks is on"));
    assert!(screen.shows(settings, "Antigravity, A setting on the host blocks this.\nThe Antigravity usage settings on the host can’t be changed. Make that file editable, then turn this off and on again."));
    assert!(!screen.has(settings, "try-claude-again"));
    let again = screen.find(settings, "try-codex-again");
    assert_eq!(again.label(), Some("Try Codex Again"));
    let items = json!([{"item": "agent_integration", "state": "installed"}]);
    upkeep.sets_agent_up_as("codex", items);
    screen.click(settings, "try-codex-again");
    assert!(screen.shows(settings, "Codex, Found on the host"));
    assert!(!screen.shows(settings, "herdr integration install codex"));

    studio.refuses(DISABLE, "host_write_failed");
    screen.click(settings, "turn-agent-codex");
    assert!(screen.shows(
        settings,
        "Codex, It wasn’t turned off and is still in use.\nThe host couldn’t do it. Try again."
    ));
    studio.accepts(DISABLE);
    screen.click(settings, "try-codex-again");
    assert!(!upkeep.agent_is_on("codex"));
}

#[gpui_kit::test]
fn a_lost_answer_is_checked_and_not_sent_again(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_its_page(System::CURRENT, cx);
    let studio = screen.computer.host.clone();
    screen.click(settings, "open-agents");
    studio.upkeep().holds(ENABLE);
    screen.click(settings, "turn-agent-claude");
    studio.goes_offline();
    screen.computer.wait(Duration::from_secs(150));
    screen.settle();
    assert!(screen.shows(settings, "Claude Code, Not sure the change went through."));
    let switch = screen.find(settings, "turn-agent-claude");
    assert_eq!(switch.disabled(), Some(true));
    studio.upkeep().answers();
    studio.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    assert!(screen.shows(settings, "Claude Code, Found on the host"));
    let switch = screen.find(settings, "turn-agent-claude");
    assert_ne!(switch.disabled(), Some(true));
    assert_eq!(studio.upkeep().times_asked(ENABLE), 1);
}

#[gpui_kit::test]
fn a_read_only_device_sees_the_agents_and_why_it_cannot_change_them(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let (mut screen, settings) = on(computer, System::CURRENT, cx);
    let door = screen.find(settings, "open-agents");
    assert_eq!(door.label(), Some("Agent Integration, View only"));
    screen.click(settings, "open-agents");
    let why = "This computer is paired read-only and can’t change this host.";
    assert!(screen.shows(settings, why));
    for agent in ["claude", "codex", "agy"] {
        let switch = screen.find(settings, format!("turn-agent-{agent}"));
        assert_eq!(switch.disabled(), Some(true), "{agent}");
    }
}

#[gpui_kit::test]
fn a_host_that_is_too_old_leads_to_updating_its_host_service(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.upkeep().lacks(["agent_activation"]);
    let (mut screen, settings) = on(computer, System::CURRENT, cx);
    let door = screen.find(settings, "open-agents");
    let expected = "Agent Integration, Update the host service first";
    assert_eq!(door.label(), Some(expected));
    screen.click(settings, "open-agents");
    assert!(screen.shows(
        settings,
        "Update the host service to change this from Purrdr."
    ));
    screen.click(settings, "go-to-host-service");
    let heading = screen.find(settings, "host-name");
    assert_eq!(heading.label(), Some("Host Service"));
}

#[gpui_kit::test]
fn the_agents_are_written_in_chinese_too(cx: &mut TestAppContext) {
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    let mut screen = Screen::open_after(Some(chinese), cx);
    add_host(&mut screen, "Studio Mac");
    let studio = screen.computer.host.clone();
    studio.upkeep().others_use("claude", 2);
    let settings = open_host_page(&mut screen);
    assert!(screen.shows(settings, "Agent 整合, 都沒有開啟"));
    screen.click(settings, "open-agents");
    screen.click(settings, "turn-agent-claude");
    assert!(screen.shows(settings, "Claude Code, 另外 2 台裝置也在使用"));
    screen.click(settings, "leave-host");
    assert!(screen.shows(settings, "Agent 整合, 1 種已開啟"));
}
