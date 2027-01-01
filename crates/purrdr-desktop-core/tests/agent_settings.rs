use crate::support;

use purrdr_desktop_core::{
    Action, AgentSettings, Blocked, Columns, Model, NotSwitched, PermissionMode, SettingsLock,
    UltracodeLock, Wanted, WhyNotSwitched,
};
use purrdr_desktop_testing::{FakeChat, claude_controls, claude_offers, herdr_error};
use serde_json::{Value, json};
use support::Running;
use support::writing::{open, opened, send, two_chats};

const SWITCH: &str = "agent.controls.switch";
const READ: &str = "agent.controls";

fn talking_when(prepare: impl FnOnce(&Running)) -> Running {
    let running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.offers_for("claude", claude_offers());
    host.is_set_to(claude_controls());
    host.shows(two_chats());
    prepare(&running);
    let mut running = running.reopen();
    open(&mut running, "Refund retries");
    running.settle();
    running
}

fn talking() -> Running {
    talking_when(|_| {})
}

fn settings(running: &Running) -> &AgentSettings {
    running.state().agent_settings()
}

fn named(id: &str, name: &str) -> Model {
    Model {
        id: id.into(),
        name: name.into(),
    }
}

fn sonnet() -> Wanted {
    Wanted::Model(named("sonnet", "Sonnet"))
}

fn switch(running: &mut Running, wanted: Wanted) {
    let chat = opened(running);
    running.apply(Action::Switch(chat, wanted));
    running.settle();
}

fn model(running: &Running) -> Option<&str> {
    let model = settings(running).model.as_ref()?.now.as_ref()?;
    Some(&model.name)
}

fn effort(running: &Running) -> Option<&str> {
    settings(running).effort.as_ref()?.now.as_deref()
}

fn mode(running: &Running) -> Option<PermissionMode> {
    settings(running).mode.as_ref()?.now
}

fn why(running: &Running) -> Option<WhyNotSwitched> {
    settings(running).not_switched.as_ref().map(|told| told.why)
}

fn asked(running: &Running, kind: &str) -> usize {
    running.computer.host.asked_to(kind).len()
}

fn with(change: impl FnOnce(&mut Value)) -> Value {
    let mut controls = claude_controls();
    change(&mut controls);
    controls
}

fn works(running: &mut Running, status: &'static str) {
    let [refunds, notes] = two_chats();
    running.computer.host.shows([refunds.status(status), notes]);
    running.settle();
}

#[test]
fn the_settings_and_the_choices_come_from_the_host() {
    let running = talking();
    let shown = settings(&running);
    assert_eq!(model(&running), Some("Opus"));
    let models = shown.model.as_ref().expect("模型");
    let names: Vec<_> = models.choices.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["Sonnet", "Opus", "Haiku"]);
    assert_eq!(models.recommended, Some(named("sonnet", "Sonnet")));
    let efforts = shown.effort.as_ref().expect("推理強度");
    assert_eq!(efforts.now.as_deref(), Some("high"));
    assert_eq!(efforts.choices, ["low", "medium", "high", "xhigh", "max"]);
    assert_eq!(efforts.recommended.as_deref(), Some("high"));
    let modes = shown.mode.as_ref().expect("權限模式");
    assert_eq!(modes.now, Some(PermissionMode::Manual));
    assert_eq!(
        modes.choices,
        [
            PermissionMode::Manual,
            PermissionMode::AcceptEdits,
            PermissionMode::Plan,
            PermissionMode::Auto,
        ]
    );
    let ultracode = shown.ultracode.expect("Ultracode");
    assert_eq!((ultracode.is_on, ultracode.lock), (Some(false), None));
    assert!(shown.can_switch());
}

#[test]
fn a_setting_shows_as_switched_only_after_the_host_says_so() {
    let mut running = talking();
    running.computer.host.does_not_answer(SWITCH);
    switch(&mut running, sonnet());
    assert_eq!(model(&running), Some("Opus"));
    assert_eq!(settings(&running).switching, Some(sonnet()));
    assert!(!settings(&running).can_switch());
    switch(&mut running, Wanted::Effort("low".into()));
    assert_eq!(asked(&running, SWITCH), 1);
}

