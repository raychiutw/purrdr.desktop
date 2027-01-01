use crate::support;

use purrdr_desktop_core::{
    Action, Blocked, ClosingWorkspace, Content, OpenWorktrees, Renamed, RenamingTab, TabAct,
    TabChange, TabTrouble, Typed,
};
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, herdr_error, worktrees_open};
use support::Running;

fn with_chats() -> Running {
    with_chats_on(|_| {})
}

fn with_chats_on(prepare: impl FnOnce(&FakeHost)) -> Running {
    let computer = Computer::new();
    prepare(&computer.host);
    let mut running = Running::with_the_host_of(computer);
    running.computer.host.shows([
        FakeChat::new("t1", "refunds").status("working"),
        FakeChat::new("t2", "weekly").workspace("notes"),
        FakeChat::new("t3", "exports"),
    ]);
    running.settle();
    running
}

fn act(running: &mut Running, act: TabAct) {
    running.apply(Action::OnTab(act));
    running.settle();
}

fn rename(running: &mut Running, chat: &str) {
    running.apply(Action::RenameWorkspace(running.key(chat)));
}

fn close(running: &mut Running, chat: &str) {
    running.apply(Action::CloseWorkspace(running.key(chat)));
    running.settle();
}

fn answer(running: &mut Running, closes: bool) {
    let question = asking(running).question;
    act(running, TabAct::Answer { question, closes });
}

fn write(running: &mut Running, name: &str) {
    act(running, TabAct::Write(Typed::new(name)));
}

fn renaming(running: &Running) -> &RenamingTab {
    match running.state().tab_change() {
        Some(TabChange::Renaming(renaming)) => renaming,
        other => panic!("應該正在改名:{other:?}"),
    }
}

fn asking(running: &Running) -> &ClosingWorkspace {
    match running.state().tab_change() {
        Some(TabChange::AskingAboutWorkspace(closing)) => closing,
        other => panic!("應該正在詢問:{other:?}"),
    }
}

fn working(running: &Running) -> Vec<(&str, &str)> {
    let working = asking(running).working.iter();
    working
        .map(|agent| (agent.chat.as_str(), agent.agent.as_str()))
        .collect()
}

fn asked(running: &Running, kind: &str) -> usize {
    running.computer.host.asked_to(kind).len()
}

fn names(running: &Running) -> Vec<String> {
    let listed = running.state().listed_chats();
    let mut names: Vec<_> = listed.iter().map(|chat| chat.name.clone()).collect();
    names.sort();
    names
}

fn workspace_of(running: &Running, chat: &str) -> (String, Option<Blocked>) {
    let chat = running.key(chat);
    let state = running.state();
    let name = state.workspace_name(&chat).expect("Workspace").to_owned();
    (name, state.workspace_blocked(&chat))
}

#[test]
fn a_workspace_is_renamed_and_its_tabs_keep_their_names() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    assert_eq!(renaming(&running).name, "payments");
    assert_eq!(renaming(&running).what, Renamed::Workspace { tabs: 2 });
    assert!(!renaming(&running).can_rename());
    write(&mut running, " Billing ");
    act(&mut running, TabAct::Rename);
    assert!(running.state().tab_change().is_none());
    assert_eq!(names(&running), ["exports", "refunds", "weekly"]);
    assert_eq!(workspace_of(&running, "exports"), ("Billing".into(), None));
    assert_eq!(asked(&running, "workspace.rename"), 1);
    assert_eq!(asked(&running, "tab.rename"), 0);
}

#[test]
fn an_empty_workspace_name_is_not_sent() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    write(&mut running, "  ");
    act(&mut running, TabAct::Rename);
    assert_eq!(asked(&running, "workspace.rename"), 0);
}

#[test]
fn a_workspace_that_may_be_renamed_is_not_sent_again() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    write(&mut running, "Billing");
    let host = &running.computer.host;
    host.is_cut_off_answering("workspace.rename");
    act(&mut running, TabAct::Rename);
    running.finish_retries();
    running.settle();
    assert_eq!(renaming(&running).trouble, Some(TabTrouble::Unsure));
    assert_eq!(asked(&running, "workspace.rename"), 1);
}

