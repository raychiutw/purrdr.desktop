use crate::support;

use purrdr_desktop_core::{
    Action, BotId, ChatOpening, ItemBarrier, NewItem, NewItemAct, NewItemStage, NotCreated,
};
use purrdr_desktop_testing::{FakeTool, Herdr, chat_fields, refused};
use serde_json::{Value, json};
use support::Running;
use support::creating::{
    CREATE, SOURCES, Source, act, asked, form, id, is_filling, name, opening, stage, start, with,
    write,
};

const OPTIONS: &str = "agent_source.create_options";
const FIRST: &str = "Explain this error";

fn tool(source: Source) -> FakeTool {
    FakeTool::new(source.0, source.1).creates(&["chat", "project"])
}

fn plain(source: Source, fields: Option<Value>) -> Running {
    let mut running = with([FakeTool::HERDR, tool(source)], Herdr::Running, source);
    if let Some(fields) = fields {
        running.computer.host.asks_for_a_chat(fields);
    }
    running.apply(Action::New(NewItem::PlainChat(id(source))));
    running.settle();
    running
}

fn try_again(running: &mut Running) {
    act(running, NewItemAct::TryAgain);
    running.settle();
    running.settle();
}

fn keys(running: &Running) -> Vec<Value> {
    let asked = asked(running).into_iter();
    asked.map(|it| it["idempotency_key"].clone()).collect()
}

#[test]
fn a_tool_that_can_start_a_plain_chat_lists_it() {
    for source in SOURCES {
        let running = with([FakeTool::HERDR, tool(source)], Herdr::Running, source);
        let new = running.state().new_items();
        let elsewhere = [
            NewItem::PlainChat(id(source)),
            NewItem::InProject(id(source)),
        ];
        assert_eq!(new.groups[0].items, [NewItem::Chat]);
        assert_eq!(new.groups[1].items, elsewhere);
        assert_eq!(new.first, NewItem::Chat);
        let running = with([tool(source)], Herdr::NotInstalled, source);
        let new = running.state().new_items();
        assert_eq!(new.first, NewItem::PlainChat(id(source)));
    }
}

#[test]
fn a_plain_chat_is_made_from_what_the_host_asks_for() {
    for source in SOURCES {
        let mut running = plain(source, None);
        let new = form(&running);
        assert_eq!(new.agent_name(), Some("Claude Code"));
        assert_eq!(new.opening, Some(ChatOpening::Chat));
        assert!(new.projects.is_empty());
        assert!(new.takes_first_message);
        assert!(new.can_start());
        act(&mut running, NewItemAct::ChooseEffort(Some("max".into())));
        write(&mut running, FIRST);
        start(&mut running);
        assert!(!is_filling(&running));
        assert_eq!(running.opened(), Some("Quick question"));
        let asked = asked(&running);
        let [asked] = asked.as_slice() else {
            panic!("只送一次:{asked:?}");
        };
        assert_eq!(asked["source"], source.0);
        let chat = &asked["chat"];
        assert_eq!(chat["agent"], "claude");
        assert_eq!(chat["opening"], "chat");
        assert_eq!(chat["effort"], "max");
        assert_eq!(chat["first_message"], FIRST);
        assert!(asked["project"].is_null());
    }
}

#[test]
fn what_the_host_does_not_ask_for_is_not_offered() {
    let fields = json!([
        {"name": "agent", "is_required": true}, {"name": "opening", "is_required": true},
    ]);
    let mut running = plain(SOURCES[0], Some(fields));
    let new = form(&running);
    assert!(!new.takes_first_message);
    assert!(new.launch.is_none());
    assert!(new.can_start());
    write(&mut running, FIRST);
    start(&mut running);
    let asked = asked(&running);
    let chat = &asked[0]["chat"];
    for name in ["model", "effort", "first_message"] {
        assert!(chat[name].is_null(), "{name}");
    }
}

