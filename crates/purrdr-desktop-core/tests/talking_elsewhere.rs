use crate::support;

use purrdr_desktop_core::{
    Action, AgentSettings, Blocked, Caret, ChatContext, ChatPlan, ChatUsage, CommandSource,
    MissingCommands, Model, NoUsage, NotSent, OutgoingStatus, PanelSection, PermissionMode,
    SettingsLock, SlashList, SourceTrouble, Typed, UsageAgent, Wanted, WhyNotSwitched,
};
use purrdr_desktop_testing::{
    FakeChat, FakeHost, FakeMessage, FakeOtherChat, FakePlan, FakeSource, approval,
    asked_elsewhere, claude_controls, claude_offers, command,
};
use serde_json::{Value, json};
use support::Running;
use support::writing::{open, opened, outgoing, send, write};

const SOURCES: [(&str, &str); 2] = [("nestor", "Nestor"), ("quill", "Quill")];
const SWITCH: &str = "agent.controls.switch";
const READ: &str = "agent.controls";
const CHAT: &str = "Ledger totals";
const LATER: &str = "2999-01-01T00:00:00Z";
const MORNING: &str = "2025-12-05T01:00:00Z";
const NEXT: &str = "Check March too";

fn ledger(source: &str, status: &'static str) -> FakeOtherChat {
    let chat = FakeOtherChat::new(source, "a1", CHAT).status(status);
    chat.can(&["read", "send", "stop"])
}

fn id(source: &str) -> String {
    format!("{source}:a1")
}

fn talking_in((source, name): (&str, &str), prepare: impl FnOnce(&FakeHost, &str)) -> Running {
    let running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.has_sources([FakeSource::new(source, name)]);
    host.shows_elsewhere([
        ledger(source, "idle"),
        FakeOtherChat::new(source, "a2", "Payment notes").can(&["read", "send"]),
    ]);
    host.writes(&id(source), [FakeMessage::agent("m1", "Adding them up")]);
    host.writes(&format!("{source}:a2"), [FakeMessage::agent("n1", "Noted")]);
    prepare(&host, &id(source));
    let mut running = running.reopen();
    open(&mut running, CHAT);
    running.settle();
    running
}

fn becomes(running: &mut Running, source: &str, status: &'static str) {
    let host = running.computer.host.clone();
    host.shows_elsewhere([ledger(source, status)]);
    running.settle();
}

fn controls() -> Value {
    let mut controls = claude_controls();
    controls["model_options"] = json!([
        {"value": "opus", "display": "Opus"}, {"value": "sonnet", "display": "Sonnet"},
    ]);
    controls
}

fn with(change: impl FnOnce(&mut Value)) -> Value {
    let mut controls = controls();
    change(&mut controls);
    controls
}

fn set_to(controls: Value) -> impl FnOnce(&FakeHost, &str) {
    move |host, chat| host.is_set_elsewhere(chat, controls)
}

fn settings(running: &Running) -> &AgentSettings {
    running.state().agent_settings()
}

