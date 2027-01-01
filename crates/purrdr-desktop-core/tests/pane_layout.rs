use crate::support;

use purrdr_desktop_core::{
    Action, ChatStatus, Columns, Content, ConversationPhase, LayoutStage, NewChatAct, PaneCard,
    PanePosition, PaneRuns, PaneShare, RowContent, TabLayout, TerminalSize, TerminalStatus, Toward,
    Typed, ViewAct, Viewer,
};
use purrdr_desktop_testing::{FakeChat, FakeMessage, Herdr};
use support::Running;

const CLAUDE: &str = "t1-pane";
const CODEX: &str = "beside-0";
const TERMINAL: &str = "beside-1";

fn with_panes() -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.shows([
        FakeChat::new("t1", "refunds")
            .status("blocked")
            .said("may I update the database", "2026-12-28T08:00:00Z"),
        FakeChat::new("t2", "report").workspace("notes"),
    ]);
    host.has_an_agent_beside("t1", "codex", "working");
    host.has_a_terminal_beside("t1");
    host.arranges(
        "t1",
        &[
            (CODEX, [120, 0, 80, 30]),
            (CLAUDE, [0, 0, 120, 50]),
            (TERMINAL, [120, 30, 80, 20]),
        ],
    );
    running.settle();
    running
}

fn showing() -> Running {
    let mut running = with_panes();
    show(&mut running, "refunds");
    running
}

fn show(running: &mut Running, chat: &str) {
    running.apply(Action::ShowLayout(running.key(chat)));
    running.settle();
}

fn layout(running: &Running) -> &TabLayout {
    match running.state().content() {
        Content::Layout(layout) => layout,
        _ => panic!("沒有在看版面"),
    }
}

fn is_showing(running: &Running) -> bool {
    matches!(running.state().content(), Content::Layout(_))
}

fn card<'a>(running: &'a Running, pane: &str) -> &'a PaneCard {
    let mut panes = layout(running).panes().iter();
    let card = panes.find(|card| card.pane.as_str() == pane);
    card.expect("版面上有這個 Pane")
}

fn choose(running: &mut Running, pane: &str) {
    let pane = card(running, pane).pane.clone();
    running.apply(Action::OpenPane(pane));
    running.settle();
}

fn agent(running: &Running, pane: &str) -> (String, ChatStatus, String) {
    match &card(running, pane).runs {
        PaneRuns::Agent {
            name,
            status,
            last_message,
        } => (
            name.clone().unwrap_or_default(),
            *status,
            last_message.clone().unwrap_or_default(),
        ),
        PaneRuns::Terminal { .. } => panic!("這個 Pane 應該有 Agent"),
    }
}

#[test]
fn the_panes_are_as_large_as_on_the_host() {
    let running = showing();
    let layout = layout(&running);
    assert_eq!(layout.name, "refunds");
    assert_eq!(layout.workspace, "payments");
    let shares: Vec<_> = layout.panes().iter().map(|card| card.share).collect();
    let share = |left, top, width, height| PaneShare {
        left,
        top,
        width,
        height,
    };
    assert_eq!(
        shares,
        [
            share(0., 0., 0.6, 1.),
            share(0.6, 0., 0.4, 0.6),
            share(0.6, 0.6, 0.4, 0.4),
        ]
    );
    let places = shares.iter().map(|share| share.position());
    let expected = [
        PanePosition::Left,
        PanePosition::TopRight,
        PanePosition::BottomRight,
    ];
    assert!(places.eq(expected));
}

#[test]
fn every_pane_says_what_runs_in_it() {
    let running = showing();
    let claude = agent(&running, CLAUDE);
    let asked = "may I update the database".to_owned();
    assert_eq!(claude, ("Claude Code".into(), ChatStatus::NeedsYou, asked));
    let codex = agent(&running, CODEX);
    let nothing = String::new();
    assert_eq!(codex, ("Codex".into(), ChatStatus::Working, nothing));
    let terminal = &card(&running, TERMINAL).runs;
    assert!(matches!(terminal, PaneRuns::Terminal { .. }));
    assert!(card(&running, CLAUDE).is_current);
    assert!(!card(&running, CODEX).is_current);
}

