use crate::support;

use purrdr_desktop_core::{
    Action, AgentLetters, Language, NotificationKind, RowContent, ViewAct, Viewer,
};
use purrdr_desktop_testing::{Computer, FakeMessage, FakeOtherChat, FakeSource, Herdr};
use support::Running;
use support::creating::SOURCES;
use support::writing::{open, talking};

const CHINESE: Language = Language::TraditionalChinese;
const ENGLISH: Language = Language::English;

fn reading_in(source: &str, messages: Vec<FakeMessage>) -> Running {
    let computer = Computer::new();
    let host = &computer.host;
    host.herdr(Herdr::NotInstalled);
    host.has_sources([FakeSource::new(source, "Nestor")]);
    host.writes(&format!("{source}:release"), messages);
    let release = FakeOtherChat::new(source, "release", "Release").can(&["read", "send"]);
    host.shows_elsewhere([release.said("All checks pass", "2026-12-05T01:40:00Z")]);
    let mut running = Running::with_the_host_of(computer);
    running.finish_retries();
    open(&mut running, "Release");
    running.settle();
    running
}

fn reading(messages: Vec<FakeMessage>) -> Running {
    reading_in("nestor", messages)
}

fn contents(running: &Running) -> Vec<&RowContent> {
    let rows = running.state().conversation().rows.iter();
    let rows = rows.map(|row| &row.content);
    rows.filter(|content| !matches!(content, RowContent::Time(_) | RowContent::Away(_)))
        .collect()
}

fn cards(running: &Running) -> Vec<&AgentLetters> {
    let letters = contents(running).into_iter();
    let letters = letters.filter_map(|content| match content {
        RowContent::AgentLetters(letters) => Some(letters),
        _ => None,
    });
    letters.collect()
}

fn received(id: &str, name: &str, subject: &str, body: &str) -> FakeMessage {
    FakeMessage::letters(id, "received", &[(name, subject, body)]).at("2026-12-05T01:42:00Z")
}

fn sent(id: &str, name: &str, subject: &str, body: &str) -> FakeMessage {
    FakeMessage::letters(id, "sent", &[(name, subject, body)]).at("2026-12-05T01:43:00Z")
}

#[test]
fn a_received_message_says_who_and_what_and_when() {
    for (source, _) in SOURCES {
        let letter = received("a", "審查 Bot", "退款測試結果", "全部通過");
        let running = reading_in(source, vec![letter]);
        let cards = cards(&running);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].title(CHINESE), "審查 Bot");
        assert_eq!(cards[0].about(CHINESE).as_deref(), Some("退款測試結果"));
        let at = "2026-12-05T01:42:00Z".parse().expect("時間");
        assert_eq!(cards[0].at(), Some(at));
    }
}

#[test]
fn a_sent_message_says_whom_it_went_to() {
    let running = reading(vec![sent("a", "Review Bot", "Refunds", "Please look")]);
    assert_eq!(cards(&running)[0].title(CHINESE), "交給 Review Bot");
    assert_eq!(cards(&running)[0].title(ENGLISH), "To Review Bot");
}

#[test]
fn a_message_without_a_name_is_another_agents() {
    let running = reading(vec![
        received("a", "", "Refunds", "Done"),
        FakeMessage::agent("b", "Thanks"),
        sent("c", "", "Refunds", "Please look"),
    ]);
    let cards = cards(&running);
    let titles = |language| {
        cards
            .iter()
            .map(|card| card.title(language))
            .collect::<Vec<_>>()
    };
    assert_eq!(titles(CHINESE), ["另一個 Agent", "交給另一個 Agent"]);
    assert_eq!(titles(ENGLISH), ["Another Agent", "To Another Agent"]);
}

#[test]
fn messages_in_a_row_become_one_card_with_the_last_time() {
    let last = received("c", "測試 Bot", "三", "3").at("2026-12-05T01:55:00Z");
    let running = reading(vec![
        received("a", "審查 Bot", "一", "1"),
        received("b", "審查 Bot", "二", "2"),
        last,
    ]);
    let cards = cards(&running);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].title(CHINESE), "審查 Bot、測試 Bot");
    assert_eq!(cards[0].about(CHINESE).as_deref(), Some("3 則訊息"));
    assert_eq!(cards[0].about(ENGLISH).as_deref(), Some("3 messages"));
    let at = "2026-12-05T01:55:00Z".parse().expect("時間");
    assert_eq!(cards[0].at(), Some(at));
}