fn sonnet() -> Wanted {
    Wanted::Model(Model {
        id: "sonnet".into(),
        name: "Sonnet".into(),
    })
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

fn why(running: &Running) -> Option<WhyNotSwitched> {
    settings(running).not_switched.as_ref().map(|told| told.why)
}

fn asked(running: &Running, kind: &str) -> usize {
    running.computer.host.asked_to(kind).len()
}

#[test]
fn the_settings_of_a_chat_elsewhere_are_switched_like_any_other() {
    for source in SOURCES {
        let mut running = talking_in(source, set_to(controls()));
        assert_eq!(model(&running), Some("Opus"));
        let models = settings(&running).model.as_ref().expect("模型");
        let names: Vec<_> = models.choices.iter().map(|it| it.name.as_str()).collect();
        assert_eq!(names, ["Opus", "Sonnet"]);
        assert!(settings(&running).can_switch());
        switch(&mut running, sonnet());
        switch(&mut running, Wanted::Effort("low".into()));
        switch(&mut running, Wanted::Mode(PermissionMode::Plan));
        assert_eq!(model(&running), Some("Sonnet"));
        let shown = settings(&running);
        let effort = shown.effort.as_ref().and_then(|it| it.now.as_deref());
        assert_eq!(effort, Some("low"));
        let mode = shown.mode.as_ref().and_then(|it| it.now);
        assert_eq!(mode, Some(PermissionMode::Plan));
        assert_eq!(
            (&shown.not_switched, &*shown.from_next_turn),
            (&None, &[][..])
        );
        let asked = running.computer.host.asked_to(SWITCH);
        assert!(asked.iter().all(|asked| asked["pane_id"] == id(source.0)));
        assert_eq!(asked.len(), 3);
    }
}

#[test]
fn only_what_can_be_changed_is_shown() {
    for source in SOURCES {
        let only_the_model = with(|controls| {
            controls["effort_options"] = json!([]);
            controls["permission_mode_options"] = json!([]);
        });
        let running = talking_in(source, set_to(only_the_model));
        let shown = settings(&running);
        assert_eq!(model(&running), Some("Opus"));
        assert_eq!((&shown.effort, &shown.mode), (&None, &None));

        let nothing = with(|controls| {
            for options in ["model_options", "effort_options", "permission_mode_options"] {
                controls[options] = json!([]);
            }
        });
        let running = talking_in(source, set_to(nothing));
        assert!(settings(&running).is_empty());
        assert_eq!(settings(&running).lock, None);

        let running = talking_in(source, |host, _| host.switches_elsewhere());
        assert!(settings(&running).is_empty());
        assert_eq!(settings(&running).lock, None);
    }
}

#[test]
fn models_the_host_does_not_name_are_not_borrowed_from_herdr() {
    let mut running = talking_in(SOURCES[0], |host, chat| {
        host.offers_for("claude", claude_offers());
        host.is_set_to(claude_controls());
        host.shows([FakeChat::new("t1", "Refund retries")]);
        host.is_set_elsewhere(chat, claude_controls());
    });
    open(&mut running, "Refund retries");
    running.settle();
    open(&mut running, CHAT);
    running.settle();
    let shown = settings(&running).model.as_ref().expect("模型");
    assert_eq!(model(&running), Some("Opus"));
    assert!(shown.choices.is_empty());
    assert_eq!(shown.recommended, None);
}

#[test]
fn a_change_that_starts_with_the_next_message_says_so() {
    for source in SOURCES {
        let mut running = talking_in(source, set_to(controls()));
        becomes(&mut running, source.0, "working");
        running.computer.host.switches_with("next_turn", None);
        switch(&mut running, sonnet());
        let shown = settings(&running);
        assert_eq!(shown.from_next_turn, [sonnet()]);
        assert_eq!(shown.not_switched, None);
        assert_eq!(model(&running), Some("Opus"));
        becomes(&mut running, source.0, "blocked");
        becomes(&mut running, source.0, "working");
        assert_eq!(settings(&running).from_next_turn, [sonnet()]);
        becomes(&mut running, source.0, "idle");
        let low = Wanted::Effort("low".into());
        switch(&mut running, low.clone());
        assert_eq!(settings(&running).from_next_turn, [sonnet(), low]);
        send(&mut running, "Go on");
        running.settle();
        assert_eq!(settings(&running).from_next_turn, []);
        assert_eq!(asked(&running, SWITCH), 2);
    }
}

#[test]
fn a_change_that_was_not_made_elsewhere_says_why() {
    use WhyNotSwitched as Why;
    for source in SOURCES {
        for (outcome, reason, expected) in [
            ("busy", Some("working"), Why::Working),
            ("busy", Some("waiting_for_answer"), Why::NeedsAnswer),
            ("unsupported", None, Why::AgentCannot),
            ("not_applied", Some("refused"), Why::Refused),
            ("not_applied", Some("not_reached"), Why::NotConfirmed),
            ("not_applied", Some("unconfirmed"), Why::OutcomeUnknown),
        ] {
            let mut running = talking_in(source, set_to(controls()));
            running.computer.host.switches_with(outcome, reason);
            switch(&mut running, sonnet());
            assert_eq!(why(&running), Some(expected), "{outcome} {reason:?}");
            assert_eq!(model(&running), Some("Opus"));
            assert_eq!(asked(&running, SWITCH), 1);
        }
        let mut running = talking_in(source, set_to(controls()));
        let away = json!({"type": "error", "code": "agent_source_unavailable", "message": "?"});
        running.computer.host.refuses_to(SWITCH, Some(away));
        switch(&mut running, sonnet());
        assert_eq!(why(&running), Some(Why::SourceAway));
    }
}

#[test]
fn an_unknown_outcome_elsewhere_is_told_and_not_repeated() {
    for source in SOURCES {
        let mut running = talking_in(source, set_to(controls()));
        running.computer.host.does_not_answer(SWITCH);
        switch(&mut running, sonnet());
        running.computer.host.goes_offline();
        running.finish_retries();
        running.computer.host.comes_back();
        running.finish_retries();
        running.settle();
        assert_eq!(why(&running), Some(WhyNotSwitched::OutcomeUnknown));
        assert_eq!(asked(&running, SWITCH), 1);
    }
}

#[test]
fn nothing_is_switched_while_it_cannot_be() {
    for source in SOURCES {
        let mut running = talking_in(source, |host, chat| {
            host.is_set_elsewhere(chat, controls());
            host.terminal().is_read_only();
        });
        assert_eq!(model(&running), Some("Opus"));
        let read_only = Some(SettingsLock::Blocked(Blocked::ReadOnly));
        assert_eq!(settings(&running).lock, read_only);
        switch(&mut running, sonnet());
        assert_eq!(asked(&running, SWITCH), 0);

        let mut running = talking_in(source, |_, _| {});
        assert_eq!(settings(&running).lock, Some(SettingsLock::HostTooOld));
        switch(&mut running, sonnet());
        assert_eq!((asked(&running, READ), asked(&running, SWITCH)), (0, 0));

        let mut running = talking_in(source, set_to(controls()));
        running.computer.host.source_is(source.0, "not_running");
        running.settle();
        let away = Blocked::Source(SourceTrouble::NotRunning);
        assert_eq!(settings(&running).lock, Some(SettingsLock::Blocked(away)));
        switch(&mut running, sonnet());
        assert_eq!(asked(&running, SWITCH), 0);

        let mut running = talking_in(source, set_to(controls()));
        becomes(&mut running, source.0, "blocked");
        assert_eq!(settings(&running).lock, Some(SettingsLock::NeedsAnswer));
        switch(&mut running, sonnet());
        assert_eq!(asked(&running, SWITCH), 0);
    }
}

fn usage(running: &Running) -> Option<&ChatUsage> {
    running.state().chat_usage()
}

fn context(running: &Running) -> Option<u64> {
    match usage(running)?.context {
        ChatContext::Known(context) => Some(context.tokens),
        _ => None,
    }
}

fn used(running: &Running) -> Option<u8> {
    match &usage(running)?.plan {
        ChatPlan::Known(plan) => Some(plan.limits[0].used),
        _ => None,
    }
}

fn plan(used: f64) -> FakePlan {
    FakePlan::of("demo@example.com", MORNING).used("five_hour", used, LATER)
}

fn beside_the_panel(source: (&str, &str), prepare: impl FnOnce(&FakeHost, &str)) -> Running {
    let mut running = talking_in(source, prepare);
    running.apply(Action::ToggleChatPanel);
    running.settle();
    running
}

#[test]
fn the_panel_tells_the_usage_of_a_chat_elsewhere() {
    for source in SOURCES {
        let mut running = beside_the_panel(source, |host, chat| {
            host.has_plan_elsewhere(chat, plan(41.));
            host.has_context_elsewhere(chat, 124_000, Some(200_000));
            host.terminal().is_read_only();
        });
        let sections = running.state().panel_sections();
        assert_eq!(sections, [PanelSection::Usage, PanelSection::Todos]);
        let shown = usage(&running).expect("用量");
        assert_eq!(shown.agent, Some(UsageAgent::Claude));
        assert_eq!(context(&running), Some(124_000));
        assert_eq!(used(&running), Some(41));
        let host = running.computer.host.clone();
        assert!(host.usage().asked("claude").is_empty());

        host.has_plan_elsewhere(&id(source.0), plan(55.));
        host.has_context_elsewhere(&id(source.0), 150_000, Some(200_000));
        running.apply(Action::ReloadChatUsage);
        running.settle();
        assert_eq!(context(&running), Some(150_000));
        assert_eq!(used(&running), Some(55));
        let asked = host.asked_to("usage.claude");
        let anew: Vec<_> = asked.iter().map(|it| it["refresh"] == true).collect();
        assert_eq!(anew, [false, true]);
        assert!(asked.iter().all(|asked| asked["pane_id"] == id(source.0)));
    }
}

#[test]
fn what_the_host_does_not_give_is_left_out() {
    for source in SOURCES {
        let running = beside_the_panel(source, |host, chat| {
            host.has_context_elsewhere(chat, 124_000, Some(200_000));
        });
        let shown = usage(&running).expect("用量");
        assert_eq!(shown.plan, ChatPlan::NotGiven);
        assert_eq!(context(&running), Some(124_000));

        let running = beside_the_panel(source, |host, chat| {
            host.has_plan_elsewhere(chat, plan(41.));
        });
        let shown = usage(&running).expect("用量");
        assert_eq!(shown.context, ChatContext::NotGiven);
        assert_eq!(used(&running), Some(41));

        let running = beside_the_panel(source, |host, _| host.tells_usage_elsewhere());
        assert_eq!(usage(&running), None);

        let running = beside_the_panel(source, |_, _| {});
        assert_eq!(usage(&running), None);
        assert!(running.state().panel_sections().is_empty());
        assert_eq!(asked(&running, "usage.claude"), 0);
    }
}

#[test]
fn usage_elsewhere_that_is_not_read_yet_is_not_called_missing() {
    let mut running = talking_in(SOURCES[0], |host, _| {
        host.tells_usage_elsewhere();
        host.does_not_answer("usage.claude");
    });
    running.apply(Action::ToggleChatPanel);
    running.settle();
    let shown = usage(&running).expect("用量");
    assert_eq!((&shown.plan, shown.is_reading), (&ChatPlan::Reading, true));

    let failed = json!({"type": "error", "code": "agent_source_unavailable", "message": "?"});
    let running = beside_the_panel(SOURCES[0], |host, _| {
        host.tells_usage_elsewhere();
        host.refuses_to("usage.claude", Some(failed));
    });
    let shown = usage(&running).expect("用量");
    assert_eq!(shown.plan, ChatPlan::Nothing(NoUsage::NotRead));
}

#[test]
fn usage_elsewhere_belongs_to_its_chat() {
    let mut running = beside_the_panel(SOURCES[0], |host, chat| {
        host.has_plan_elsewhere(chat, plan(41.));
        host.has_context_elsewhere(chat, 124_000, Some(200_000));
    });
    open(&mut running, "Payment notes");
    running.settle();
    assert_eq!(usage(&running), None);
    open(&mut running, CHAT);
    running.settle();
    assert_eq!(
        (context(&running), used(&running)),
        (Some(124_000), Some(41))
    );
    running.apply(Action::ToggleChatPanel);
    let before = asked(&running, "usage.claude");
    becomes(&mut running, "nestor", "working");
    becomes(&mut running, "nestor", "idle");
    assert_eq!(asked(&running, "usage.claude"), before);
}

fn list(running: &Running) -> Option<&SlashList> {
    Some(&running.state().composer().slash_menu.as_ref()?.list)
}

fn from_the_host(running: &Running) -> Vec<(char, &str)> {
    let Some(SlashList::Commands { commands, .. }) = list(running) else {
        return Vec::new();
    };
    let commands = commands.iter();
    let listed = commands.filter(|command| command.source != CommandSource::BuiltIn);
    listed
        .map(|command| (command.prefix, &*command.name))
        .collect()
}

#[test]
fn the_skills_of_a_chat_elsewhere_are_listed() {
    for source in SOURCES {
        let mut running = talking_in(source, |host, chat| {
            host.has_commands([command("wrong-chat", "project", "?")]);
            host.has_commands_elsewhere(
                chat,
                [
                    command("refund-report", "project", "Summarize refunds"),
                    command("notes", "user", "Write a note"),
                ],
            );
        });
        write(&mut running, "/");
        let listed = [('/', "refund-report"), ('/', "notes")];
        assert_eq!(from_the_host(&running), listed);
        write(&mut running, "/refund");
        assert_eq!(from_the_host(&running), [('/', "refund-report")]);
        let menu = running.state().composer().slash_menu.as_ref();
        assert_eq!(menu.expect("選單").missing, None);
    }
}

#[test]
fn a_chat_whose_skills_are_unknown_still_takes_what_i_type() {
    for source in SOURCES {
        let mut running = talking_in(source, |host, _| host.lists_commands_elsewhere());
        write(&mut running, "/");
        let menu = running.state().composer().slash_menu.as_ref();
        let missing = menu.expect("選單").missing;
        assert_eq!(missing, Some(MissingCommands::NotKnown));
        assert!(from_the_host(&running).is_empty());
        write(&mut running, "/refund-report");
        assert!(matches!(list(&running), Some(SlashList::NotListed)));
        send(&mut running, "/refund-report May");
        let prompts = running.computer.host.agent().prompts();
        assert_eq!(prompts, ["/refund-report May"]);

        let mut running = talking_in(source, |host, chat| {
            host.lists_commands_elsewhere();
            let mut unnamed = ledger(chat.split(':').next().expect("來源"), "idle");
            unnamed.agent = "something-new".into();
            host.shows_elsewhere([unnamed]);
        });
        write(&mut running, "/");
        assert!(matches!(list(&running), Some(SlashList::NotListed)));

        let failed = json!({"type": "error", "code": "agent_source_unavailable", "message": "?"});
        let mut running = talking_in(source, |host, _| {
            host.lists_commands_elsewhere();
            host.refuses_to("slash.list", Some(failed));
        });
        write(&mut running, "/refund-report");
        assert!(matches!(list(&running), Some(SlashList::NotListed)));
        let menu = running.state().composer().slash_menu.as_ref();
        let missing = menu.expect("選單").missing;
        assert_eq!(missing, Some(MissingCommands::NotRead));

        let mut running = talking_in(source, |_, _| {});
        write(&mut running, "/");
        assert!(matches!(list(&running), Some(SlashList::HostTooOld)));
        assert_eq!(asked(&running, "slash.list"), 0);
    }
}

#[test]
fn a_host_command_is_not_promised_elsewhere() {
    let mut running = talking_in(SOURCES[0], |host, _| host.lists_commands_elsewhere());
    write(&mut running, "!ls");
    assert!(!running.state().composer().runs_on_host);
    let chat = opened(&running);
    running.apply(Action::WriteAt(chat, Typed::new("!lsㄓ"), Caret::Composing));
    assert!(!running.state().composer().runs_on_host);
}

fn suggestion(running: &Running) -> Option<&str> {
    running.state().composer().suggestion.as_deref()
}

fn suggesting(source: (&str, &str)) -> Running {
    talking_in(source, |host, chat| {
        host.suggests_elsewhere(chat, Some(NEXT))
    })
}

#[test]
fn what_an_agent_elsewhere_suggests_is_put_in_the_draft() {
    for source in SOURCES {
        let mut running = suggesting(source);
        assert_eq!(suggestion(&running), Some(NEXT));
        let chat = opened(&running);
        running.apply(Action::TakeSuggestion(chat));
        let composer = running.state().composer();
        assert_eq!((&*composer.draft, composer.caret), (NEXT, Some(NEXT.len())));
        assert_eq!(suggestion(&running), None);
        assert!(running.computer.host.agent().prompts().is_empty());
        let chat = opened(&running);
        running.apply(Action::WriteAt(chat, Typed::new(""), Caret::At(0)));
        assert_eq!(suggestion(&running), Some(NEXT));
        assert_eq!(running.computer.host.agent().screens_read(), 0);
    }
}

#[test]
fn a_suggestion_elsewhere_changes_without_a_new_message() {
    for source in SOURCES {
        let mut running = suggesting(source);
        let host = running.computer.host.clone();
        host.suggests_elsewhere(&id(source.0), Some("Write the tests"));
        running.settle();
        assert_eq!(suggestion(&running), Some("Write the tests"));
        host.suggests_elsewhere(&id(source.0), None);
        running.settle();
        assert_eq!(suggestion(&running), None);
    }
}

#[test]
fn a_suggestion_elsewhere_waits_for_its_turn() {
    for source in SOURCES {
        let mut running = suggesting(source);
        let host = running.computer.host.clone();
        write(&mut running, "My own words");
        assert_eq!(suggestion(&running), None);
        write(&mut running, "");
        becomes(&mut running, source.0, "working");
        assert_eq!(suggestion(&running), None);
        becomes(&mut running, source.0, "idle");
        assert_eq!(suggestion(&running), Some(NEXT));

        host.agent().holds_answers();
        send(&mut running, "Something else");
        assert_eq!(suggestion(&running), None);
        host.agent().answers_at_once();
        running.settle();

        let mut running = suggesting(source);
        let request = asked_elsewhere(approval("r1", "t1", "command", "ls"), &id(source.0));
        running.computer.host.agent_requests().opens(request);
        running.settle();
        assert_eq!(suggestion(&running), None);
    }
}

#[test]
fn a_suggestion_elsewhere_stays_with_its_chat_and_line() {
    for source in SOURCES {
        let mut running = suggesting(source);
        let host = running.computer.host.clone();
        open(&mut running, "Payment notes");
        running.settle();
        assert_eq!(suggestion(&running), None);
        open(&mut running, CHAT);
        running.settle();
        assert_eq!(suggestion(&running), Some(NEXT));
        host.goes_offline();
        running.settle();
        assert_eq!(suggestion(&running), None);
        host.suggests_elsewhere(&id(source.0), None);
        host.comes_back();
        running.finish_retries();
        assert_eq!(suggestion(&running), None);
        host.suggests_elsewhere(&id(source.0), Some(NEXT));
        running.settle();
        assert_eq!(suggestion(&running), Some(NEXT));
        host.rewrites(&id(source.0), [FakeMessage::agent("m9", "Fresh start")]);
        running.settle();
        assert_eq!(suggestion(&running), None);
    }
}

#[test]
fn a_suggestion_needs_a_chat_that_can_be_sent_to() {
    for source in SOURCES {
        let mut running = suggesting(source);
        let host = running.computer.host.clone();
        let look = FakeOtherChat::new(source.0, "a1", CHAT);
        host.shows_elsewhere([look.clone()]);
        running.settle();
        assert_eq!(suggestion(&running), None);
        host.shows_elsewhere([look.group("Release crew").can(&["read", "post_to_group"])]);
        running.settle();
        assert_eq!(suggestion(&running), None);

        let running = talking_in(source, |host, chat| {
            host.suggests_elsewhere(chat, Some(NEXT));
            host.terminal().is_read_only();
        });
        assert_eq!(suggestion(&running), None);

        let running = talking_in(source, |_, _| {});
        assert_eq!(suggestion(&running), None);
        assert_eq!(running.computer.host.agent().screens_read(), 0);
    }
}

const EARLIER_SAID: &str = "2099-01-01T01:00:00.000Z";
const LATER_SAID: &str = "2099-01-01T02:00:00.000Z";

fn sends_before_the_new_list(queues_first: bool, now: (&str, &str)) -> Running {
    let chat = |text: &str, at: &str| ledger("nestor", "idle").said(text, at);
    let mut running = talking_in(SOURCES[0], |host, _| {
        host.shows_elsewhere([chat("Adding them up", EARLIER_SAID)]);
    });
    let host = running.computer.host.clone();
    running.wait(3);
    host.goes_offline();
    running.finish_retries();
    if queues_first {
        send(&mut running, "First");
        assert_eq!(outgoing(&running), [("First", OutgoingStatus::Queued)]);
    }
    host.shows_elsewhere([chat(now.0, now.1)]);
    host.holds_lists();
    host.comes_back();
    for _ in 0..40 {
        if running.state().hosts[0].is_reached {
            break;
        }
        running.wait(1);
    }
    assert!(running.state().hosts[0].is_reached);
    send(&mut running, "Second");
    assert!(host.agent().prompts().is_empty());
    running
}

fn sent_before_the_new_list(queues_first: bool, now: (&str, &str)) -> Running {
    let mut running = sends_before_the_new_list(queues_first, now);
    running.computer.host.answers_lists();
    running.wait(20);
    running
}

#[test]
fn what_i_send_before_a_list_that_never_comes_stops_waiting() {
    let mut running = sends_before_the_new_list(false, ("Starting over", LATER_SAID));
    for _ in 0..70 {
        running.wait(10);
    }
    let why = OutgoingStatus::NotSent(NotSent::WaitedTooLong);
    assert_eq!(outgoing(&running), [("Second", why)]);
    assert!(running.computer.host.agent().prompts().is_empty());
}

#[test]
fn what_i_send_before_the_new_list_does_not_go_to_a_chat_that_went_on() {
    for queues_first in [true, false] {
        let running = sent_before_the_new_list(queues_first, ("Starting over", LATER_SAID));
        assert!(running.computer.host.agent().prompts().is_empty());
        let told = outgoing(&running);
        assert_eq!(told.len(), if queues_first { 2 } else { 1 });
        let why = OutgoingStatus::NotSent(NotSent::MayHaveChanged);
        assert!(told.iter().all(|(_, status)| *status == why), "{told:?}");
    }
}

#[test]
fn what_i_send_before_the_new_list_goes_out_when_nothing_changed() {
    let running = sent_before_the_new_list(true, ("Adding them up", EARLIER_SAID));
    let prompts = running.computer.host.agent().prompts();
    assert_eq!(prompts, ["First", "Second"]);
}
