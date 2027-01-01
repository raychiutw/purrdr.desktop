use crate::support;

use purrdr_desktop_core::{
    Action, Barrier, Blocked, Content, HostId, NewChat, NewChatAct, NewChatStage, NotStarted,
    OutgoingStatus, State, Step, Typed,
};
use purrdr_desktop_testing::{
    FakeChat, FakeHost, FakeMessage, Herdr, herdr_error, may_have_reached_herdr,
};
use support::Running;

const FIRST: &str = "先看現在怎麼存的";

fn with_chats() -> Running {
    let mut running = Running::with_a_host();
    running.computer.host.shows([
        FakeChat::new("t1", "refunds"),
        FakeChat::new("t2", "notes").workspace("notes"),
    ]);
    running.settle();
    running
}

fn filling(message: &str) -> Running {
    let mut running = with_chats();
    running.apply(Action::NewChat);
    write(&mut running, message);
    running
}

fn act(running: &mut Running, act: NewChatAct) {
    running.apply(Action::OnNewChat(act));
}

fn write(running: &mut Running, message: &str) {
    act(running, NewChatAct::Write(Typed::new(message)));
}

fn start(running: &mut Running) {
    act(running, NewChatAct::Start);
    running.settle();
    running.settle();
}

fn form(running: &Running) -> &NewChat {
    shown(running.state()).expect("正在新增聊天")
}

fn shown(state: &State) -> Option<&NewChat> {
    match state.content() {
        Content::NewChat(new_chat) => Some(new_chat),
        _ => None,
    }
}

fn workspaces(new_chat: &NewChat) -> Vec<(&str, Option<&str>)> {
    let workspaces = new_chat.workspaces.iter();
    let named = workspaces.map(|kept| (kept.name.as_str(), kept.folder.as_deref()));
    named.collect()
}

fn choose_workspace(running: &mut Running, name: &str) {
    let mut workspaces = form(running).workspaces.iter();
    let wanted = workspaces.find(|kept| kept.name == name);
    let id = wanted.expect("Workspace").id.clone();
    act(running, NewChatAct::ChooseWorkspace(id));
}

fn sent(running: &Running) -> Vec<String> {
    running.computer.host.agent().prompts()
}

#[test]
fn the_host_says_which_agents_and_workspaces_there_are() {
    let mut running = with_chats();
    running.computer.host.has_agents(["codex", "agy"]);
    running.computer.host.has_workspace("tools", "/srv/tools");
    running.apply(Action::NewChat);
    let new_chat = form(&running);
    let agents: Vec<_> = new_chat.agents.iter().map(|agent| &agent.name).collect();
    assert_eq!(agents, ["Codex", "Antigravity"]);
    assert_eq!(new_chat.agent_name(), Some("Codex"));
    assert_eq!(
        workspaces(new_chat),
        [
            ("tools", Some("/srv/tools")),
            ("payments", Some("~/payments")),
            ("notes", Some("~/notes")),
        ]
    );
    assert_eq!(new_chat.workspace_name(), Some("tools"));
    assert!(new_chat.can_start());
}

#[test]
fn the_workspace_starts_as_the_one_of_the_open_chat() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key("notes")));
    running.apply(Action::NewChat);
    assert_eq!(form(&running).workspace_name(), Some("notes"));
    assert!(running.state().selected_chat().is_none());
}

#[test]
fn the_host_starts_as_the_one_being_shown() {
    let mut running = with_chats();
    let office = running.computer.another_host();
    office.has_workspace("catalog", "/srv/catalog");
    let office = running.add(&office, "Office PC");
    running.apply(Action::NewChat);
    assert_eq!(form(&running).host_name(), "Studio Mac");
    act(&mut running, NewChatAct::Leave);
    running.apply(Action::ShowHost(Some(office)));
    running.apply(Action::NewChat);
    assert_eq!(form(&running).host_name(), "Office PC");
    assert_eq!(form(&running).workspace_name(), Some("catalog"));
}

#[test]
fn choosing_another_host_keeps_the_message_and_asks_that_host() {
    let mut running = filling(FIRST);
    let office = running.computer.another_host();
    office.has_workspace("catalog", "/srv/catalog");
    office.has_agents(["codex"]);
    let office = running.add(&office, "Office PC");
    act(&mut running, NewChatAct::ChooseHost(office));
    let new_chat = form(&running);
    assert_eq!(new_chat.host_name(), "Office PC");
    assert_eq!(new_chat.agent_name(), Some("Codex"));
    assert_eq!(new_chat.workspace_name(), Some("catalog"));
    assert_eq!(&*new_chat.message, FIRST);
}

