use purrdr_desktop_core::{
    Action, DEFAULT_TERMINAL_TEXT, ShellAct, Step, TerminalColors, TerminalSize, ViewAct, Viewer,
};
use purrdr_desktop_testing::FakeChat;
use support::Running;

use crate::support;

const SIZE: TerminalSize = TerminalSize {
    columns: 80,
    rows: 6,
};
const SCREEN: &str = "answer\r\n\r\n────\r\n> \r\n────\r\nmodel · 12%";

fn in_terminal_of(agent: &str) -> Running {
    let mut running = Running::with_a_host();
    let mut chat = FakeChat::new("t1", "Refunds");
    chat.agent = agent.into();
    running.computer.host.shows([chat]);
    running.settle();
    let terminal = running.computer.host.terminal();
    terminal.remembers((SIZE.columns, SIZE.rows), SCREEN);
    terminal.has_status_bar(1, SIZE.rows);
    let refunds = running.key("Refunds");
    running.apply(Action::OpenChat(refunds));
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminal(SIZE)));
    running
}

fn hidden(running: &Running) -> u16 {
    let terminal = running.desktop.terminal(&Viewer::Main);
    terminal.expect("終端機").hidden_rows()
}

#[test]
fn the_text_size_steps_within_its_range_and_is_remembered() {
    let mut running = Running::with_a_host();
    assert_eq!(
        running.state().terminal_text.points(),
        DEFAULT_TERMINAL_TEXT
    );
    running.apply(Action::StepTerminalText(Step::Next));
    running.apply(Action::StepTerminalText(Step::Next));
    assert_eq!(running.state().terminal_text.points(), 15);

    let mut running = running.reopen();
    assert_eq!(running.state().terminal_text.points(), 15);
    for _ in 0..30 {
        running.apply(Action::StepTerminalText(Step::Next));
    }
    assert_eq!(running.state().terminal_text.points(), 24);
    assert!(!running.state().terminal_text.can_step(Step::Next));
    for _ in 0..30 {
        running.apply(Action::StepTerminalText(Step::Previous));
    }
    assert_eq!(running.state().terminal_text.points(), 9);
    assert!(!running.state().terminal_text.can_step(Step::Previous));
    running.apply(Action::ResetTerminalText);
    assert_eq!(running.state().terminal_text.points(), 13);
}

#[test]
fn the_colors_are_remembered_and_readable() {
    let mut running = Running::with_a_host();
    assert_eq!(running.state().terminal_colors, TerminalColors::Default);
    running.apply(Action::ChooseTerminalColors(TerminalColors::SolarizedLight));
    let running = running.reopen();
    assert_eq!(
        running.state().terminal_colors,
        TerminalColors::SolarizedLight
    );
    for colors in TerminalColors::ALL {
        let contrast = contrast(colors.foreground(), colors.background());
        assert!(contrast >= 4.5, "{colors:?}: {contrast}");
    }
}

fn contrast(one: u32, other: u32) -> f64 {
    let light = |color: u32| {
        let part = |shift: u32| {
            let value = f64::from((color >> shift) & 0xff) / 255.;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) + 0.05
    };
    let (one, other) = (light(one), light(other));
    one.max(other) / one.min(other)
}

#[test]
fn the_status_bar_of_claude_code_is_hidden_when_asked() {
    let mut running = in_terminal_of("claude");
    assert!(!running.state().status_bar_hidden);
    assert_eq!(hidden(&running), 0);
    assert_eq!(running.computer.host.terminal().status_bar_reads(), 0);

    running.apply(Action::ShowStatusBar(false));
    assert_eq!(hidden(&running), 1);
    assert_eq!(
        running.computer.host.terminal().sizes(),
        [(SIZE.columns, SIZE.rows)]
    );
    running.apply(Action::ShowStatusBar(true));
    assert_eq!(hidden(&running), 0);

    running.apply(Action::ShowStatusBar(false));
    let running = running.reopen();
    assert!(running.state().status_bar_hidden);
}

#[test]
fn rows_are_shown_as_they_are_when_the_host_cannot_tell() {
    let mut running = in_terminal_of("claude");
    running.computer.host.terminal().has_no_status_bar();
    running.apply(Action::ShowStatusBar(false));
    assert_eq!(hidden(&running), 0);

    let mut running = in_terminal_of("claude");
    running.computer.host.terminal().has_status_bar(1, 40);
    running.apply(Action::ShowStatusBar(false));
    assert_eq!(hidden(&running), 0);
}

#[test]
fn rows_come_back_as_soon_as_the_screen_moves() {
    let mut running = in_terminal_of("claude");
    running.apply(Action::ShowStatusBar(false));
    assert_eq!(hidden(&running), 1);
    let terminal = running.computer.host.terminal();
    terminal.has_no_status_bar();
    terminal.shows("\x1b[5;1H\x1b[2K1. Yes\x1b[6;1H\x1b[2K2. No");
    running.settle();
    assert_eq!(hidden(&running), 0);
    running.wait(2);
    assert_eq!(hidden(&running), 0);
}

#[test]
fn other_programs_keep_every_row() {
    let mut running = in_terminal_of("codex");
    running.apply(Action::ShowStatusBar(false));
    assert_eq!(hidden(&running), 0);
    assert_eq!(running.computer.host.terminal().status_bar_reads(), 0);

    let host = running.host_id();
    running.apply(Action::OnShell(host, ShellAct::Open));
    let shell = running.state().shell_windows[0].key.clone();
    let viewer = Viewer::Shell(shell);
    running.apply(Action::InView(viewer.clone(), ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(viewer.clone(), ViewAct::FitTerminal(SIZE)));
    let terminal = running.desktop.terminal(&viewer).expect("終端機");
    assert_eq!(terminal.hidden_rows(), 0);
}
