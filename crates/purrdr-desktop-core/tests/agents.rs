use crate::support;

use purrdr_desktop_core::{
    Action, ActivationItemKind, ActivationItemState, ActivationProblem, AgentKind, AgentNote,
    AgentOnHost, UpkeepAct, UpkeepTrouble,
};
use purrdr_desktop_testing::FakeHost;
use serde_json::{Value, json};
use support::Running;

const STATUS: &str = "agent_activation.status";
const ENABLE: &str = "agent_activation.enable";
const DISABLE: &str = "agent_activation.disable";

fn opens_the_page(running: &mut Running) -> FakeHost {
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    running.computer.host.clone()
}

fn with_its_page() -> (Running, FakeHost) {
    let mut running = Running::with_a_host();
    let studio = opens_the_page(&mut running);
    (running, studio)
}

fn turn(running: &mut Running, agent: &str, on: bool) {
    let id = running.state().hosts[0].id.clone();
    let agent = AgentKind::from(agent.to_owned());
    running.apply(Action::OnHost(id, UpkeepAct::TurnAgent(agent, on)));
}

fn agent(running: &Running, kind: &str) -> AgentOnHost {
    let upkeep = running.state().host_upkeep.as_ref().expect("主機頁開著");
    let mut agents = upkeep.agents.agents().expect("讀到了").into_iter();
    let agent = agents.find(|agent| agent.kind.as_str() == kind);
    agent.expect("主機列出這種 Agent")
}

fn sets_up_as(items: Value) -> (Running, FakeHost) {
    let (mut running, studio) = with_its_page();
    studio.upkeep().sets_agent_up_as("claude", items);
    turn(&mut running, "claude", true);
    (running, studio)
}

#[test]
fn every_kind_the_host_knows_is_listed_with_whether_it_was_found() {
    let (running, _) = with_its_page();
    let upkeep = running.state().host_upkeep.as_ref().expect("主機頁開著");
    let agents = upkeep.agents.agents().expect("讀到了");
    let names: Vec<_> = agents.iter().map(|agent| agent.name.as_str()).collect();
    assert_eq!(names, ["Claude Code", "Codex", "Antigravity"]);
    assert!(agents.iter().all(|agent| !agent.is_on));
    assert_eq!(agent(&running, "claude").note, Some(AgentNote::Found));
    assert_eq!(agent(&running, "agy").note, Some(AgentNote::NotFound));
}

#[test]
fn an_agent_is_shown_as_on_or_off_only_after_the_host_says_so() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().holds(ENABLE);
    turn(&mut running, "claude", true);
    let waiting = agent(&running, "claude");
    assert!(!waiting.is_on);
    assert!(waiting.waits());
    assert_eq!(waiting.note, Some(AgentNote::Turning { on: true }));
    turn(&mut running, "claude", true);
    studio.upkeep().answers();
    running.settle();
    assert!(agent(&running, "claude").is_on);
    assert_eq!(studio.upkeep().times_asked(ENABLE), 1);
    turn(&mut running, "claude", false);
    assert!(!agent(&running, "claude").is_on);
    assert!(!studio.upkeep().agent_is_on("claude"));
}

#[test]
fn an_older_reading_does_not_undo_what_the_host_just_said() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().holds(STATUS);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ReloadHost(id));
    turn(&mut running, "codex", true);
    assert!(agent(&running, "codex").is_on);
    studio.upkeep().answers();
    running.settle();
    assert!(agent(&running, "codex").is_on);
    assert_eq!(studio.upkeep().times_asked(STATUS), 3);
}

#[test]
fn an_agent_to_open_again_is_remembered_until_it_is_turned_off() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().needs_agent_restarted("codex");
    turn(&mut running, "codex", true);
    let restart = Some(AgentNote::NeedsRestart);
    assert_eq!(agent(&running, "codex").note, restart);
    running.apply(Action::LeaveHostPage);
    opens_the_page(&mut running);
    assert_eq!(agent(&running, "codex").note, restart);
    turn(&mut running, "codex", false);
    assert_eq!(agent(&running, "codex").note, Some(AgentNote::Found));
}

#[test]
fn other_devices_that_use_an_agent_are_counted() {
    let running = Running::with_a_host();
    running.computer.host.upkeep().others_use("claude", 2);
    let mut running = running;
    opens_the_page(&mut running);
    let others = Some(AgentNote::OtherDevices(2));
    assert_eq!(agent(&running, "claude").note, Some(AgentNote::Found));
    turn(&mut running, "claude", true);
    assert_eq!(agent(&running, "claude").note, others);
}

#[test]
fn a_setup_that_did_not_finish_can_be_tried_again() {
    let (mut running, studio) = sets_up_as(json!([
        {"item": "claude_hook", "state": "failed", "reason": "claude_not_found"},
        {"item": "agent_integration", "state": "failed", "reason": "agent_integration_herdr_too_old"},
    ]));
    let failed = agent(&running, "claude");
    assert!(failed.is_on);
    let note = failed.note.expect("說明沒有設定完成");
    let command = "herdr integration install claude";
    assert_eq!(note.command(&failed.kind).as_deref(), Some(command));
    let AgentNote::NotSetUp(item) = &note else {
        panic!("應該說沒有設定完成:{note:?}");
    };
    let why = ActivationItemState::Failed(ActivationProblem::HerdrTooOld);
    assert_eq!(item.state, why);
    assert_eq!(note.may_be_tried_again(), Some(true));
    turn(&mut running, "codex", true);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ReloadHost(id));
    assert_eq!(agent(&running, "claude").note, Some(note));
    let items = json!([{"item": "agent_integration", "state": "installed"}]);
    studio.upkeep().sets_agent_up_as("claude", items);
    turn(&mut running, "claude", true);
    assert_eq!(studio.upkeep().times_asked(ENABLE), 3);
    assert_eq!(agent(&running, "claude").note, Some(AgentNote::Found));
}