#[test]
fn a_started_chat_opens_and_the_first_message_is_sent_once() {
    let mut running = filling(&format!("  {FIRST}\n"));
    choose_workspace(&mut running, "notes");
    act(&mut running, NewChatAct::Start);
    start(&mut running);
    assert_eq!(running.opened(), Some("made-1"));
    assert_eq!(sent(&running), [FIRST]);
    let outgoing = &running.state().composer().outgoing;
    assert_eq!(outgoing.len(), 1);
    assert_eq!(outgoing[0].status, OutgoingStatus::Delivered);
    assert_eq!(&*running.state().composer().draft, "");
    let host = &running.computer.host;
    let created = host.asked_to("tab.create");
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["workspace_id"], "notes");
    let started = host.asked_to("agent.start");
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["kind"], "claude");
    assert!(host.closed_tabs().is_empty());
    host.writes("made-1", [FakeMessage::user("m1", FIRST)]);
    running.settle();
    running.wait(10);
    assert!(running.state().composer().outgoing.is_empty());
}

#[test]
fn a_chat_may_start_without_a_message() {
    let mut running = filling("");
    start(&mut running);
    assert_eq!(running.opened(), Some("made-1"));
    assert!(sent(&running).is_empty());
    assert!(running.state().composer().outgoing.is_empty());
}

#[test]
fn an_agent_that_is_not_ready_leaves_the_message_in_the_composer() {
    let mut running = filling(FIRST);
    running.computer.host.leaves_new_agents_waiting();
    start(&mut running);
    assert_eq!(running.opened(), Some("made-1"));
    assert!(sent(&running).is_empty());
    assert_eq!(&*running.state().composer().draft, FIRST);
}

#[test]
fn what_was_filled_in_stays_when_the_chat_does_not_start() {
    let mut running = filling(FIRST);
    choose_workspace(&mut running, "notes");
    let refusal = herdr_error("unsupported_agent_kind");
    running
        .computer
        .host
        .refuses_to("agent.start", Some(refusal));
    start(&mut running);
    let new_chat = form(&running);
    let why = NotStarted::AgentUnsupported;
    assert_eq!(new_chat.stage, NewChatStage::NotStarted(why));
    assert_eq!(&*new_chat.message, FIRST);
    assert_eq!(new_chat.workspace_name(), Some("notes"));
    assert!(new_chat.can_start());
    running.computer.host.refuses_to("agent.start", None);
    start(&mut running);
    assert_eq!(running.opened(), Some("made-1"));
    assert_eq!(running.computer.host.asked_to("tab.create").len(), 1);
    assert_eq!(sent(&running), [FIRST]);
}

#[test]
fn a_workspace_that_is_gone_is_told_and_the_list_is_read_again() {
    let mut running = with_chats();
    running.computer.host.has_workspace("tools", "/srv/tools");
    running.apply(Action::NewChat);
    running.computer.host.loses_workspace("tools");
    start(&mut running);
    let new_chat = form(&running);
    let why = NotStarted::WorkspaceGone;
    assert_eq!(new_chat.stage, NewChatStage::NotStarted(why));
    assert_eq!(new_chat.workspace_name(), Some("payments"));
}

#[test]
fn leaving_asks_first_only_when_something_was_written() {
    let mut running = filling("");
    act(&mut running, NewChatAct::Leave);
    assert!(shown(running.state()).is_none());
    running.apply(Action::NewChat);
    write(&mut running, FIRST);
    act(&mut running, NewChatAct::Leave);
    assert!(form(&running).asks_before_leaving);
    act(&mut running, NewChatAct::Stay);
    assert!(!form(&running).asks_before_leaving);
    assert_eq!(&*form(&running).message, FIRST);
    act(&mut running, NewChatAct::Leave);
    act(&mut running, NewChatAct::Abandon);
    assert!(shown(running.state()).is_none());
    running.apply(Action::NewChat);
    assert_eq!(&*form(&running).message, "");
}