#[test]
fn many_names_are_cut_to_two_and_a_count() {
    let names = ["審查 Bot", "測試 Bot", "文件 Bot", "發布 Bot", "監看 Bot"];
    let letters = names.iter().map(|name| received(name, name, "", "x"));
    let running = reading(letters.collect());
    let title = cards(&running)[0].title(CHINESE);
    assert_eq!(title, "審查 Bot、測試 Bot 與另外 3 個");
    let title = cards(&running)[0].title(ENGLISH);
    assert_eq!(title, "審查 Bot, 測試 Bot, and 3 others");
}

#[test]
fn received_and_sent_messages_are_not_mixed() {
    let running = reading(vec![
        received("a", "Review Bot", "", "x"),
        sent("b", "Review Bot", "", "y"),
    ]);
    assert_eq!(cards(&running).len(), 2);
}

#[test]
fn something_said_in_between_starts_another_card() {
    let running = reading(vec![
        received("a", "Review Bot", "", "x"),
        FakeMessage::agent("b", "I see"),
        received("c", "Review Bot", "", "y"),
    ]);
    assert_eq!(cards(&running).len(), 2);
}

#[test]
fn a_card_unfolds_and_copies_one_or_all() {
    let mut running = reading(vec![
        received("a", "Review Bot", "Refunds", "All pass"),
        received("b", "Test Bot", "Coverage", "Went up"),
    ]);
    assert!(!cards(&running)[0].unfolded);
    let rows = running.state().conversation().rows.iter();
    let mut rows = rows.filter(|row| matches!(row.content, RowContent::AgentLetters(_)));
    let id = rows.next().expect("卡片").id.clone();
    running.apply(Action::InView(Viewer::Main, ViewAct::ToggleSteps(id)));
    let card = cards(&running)[0];
    assert!(card.unfolded);
    let one = card.all[0].copied();
    assert!(one.contains("Refunds") && one.contains("All pass"));
    assert!(!one.contains("Went up"));
    let all = card.copied(ENGLISH);
    for part in ["Review Bot", "All pass", "Test Bot", "Went up"] {
        assert!(all.contains(part), "{part}");
    }
}

#[test]
fn what_a_person_typed_stays_theirs() {
    for typed in ["NO_REPLY", "Subject: refunds"] {
        let running = reading(vec![FakeMessage::user("u", typed)]);
        assert!(cards(&running).is_empty());
        match &contents(&running)[..] {
            [RowContent::User(said)] => assert_eq!(said.text, typed),
            _ => panic!("不是預期的內容"),
        }
    }
}

#[test]
fn an_older_host_shows_messages_as_they_are() {
    let note = serde_json::json!({
        "type": "note", "name": "Review Bot", "title": "Refunds", "text": "All pass",
    });
    let running = reading(vec![
        FakeMessage::new("n", "system").part(note),
        FakeMessage::agent("a", "Thanks"),
    ]);
    assert!(cards(&running).is_empty());
    let last = contents(&running).last().map(|content| match content {
        RowContent::Prose(text) => text.clone(),
        _ => panic!("不是預期的內容"),
    });
    assert_eq!(last.as_deref(), Some("Thanks"));
}

#[test]
fn coming_back_does_not_repeat_or_split_a_card() {
    let mut running = reading(vec![
        received("a", "Review Bot", "", "1"),
        received("b", "Review Bot", "", "2"),
    ]);
    running.computer.host.goes_offline();
    running.wait(5);
    let next = [received("c", "Review Bot", "", "3")];
    running.computer.host.writes("nestor:release", next);
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(cards(&running).len(), 1);
    assert_eq!(cards(&running)[0].all.len(), 3);
}

#[test]
fn older_messages_join_the_same_card() {
    let mut messages: Vec<_> = (0..160)
        .map(|n| received(&format!("m{n}"), "Review Bot", "", &n.to_string()))
        .collect();
    messages.push(FakeMessage::agent("end", "Done"));
    let mut running = reading(messages);
    for _ in 0..12 {
        running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
        running.settle();
    }
    let cards = cards(&running);
    assert_eq!(cards.len(), 1);
    let bodies: Vec<_> = cards[0]
        .all
        .iter()
        .map(|letter| letter.body.clone())
        .collect();
    let expected: Vec<_> = (0..160).map(|n| n.to_string()).collect();
    assert_eq!(bodies, expected);
}

