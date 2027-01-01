use crate::support;

use std::sync::atomic::Ordering::SeqCst;

use purrdr_desktop_core::{
    Action, Blocked, ClosingTab, Content, Renamed, RenamingTab, TabAct, TabChange, TabTrouble,
    Typed, ViewAct, Viewer,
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
    running.apply(Action::RenameTab(running.key(chat)));
}

fn close(running: &mut Running, chat: &str) {
    running.apply(Action::CloseTab(running.key(chat)));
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

fn asking(running: &Running) -> &ClosingTab {
    match running.state().tab_change() {
        Some(TabChange::Asking(closing)) => closing,
        other => panic!("應該正在詢問:{other:?}"),
    }
}

fn asked(running: &Running, kind: &str) -> usize {
    running.computer.host.asked_to(kind).len()
}

fn names(running: &Running) -> Vec<String> {
    let mut names: Vec<_> = running
        .state()
        .listed_chats()
        .iter()
        .map(|chat| chat.name.clone())
        .collect();
    names.sort();
    names
}

fn has_nothing_open(running: &Running) -> bool {
    matches!(running.state().content(), Content::NothingSelected)
}

#[test]
fn a_tab_is_renamed_on_the_host() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    assert_eq!(renaming(&running).name, "refunds");
    let workspace = "payments".into();
    assert_eq!(renaming(&running).what, Renamed::TabIn(workspace));
    assert!(!renaming(&running).can_rename());
    write(&mut running, " Refund retries ");
    assert!(renaming(&running).can_rename());
    act(&mut running, TabAct::Rename);
    assert!(running.state().tab_change().is_none());
    assert_eq!(names(&running), ["Refund retries", "exports", "weekly"]);
    assert_eq!(asked(&running, "tab.rename"), 1);
}

#[test]
fn an_empty_name_is_not_sent() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    write(&mut running, "   ");
    assert!(!renaming(&running).can_rename());
    act(&mut running, TabAct::Rename);
    act(&mut running, TabAct::Dismiss);
    assert!(running.state().tab_change().is_none());
    assert_eq!(asked(&running, "tab.rename"), 0);
}

#[test]
fn a_tab_that_was_not_renamed_says_why_and_keeps_the_name() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    write(&mut running, &"a".repeat(201));
    act(&mut running, TabAct::Rename);
    assert_eq!(renaming(&running).trouble, Some(TabTrouble::InvalidName));
    write(&mut running, "Retries");
    assert_eq!(renaming(&running).trouble, None);
    let refusal = herdr_error("tab_not_found");
    let host = &running.computer.host;
    host.refuses_to("tab.rename", Some(refusal));
    act(&mut running, TabAct::Rename);
    assert_eq!(renaming(&running).trouble, Some(TabTrouble::Gone));
    assert_eq!(renaming(&running).name, "Retries");
}

#[test]
fn a_rename_that_may_have_happened_is_not_sent_again() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    write(&mut running, "Retries");
    running.computer.host.is_cut_off_answering("tab.rename");
    act(&mut running, TabAct::Rename);
    running.finish_retries();
    running.settle();
    assert_eq!(renaming(&running).trouble, Some(TabTrouble::Unsure));
    assert_eq!(asked(&running, "tab.rename"), 1);
    assert_eq!(names(&running), ["Retries", "exports", "weekly"]);
}

#[test]
fn closing_says_what_will_stop() {
    let mut running = with_chats();
    let host = &running.computer.host;
    host.has_a_terminal_beside("t1");
    host.has_an_agent_beside("t1", "codex", "blocked");
    running.settle();
    close(&mut running, "refunds");
    let closing = asking(&running);
    assert_eq!(closing.name, "refunds");
    assert_eq!(closing.panes, 3);
    assert_eq!(closing.working, ["Claude Code"]);
    assert_eq!(closing.waiting, ["Codex"]);
    assert!(!closing.closes_workspace);
    assert_eq!(asked(&running, "tab.close"), 0);
}

#[test]
fn closing_the_last_tab_says_the_workspace_closes_too() {
    let mut running = with_chats();
    close(&mut running, "weekly");
    let closing = asking(&running);
    assert!(closing.closes_workspace);
    assert_eq!(closing.workspace, "notes");
    assert!(closing.working.is_empty());
}