#[test]
fn what_the_host_needs_has_to_be_filled_in() {
    let mut running = plain(SOURCES[0], Some(chat_fields(&["first_message"])));
    assert!(form(&running).needs_first_message);
    assert!(!form(&running).can_start());
    write(&mut running, "  ");
    assert!(!form(&running).can_start());
    write(&mut running, FIRST);
    assert!(form(&running).can_start());
    let mut running = plain(SOURCES[0], Some(chat_fields(&["model", "effort"])));
    start(&mut running);
    let asked = asked(&running);
    assert_eq!(asked[0]["chat"]["model"], "opus");
    assert_eq!(asked[0]["chat"]["effort"], "high");
}

#[test]
fn a_field_this_version_does_not_know_asks_for_an_update() {
    for (is_required, expected) in [(true, Some(ItemBarrier::PurrdrTooOld)), (false, None)] {
        let mut fields = chat_fields(&[]);
        let more = json!({"name": "planet", "is_required": is_required});
        fields.as_array_mut().expect("欄位").push(more);
        let running = plain(SOURCES[0], Some(fields));
        assert_eq!(form(&running).barrier, expected);
        assert_eq!(form(&running).can_start(), expected.is_none());
    }
}

#[test]
fn trying_again_after_an_unknown_outcome_makes_only_one() {
    for source in SOURCES {
        let items: [fn(_) -> _; 4] = [
            NewItem::PlainChat,
            NewItem::InProject,
            NewItem::Bot,
            NewItem::BotGroup,
        ];
        for item in items {
            let every = FakeTool::new(source.0, source.1);
            let every = every.creates(&["chat", "project", "bot", "bot_group"]);
            let mut running = with([FakeTool::HERDR, every], Herdr::Running, source);
            running.apply(Action::New(item(id(source))));
            running.settle();
            name(&mut running, "Night shift");
            let member = NewItemAct::ChooseMember(BotId::from("b1".to_owned()), true);
            act(&mut running, member);
            running.computer.host.loses_answers_to_new(2);
            start(&mut running);
            assert_eq!(*stage(&running), NewItemStage::Unsure);
            assert!(form(&running).can_try_again);
            running.finish_retries();
            running.wait(120);
            assert_eq!(keys(&running).len(), 1);
            try_again(&mut running);
            assert_eq!(*stage(&running), NewItemStage::Unsure);
            try_again(&mut running);
            assert!(!is_filling(&running));
            let keys = keys(&running);
            assert_eq!(keys.len(), 3);
            assert!(keys.iter().all(|key| *key == keys[0]));
            let made = running.chats().into_iter();
            let made = made.filter(|chat| chat.source_name() == source.1);
            assert_eq!(made.count(), 1);
        }
    }
}

#[test]
fn starting_again_after_looking_at_the_list_is_the_same_one_until_it_is_changed() {
    for changes in [false, true] {
        let mut running = plain(SOURCES[0], None);
        running.computer.host.loses_answers_to_new(1);
        start(&mut running);
        act(&mut running, NewItemAct::LookAtList);
        assert_eq!(*stage(&running), NewItemStage::Filling);
        if changes {
            write(&mut running, FIRST);
        }
        start(&mut running);
        let keys = keys(&running);
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0] != keys[1], changes);
    }
}

#[test]
fn a_retry_that_does_not_reach_the_host_is_still_unsure() {
    let mut running = plain(SOURCES[0], None);
    running.computer.host.loses_answers_to_new(1);
    start(&mut running);
    running.computer.host.is_cut_off_answering(CREATE);
    try_again(&mut running);
    running.finish_retries();
    assert_eq!(*stage(&running), NewItemStage::Unsure);
    try_again(&mut running);
    assert!(!is_filling(&running));
    let keys = keys(&running);
    assert!(keys.iter().all(|key| *key == keys[0]));
}

