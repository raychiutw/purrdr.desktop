use crate::support;

use std::sync::atomic::Ordering::SeqCst;

use purrdr_desktop_core::{
    Action, Blocked, Content, NewChat, NewChatAct, NewWorktree, Typed, WorktreeAct, WorktreeStage,
    WorktreeTrouble,
};
use purrdr_desktop_testing::{
    Computer, FakeChat, FakeHost, git_not_installed, git_refused, herdr_error,
};
use support::Running;

const BRANCH: &str = "fix/late-refunds";
const MADE: &str = "payments-fix-late-refunds";

fn with_chats_on(prepare: impl FnOnce(&FakeHost)) -> Running {
    let computer = Computer::new();
    prepare(&computer.host);
    let mut running = Running::with_the_host_of(computer);
    running.computer.host.shows([
        FakeChat::new("t1", "refunds"),
        FakeChat::new("t2", "weekly").workspace("notes"),
    ]);
    running.settle();
    running
}

fn act(running: &mut Running, act: WorktreeAct) {
    running.apply(Action::OnWorktree(act));
    running.settle();
}

fn naming(running: &mut Running, chat: &str, branch: &str) {
    running.apply(Action::NewWorktree(running.key(chat)));
    act(running, WorktreeAct::Write(Typed::new(branch)));
}

fn create_from(running: &mut Running, chat: &str) {
    naming(running, chat, BRANCH);
    act(running, WorktreeAct::Create);
}

fn shown(running: &Running) -> &NewWorktree {
    let shown = running.state().new_worktree();
    shown.expect("正在新增 worktree")
}

fn trouble(running: &Running) -> &WorktreeTrouble {
    match &shown(running).stage {
        WorktreeStage::NotCreated(trouble) => trouble,
        stage => panic!("應該沒有新增:{stage:?}"),
    }
}

fn form(running: &Running) -> &NewChat {
    match running.state().content() {
        Content::NewChat(new_chat) => new_chat,
        _ => panic!("應該在新增聊天"),
    }
}

fn is_filling(running: &Running) -> bool {
    matches!(running.state().content(), Content::NewChat(_))
}

fn asked(running: &Running, kind: &str) -> usize {
    running.computer.host.asked_to(kind).len()
}

fn start(running: &mut Running) {
    running.apply(Action::OnNewChat(NewChatAct::Start));
    running.settle();
    running.settle();
}

#[test]
fn a_new_worktree_is_chosen_in_the_new_chat() {
    let mut running = with_chats_on(|_| {});
    running.apply(Action::NewWorktree(running.key("refunds")));
    assert_eq!(shown(&running).workspace, "payments");
    assert!(!shown(&running).can_create());
    act(
        &mut running,
        WorktreeAct::Write(Typed::new(" fix/late-refunds ")),
    );
    act(&mut running, WorktreeAct::Create);
    assert!(running.state().new_worktree().is_none());
    assert_eq!(form(&running).workspace_name(), Some(MADE));
    assert!(form(&running).is_new_worktree);
    let asked = &running.computer.host.asked_to("worktree.create")[0];
    assert_eq!(asked["branch"], BRANCH);
    assert_eq!(asked["workspace_id"], "payments");
}

#[test]
fn the_new_chat_uses_the_tab_the_worktree_came_with() {
    let mut running = with_chats_on(|_| {});
    create_from(&mut running, "refunds");
    start(&mut running);
    assert_eq!(running.opened(), Some("made-1"));
    assert_eq!(asked(&running, "tab.create"), 0);
    assert_eq!(asked(&running, "workspace.create"), 0);
}

#[test]
fn leaving_the_new_chat_keeps_the_worktree() {
    let mut running = with_chats_on(|_| {});
    create_from(&mut running, "refunds");
    running.apply(Action::OnNewChat(NewChatAct::Leave));
    running.settle();
    assert!(!is_filling(&running));
    assert!(running.computer.host.closed_tabs().is_empty());
}

#[test]
fn a_chat_elsewhere_keeps_the_worktree() {
    let mut running = with_chats_on(|_| {});
    create_from(&mut running, "refunds");
    let mut workspaces = form(&running).workspaces.iter();
    let notes = workspaces.find(|kept| kept.name == "notes").unwrap();
    let notes = notes.id.clone();
    running.apply(Action::OnNewChat(NewChatAct::ChooseWorkspace(notes)));
    assert!(!form(&running).is_new_worktree);
    start(&mut running);
    assert_eq!(running.opened(), Some("made-2"));
    assert!(running.computer.host.closed_tabs().is_empty());
}