#[test]
fn a_finished_turn_tells_what_the_agent_said_not_what_agents_wrote() {
    let mut running = reading(vec![FakeMessage::user("u", "Check it")]);
    running.apply(Action::TurnNotifications(true));
    running.apply(Action::ShowMessageInNotifications(true));
    let host = running.state().hosts[0].id.clone();
    let kind = NotificationKind::Done;
    running.apply(Action::TurnNotificationKind(host, kind, true));
    let release = || FakeOtherChat::new("nestor", "release", "Release").can(&["read", "send"]);
    let said = |chat: FakeOtherChat| {
        let chat = chat.said("All checks pass", "2026-12-05T01:44:00Z");
        chat.may_contain_secret(false)
    };
    let host = &running.computer.host;
    host.shows_elsewhere([release().status("working")]);
    running.finish_retries();
    let host = &running.computer.host;
    host.writes(
        "nestor:release",
        [
            FakeMessage::agent("a", "All checks pass"),
            received("b", "Review Bot", "Private", "between agents"),
        ],
    );
    host.shows_elsewhere([said(release()).status("done")]);
    running.finish_retries();
    let told = running.state().notifications().iter();
    let mut told = told.filter(|one| one.kind == NotificationKind::Done);
    let told = told.next().expect("通知");
    assert!(told.body.contains("All checks pass"), "{}", told.body);
    assert!(!told.body.contains("between agents"));
}

#[test]
fn a_herdr_chat_has_no_such_cards() {
    let running = talking();
    assert!(cards(&running).is_empty());
    assert!(matches!(contents(&running)[..], [RowContent::User(_)]));
}

fn sent_for(purpose: serde_json::Value, name: &str) -> FakeMessage {
    let id = format!("{purpose}{name}");
    FakeMessage::agent(&id, "").part(serde_json::json!({
        "type": "agentMessages", "direction": "sent",
        "items": [{"name": name, "subject": "Refunds", "body": "", "purpose": purpose}],
    }))
}

#[test]
fn a_question_to_another_agent_is_told_apart_from_a_handover() {
    let other = serde_json::json!("something_new");
    for (source, _) in SOURCES {
        for (purpose, chinese, english) in [
            ("question".into(), "詢問 審查 Bot", "Question for 審查 Bot"),
            ("handoff".into(), "交給 審查 Bot", "To 審查 Bot"),
            (other.clone(), "交給 審查 Bot", "To 審查 Bot"),
            (serde_json::Value::Null, "交給 審查 Bot", "To 審查 Bot"),
        ] {
            let running = reading_in(source, vec![sent_for(purpose, "審查 Bot")]);
            let card = cards(&running)[0];
            assert_eq!(card.title(CHINESE), chinese);
            assert_eq!(card.title(ENGLISH), english);
            assert_eq!(card.about(CHINESE).as_deref(), Some("Refunds"));
            assert_eq!(card.copied(CHINESE), "Refunds");
        }
    }
}

#[test]
fn a_question_without_a_name_is_for_another_agent() {
    let letter = FakeMessage::agent("q", "").part(serde_json::json!({
        "type": "agentMessages", "direction": "sent",
        "items": [{"subject": "Refunds", "body": "", "purpose": "question"}],
    }));
    let running = reading(vec![letter]);
    assert_eq!(cards(&running)[0].title(CHINESE), "詢問另一個 Agent");
    let english = cards(&running)[0].title(ENGLISH);
    assert_eq!(english, "Question for Another Agent");
}

#[test]
fn questions_and_handovers_in_a_row_are_called_messages_to_them() {
    let running = reading(vec![
        sent_for("question".into(), "Nora"),
        sent_for("handoff".into(), "Omar"),
    ]);
    let cards = cards(&running);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].title(CHINESE), "交給 Nora、Omar");
}

#[test]
fn a_question_that_was_kept_is_still_a_question() {
    let running = reading(vec![sent_for("question".into(), "Nora")]);
    let kept = serde_json::to_value(cards(&running)[0]).expect("可以保存");
    let read: AgentLetters = serde_json::from_value(kept.clone()).expect("讀得回來");
    assert_eq!(read.title(CHINESE), "詢問 Nora");
    let mut old = kept;
    let letter = old["all"][0].as_object_mut().expect("一則訊息");
    letter.remove("is_question");
    let read: AgentLetters = serde_json::from_value(old).expect("讀得懂舊的內容");
    assert_eq!(read.title(CHINESE), "交給 Nora");
}