#[test]
fn closing_a_workspace_says_what_will_stop() {
    let mut running = with_chats();
    let host = &running.computer.host;
    host.has_a_terminal_beside("t1");
    host.has_an_agent_beside("t3", "codex", "working");
    running.settle();
    close(&mut running, "exports");
    let closing = asking(&running);
    assert_eq!(closing.name, "payments");
    assert_eq!((closing.tabs, closing.panes), (2, 4));
    assert!(!closing.has_changed);
    assert_eq!(
        working(&running),
        [("refunds", "Claude Code"), ("exports", "Codex")]
    );
    assert_eq!(asked(&running, "workspace.close"), 0);
}

#[test]
fn a_workspace_closes_only_after_it_is_confirmed() {
    let mut running = with_chats();
    close(&mut running, "refunds");
    answer(&mut running, false);
    assert!(running.state().tab_change().is_none());
    assert_eq!(asked(&running, "workspace.close"), 0);
    close(&mut running, "refunds");
    answer(&mut running, true);
    assert!(running.state().tab_change().is_none());
    assert_eq!(asked(&running, "workspace.close"), 1);
    assert_eq!(names(&running), ["weekly"]);
}

#[test]
fn the_open_chat_leaves_with_its_workspace() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key("exports")));
    close(&mut running, "refunds");
    answer(&mut running, true);
    assert!(matches!(
        running.state().content(),
        Content::NothingSelected
    ));
    assert_eq!(running.state().closed_workspace(), Some("payments"));
    running.apply(Action::OpenChat(running.key("weekly")));
    assert_eq!(running.state().closed_workspace(), None);
}

#[test]
fn a_chat_in_another_workspace_stays_open() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key("weekly")));
    close(&mut running, "refunds");
    answer(&mut running, true);
    assert_eq!(running.opened(), Some("weekly"));
    assert_eq!(running.state().closed_workspace(), None);
}

#[test]
fn an_open_terminal_leaves_with_its_workspace() {
    let mut running = with_chats();
    running
        .computer
        .host
        .has_workspace("tools", "/home/ada/tools");
    running.settle();
    let tab = running.state().terminal_tabs()[0].tab.clone();
    running.apply(Action::OpenTerminalTab(tab.clone()));
    running.settle();
    assert_eq!(running.state().workspace_name(&tab), Some("tools"));
    running.apply(Action::CloseWorkspace(tab));
    running.settle();
    answer(&mut running, true);
    assert!(matches!(
        running.state().content(),
        Content::NothingSelected
    ));
    assert_eq!(running.state().closed_workspace(), Some("tools"));
}

#[test]
fn it_asks_again_when_the_workspace_changed_meanwhile() {
    let mut running = with_chats();
    close(&mut running, "weekly");
    assert!(working(&running).is_empty());
    let host = running.computer.host.clone();
    host.has_an_agent_beside("t2", "codex", "working");
    answer(&mut running, true);
    assert!(asking(&running).has_changed);
    assert_eq!(asking(&running).panes, 2);
    assert_eq!(working(&running), [("weekly", "Codex")]);
    assert_eq!(asked(&running, "workspace.close"), 0);
    answer(&mut running, true);
    assert_eq!(asked(&running, "workspace.close"), 1);
}

#[test]
fn it_asks_again_when_another_pane_took_the_place_of_one() {
    let mut running = with_chats();
    close(&mut running, "weekly");
    running.computer.host.shows([
        FakeChat::new("t1", "refunds").status("working"),
        FakeChat::new("t9", "monthly").workspace("notes"),
        FakeChat::new("t3", "exports"),
    ]);
    answer(&mut running, true);
    assert!(asking(&running).has_changed);
    assert_eq!(asked(&running, "workspace.close"), 0);
}

#[test]
fn open_worktrees_of_the_same_repo_keep_it_open() {
    let mut running = with_chats();
    close(&mut running, "refunds");
    let refusal = herdr_error("workspace_group_close_required");
    let host = &running.computer.host;
    host.refuses_to("workspace.close", Some(refusal));
    answer(&mut running, true);
    let told = TabChange::WorkspaceNotClosed {
        name: "payments".into(),
        trouble: TabTrouble::WorktreesOpen(OpenWorktrees::default()),
    };
    assert_eq!(running.state().tab_change(), Some(&told));
    assert_eq!(names(&running), ["exports", "refunds", "weekly"]);
    act(&mut running, TabAct::Dismiss);
    assert!(running.state().tab_change().is_none());
}