#[test]
fn a_retry_cannot_be_asked_for_while_the_host_is_away() {
    let mut running = plain(SOURCES[0], None);
    running.computer.host.loses_answers_to_new(1);
    start(&mut running);
    running.computer.host.goes_offline();
    running.finish_retries();
    assert_eq!(*stage(&running), NewItemStage::Unsure);
    assert!(!form(&running).can_try_again);
    try_again(&mut running);
    assert_eq!(*stage(&running), NewItemStage::Unsure);
    running.computer.host.comes_back();
    running.finish_retries();
    assert!(form(&running).can_try_again);
}

#[test]
fn only_a_clear_refusal_of_a_retry_says_that_nothing_was_made() {
    for (reason, expected) in [
        (
            "agent_not_installed",
            NewItemStage::NotCreated(NotCreated::AgentNotInstalled),
        ),
        ("moon_phase", NewItemStage::Unsure),
    ] {
        let mut running = plain(SOURCES[0], None);
        running.computer.host.loses_answers_to_new(1);
        start(&mut running);
        running.computer.host.answers_new_with(refused(reason));
        try_again(&mut running);
        assert_eq!(*stage(&running), expected, "{reason}");
    }
}

#[test]
fn an_attempt_the_host_may_have_forgotten_is_not_sent_again() {
    let mut running = plain(SOURCES[0], None);
    running.computer.host.loses_answers_to_new(1);
    start(&mut running);
    running.wait(23 * 60 * 60 + 60);
    running.finish_retries();
    assert!(!form(&running).can_try_again);
    try_again(&mut running);
    assert_eq!(*stage(&running), NewItemStage::Unsure);
    assert!(!form(&running).can_try_again);
    assert_eq!(keys(&running).len(), 1);
}

#[test]
fn an_attempt_from_before_pairing_again_is_not_sent_again() {
    let mut running = plain(SOURCES[0], None);
    running.computer.host.loses_answers_to_new(1);
    start(&mut running);
    assert!(form(&running).can_try_again);
    running.pair();
    running.computer.host.approve();
    running.settle();
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    running.wait(20);
    assert_eq!(*stage(&running), NewItemStage::Unsure);
    assert!(form(&running).barrier.is_none());
    assert!(!form(&running).can_try_again);
    try_again(&mut running);
    assert_eq!(keys(&running).len(), 1);
}

#[test]
fn what_is_filled_in_for_me_afterwards_does_not_make_it_another_one() {
    let source = SOURCES[0];
    let bots = FakeTool::new(source.0, source.1).creates(&["bot"]);
    let mut running = with([FakeTool::HERDR, bots], Herdr::Running, source);
    let host = running.computer.host.clone();
    let failed = json!({"type": "error", "code": "agent_source_unavailable"});
    running.apply(Action::New(NewItem::Bot(id(source))));
    running.settle();
    name(&mut running, "Night shift");
    host.refuses_to(OPTIONS, Some(failed));
    let codex = form(&running).agents[1].kind.clone();
    act(&mut running, NewItemAct::ChooseAgent(codex));
    running.settle();
    host.loses_answers_to_new(1);
    start(&mut running);
    act(&mut running, NewItemAct::LookAtList);
    host.refuses_to(OPTIONS, None);
    host.goes_offline();
    running.finish_retries();
    host.comes_back();
    running.finish_retries();
    running.settle();
    start(&mut running);
    let asked = asked(&running);
    assert!(asked[0]["bot"]["permission_mode"].is_null());
    let keys = keys(&running);
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0], keys[1]);
}

#[test]
fn a_workspace_whose_agent_is_unknown_is_not_made_again() {
    let mut running = opening(SOURCES[0], NewItem::InProject);
    let half = json!({"outcome": "unconfirmed", "workspace_id": "w-9"});
    running.computer.host.answers_new_with(half);
    start(&mut running);
    assert_eq!(*stage(&running), NewItemStage::Unsure);
    assert!(!form(&running).can_try_again);
    try_again(&mut running);
    assert_eq!(keys(&running).len(), 1);
}