fn terminal(running: &Running) -> (Option<String>, Option<String>) {
    match &card(running, TERMINAL).runs {
        PaneRuns::Terminal { title, folder } => (title.clone(), folder.clone()),
        PaneRuns::Agent { .. } => panic!("這個 Pane 應該是終端機"),
    }
}

#[test]
fn terminals_say_their_title_and_every_agent_its_last_words() {
    let mut running = showing();
    assert_eq!(terminal(&running).0, None);
    let host = running.computer.host.clone();
    host.titles_the_terminal(TERMINAL, "vim notes.md");
    host.says_beside(CODEX, "the tests pass");
    running.wait(31);
    assert_eq!(terminal(&running).0.as_deref(), Some("vim notes.md"));
    let said = "the tests pass".to_owned();
    let codex = agent(&running, CODEX);
    assert_eq!(codex, ("Codex".into(), ChatStatus::Working, said));
}

#[test]
fn choosing_the_first_agent_opens_its_chat() {
    let mut running = showing();
    choose(&mut running, CLAUDE);
    assert_eq!(running.opened(), Some("refunds"));
    assert_eq!(running.state().terminal(), None);
}

#[test]
fn choosing_another_agent_opens_its_own_chat() {
    let mut running = with_panes();
    let host = &running.computer.host;
    host.writes("beside-0", [FakeMessage::agent("a", "the tests pass")]);
    host.writes("t1", [FakeMessage::agent("b", "may I")]);
    show(&mut running, "refunds");
    choose(&mut running, CODEX);
    let Content::Chat(chat) = running.state().content() else {
        panic!("應該打開聊天");
    };
    assert_eq!(chat.agent.as_deref(), Some("Codex"));
    assert_eq!(chat.status, ChatStatus::Working);
    let chat = chat.key.clone();
    assert_eq!(said(&running), ["the tests pass"]);
    assert_eq!(running.chat_names(), ["refunds", "report"]);
    assert!(running.state().is_selected(&running.key("refunds")));
    running.apply(Action::Write(chat.clone(), Typed::new("also the docs")));
    running.apply(Action::Send(chat));
    running.settle();
    let sent = running.computer.host.agent().prompted();
    assert_eq!(sent, [(CODEX.to_owned(), "also the docs".to_owned())]);
    show(&mut running, "refunds");
    assert!(card(&running, CODEX).is_current);
}

fn said(running: &Running) -> Vec<String> {
    let rows = running.state().conversation().rows.iter();
    let said = rows.filter_map(|row| match &row.content {
        RowContent::Prose(text) => Some(text.trim().to_owned()),
        _ => None,
    });
    said.collect()
}

#[test]
fn a_chat_beside_the_first_one_is_gone_when_its_pane_closes() {
    let mut running = showing();
    choose(&mut running, CODEX);
    running
        .computer
        .host
        .shows([FakeChat::new("t2", "report").workspace("notes")]);
    running.settle();
    let Content::Chat(chat) = running.state().content() else {
        panic!("聊天留著,說明已經關閉");
    };
    assert_eq!(chat.status, ChatStatus::Unknown);
    assert!(running.state().composer().blocked.is_some());
}

#[test]
fn choosing_a_terminal_opens_it() {
    let mut running = showing();
    choose(&mut running, TERMINAL);
    let content = running.state().content();
    assert!(matches!(content, Content::Terminal(shown) if shown.host_name == "Studio Mac"));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::FitTerminal(TerminalSize {
            columns: 80,
            rows: 24,
        }),
    ));
    running.settle();
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
    let opened = running.computer.host.terminal().targets();
    assert_eq!(opened.last().map(String::as_str), Some(TERMINAL));
    running.apply(Action::ShowLayoutOfTerminal);
    running.settle();
    assert_eq!(layout(&running).panes().len(), 3);
}

#[test]
fn the_layout_follows_the_host() {
    let mut running = showing();
    let host = &running.computer.host;
    host.arranges(
        "t1",
        &[
            (CLAUDE, [0, 0, 100, 25]),
            (CODEX, [0, 25, 50, 25]),
            (TERMINAL, [50, 25, 50, 25]),
        ],
    );
    running.settle();
    assert_eq!(card(&running, CLAUDE).share.width, 1.);
    let position = card(&running, CODEX).share.position();
    assert_eq!(position, PanePosition::BottomLeft);
}

