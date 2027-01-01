use crate::support;

use purrdr_desktop_core::{
    Action, Barrier, Content, NewChat, NewChatAct, NewChatStage, NotStarted, SessionAct,
    SessionPicker, SessionsStage, Setting, Step, Typed, Viewer,
};
use purrdr_desktop_testing::{
    FakeChat, FakeSession, claude_offers, herdr_error, may_have_reached_herdr,
};
use serde_json::{Value, json};
use support::Running;

const LEDGER: &str = "Unify dates in exports";
const REFUNDS: &str = "Move refund details to a new table";

fn with_sessions() -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.shows([FakeChat::new("t1", "refunds")]);
    host.offers_for("claude", claude_offers());
    host.has_sessions([
        FakeSession::new("s1", REFUNDS),
        FakeSession::new("s2", LEDGER)
            .agent("codex")
            .folder("/srv/ledger")
            .modified("2026-12-18T08:00:00Z"),
        FakeSession::new("s3", ""),
    ]);
    running.settle();
    running
}

fn choosing() -> Running {
    let mut running = with_sessions();
    show(&mut running);
    running
}

fn show(running: &mut Running) {
    running.apply(Action::NewChat);
    act(running, NewChatAct::ShowSessions(true));
}

fn act(running: &mut Running, act: NewChatAct) {
    running.apply(Action::OnNewChat(act));
    running.settle();
}

fn search(running: &mut Running, text: &str) {
    let text = SessionAct::Search(Typed::new(text));
    act(running, NewChatAct::OnSessions(text));
}

fn select(running: &mut Running, id: &str) {
    let selected = SessionAct::Select(id.into());
    act(running, NewChatAct::OnSessions(selected));
}

fn form(running: &Running) -> &NewChat {
    match running.state().content() {
        Content::NewChat(new_chat) => new_chat,
        _ => panic!("應該還在新增聊天"),
    }
}

fn picker(running: &Running) -> &SessionPicker {
    form(running).sessions.as_ref().expect("在看舊的 session")
}

fn listed(running: &Running) -> Vec<(&str, &str, &str)> {
    let sessions = picker(running).sessions().iter();
    let told = sessions.map(|session| {
        let title = session.title.as_deref().unwrap_or("-");
        let folder = session.folder.as_deref().unwrap_or("-");
        (title, session.agent.as_str(), folder)
    });
    told.collect()
}

fn asked(running: &Running, kind: &str) -> Vec<Value> {
    running.computer.host.asked_to(kind)
}

fn refuses(running: &Running, asked: &'static str, refusal: Option<Value>) {
    running.computer.host.refuses_to(asked, refusal);
}

#[test]
fn the_host_says_which_sessions_can_be_resumed() {
    let running = choosing();
    assert_eq!(
        listed(&running),
        [
            (REFUNDS, "Claude Code", "~/payments"),
            (LEDGER, "Codex", "/srv/ledger"),
            ("-", "Claude Code", "~/payments"),
        ]
    );
    let first = picker(&running).chosen().expect("選好的 session");
    assert_eq!(first.id, "s1");
    let at = first.last_active.expect("時間");
    assert_eq!(at.to_string(), "2026-12-20T08:00:00Z");
    assert!(form(&running).can_start());
    let read = asked(&running, "sessions.list");
    assert_eq!(read.len(), 1);
    assert!(read[0]["cwd"].is_null());
}

#[test]
fn sessions_are_only_read_when_they_are_looked_at() {
    let mut running = with_sessions();
    running.apply(Action::NewChat);
    running.settle();
    assert!(form(&running).sessions.is_none());
    assert!(asked(&running, "sessions.list").is_empty());
}