#[test]
fn a_chat_that_did_not_start_keeps_the_worktree() {
    let mut running = with_chats_on(|_| {});
    create_from(&mut running, "refunds");
    let refusal = herdr_error("unsupported_agent_kind");
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(refusal));
    start(&mut running);
    assert!(is_filling(&running));
    host.refuses_to("agent.start", None);
    start(&mut running);
    assert_eq!(running.opened(), Some("made-1"));
    assert!(host.closed_tabs().is_empty());
}

#[test]
fn a_tab_in_use_is_not_tried_again() {
    let mut running = with_chats_on(|_| {});
    create_from(&mut running, "refunds");
    let host = running.computer.host.clone();
    host.refuses_to("agent.start", Some(herdr_error("agent_pane_busy")));
    start(&mut running);
    running.wait(60);
    host.refuses_to("agent.start", None);
    start(&mut running);
    assert_eq!(asked(&running, "tab.create"), 1);
    assert_eq!(running.opened(), Some("made-2"));
    assert!(host.closed_tabs().is_empty());
}

#[test]
fn a_project_that_is_not_in_git_is_known_beforehand() {
    let mut running = with_chats_on(|host| host.is_not_in_git("notes"));
    let weekly = running.key("weekly");
    running.apply(Action::OpenChat(weekly.clone()));
    running.settle();
    assert_eq!(running.state().workspace_not_in_git(&weekly), Some("notes"));
    running.apply(Action::NewWorktree(weekly));
    assert!(running.state().new_worktree().is_none());
    let refunds = running.key("refunds");
    running.apply(Action::OpenChat(refunds.clone()));
    running.settle();
    assert_eq!(running.state().workspace_not_in_git(&refunds), None);
}

#[test]
fn a_project_that_cannot_be_told_is_explained_afterwards() {
    let mut running = with_chats_on(|host| host.is_not_in_git("notes"));
    running.computer.host.has_a_terminal_beside("t2");
    running.settle();
    let weekly = running.key("weekly");
    running.apply(Action::OpenChat(weekly.clone()));
    running.settle();
    assert_eq!(running.state().workspace_not_in_git(&weekly), None);
    create_from(&mut running, "weekly");
    assert_eq!(*trouble(&running), WorktreeTrouble::NotGitProject);
    assert!(!shown(&running).can_edit());
    assert!(!shown(&running).can_create());
    assert_eq!(running.state().workspace_not_in_git(&weekly), Some("notes"));
    act(&mut running, WorktreeAct::Dismiss);
    assert!(running.state().new_worktree().is_none());
}

#[test]
fn what_git_said_is_shown_and_the_name_can_be_changed() {
    let mut running = with_chats_on(|_| {});
    let said = "fatal: 'fix/late-refunds' is already used by worktree at '/srv/payments'";
    let host = running.computer.host.clone();
    host.refuses_to("worktree.create", Some(git_refused(said)));
    create_from(&mut running, "refunds");
    let refused = WorktreeTrouble::Refused(Some(said.into()));
    assert_eq!(*trouble(&running), refused);
    assert_eq!(shown(&running).branch, BRANCH);
    act(&mut running, WorktreeAct::Write(Typed::new("fix/other")));
    assert_eq!(shown(&running).stage, WorktreeStage::Naming);
    host.refuses_to("worktree.create", None);
    act(&mut running, WorktreeAct::Create);
    assert_eq!(form(&running).workspace_name(), Some("payments-fix-other"));
}

#[test]
fn every_other_reason_is_told_apart() {
    for (refusal, expected) in [
        (
            herdr_error("workspace_not_found"),
            WorktreeTrouble::WorkspaceGone,
        ),
        (herdr_error("something_else"), WorktreeTrouble::Unknown),
        (git_not_installed(), WorktreeTrouble::GitNotInstalled),
        (git_refused(""), WorktreeTrouble::Refused(None)),
    ] {
        let mut running = with_chats_on(|_| {});
        let host = running.computer.host.clone();
        host.refuses_to("worktree.create", Some(refusal));
        create_from(&mut running, "refunds");
        assert_eq!(*trouble(&running), expected);
    }
}