#[test]
fn a_tab_with_one_pane_shows_it_whole() {
    let mut running = with_panes();
    show(&mut running, "report");
    let panes = layout(&running).panes();
    assert_eq!(panes.len(), 1);
    assert_eq!(panes[0].share.position(), PanePosition::Whole);
    assert!(running.state().is_selected(&running.key("report")));
}

#[test]
fn an_old_host_has_to_be_updated() {
    let mut running = with_panes();
    running.computer.host.does_not_say_layouts();
    show(&mut running, "refunds");
    assert!(matches!(layout(&running).stage, LayoutStage::HostTooOld));
}

#[test]
fn a_host_that_is_away_is_told_and_read_again() {
    let mut running = showing();
    running.computer.host.goes_offline();
    running.settle();
    running.finish_retries();
    assert!(matches!(layout(&running).stage, LayoutStage::Unreadable));
    running.computer.host.comes_back();
    running.apply(Action::ReadLayoutAgain);
    running.settle();
    assert_eq!(layout(&running).panes().len(), 3);
}

#[test]
fn herdr_that_stopped_is_told() {
    let mut running = showing();
    running.computer.host.herdr(Herdr::NotRunning);
    running.settle();
    running.finish_retries();
    assert!(matches!(layout(&running).stage, LayoutStage::Unreadable));
}

#[test]
fn reloading_the_host_reads_the_layout_again_too() {
    let mut running = showing();
    let host = running.computer.host.clone();
    host.herdr(Herdr::NotRunning);
    running.settle();
    running.finish_retries();
    running.finish_retries();
    assert!(matches!(layout(&running).stage, LayoutStage::Unreadable));
    host.herdr(Herdr::Running);
    let studio = running.state().hosts[0].id.clone();
    running.apply(Action::ReloadHost(studio));
    running.settle();
    assert_eq!(layout(&running).panes().len(), 3);
}

#[test]
fn a_host_that_came_back_is_not_asked_over_and_over() {
    let mut running = showing();
    let host = running.computer.host.clone();
    host.goes_offline();
    running.settle();
    host.comes_back();
    running.finish_retries();
    assert_eq!(layout(&running).panes().len(), 3);
    let listed = host.times_listed();
    running.wait(20);
    assert_eq!(host.times_listed(), listed);
    host.arranges(
        "t1",
        &[
            (CLAUDE, [0, 0, 100, 25]),
            (CODEX, [0, 25, 50, 25]),
            (TERMINAL, [50, 25, 50, 25]),
        ],
    );
    running.settle();
    assert_eq!(card(&running, CLAUDE).share.width, 1.);
}

#[test]
fn a_tab_that_was_closed_leaves_its_layout() {
    let mut running = showing();
    running
        .computer
        .host
        .shows([FakeChat::new("t2", "report").workspace("notes")]);
    running.settle();
    assert!(!is_showing(&running));
}

#[test]
fn leaving_the_layout_goes_back_to_the_chat() {
    let mut running = showing();
    running.apply(Action::LeaveLayout);
    assert_eq!(running.opened(), Some("refunds"));
    show(&mut running, "refunds");
    running.apply(Action::OpenChat(running.key("report")));
    assert_eq!(running.opened(), Some("report"));
}

#[test]
fn a_new_chat_that_is_left_goes_back_to_the_layout() {
    let mut running = showing();
    running.apply(Action::NewChat);
    assert!(!is_showing(&running));
    running.apply(Action::OnNewChat(NewChatAct::Leave));
    assert!(is_showing(&running));
}

#[test]
fn arrows_go_to_the_nearest_pane() {
    let running = showing();
    let layout = layout(&running);
    let next = |from: &str, toward| {
        let from = card(&running, from).pane.clone();
        layout.next(&from, toward).map(|pane| pane.as_str())
    };
    assert_eq!(next(CLAUDE, Toward::Right), Some(CODEX));
    assert_eq!(next(CODEX, Toward::Down), Some(TERMINAL));
    assert_eq!(next(TERMINAL, Toward::Up), Some(CODEX));
    assert_eq!(next(TERMINAL, Toward::Left), Some(CLAUDE));
    assert_eq!(next(CLAUDE, Toward::Left), None);
}