fn told_open(running: &mut Running, names: &[&str]) -> Vec<String> {
    close(running, "refunds");
    let host = &running.computer.host;
    host.refuses_to("workspace.close", Some(worktrees_open(names)));
    answer(running, true);
    let change = running.state().tab_change().expect("說明");
    assert!(!format!("{change:?}").contains("refund-tools"));
    let TabChange::WorkspaceNotClosed { trouble, .. } = change else {
        panic!("應該說沒有關閉");
    };
    let TabTrouble::WorktreesOpen(open) = trouble else {
        panic!("應該是 worktree 還開著");
    };
    let names = open.names().to_vec();
    act(running, TabAct::Dismiss);
    names
}

#[test]
fn the_worktrees_to_close_first_are_named() {
    let mut running = with_chats();
    let open = told_open(&mut running, &["refund-tools", "web-app"]);
    assert_eq!(open, ["refund-tools", "web-app"]);
}

#[test]
fn a_worktree_without_a_name_leaves_only_the_reason() {
    let mut running = with_chats();
    let open = told_open(&mut running, &["refund-tools", " "]);
    assert!(open.is_empty());
}

#[test]
fn a_workspace_that_may_have_closed_is_told_and_not_closed_again() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key("exports")));
    close(&mut running, "refunds");
    let host = &running.computer.host;
    host.is_cut_off_answering("workspace.close");
    answer(&mut running, true);
    let change = running.state().tab_change();
    assert_eq!(change, Some(&TabChange::WorkspaceMayHaveClosed));
    act(&mut running, TabAct::Dismiss);
    running.finish_retries();
    running.settle();
    assert_eq!(asked(&running, "workspace.close"), 1);
    assert_eq!(names(&running), ["weekly"]);
    assert!(matches!(
        running.state().content(),
        Content::NothingSelected
    ));
}

#[test]
fn a_workspace_that_is_already_gone_counts_as_closed() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key("weekly")));
    close(&mut running, "weekly");
    let refusal = herdr_error("workspace_not_found");
    let host = &running.computer.host;
    host.refuses_to("workspace.close", Some(refusal));
    answer(&mut running, true);
    assert!(running.state().tab_change().is_none());
    assert_eq!(running.state().closed_workspace(), Some("notes"));
}

#[test]
fn a_computer_that_only_watches_cannot_change_workspaces() {
    let mut running = with_chats_on(|host| host.terminal().is_read_only());
    let blocked = Some(Blocked::ReadOnly);
    assert_eq!(
        workspace_of(&running, "refunds"),
        ("payments".into(), blocked)
    );
    rename(&mut running, "refunds");
    close(&mut running, "refunds");
    assert!(running.state().tab_change().is_none());
    assert_eq!(asked(&running, "workspace.close"), 0);
}

#[test]
fn an_old_host_needs_an_update_to_change_workspaces() {
    let running = with_chats_on(|host| host.is_version("0.14.0"));
    let (_, blocked) = workspace_of(&running, "refunds");
    assert_eq!(blocked, Some(Blocked::HostTooOld));
}

#[test]
fn only_one_change_is_open_at_a_time() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    running.apply(Action::RenameTab(running.key("weekly")));
    close(&mut running, "weekly");
    assert_eq!(renaming(&running).what, Renamed::Workspace { tabs: 2 });
}

#[test]
fn a_workspace_that_was_not_renamed_says_why_and_keeps_the_name() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    write(&mut running, "Billing");
    let refusal = herdr_error("something_else");
    let host = &running.computer.host;
    host.refuses_to("workspace.rename", Some(refusal));
    act(&mut running, TabAct::Rename);
    assert!(renaming(&running).trouble.is_some());
    assert_eq!(renaming(&running).name, "Billing");
    assert_eq!(workspace_of(&running, "refunds").0, "payments");
}

#[test]
fn it_asks_again_every_time_the_workspace_changed() {
    let mut running = with_chats();
    close(&mut running, "weekly");
    let host = running.computer.host.clone();
    for panes in [2, 3] {
        host.has_a_terminal_beside("t2");
        running.settle();
        answer(&mut running, true);
        assert_eq!(asking(&running).panes, panes);
        assert_eq!(asked(&running, "workspace.close"), 0);
    }
    answer(&mut running, true);
    assert_eq!(asked(&running, "workspace.close"), 1);
}

#[test]
fn a_host_that_is_away_cannot_change_its_workspaces() {
    let mut running = with_chats();
    running.computer.host.goes_offline();
    running.settle();
    let blocked = Some(Blocked::Offline);
    assert_eq!(
        workspace_of(&running, "refunds"),
        ("payments".into(), blocked)
    );
    rename(&mut running, "refunds");
    close(&mut running, "refunds");
    assert!(running.state().tab_change().is_none());
}
