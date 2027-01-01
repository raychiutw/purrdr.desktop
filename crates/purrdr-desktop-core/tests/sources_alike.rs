use crate::support;

use purrdr_desktop_core::{
    Action, ChatAbilities, NotificationKind, RequestAct, RowContent, Typed, Verdict, ViewAct,
    Viewer,
};
use purrdr_desktop_testing::{
    Computer, FakeChat, FakeMessage, FakeOtherChat, FakeSource, approval, asked_elsewhere,
};
use serde_json::{Value, json};
use support::Running;
use support::writing::{open, send};

const TOOLS: [(&str, &str); 2] = [("orca", "Orca"), ("quill", "Quill Desk")];
const EVERYTHING: [&str; 5] = ["read", "send", "answer", "stop", "terminal"];

fn both(tool: (&str, &str)) -> Running {
    both_on(Computer::new(), tool)
}

fn both_on(computer: Computer, (id, name): (&str, &str)) -> Running {
    let mut running = Running::with_the_host_of(computer);
    let host = &running.computer.host;
    host.has_sources([FakeSource::new(id, name)]);
    host.writes(&format!("{id}:a1"), [FakeMessage::agent("m0", "Hello")]);
    host.writes("t1", [FakeMessage::agent("h0", "Hi")]);
    host.shows([FakeChat::new("t1", "Refund retries").said("Hi", "2025-12-05T01:00:00Z")]);
    host.shows_elsewhere([memo(id)]);
    running.settle();
    running
}

fn memo(id: &str) -> FakeOtherChat {
    let chat = FakeOtherChat::new(id, "a1", "Draft the memo").can(&EVERYTHING);
    chat.folder("/home/ada/memos")
        .said("Hello", "2025-12-05T02:00:00Z")
}

fn words(running: &Running) -> Vec<String> {
    let rows = running.state().conversation().rows.iter();
    let said = rows.filter_map(|row| match &row.content {
        RowContent::User(said) => Some(said.text.clone()),
        RowContent::Prose(text) => Some(text.clone()),
        _ => None,
    });
    said.collect()
}

fn asks(id: &str) -> Value {
    let mut request = approval("r1", "x", "command", "make deploy");
    request["permission"]["options"] = json!([
        {"index": 0, "suggestion_json": "{}", "label": "Not today", "semantic": "deny"},
        {"index": 1, "suggestion_json": "{}", "label": "Go for it", "semantic": "allow"},
        {"index": 2, "suggestion_json": "{}", "label": "Go for it in this project",
         "semantic": "allow", "persistent": true},
    ]);
    asked_elsewhere(request, &format!("{id}:a1"))
}

fn asked(tool: (&str, &str)) -> Running {
    let mut running = both(tool);
    let host = &running.computer.host;
    host.agent_requests().opens(asks(tool.0));
    host.shows_elsewhere([memo(tool.0).status("blocked")]);
    running.settle();
    open(&mut running, "Draft the memo");
    running
}

fn answer(running: &mut Running, number: i64) {
    running.wait(1);
    let key = running.state().request().expect("請求").key;
    running.apply(Action::OnRequest(
        key,
        RequestAct::Answer(Verdict::Choose(number)),
    ));
}

fn notified(running: &Running) -> Vec<(String, String)> {
    let told = running.state().notifications().iter();
    told.map(|told| (told.title.clone(), told.body.clone()))
        .collect()
}

fn turns_on_notifications(running: &mut Running) {
    let host = running.state().hosts[0].id.clone();
    running.apply(Action::TurnNotifications(true));
    running.apply(Action::TurnNotificationKind(
        host,
        NotificationKind::Done,
        true,
    ));
}

#[test]
fn chats_of_both_sources_share_one_order_search_pins_mutes_and_unread() {
    for tool in TOOLS {
        let mut running = both(tool);
        assert!(running.state().names_sources());
        assert_eq!(running.chat_names(), ["Draft the memo", "Refund retries"]);
        let sources: Vec<_> = running
            .chats()
            .iter()
            .map(|chat| chat.source_name().to_owned())
            .collect();
        assert_eq!(sources, [tool.1, "herdr"]);

        let host = &running.computer.host;
        host.shows([FakeChat::new("t1", "Refund retries").status("blocked")]);
        running.settle();
        assert_eq!(running.chat_names(), ["Refund retries", "Draft the memo"]);

        running.apply(Action::SearchChats(Typed::new("memo")));
        assert_eq!(running.chat_names(), ["Draft the memo"]);
        running.apply(Action::SearchChats(Typed::new("")));

        let key = running.key("Draft the memo");
        running.apply(Action::MarkUnread(key.clone()));
        running.apply(Action::ToggleMute(key.clone()));
        running.apply(Action::TogglePin(key.clone()));
        running.wait(1);
        let mut running = running.reopen();
        running.finish_retries();
        assert_eq!(running.pinned_names(), ["Draft the memo"]);
        assert!(running.state().is_muted(&key) && running.state().is_unread(&key));
        open(&mut running, "Draft the memo");
        assert!(!running.state().is_unread(&key));
    }
}