#[test]
fn tabs_without_an_agent_can_be_opened_again() {
    let mut running = with_panes();
    let host = &running.computer.host;
    host.has_workspace("tools", "/home/ada/tools");
    running.settle();
    let tabs = running.state().terminal_tabs();
    assert_eq!(tabs.len(), 1);
    assert_eq!(tabs[0].workspace, "tools");
    assert_eq!(tabs[0].host, "Studio Mac");
    let tab = tabs[0].tab.clone();
    running.apply(Action::OpenTerminalTab(tab.clone()));
    running.settle();
    assert!(matches!(running.state().content(), Content::Terminal(_)));
    running.apply(Action::OpenChat(running.key("report")));
    running.apply(Action::NewChat);
    running.settle();
    running.apply(Action::OnNewChat(NewChatAct::Write(Typed::new("hello"))));
    running.apply(Action::OpenTerminalTab(tab));
    assert!(
        running
            .state()
            .new_chat()
            .is_some_and(|it| it.asks_before_leaving)
    );
    running.apply(Action::OnNewChat(NewChatAct::Abandon));
    running.settle();
    assert!(matches!(running.state().content(), Content::Terminal(_)));
}

fn see_the_terminal(running: &mut Running) {
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::FitTerminal(TerminalSize {
            columns: 80,
            rows: 24,
        }),
    ));
    running.settle();
}

#[test]
fn another_terminal_opens_after_one_has_ended() {
    let mut running = with_panes();
    let host = running.computer.host.clone();
    host.has_workspace("tools", "/home/ada/tools");
    host.has_workspace("logs", "/home/ada/logs");
    running.settle();
    let tabs = running.state().terminal_tabs().to_vec();
    running.apply(Action::OpenTerminalTab(tabs[0].tab.clone()));
    see_the_terminal(&mut running);
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
    host.terminal().ends("closed", None);
    running.settle();
    let ended = running.state().terminal();
    assert!(matches!(ended, Some(TerminalStatus::Ended(_))));
    running.apply(Action::OpenTerminalTab(tabs[1].tab.clone()));
    running.settle();
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
    assert_eq!(host.terminal().targets().len(), 2);
}

#[test]
fn a_chat_that_takes_its_tab_over_is_still_being_read() {
    let mut running = showing();
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    choose(&mut running, CODEX);
    let host = running.computer.host.clone();
    host.leaves_only_the_agent_beside("t1", "all tests pass");
    running.settle();
    let refunds = running.key("refunds");
    assert!(!running.state().is_unread(&refunds));
    running.apply(Action::OpenChat(running.key("report")));
    host.leaves_only_the_agent_beside("t1", "and the docs");
    let studio = running.state().hosts[0].id.clone();
    running.apply(Action::ReloadHost(studio));
    running.settle();
    assert!(running.state().is_unread(&refunds));
}

#[test]
fn the_first_words_of_the_agent_beside_show_up() {
    let mut running = with_panes();
    let host = running.computer.host.clone();
    host.has_an_agent_beside("t2", "codex", "idle");
    host.has_a_terminal_beside("t2");
    running.settle();
    show(&mut running, "report");
    choose(&mut running, "beside-2");
    running.wait(40);
    let phase = running.state().conversation().phase;
    assert_eq!(phase, ConversationPhase::NothingYet);
    let read = host.times_read();
    host.starts_working_beside("t2");
    running.settle();
    assert_eq!(host.times_read(), read + 1);
}

#[test]
fn a_layout_catches_up_by_itself_once_the_host_is_back() {
    let mut running = showing();
    let host = running.computer.host.clone();
    host.goes_offline();
    running.settle();
    assert_eq!(layout(&running).name, "refunds");
    host.leaves_only_the_agent_beside("t1", "done");
    host.arranges("t1", &[(CODEX, [0, 0, 200, 50])]);
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(layout(&running).panes().len(), 1);
}

#[test]
fn a_computer_that_only_watches_can_see_the_layout() {
    let running = with_panes();
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    show(&mut running, "refunds");
    assert_eq!(layout(&running).panes().len(), 3);
}