#[test]
fn going_to_another_chat_asks_first_and_then_goes_there() {
    let mut running = filling(FIRST);
    let notes = running.key("notes");
    let ways = [
        Action::OpenChat(notes.clone()),
        Action::StepChat(Step::Next),
        Action::MoveSelection(Step::Next),
    ];
    for way in ways {
        running.apply(way);
        assert!(form(&running).asks_before_leaving);
        act(&mut running, NewChatAct::Stay);
    }
    running.apply(Action::OpenChat(notes));
    act(&mut running, NewChatAct::Abandon);
    assert_eq!(running.opened(), Some("notes"));
    assert!(running.computer.host.asked_to("tab.create").is_empty());
}

#[test]
fn adding_a_host_does_not_lose_the_new_chat() {
    let mut running = filling(FIRST);
    running.apply(Action::AddHost);
    assert!(shown(running.state()).is_none());
    running.apply(Action::CancelAddingHost);
    assert_eq!(&*form(&running).message, FIRST);
}

#[test]
fn a_half_built_tab_is_closed_when_leaving_without_starting() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(herdr_error("unsupported_agent_kind")));
    start(&mut running);
    assert_eq!(host.empty_tabs(), 1);
    act(&mut running, NewChatAct::Abandon);
    assert_eq!(host.closed_tabs(), ["made-1"]);
    assert_eq!(host.empty_tabs(), 0);
}

#[test]
fn a_half_built_tab_is_closed_when_another_workspace_is_chosen() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(herdr_error("unsupported_agent_kind")));
    start(&mut running);
    host.refuses_to("agent.start", None);
    choose_workspace(&mut running, "notes");
    start(&mut running);
    assert_eq!(running.opened(), Some("made-2"));
    assert_eq!(host.closed_tabs(), ["made-1"]);
}

#[test]
fn a_half_built_tab_is_closed_once_the_host_is_back() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(herdr_error("unsupported_agent_kind")));
    start(&mut running);
    host.goes_offline();
    running.settle();
    act(&mut running, NewChatAct::Abandon);
    assert!(host.closed_tabs().is_empty());
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(host.closed_tabs(), ["made-1"]);
}

#[test]
fn leaving_while_starting_does_not_leave_a_tab_behind() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(herdr_error("unsupported_agent_kind")));
    running.desktop.apply(Action::OnNewChat(NewChatAct::Start));
    assert_eq!(form(&running).stage, NewChatStage::Starting);
    running.apply(Action::OpenChat(running.key("notes")));
    running
        .desktop
        .apply(Action::OnNewChat(NewChatAct::Abandon));
    running.settle();
    running.settle();
    assert_eq!(running.opened(), Some("notes"));
    assert_eq!(host.empty_tabs(), 0);
    assert!(sent(&running).is_empty());
}

#[test]
fn a_tab_in_use_is_closed_and_another_is_opened() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(herdr_error("agent_name_taken")));
    start(&mut running);
    let why = NotStarted::TabInUse;
    assert_eq!(form(&running).stage, NewChatStage::NotStarted(why));
    host.refuses_to("agent.start", None);
    start(&mut running);
    assert_eq!(running.opened(), Some("made-2"));
    assert_eq!(sent(&running), [FIRST]);
    assert!(host.closed_tabs().is_empty());
    running.wait(10);
    running.settle();
    assert_eq!(host.closed_tabs(), ["made-1"]);
}

#[test]
fn a_tab_in_use_is_closed_when_quitting() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(herdr_error("agent_name_taken")));
    start(&mut running);
    assert!(host.closed_tabs().is_empty());
    let withdrawing = running.desktop.withdraw();
    let limit = std::time::Duration::from_secs(5);
    assert!(running.computer.finishes(withdrawing, limit));
    assert_eq!(host.closed_tabs(), ["made-1"]);
}

#[test]
fn an_agent_that_ended_at_once_does_not_hold_the_form() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.new_agents_end_at_once(true);
    start(&mut running);
    assert_eq!(form(&running).stage, NewChatStage::Starting);
    running.wait(30);
    running.settle();
    let why = NotStarted::NotFound {
        may_have_left_a_tab: true,
    };
    assert_eq!(form(&running).stage, NewChatStage::NotStarted(why));
    assert_eq!(&*form(&running).message, FIRST);
    host.new_agents_end_at_once(false);
    start(&mut running);
    assert_eq!(running.opened(), Some("made-1"));
    assert_eq!(sent(&running), [FIRST]);
}