#[test]
fn showing_one_host_filters_chats_of_every_source() {
    let mut running = both(TOOLS[1]);
    let other = running.computer.another_host();
    other.shows([FakeChat::new("t9", "Office chat")]);
    let office = running.add(&other, "Office PC");
    let studio = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHost(Some(office)));
    assert_eq!(running.chat_names(), ["Office chat"]);
    assert!(!running.state().names_sources());
    running.apply(Action::ShowHost(Some(studio)));
    assert_eq!(running.chat_names().len(), 2);
    assert!(running.state().names_sources());
}

#[test]
fn earlier_messages_and_news_arrive_once_and_in_order_across_a_break() {
    for (id, name) in TOOLS {
        let mut running = Running::with_a_host();
        let host = &running.computer.host;
        let chat = format!("{id}:a1");
        let message =
            |number: usize| FakeMessage::agent(&format!("m{number}"), &format!("Line {number}"));
        host.has_sources([FakeSource::new(id, name)]);
        host.writes(&chat, (0..240).map(message));
        host.shows_elsewhere([memo(id)]);
        running.settle();
        open(&mut running, "Draft the memo");
        assert_eq!(words(&running).last().expect("訊息"), "Line 239");
        while running.state().conversation().can_load_older() {
            running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
        }
        running.computer.host.writes(&chat, [message(240)]);
        running.settle();
        running.computer.host.goes_offline();
        running.settle();
        running
            .computer
            .host
            .writes(&chat, [message(241), message(242)]);
        running.computer.host.comes_back();
        running.finish_retries();
        while running.state().conversation().can_load_older() {
            running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
        }
        let expected: Vec<_> = (0..=242).map(|number| format!("Line {number}")).collect();
        assert_eq!(words(&running), expected);
    }
}

#[test]
fn each_ability_the_host_tells_turns_on_only_itself() {
    let all = |abilities: ChatAbilities| {
        [
            abilities.sends,
            abilities.answers,
            abilities.stops,
            abilities.opens_terminal,
            abilities.posts_to_group,
        ]
    };
    let kinds = ["send", "answer", "stop", "terminal", "post_to_group"];
    for (id, name) in TOOLS {
        let mut running = both((id, name));
        for (place, kind) in kinds.into_iter().enumerate() {
            let chat = FakeOtherChat::new(id, "a1", "Draft the memo");
            running
                .computer
                .host
                .shows_elsewhere([chat.can(&["read", kind]).group("Editors")]);
            running.settle();
            let chats = running.chats();
            let chat = chats.iter().find(|chat| chat.name == "Draft the memo");
            let mut expected = [false; 5];
            expected[place] = true;
            assert_eq!(all(chat.expect("聊天").abilities), expected, "{kind}");
        }
        let chat = FakeOtherChat::new(id, "a1", "Draft the memo").can(&[]);
        running.computer.host.shows_elsewhere([chat]);
        running.settle();
        open(&mut running, "Draft the memo");
        send(&mut running, "Anyone?");
        assert!(running.computer.host.agent().prompts().is_empty());
    }
}

#[test]
fn nothing_is_answered_by_itself_nor_while_the_tool_or_host_is_away() {
    for tool in TOOLS {
        let mut running = asked(tool);
        running.wait(3600);
        running.computer.host.source_is(tool.0, "not_running");
        running.settle();
        let card = running.state().request().expect("請求還在");
        assert!(!card.can_answer() && card.hindrance.is_some());
        answer(&mut running, 1);
        running.computer.host.source_is(tool.0, "available");
        running.settle();
        running.computer.host.goes_offline();
        running.settle();
        let card = running.state().request().expect("請求還在");
        assert!(!card.can_answer() && card.hindrance.is_some());
        answer(&mut running, 1);
        running.computer.host.comes_back();
        running.finish_retries();
        let mut running = running.reopen();
        running.finish_retries();
        assert!(running.computer.host.agent_requests().answers().is_empty());
        open(&mut running, "Draft the memo");
        assert!(running.state().request().expect("還在等").can_answer());
    }
}

#[test]
fn done_without_choosing_it_muted_or_turned_off_tells_nothing() {
    for quiet in ["done not chosen", "muted", "host off", "all off"] {
        let mut running = both(TOOLS[1]);
        turns_on_notifications(&mut running);
        let host = running.state().hosts[0].id.clone();
        let key = running.key("Draft the memo");
        running.apply(match quiet {
            "done not chosen" => Action::TurnNotificationKind(host, NotificationKind::Done, false),
            "muted" => Action::ToggleMute(key),
            "host off" => Action::TurnHostNotifications(host, false),
            _ => Action::TurnNotifications(false),
        });
        for status in ["working", "done"] {
            running
                .computer
                .host
                .shows_elsewhere([memo("quill").status(status)]);
            running.settle();
            running.wait(6);
        }
        assert!(notified(&running).is_empty(), "{quiet}");
        if quiet != "done not chosen" {
            running.computer.host.agent_requests().opens(asks("quill"));
            running
                .computer
                .host
                .shows_elsewhere([memo("quill").status("blocked")]);
            running.settle();
            running.wait(6);
            assert!(notified(&running).is_empty(), "{quiet}");
        }
    }
}