#[test]
fn a_tab_closes_only_after_it_is_confirmed() {
    let mut running = with_chats();
    close(&mut running, "refunds");
    answer(&mut running, false);
    assert_eq!(asked(&running, "tab.close"), 0);
    close(&mut running, "refunds");
    answer(&mut running, true);
    assert!(running.state().tab_change().is_none());
    assert_eq!(running.computer.host.closed_tabs(), ["t1"]);
    assert_eq!(names(&running), ["exports", "weekly"]);
}

#[test]
fn the_last_tab_stays_while_worktrees_of_the_same_repo_are_open() {
    let mut running = with_chats();
    close(&mut running, "weekly");
    let refusal = worktrees_open(&["refund-tools"]);
    let host = &running.computer.host;
    host.refuses_to("tab.close", Some(refusal));
    answer(&mut running, true);
    let Some(TabChange::NotClosed(TabTrouble::WorktreesOpen(open))) = running.state().tab_change()
    else {
        panic!("應該是 worktree 還開著");
    };
    assert_eq!(open.names(), ["refund-tools"]);
    assert_eq!(names(&running), ["exports", "refunds", "weekly"]);
}

#[test]
fn closing_the_open_chat_leaves_it() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key("refunds")));
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    close(&mut running, "refunds");
    answer(&mut running, true);
    assert!(has_nothing_open(&running));
    assert_eq!(running.state().terminal(), None);
}

#[test]
fn closing_another_chat_keeps_the_open_one() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key("exports")));
    close(&mut running, "refunds");
    answer(&mut running, true);
    assert_eq!(running.opened(), Some("exports"));
}

#[test]
fn it_asks_again_when_more_would_stop_than_was_said() {
    let mut running = with_chats();
    close(&mut running, "exports");
    assert_eq!(asking(&running).panes, 1);
    let host = &running.computer.host;
    host.has_an_agent_beside("t3", "codex", "working");
    answer(&mut running, true);
    assert_eq!(asking(&running).panes, 2);
    assert_eq!(asking(&running).working, ["Codex"]);
    assert_eq!(asked(&running, "tab.close"), 0);
    answer(&mut running, true);
    assert_eq!(asked(&running, "tab.close"), 1);
}

#[test]
fn a_tab_that_may_have_closed_is_told_and_not_closed_again() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key("refunds")));
    close(&mut running, "refunds");
    running.computer.host.is_cut_off_answering("tab.close");
    answer(&mut running, true);
    assert_eq!(
        running.state().tab_change(),
        Some(&TabChange::MayHaveClosed)
    );
    act(&mut running, TabAct::Dismiss);
    running.finish_retries();
    running.settle();
    assert_eq!(asked(&running, "tab.close"), 1);
    assert_eq!(names(&running), ["exports", "weekly"]);
    assert!(has_nothing_open(&running));
}

#[test]
fn a_tab_that_did_not_close_says_why() {
    let mut running = with_chats();
    close(&mut running, "refunds");
    let refusal = herdr_error("something_else");
    let host = &running.computer.host;
    host.refuses_to("tab.close", Some(refusal));
    answer(&mut running, true);
    assert!(matches!(
        running.state().tab_change(),
        Some(TabChange::NotClosed(_))
    ));
    assert_eq!(names(&running), ["exports", "refunds", "weekly"]);
}

#[test]
fn a_computer_that_only_watches_cannot_change_tabs() {
    let mut running = with_chats_on(|host| host.terminal().is_read_only());
    let chat = running.key("refunds");
    assert_eq!(running.state().tabs_blocked(&chat), Some(Blocked::ReadOnly));
    rename(&mut running, "refunds");
    close(&mut running, "refunds");
    assert!(running.state().tab_change().is_none());
    assert_eq!(asked(&running, "tab.close"), 0);
}

#[test]
fn an_old_host_needs_an_update_first() {
    let running = with_chats_on(|host| host.is_version("0.14.0"));
    let chat = running.key("refunds");
    let blocked = running.state().tabs_blocked(&chat);
    assert_eq!(blocked, Some(Blocked::HostTooOld));
}

#[test]
fn a_host_that_is_away_cannot_change_its_tabs() {
    let mut running = with_chats();
    let chat = running.key("refunds");
    assert_eq!(running.state().tabs_blocked(&chat), None);
    running.computer.host.goes_offline();
    running.settle();
    let blocked = running.state().tabs_blocked(&chat);
    assert_eq!(blocked, Some(Blocked::Offline));
}