#[test]
fn a_name_git_does_not_take_is_not_sent() {
    let mut running = with_chats_on(|_| {});
    naming(&mut running, "refunds", "fix late refunds");
    act(&mut running, WorktreeAct::Create);
    assert_eq!(*trouble(&running), WorktreeTrouble::InvalidBranch);
    assert_eq!(asked(&running, "worktree.create"), 0);
}

#[test]
fn a_worktree_that_may_exist_is_not_asked_for_again() {
    let mut running = with_chats_on(|_| {});
    running
        .computer
        .host
        .is_cut_off_answering("worktree.create");
    create_from(&mut running, "refunds");
    running.finish_retries();
    running.settle();
    assert_eq!(shown(&running).stage, WorktreeStage::MayExist);
    act(&mut running, WorktreeAct::Create);
    assert_eq!(asked(&running, "worktree.create"), 1);
    act(&mut running, WorktreeAct::Dismiss);
    assert!(running.state().new_worktree().is_none());
    assert!(!is_filling(&running));
}

#[test]
fn a_worktree_on_its_way_cannot_be_dismissed_or_changed() {
    let mut running = with_chats_on(|_| {});
    running.computer.host.does_not_answer("worktree.create");
    create_from(&mut running, "refunds");
    act(&mut running, WorktreeAct::Write(Typed::new("other")));
    act(&mut running, WorktreeAct::Dismiss);
    assert_eq!(shown(&running).stage, WorktreeStage::UnderWay);
    assert_eq!(shown(&running).branch, BRANCH);
}

#[test]
fn a_worktree_may_exist_when_its_host_is_removed_meanwhile() {
    let mut running = with_chats_on(|_| {});
    running.computer.host.does_not_answer("worktree.create");
    create_from(&mut running, "refunds");
    running.computer.secrets.cannot_delete.store(true, SeqCst);
    running.remove_first();
    assert_eq!(shown(&running).stage, WorktreeStage::MayExist);
}

#[test]
fn a_computer_that_only_watches_cannot_add_a_worktree() {
    let mut running = with_chats_on(|host| host.terminal().is_read_only());
    let refunds = running.key("refunds");
    let blocked = running.state().tabs_blocked(&refunds);
    assert_eq!(blocked, Some(Blocked::ReadOnly));
    running.apply(Action::NewWorktree(refunds));
    assert!(running.state().new_worktree().is_none());
}

#[test]
fn a_chat_that_is_starting_is_not_left_for_a_worktree() {
    let mut running = with_chats_on(|_| {});
    running.apply(Action::NewChat);
    running.computer.host.does_not_answer("tab.create");
    start(&mut running);
    running.apply(Action::NewWorktree(running.key("refunds")));
    assert!(running.state().new_worktree().is_none());
    assert!(form(&running).asks_before_leaving);
}

#[test]
fn a_terminal_alone_says_why_it_cannot_have_a_worktree() {
    let read_only = |host: &FakeHost| host.terminal().is_read_only();
    let mut running = with_chats_on(read_only);
    let host = running.computer.host.clone();
    host.has_workspace("tools", "/home/ada/tools");
    running.settle();
    let tab = running.state().terminal_tabs()[0].tab.clone();
    running.apply(Action::OpenTerminalTab(tab.clone()));
    running.settle();
    assert_eq!(running.state().tab_in_front(), Some(&tab));
    assert_eq!(running.state().tabs_blocked(&tab), Some(Blocked::ReadOnly));
}

#[test]
fn the_message_being_written_goes_along_to_the_new_worktree() {
    let mut running = with_chats_on(|_| {});
    running.apply(Action::NewChat);
    let message = NewChatAct::Write(Typed::new("go on"));
    running.apply(Action::OnNewChat(message));
    create_from(&mut running, "refunds");
    assert_eq!(form(&running).workspace_name(), Some(MADE));
    assert_eq!(&*form(&running).message, "go on");
    assert!(!form(&running).asks_before_leaving);
}

#[test]
fn asking_twice_adds_one_worktree() {
    let mut running = with_chats_on(|_| {});
    naming(&mut running, "refunds", BRANCH);
    let create = || Action::OnWorktree(WorktreeAct::Create);
    running.desktop.apply(create());
    running.apply(create());
    assert_eq!(asked(&running, "worktree.create"), 1);
}