#[test]
fn searching_looks_at_the_words_the_agent_and_the_folder() {
    let mut running = choosing();
    search(&mut running, "DATES codex");
    assert_eq!(listed(&running), [(LEDGER, "Codex", "/srv/ledger")]);
    assert_eq!(form(&running).agent_name(), Some("Codex"));
    search(&mut running, "ledger");
    assert_eq!(listed(&running).len(), 1);
    search(&mut running, "invoice");
    assert_eq!(picker(&running).stage, SessionsStage::NothingFound);
    assert!(!form(&running).can_start());
    search(&mut running, "");
    assert_eq!(listed(&running).len(), 3);
    assert_eq!(asked(&running, "sessions.list").len(), 1);
}

#[test]
fn the_selection_moves_one_session_at_a_time() {
    let mut running = choosing();
    let step = |step| NewChatAct::OnSessions(SessionAct::Step(step));
    act(&mut running, step(Step::Previous));
    assert_eq!(picker(&running).selected.as_deref(), Some("s1"));
    for expected in ["s2", "s3", "s3"] {
        act(&mut running, step(Step::Next));
        assert_eq!(picker(&running).selected.as_deref(), Some(expected));
    }
}

#[test]
fn a_session_is_resumed_in_its_own_folder_and_its_chat_opens() {
    let mut running = choosing();
    let Setting::Known { choices, .. } = &form(&running).launch.as_ref().expect("模型").models
    else {
        panic!("模型清單");
    };
    let opus = choices[1].clone();
    act(&mut running, NewChatAct::ChooseModel(Some(opus)));
    act(&mut running, NewChatAct::Write(Typed::new("go on")));
    act(&mut running, NewChatAct::Start);
    let created = asked(&running, "workspace.create");
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["cwd"], "/home/ada/payments");
    let started = asked(&running, "agent.start");
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["resume_session"], "s1");
    assert_eq!(started[0]["kind"], "claude");
    assert_eq!(started[0]["model"], "opus");
    assert!(started[0]["permission_mode"].is_null());
    running.settle();
    assert!(matches!(running.state().content(), Content::Chat(_)));
    assert_eq!(running.computer.host.agent().prompts(), ["go on"]);
}

#[test]
fn the_message_of_a_resumed_session_is_checked_before_anything_starts() {
    let token = ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat();
    for starts_as_a_terminal in [false, true] {
        let mut running = with_sessions();
        running.apply(Action::NewChat);
        if starts_as_a_terminal {
            act(&mut running, NewChatAct::ChooseOnlyATerminal);
        }
        act(&mut running, NewChatAct::ShowSessions(true));
        act(&mut running, NewChatAct::Write(Typed::new(&token)));
        act(&mut running, NewChatAct::Start);
        assert!(running.state().found_secrets().is_some());
        assert!(asked(&running, "agent.start").is_empty());
        running.apply(Action::SendAnyway(Viewer::Main));
        running.settle();
        assert_eq!(asked(&running, "agent.start").len(), 1);
        assert_eq!(
            running.computer.host.agent().prompts(),
            std::slice::from_ref(&token)
        );
    }
}

#[test]
fn only_what_the_agent_takes_when_resuming_is_offered() {
    let mut running = with_sessions();
    let mut offers = claude_offers();
    offers["resume"] = json!({"model": true, "effort": false});
    running.computer.host.offers_for("claude", offers);
    show(&mut running);
    let launch = form(&running).launch.as_ref().expect("模型");
    assert!(matches!(launch.models, Setting::Known { .. }));
    assert!(matches!(launch.efforts, Setting::NotOffered));
    assert!(matches!(launch.modes, Setting::NotOffered));
    select(&mut running, "s2");
    let launch = form(&running).launch.as_ref().expect("模型");
    assert!(matches!(launch.models, Setting::NotOffered));
}