#[test]
fn an_answer_only_closes_the_tab_that_was_asked_about() {
    let mut running = with_chats();
    close(&mut running, "refunds");
    let question = asking(&running).question;
    close(&mut running, "exports");
    rename(&mut running, "exports");
    assert_eq!(asking(&running).name, "refunds");
    answer(&mut running, false);
    close(&mut running, "exports");
    let closes = true;
    act(&mut running, TabAct::Answer { question, closes });
    assert_eq!(asked(&running, "tab.close"), 0);
    assert_eq!(asking(&running).name, "exports");
}

#[test]
fn another_tab_cannot_take_over_a_name_being_written() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    write(&mut running, "Retries");
    rename(&mut running, "exports");
    close(&mut running, "exports");
    assert_eq!(renaming(&running).name, "Retries");
    act(&mut running, TabAct::Rename);
    assert_eq!(names(&running), ["Retries", "exports", "weekly"]);
}

#[test]
fn it_asks_again_when_another_agent_of_the_same_kind_starts_working() {
    let mut running = with_chats();
    running
        .computer
        .host
        .has_an_agent_beside("t1", "claude", "idle");
    running.settle();
    close(&mut running, "refunds");
    assert_eq!(asking(&running).working, ["Claude Code"]);
    let host = running.computer.host.clone();
    host.starts_working_beside("t1");
    answer(&mut running, true);
    assert_eq!(asking(&running).working, ["Claude Code", "Claude Code"]);
    assert_eq!(asked(&running, "tab.close"), 0);
}

#[test]
fn a_rename_on_its_way_cannot_be_dismissed() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    write(&mut running, "Retries");
    running.computer.host.does_not_answer("tab.rename");
    act(&mut running, TabAct::Rename);
    act(&mut running, TabAct::Dismiss);
    assert!(renaming(&running).is_under_way);
    running.finish_retries();
    running.settle();
    assert!(renaming(&running).trouble.is_some());
    act(&mut running, TabAct::Dismiss);
    assert!(running.state().tab_change().is_none());
}

#[test]
fn closing_on_a_removed_host_says_it_did_not_happen() {
    let mut running = with_chats();
    close(&mut running, "refunds");
    let host = running.key("refunds").host().clone();
    running.apply(Action::RemoveHost(host));
    running.settle();
    answer(&mut running, true);
    assert!(matches!(
        running.state().tab_change(),
        Some(TabChange::NotClosed(TabTrouble::Offline))
    ));
}

#[test]
fn a_rename_ends_when_its_host_cannot_be_removed() {
    let mut running = with_chats();
    rename(&mut running, "refunds");
    write(&mut running, "Retries");
    running.computer.host.does_not_answer("tab.rename");
    act(&mut running, TabAct::Rename);
    running.computer.secrets.cannot_delete.store(true, SeqCst);
    running.remove_first();
    assert_eq!(renaming(&running).trouble, Some(TabTrouble::Unsure));
    act(&mut running, TabAct::Dismiss);
    assert!(running.state().tab_change().is_none());
}

#[test]
fn a_tab_may_have_closed_when_its_host_is_removed_meanwhile() {
    let mut running = with_chats();
    close(&mut running, "refunds");
    running.computer.host.does_not_answer("tab.close");
    answer(&mut running, true);
    running.computer.secrets.cannot_delete.store(true, SeqCst);
    running.remove_first();
    let change = running.state().tab_change();
    assert!(matches!(change, Some(TabChange::MayHaveClosed)));
    act(&mut running, TabAct::Dismiss);
    assert!(running.state().tab_change().is_none());
}

#[test]
fn a_tab_the_host_closed_while_asking_is_not_left_open() {
    let mut running = with_chats();
    running.apply(Action::OpenChat(running.key("refunds")));
    close(&mut running, "refunds");
    running.computer.host.shows([
        FakeChat::new("t2", "weekly").workspace("notes"),
        FakeChat::new("t3", "exports"),
    ]);
    running.settle();
    answer(&mut running, true);
    assert!(has_nothing_open(&running));
    assert_eq!(names(&running), ["exports", "weekly"]);
}