#[test]
fn a_tab_that_would_not_close_is_tried_again() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(herdr_error("unsupported_agent_kind")));
    host.refuses_to("tab.close", Some(herdr_error("something_else")));
    start(&mut running);
    act(&mut running, NewChatAct::Abandon);
    running.settle();
    running.settle();
    assert_eq!(host.asked_to("tab.close").len(), 1);
    host.refuses_to("tab.close", None);
    running.wait(10);
    running.settle();
    assert_eq!(host.closed_tabs(), ["made-1"]);
}

#[test]
fn nothing_is_sent_while_asking_whether_to_leave() {
    let mut running = filling(FIRST);
    running.desktop.apply(Action::OnNewChat(NewChatAct::Start));
    running.apply(Action::OpenChat(running.key("notes")));
    running.settle();
    running.settle();
    assert!(form(&running).asks_before_leaving);
    assert!(sent(&running).is_empty());
    act(&mut running, NewChatAct::Stay);
    running.settle();
    assert_eq!(running.opened(), Some("made-1"));
    assert_eq!(sent(&running), [FIRST]);
}

#[test]
fn leaving_after_the_agent_started_sends_nothing() {
    let mut running = filling(FIRST);
    running.desktop.apply(Action::OnNewChat(NewChatAct::Start));
    running.apply(Action::OpenChat(running.key("notes")));
    running.settle();
    running.settle();
    act(&mut running, NewChatAct::Abandon);
    running.settle();
    assert_eq!(running.opened(), Some("notes"));
    assert!(sent(&running).is_empty());
}

#[test]
fn quitting_does_not_leave_a_tab_behind() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(herdr_error("unsupported_agent_kind")));
    start(&mut running);
    let withdrawing = running.desktop.withdraw();
    let limit = std::time::Duration::from_secs(5);
    assert!(running.computer.finishes(withdrawing, limit));
    assert_eq!(host.closed_tabs(), ["made-1"]);
}

#[test]
fn a_tab_that_may_exist_is_not_built_twice() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.is_cut_off_answering("tab.create");
    host.refuses_to("agents.installed", Some(herdr_error("something_else")));
    start(&mut running);
    running.finish_retries();
    running.settle();
    assert_eq!(form(&running).stage, NewChatStage::Unsure);
    assert_eq!(form(&running).barrier, Some(Barrier::Unreadable));
    assert!(!form(&running).can_start());
    start(&mut running);
    assert_eq!(host.asked_to("tab.create").len(), 1);
    host.refuses_to("agents.installed", None);
    act(&mut running, NewChatAct::LookAgain);
    let why = NotStarted::NotFound {
        may_have_left_a_tab: true,
    };
    assert_eq!(form(&running).stage, NewChatStage::NotStarted(why));
    assert!(form(&running).can_start());
    assert_eq!(&*form(&running).message, FIRST);
    assert_eq!(host.asked_to("tab.create").len(), 1);
}

#[test]
fn a_start_that_was_cut_off_is_followed_to_its_end() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.is_cut_off_answering("agent.start");
    start(&mut running);
    running.finish_retries();
    running.settle();
    assert_eq!(running.opened(), Some("made-1"));
    assert_eq!(host.asked_to("tab.create").len(), 1);
    assert_eq!(sent(&running), [FIRST]);
}

#[test]
fn an_agent_that_did_start_is_found_by_reading_the_list_again() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(may_have_reached_herdr()));
    host.refuses_to("agents.installed", Some(herdr_error("something_else")));
    start(&mut running);
    assert_eq!(form(&running).stage, NewChatStage::Unsure);
    host.shows([
        FakeChat::new("t1", "refunds"),
        FakeChat::new("made-1", "made-1"),
    ]);
    host.refuses_to("agents.installed", None);
    running.settle();
    act(&mut running, NewChatAct::LookAgain);
    running.settle();
    assert_eq!(running.opened(), Some("made-1"));
    assert_eq!(host.asked_to("agent.start").len(), 1);
    assert_eq!(&*running.state().composer().draft, FIRST);
    assert!(sent(&running).is_empty());
}

#[test]
fn a_computer_that_may_only_look_says_so() {
    let computer = purrdr_desktop_testing::Computer::new();
    computer.host.shows([FakeChat::new("t1", "refunds")]);
    computer.host.terminal().is_read_only();
    let mut running = Running::with_the_host_of(computer);
    running.apply(Action::NewChat);
    let new_chat = form(&running);
    assert_eq!(new_chat.barrier, Some(Barrier::ReadOnly));
    assert_eq!(new_chat.hosts[0].blocked, Some(Blocked::ReadOnly));
    assert_eq!(new_chat.workspace_name(), Some("payments"));
    assert!(!new_chat.can_start() && !new_chat.can_edit());
    start(&mut running);
    assert!(running.computer.host.asked_to("tab.create").is_empty());
}