#[test]
fn a_session_that_is_already_open_is_opened_and_not_resumed_again() {
    let mut running = with_sessions();
    let host = &running.computer.host;
    host.has_an_agent_beside("t1", "codex", "working");
    host.cannot_tell_what_runs(true);
    host.has_sessions([
        FakeSession::new("t1-conversation", REFUNDS),
        FakeSession::of_the_agent_beside(0, LEDGER).agent("codex"),
    ]);
    for (session, agent) in [
        ("t1-conversation", "Claude Code"),
        ("beside-0-conversation", "Codex"),
    ] {
        show(&mut running);
        assert!(picker(&running).some_may_be_open);
        select(&mut running, session);
        act(&mut running, NewChatAct::Write(Typed::new("go on")));
        act(&mut running, NewChatAct::Start);
        let Content::Chat(chat) = running.state().content() else {
            panic!("應該打開 {agent}");
        };
        assert_eq!(chat.agent.as_deref(), Some(agent));
        assert_eq!(&*running.state().composer().draft, "go on");
    }
    assert!(asked(&running, "workspace.create").is_empty());
    assert!(asked(&running, "agent.start").is_empty());
    assert!(running.computer.host.agent().prompts().is_empty());
}

#[test]
fn what_was_being_written_stays_when_an_open_session_is_opened() {
    let mut running = with_sessions();
    let host = &running.computer.host;
    host.cannot_tell_what_runs(true);
    host.has_sessions([FakeSession::new("t1-conversation", REFUNDS)]);
    let chat = running.key("refunds");
    running.apply(Action::Write(chat, Typed::new("half a thought")));
    for (message, draft) in [("", "half a thought"), ("go on", "half a thought\n\ngo on")] {
        show(&mut running);
        select(&mut running, "t1-conversation");
        act(&mut running, NewChatAct::Write(Typed::new(message)));
        act(&mut running, NewChatAct::Start);
        assert_eq!(&*running.state().composer().draft, draft);
    }
}

#[test]
fn a_resume_whose_outcome_is_unknown_is_not_repeated() {
    let mut running = choosing();
    refuses(&running, "agent.start", Some(may_have_reached_herdr()));
    act(&mut running, NewChatAct::Start);
    running.settle();
    let stage = form(&running).stage;
    let not_found = NotStarted::NotFound {
        may_have_left_a_tab: true,
    };
    assert_eq!(stage, NewChatStage::NotStarted(not_found));
    assert_eq!(asked(&running, "agent.start").len(), 1);
    assert_eq!(asked(&running, "workspace.create").len(), 1);
}

#[test]
fn a_session_whose_history_is_gone_is_not_started_and_the_list_is_read_again() {
    let mut running = choosing();
    let gone = json!({"type": "error", "code": "transcript_absent", "message": "?"});
    refuses(&running, "agent.start", Some(gone));
    act(&mut running, NewChatAct::Start);
    let stage = form(&running).stage;
    assert_eq!(stage, NewChatStage::NotStarted(NotStarted::SessionGone));
    assert_eq!(asked(&running, "sessions.list").len(), 2);
}

#[test]
fn a_list_that_cannot_be_read_can_be_read_again() {
    let mut running = with_sessions();
    refuses(&running, "sessions.list", Some(herdr_error("internal")));
    show(&mut running);
    assert_eq!(picker(&running).stage, SessionsStage::Unreadable);
    assert!(!form(&running).can_start());
    refuses(&running, "sessions.list", None);
    act(&mut running, NewChatAct::LookAgain);
    assert_eq!(listed(&running).len(), 3);
}

#[test]
fn a_host_without_old_sessions_or_too_old_to_list_them_says_so() {
    let mut running = with_sessions();
    running.computer.host.has_sessions([]);
    show(&mut running);
    assert_eq!(picker(&running).stage, SessionsStage::NoneOnHost);
    let mut running = Running::with_a_host();
    running.computer.host.lacks("sessions_list_all");
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.comes_back();
    running.finish_retries();
    show(&mut running);
    assert_eq!(picker(&running).stage, SessionsStage::HostTooOld);
}

