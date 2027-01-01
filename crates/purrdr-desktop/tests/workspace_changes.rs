use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::{MenuLine, System};
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, herdr_error, worktrees_open};
use support::{Notices, Screen, add_host, type_text};

const REFUNDS: &str = "Refund retries, Working, Studio Mac";
const REPORT: &str = "Weekly report, Idle, Studio Mac";

fn with_chats(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    showing_chats(Screen::open_as(system, cx))
}

fn showing_chats(mut screen: Screen<'_>) -> Screen<'_> {
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    screen.computer.host.shows([
        FakeChat::new("t1", "Refund retries").status("working"),
        FakeChat::new("t2", "Weekly report").workspace("notes"),
        FakeChat::new("t3", "Old branches"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen
}

fn asked(screen: &Screen, kind: &str) -> usize {
    screen.computer.host.asked_to(kind).len()
}

fn pick(screen: &mut Screen, chat: &str, wanted: &str) {
    let main = screen.main;
    screen.right_click_label(main, chat);
    screen.pick(main, wanted);
    screen.settle();
}

fn renames_with_the_keyboard(system: System, cx: &mut TestAppContext) {
    let mut screen = with_chats(system, cx);
    let main = screen.main;
    pick(&mut screen, REFUNDS, "Rename Workspace…");
    let told = "This names the whole workspace. Its 2 tabs keep their names. herdr on the host will be renamed too.";
    assert!(screen.shows(main, "Rename Workspace"));
    assert!(screen.shows(main, told));
    assert_eq!(screen.find(main, "tab-name").value(), Some("payments"));
    assert_eq!(screen.find(main, "tab-name").focused(), Some(true));
    type_text(&mut screen, "billing");
    screen.press("enter");
    screen.settle();
    assert!(!screen.has(main, "tab-name"));
    assert!(screen.shows(main, REFUNDS));
    assert_eq!(asked(&screen, "workspace.rename"), 1);
    assert_eq!(asked(&screen, "tab.rename"), 0);
}

#[gpui_kit::test]
fn a_workspace_is_renamed_on_a_mac(cx: &mut TestAppContext) {
    renames_with_the_keyboard(System::Mac, cx);
}

#[gpui_kit::test]
fn a_workspace_is_renamed_on_linux(cx: &mut TestAppContext) {
    renames_with_the_keyboard(System::Linux, cx);
}

#[gpui_kit::test]
fn the_menus_name_the_workspace(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    screen.click_label(main, REPORT);
    assert!(!screen.can_choose("Workspace “notes”"));
    assert!(screen.can_choose("Close Workspace…"));
    screen.right_click_label(main, REFUNDS);
    let lines = screen.panels.menu().expect("右鍵選單");
    let place = lines
        .iter()
        .position(|line| *line == MenuLine::Heading("Workspace “payments”".into()));
    assert_eq!(place, Some(lines.len() - 3));
}

fn closes_after_naming_the_agents(system: System, cx: &mut TestAppContext) {
    let mut screen = with_chats(system, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.has_an_agent_beside("t3", "codex", "working");
    screen.settle();
    pick(&mut screen, REFUNDS, "Close Workspace…");
    assert!(screen.is_asked(main, "Close Workspace “payments”?"));
    let told = "It has 2 tabs and 3 panes. Everything running in this workspace will stop, including its agents. Chat history stays on the host.";
    assert!(screen.is_asked(main, told));
    let working = [("Refund retries", "Claude Code"), ("Old branches", "Codex")];
    if system == System::Mac {
        let list = screen.panels.question().and_then(|asked| asked.list);
        let list = list.expect("正在工作的 Agent");
        assert_eq!(list.heading, "Agents at work");
        let rows = working.map(|(chat, agent)| (chat.to_owned(), agent.to_owned()));
        assert_eq!(list.rows, rows);
    } else {
        assert!(screen.shows(main, "Agents at work"));
        for (chat, agent) in working {
            assert!(screen.shows(main, &format!("{chat}, {agent}")));
        }
    }
    screen.answer(main, false);
    assert_eq!(asked(&screen, "workspace.close"), 0);
    pick(&mut screen, REFUNDS, "Close Workspace…");
    screen.answer(main, true);
    screen.settle();
    assert_eq!(asked(&screen, "workspace.close"), 1);
    assert!(!screen.shows(main, REFUNDS));
    assert!(screen.shows(main, REPORT));
}

#[gpui_kit::test]
fn closing_a_workspace_names_the_agents_at_work_on_a_mac(cx: &mut TestAppContext) {
    closes_after_naming_the_agents(System::Mac, cx);
}

#[gpui_kit::test]
fn closing_a_workspace_names_the_agents_at_work_on_windows(cx: &mut TestAppContext) {
    closes_after_naming_the_agents(System::Windows, cx);
}

#[gpui_kit::test]
fn a_workspace_that_changed_is_asked_about_again(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    pick(&mut screen, REPORT, "Close Workspace…");
    let asked_first = screen.panels.question().expect("詢問");
    assert_eq!(
        asked_first.told,
        "It has 1 tab and 1 pane, and no agent is working. Everything running in it will stop. Chat history stays on the host."
    );
    assert_eq!(asked_first.list, None);
    assert!(asked_first.is_destructive);
    screen.computer.host.has_a_terminal_beside("t2");
    screen.answer(main, true);
    screen.settle();
    let told = "Something just changed, so check again. It now has 1 tab and 2 panes. Everything running in it will stop.";
    assert!(screen.is_asked(main, told));
    assert_eq!(asked(&screen, "workspace.close"), 0);
}

#[gpui_kit::test]
fn the_question_is_asked_in_chinese(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let computer = Computer::new();
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    let screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    let mut screen = showing_chats(screen);
    pick(
        &mut screen,
        "Weekly report, 閒置, Studio Mac",
        "關閉 Workspace⋯",
    );
    let asked = screen.panels.question().expect("詢問");
    assert_eq!(asked.title, "要關閉 Workspace「notes」嗎？");
    assert_eq!(
        asked.told,
        "裡面有 1 個 Tab、1 個 Pane，沒有 Agent 在工作。執行中的一切都會停止。聊天紀錄仍留在主機上。"
    );
    assert_eq!(asked.yes, "關閉 Workspace");
}

#[gpui_kit::test]
fn the_open_workspace_says_that_it_closed(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    screen.click_label(main, REPORT);
    screen.choose("Close Workspace…");
    screen.settle();
    screen.answer(main, true);
    screen.settle();
    assert!(screen.shows(main, "Closed Workspace “notes”"));
    assert!(screen.shows(main, "Choose a chat on the left."));
    screen.click_label(main, REFUNDS);
    assert!(!screen.shows(main, "Closed Workspace “notes”"));
}

fn told_after(prepare: impl FnOnce(&FakeHost), title: &str, told: &str, cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    pick(&mut screen, REFUNDS, "Close Workspace…");
    prepare(&screen.computer.host);
    screen.answer(main, true);
    screen.settle();
    assert!(screen.is_asked(main, title));
    assert!(screen.is_asked(main, told));
    screen.answer(main, true);
    assert_eq!(asked(&screen, "workspace.close"), 1);
    assert!(screen.panels.question().is_none());
}

#[gpui_kit::test]
fn open_worktrees_are_told(cx: &mut TestAppContext) {
    told_after(
        |host| {
            let refusal = herdr_error("workspace_group_close_required");
            host.refuses_to("workspace.close", Some(refusal));
        },
        "Couldn’t Close Workspace “payments”",
        "This repo’s worktree workspaces are still open. Close them first.",
        cx,
    );
}

#[gpui_kit::test]
fn the_worktrees_to_close_first_are_named(cx: &mut TestAppContext) {
    told_after(
        |host| {
            let refusal = worktrees_open(&["refund-tools", "web-app"]);
            host.refuses_to("workspace.close", Some(refusal));
        },
        "Couldn’t Close Workspace “payments”",
        "This repo’s worktree workspaces are still open. Close them first: refund-tools, web-app.",
        cx,
    );
}

#[gpui_kit::test]
fn a_workspace_that_may_have_closed_is_told(cx: &mut TestAppContext) {
    told_after(
        |host| host.is_cut_off_answering("workspace.close"),
        "The Workspace May or May Not Have Closed",
        "The host didn’t reply, so Purrdr can’t tell whether this finished. Purrdr won’t send it again. After the list updates, check whether its chats are still there, then decide.",
        cx,
    );
}

#[gpui_kit::test]
fn enter_does_not_close_a_workspace(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Windows, cx);
    let main = screen.main;
    pick(&mut screen, REPORT, "Close Workspace…");
    assert!(screen.is_asked(main, "Close Workspace “notes”?"));
    screen.press("enter");
    screen.settle();
    assert_eq!(asked(&screen, "workspace.close"), 0);
}