#[test]
fn every_setting_is_switched_for_this_chat() {
    let mut running = talking();
    switch(&mut running, sonnet());
    switch(&mut running, Wanted::Effort("low".into()));
    switch(&mut running, Wanted::Mode(PermissionMode::Plan));
    switch(&mut running, Wanted::Ultracode(true));
    assert_eq!(model(&running), Some("Sonnet"));
    assert_eq!(effort(&running), Some("low"));
    assert_eq!(mode(&running), Some(PermissionMode::Plan));
    let ultracode = settings(&running).ultracode.expect("Ultracode");
    assert_eq!(ultracode.is_on, Some(true));
    assert_eq!(settings(&running).not_switched, None);
    let asked = running.computer.host.asked_to(SWITCH).into_iter();
    let asked: Vec<_> = asked
        .map(|asked| (asked["control"].clone(), asked["value"].clone()))
        .collect();
    let expected = [
        ("model", "sonnet"),
        ("effort", "low"),
        ("permission_mode", "plan"),
        ("ultracode", "on"),
    ];
    assert_eq!(
        asked,
        expected.map(|(kind, value)| (kind.into(), value.into()))
    );
}

#[test]
fn a_switch_that_did_not_happen_shows_the_real_setting_and_why() {
    use WhyNotSwitched as Why;
    for (outcome, reason, expected, may_try_again) in [
        ("busy", Some("working"), Why::Working, true),
        ("busy", Some("waiting_for_answer"), Why::NeedsAnswer, true),
        (
            "unsupported",
            Some("value_not_offered"),
            Why::NotOffered,
            false,
        ),
        (
            "not_applied",
            Some("input_not_empty"),
            Why::InputNotEmpty,
            true,
        ),
        ("not_applied", Some("not_reached"), Why::NotConfirmed, true),
        ("not_applied", None, Why::NotConfirmed, true),
        (
            "not_applied",
            Some("unconfirmed"),
            Why::OutcomeUnknown,
            false,
        ),
    ] {
        let mut running = talking();
        running.computer.host.switches_with(outcome, reason);
        switch(&mut running, sonnet());
        let told = NotSwitched {
            wanted: sonnet(),
            why: expected,
        };
        assert_eq!(settings(&running).not_switched, Some(told), "{outcome}");
        assert_eq!(expected.may_try_again(), may_try_again, "{outcome}");
        assert_eq!(model(&running), Some("Opus"));
        assert!(settings(&running).can_switch());
        running.computer.host.switches_when_asked();
        switch(&mut running, sonnet());
        assert_eq!(settings(&running).not_switched, None);
        assert_eq!(model(&running), Some("Sonnet"));
    }
}

#[test]
fn a_chat_that_is_another_one_now_is_not_switched() {
    let mut running = talking();
    let refusal = json!({"type": "error", "code": "pane_changed", "message": "?"});
    running.computer.host.refuses_to(SWITCH, Some(refusal));
    switch(&mut running, sonnet());
    assert_eq!(why(&running), Some(WhyNotSwitched::ChatChanged));
}

#[test]
fn a_switch_whose_outcome_is_unknown_is_not_repeated() {
    let mut running = talking();
    running.computer.host.does_not_answer(SWITCH);
    switch(&mut running, sonnet());
    running.wait(90);
    running.settle();
    assert_eq!(why(&running), Some(WhyNotSwitched::OutcomeUnknown));
    assert_eq!(settings(&running).switching, None);
    assert_eq!(asked(&running, SWITCH), 1);
    let sonnet = json!({"state": "known", "value": "sonnet", "display": "Sonnet"});
    let changed = with(|controls| controls["model"] = sonnet);
    running.computer.host.is_set_to(changed);
    works(&mut running, "working");
    running.settle();
    assert_eq!(model(&running), Some("Sonnet"));
    assert_eq!(settings(&running).not_switched, None);
    assert_eq!(asked(&running, SWITCH), 1);
}

#[test]
fn a_switch_that_went_through_as_the_line_broke_is_seen_after_reconnecting() {
    let mut running = talking();
    running.computer.host.is_cut_off_answering(SWITCH);
    switch(&mut running, sonnet());
    running.finish_retries();
    running.settle();
    assert_eq!(settings(&running).switching, None);
    assert_eq!(settings(&running).not_switched, None);
    assert_eq!(asked(&running, SWITCH), 1);
    assert_eq!(model(&running), Some("Sonnet"));
}

#[test]
fn the_host_tells_why_nothing_was_switched() {
    let stopped = json!({
        "type": "error", "code": "herdr_unavailable", "message": "?",
        "herdr_state": "not_running", "may_have_reached_herdr": false,
    });
    let gone = herdr_error("pane_not_found");
    let reasons = [
        (stopped, WhyNotSwitched::Herdr),
        (gone, WhyNotSwitched::ChatClosed),
    ];
    for (refusal, expected) in reasons {
        let mut running = talking();
        running.computer.host.refuses_to(SWITCH, Some(refusal));
        switch(&mut running, sonnet());
        assert_eq!(why(&running), Some(expected));
        assert_eq!(model(&running), Some("Opus"));
    }
}