#[test]
fn an_old_host_needs_an_update_first() {
    let computer = purrdr_desktop_testing::Computer::new();
    computer.host.is_version("0.21.0");
    computer.host.shows([FakeChat::new("t1", "refunds")]);
    let mut running = Running::with_the_host_of(computer);
    running.apply(Action::NewChat);
    assert_eq!(form(&running).barrier, Some(Barrier::HostTooOld));
    assert!(!form(&running).can_start());
}

#[test]
fn a_host_that_is_away_is_told_and_looked_at_when_it_is_back() {
    let mut running = with_chats();
    running.computer.host.goes_offline();
    running.settle();
    running.apply(Action::NewChat);
    assert_eq!(form(&running).barrier, Some(Barrier::Offline));
    running.computer.host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(form(&running).barrier, None);
    assert!(form(&running).can_start());
}

#[test]
fn herdr_that_stopped_is_told() {
    let mut running = with_chats();
    running.computer.host.herdr(Herdr::NotRunning);
    running.settle();
    running.apply(Action::NewChat);
    assert_eq!(form(&running).barrier, Some(Barrier::Herdr));
}

#[test]
fn a_host_without_agents_or_workspaces_says_what_is_missing() {
    let mut running = with_chats();
    running.computer.host.has_agents([]);
    running.apply(Action::NewChat);
    assert_eq!(form(&running).barrier, Some(Barrier::NoAgents));
    running.computer.host.has_agents(["claude"]);
    running.computer.host.shows([]);
    act(&mut running, NewChatAct::LookAgain);
    assert_eq!(form(&running).barrier, Some(Barrier::NoWorkspaces));
}

#[test]
fn a_removed_host_is_no_longer_where_the_chat_starts() {
    let mut running = filling(FIRST);
    let office = running.computer.another_host();
    office.has_workspace("catalog", "/srv/catalog");
    running.add(&office, "Office PC");
    running.remove_first();
    assert_eq!(form(&running).host_name(), "Office PC");
    assert_eq!(&*form(&running).message, FIRST);
    running.remove_first();
    assert!(shown(running.state()).is_none());
}

fn with_an_office() -> (Running, FakeHost, HostId) {
    let mut running = with_chats();
    let office = running.computer.another_host();
    let id = running.add(&office, "Office PC");
    office.shows([FakeChat::new("o1", "catalog").workspace("catalog")]);
    running.settle();
    (running, office, id)
}

#[test]
fn the_host_is_the_one_of_the_open_chat_when_every_host_is_shown() {
    let (mut running, _, _) = with_an_office();
    running.apply(Action::ShowHost(None));
    for (chat, host) in [("catalog", "Office PC"), ("notes", "Studio Mac")] {
        running.apply(Action::OpenChat(running.key(chat)));
        running.apply(Action::NewChat);
        assert_eq!(form(&running).host_name(), host);
        act(&mut running, NewChatAct::Leave);
    }
}

#[test]
fn another_host_can_be_chosen_when_one_may_only_be_looked_at() {
    let computer = purrdr_desktop_testing::Computer::new();
    computer.host.terminal().is_read_only();
    let mut running = Running::with_the_host_of(computer);
    let office = running.computer.another_host();
    office.has_workspace("catalog", "/srv/catalog");
    let id = running.add(&office, "Office PC");
    let studio = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHost(Some(studio)));
    running.apply(Action::NewChat);
    assert_eq!(form(&running).barrier, Some(Barrier::ReadOnly));
    act(&mut running, NewChatAct::ChooseHost(id));
    assert_eq!(form(&running).barrier, None);
    start(&mut running);
    assert_eq!(office.asked_to("agent.start").len(), 1);
}

#[test]
fn what_is_written_stays_while_the_host_is_away() {
    let mut running = filling(FIRST);
    let host = running.computer.host.clone();
    host.goes_offline();
    running.settle();
    running.finish_retries();
    assert_eq!(form(&running).barrier, Some(Barrier::Offline));
    assert_eq!(form(&running).hosts[0].blocked, Some(Blocked::Offline));
    assert_eq!(&*form(&running).message, FIRST);
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert!(form(&running).can_start());
    assert_eq!(&*form(&running).message, FIRST);
}