#[test]
fn a_setup_that_did_not_finish_before_is_still_told() {
    let failed = json!([{"item": "agent_integration", "state": "failed"}]);
    let (running, studio) = sets_up_as(failed);
    let mut running = running.reopen();
    opens_the_page(&mut running);
    let left = agent(&running, "claude");
    assert!(left.is_on);
    let note = left.note.expect("說明沒有設定完成");
    let AgentNote::NotSetUp(item) = &note else {
        panic!("應該說沒有設定完成:{note:?}");
    };
    assert_eq!(item.state, ActivationItemState::NotInstalled);
    let items = json!([{"item": "agent_integration", "state": "installed"}]);
    studio.upkeep().sets_agent_up_as("claude", items);
    turn(&mut running, "claude", true);
    assert_eq!(agent(&running, "claude").note, Some(AgentNote::Found));
}

#[test]
fn settings_the_host_will_not_touch_are_told_and_trying_again_is_not_offered() {
    let (mut running, studio) = sets_up_as(json!([
        {"item": "agent_integration", "state": "installed"},
        {"item": "claude_hook", "state": "locked", "reason": "claude_settings_locked"},
    ]));
    let note = agent(&running, "claude").note.expect("說明被擋住");
    let AgentNote::Blocked(item) = &note else {
        panic!("應該說被擋住:{note:?}");
    };
    assert_eq!(item.kind, ActivationItemKind::ClaudeHook);
    assert_eq!(note.may_be_tried_again(), None);
    assert_eq!(note.command(&agent(&running, "claude").kind), None);
    turn(&mut running, "claude", true);
    assert_eq!(studio.upkeep().times_asked(ENABLE), 1);
    turn(&mut running, "claude", false);
    assert!(!agent(&running, "claude").is_on);
}

#[test]
fn items_of_an_agent_that_is_off_are_no_trouble() {
    let running = Running::with_a_host();
    let failed = json!([{"item": "agent_integration", "state": "failed"}]);
    let upkeep = running.computer.host.upkeep();
    upkeep.sets_agent_up_as("claude", failed);
    let mut running = running;
    opens_the_page(&mut running);
    assert_eq!(agent(&running, "claude").note, Some(AgentNote::Found));
}

#[test]
fn an_agent_that_is_not_turned_off_stays_on_and_says_so() {
    let (mut running, studio) = with_its_page();
    turn(&mut running, "claude", true);
    studio.refuses(DISABLE, "host_write_failed");
    turn(&mut running, "claude", false);
    let kept = agent(&running, "claude");
    assert!(kept.is_on);
    let trouble = UpkeepTrouble::Failed;
    let note = AgentNote::NotTurned { on: false, trouble };
    assert_eq!(note.may_be_tried_again(), Some(false));
    assert_eq!(kept.note, Some(note));
    studio.accepts(DISABLE);
    turn(&mut running, "claude", false);
    assert!(!agent(&running, "claude").is_on);
}

#[test]
fn a_lost_answer_is_told_as_unsure_until_it_is_read_and_never_sent_again() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().holds(ENABLE);
    turn(&mut running, "claude", true);
    studio.goes_offline();
    running.wait(150);
    let unsure = agent(&running, "claude");
    let trouble = UpkeepTrouble::Unsure;
    let note = AgentNote::NotTurned { on: true, trouble };
    assert_eq!(note.may_be_tried_again(), None);
    assert_eq!(unsure.note, Some(note));
    assert!(unsure.waits());
    turn(&mut running, "claude", true);
    studio.upkeep().answers();
    studio.comes_back();
    running.finish_retries();
    let read = agent(&running, "claude");
    assert!(read.is_on);
    assert_eq!(read.note, Some(AgentNote::Found));
    assert_eq!(studio.upkeep().times_asked(ENABLE), 1);
}

#[test]
fn reloading_reads_every_agent_again_and_keeps_what_is_known_until_then() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().turns_agent("claude", true);
    studio.upkeep().holds(STATUS);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ReloadHost(id));
    assert!(!agent(&running, "claude").is_on);
    studio.upkeep().answers();
    running.settle();
    assert!(agent(&running, "claude").is_on);
}

#[test]
fn a_read_only_device_can_look_but_changes_nothing() {
    let running = Running::with_a_host();
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    let studio = opens_the_page(&mut running);
    turn(&mut running, "claude", true);
    let trouble = UpkeepTrouble::ReadOnly;
    let refused = Some(AgentNote::NotTurned { on: true, trouble });
    assert_eq!(agent(&running, "claude").note, refused);
    assert_eq!(studio.upkeep().times_asked(ENABLE), 0);
}

#[test]
fn a_host_that_cannot_do_this_yet_says_so() {
    let running = Running::with_a_host();
    running.computer.host.upkeep().lacks(["agent_activation"]);
    let mut running = running.reopen();
    opens_the_page(&mut running);
    let upkeep = running.state().host_upkeep.as_ref().expect("主機頁開著");
    assert_eq!(upkeep.agents.agents(), None);
    let trouble = Some(UpkeepTrouble::HostTooOld);
    assert_eq!(upkeep.agents.now.trouble, trouble);
}