#[test]
fn what_the_agent_does_not_have_is_not_shown() {
    let none = json!({"state": "unsupported"});
    let codex = json!({
        "agent": "codex", "model": {"state": "known", "value": "gpt-5.5", "display": "GPT-5.5"},
        "effort": {"state": "known", "value": "medium"}, "permission_mode": none,
        "permission_mode_options": [], "effort_options": [],
    });
    let running = talking_when(|running| running.computer.host.is_set_to(codex));
    let shown = settings(&running);
    assert_eq!(model(&running), Some("GPT-5.5"));
    assert_eq!(effort(&running), Some("medium"));
    assert!(shown.effort.as_ref().expect("推理強度").choices.is_empty());
    assert_eq!((&shown.mode, &shown.ultracode), (&None, &None));
}

#[test]
fn a_setting_the_agent_cannot_switch_is_offered_only_once() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.switches_with("unsupported", Some("agent_unsupported"));
    switch(&mut running, sonnet());
    assert_eq!(why(&running), Some(WhyNotSwitched::AgentCannot));
    let models = settings(&running).model.as_ref().expect("模型");
    assert!(models.choices.is_empty());
    let efforts = settings(&running).effort.as_ref().expect("推理強度");
    assert!(!efforts.choices.is_empty());
}

#[test]
fn a_device_that_can_only_look_sees_the_settings_but_cannot_switch() {
    let mut running = talking_when(|running| running.computer.host.terminal().is_read_only());
    assert_eq!(model(&running), Some("Opus"));
    let lock = Some(SettingsLock::Blocked(Blocked::ReadOnly));
    assert_eq!(settings(&running).lock, lock);
    switch(&mut running, sonnet());
    assert_eq!(asked(&running, SWITCH), 0);
}

#[test]
fn an_old_host_is_asked_to_update_before_switching() {
    let running = talking_when(|running| running.computer.host.lacks("agent_controls"));
    assert_eq!(settings(&running).lock, Some(SettingsLock::HostTooOld));
    assert!(settings(&running).is_empty());
    assert_eq!(asked(&running, READ), 0);
    let running = talking_when(|running| running.computer.host.lacks("agent_controls_switch"));
    assert_eq!(settings(&running).lock, Some(SettingsLock::HostTooOld));
    assert_eq!(model(&running), Some("Opus"));
}

#[test]
fn an_agent_waiting_for_an_answer_is_answered_first() {
    let mut running = talking();
    works(&mut running, "blocked");
    assert_eq!(settings(&running).lock, Some(SettingsLock::NeedsAnswer));
    switch(&mut running, sonnet());
    assert_eq!(asked(&running, SWITCH), 0);
}

#[test]
fn ultracode_says_why_it_cannot_be_turned() {
    let lock = |running: &Running| settings(running).ultracode.and_then(|it| it.lock);
    let mut running = talking_when(|running| {
        running.computer.host.lacks("agent_controls_switch_working");
    });
    works(&mut running, "working");
    assert_eq!(lock(&running), Some(UltracodeLock::Working));
    assert!(settings(&running).can_switch());
    let mut running = talking();
    works(&mut running, "working");
    assert_eq!(lock(&running), None);
    let running = talking_when(|running| running.computer.host.lacks("agent_controls_ultracode"));
    assert_eq!(lock(&running), Some(UltracodeLock::HostTooOld));
    let unknown = with(|controls| controls["ultracode"] = json!({"state": "unknown"}));
    let running = talking_when(|running| running.computer.host.is_set_to(unknown));
    assert_eq!(lock(&running), Some(UltracodeLock::Unreadable));
}

#[test]
fn a_change_made_elsewhere_shows_up_while_the_chat_is_looked_at() {
    let mut running = talking();
    let plan = json!({"state": "known", "value": "plan"});
    let changed = with(|controls| controls["permission_mode"] = plan);
    running.computer.host.is_set_to(changed);
    let before = asked(&running, READ);
    running.wait(60);
    assert_eq!(asked(&running, READ), before);
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    running.wait(11);
    running.settle();
    assert_eq!(mode(&running), Some(PermissionMode::Plan));
}

#[test]
fn each_chat_keeps_its_own_failure_until_something_is_said() {
    let mut running = talking();
    running.computer.host.switches_with("busy", Some("working"));
    switch(&mut running, sonnet());
    open(&mut running, "Release notes");
    assert_eq!(why(&running), None);
    open(&mut running, "Refund retries");
    assert_eq!(why(&running), Some(WhyNotSwitched::Working));
    send(&mut running, "Never mind");
    assert_eq!(why(&running), None);
}

#[test]
fn a_chat_without_known_settings_shows_none() {
    let mut running = Running::with_a_host();
    running.computer.host.shows([FakeChat::new("t1", "Plain")]);
    running.settle();
    open(&mut running, "Plain");
    running.settle();
    assert!(settings(&running).is_empty());
    assert_eq!(settings(&running).lock, None);
}