#[test]
fn a_computer_that_can_only_watch_does_not_resume() {
    let running = with_sessions();
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    show(&mut running);
    assert_eq!(form(&running).barrier, Some(Barrier::ReadOnly));
    act(&mut running, NewChatAct::Start);
    assert!(asked(&running, "agent.start").is_empty());
}

#[test]
fn another_host_is_searched_for_the_same_words() {
    let mut running = with_sessions();
    let office = running.computer.another_host();
    office.has_sessions([FakeSession::new("o1", "Invoice layout")]);
    let office = running.add(&office, "Office PC");
    running.apply(Action::ShowHost(None));
    show(&mut running);
    let mac = running.state().hosts[0].id.clone();
    act(&mut running, NewChatAct::ChooseHost(mac));
    search(&mut running, "invoice");
    act(&mut running, NewChatAct::Write(Typed::new("go on")));
    act(&mut running, NewChatAct::ChooseHost(office));
    assert_eq!(listed(&running)[0].0, "Invoice layout");
    assert_eq!(&*form(&running).message, "go on");
}

#[test]
fn the_new_chat_keeps_its_choices_while_sessions_are_looked_at() {
    let mut running = with_sessions();
    running.apply(Action::NewChat);
    let codex = form(&running).agents[1].kind.clone();
    act(&mut running, NewChatAct::ChooseAgent(codex));
    act(&mut running, NewChatAct::ShowSessions(true));
    assert_eq!(form(&running).agent_name(), Some("Claude Code"));
    act(&mut running, NewChatAct::ShowSessions(false));
    assert_eq!(form(&running).agent_name(), Some("Codex"));
    act(&mut running, NewChatAct::Start);
    let started = asked(&running, "agent.start");
    assert!(started[0]["resume_session"].is_null());
    assert_eq!(started[0]["kind"], "codex");
}

#[test]
fn a_late_answer_from_the_host_before_is_not_shown() {
    let mut running = with_sessions();
    let studio = running.computer.host.clone();
    let office = running.computer.another_host();
    office.has_sessions([FakeSession::new("o1", "Invoice layout")]);
    let office = running.add(&office, "Office PC");
    let mac = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHost(Some(mac)));
    studio.holds("sessions.list");
    show(&mut running);
    act(&mut running, NewChatAct::ChooseHost(office));
    assert_eq!(listed(&running)[0].0, "Invoice layout");
    studio.answers_again("sessions.list");
    running.settle();
    assert_eq!(listed(&running).len(), 1);
    assert_eq!(listed(&running)[0].0, "Invoice layout");
}

#[test]
fn a_session_the_search_hides_is_not_the_one_resumed() {
    let mut running = choosing();
    select(&mut running, "s1");
    search(&mut running, "ledger");
    act(&mut running, NewChatAct::Start);
    running.settle();
    let started = asked(&running, "agent.start");
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["resume_session"], "s2");
}

#[test]
fn a_refused_resume_keeps_the_session_and_the_message() {
    let mut running = choosing();
    select(&mut running, "s1");
    act(&mut running, NewChatAct::Write(Typed::new("go on")));
    let refusal = herdr_error("agent_start_failed");
    refuses(&running, "agent.start", Some(refusal));
    act(&mut running, NewChatAct::Start);
    running.settle();
    assert!(matches!(form(&running).stage, NewChatStage::NotStarted(_)));
    assert_eq!(picker(&running).selected.as_deref(), Some("s1"));
    assert_eq!(&*form(&running).message, "go on");
}

#[test]
fn a_list_on_its_way_is_not_told_as_empty() {
    let mut running = with_sessions();
    running.computer.host.holds("sessions.list");
    show(&mut running);
    assert_eq!(picker(&running).stage, SessionsStage::Loading);
    assert!(!form(&running).can_start());
    running.computer.host.answers_again("sessions.list");
    running.settle();
    assert_eq!(listed(&running).len(), 3);
}
