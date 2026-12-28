use purrdr_desktop_validation::terminal_host::{Recording, ReplayHost};
use purrdr_desktop_validation::terminal_screen::TerminalScreen;

struct Session {
    host: ReplayHost,
    screen: TerminalScreen,
}

impl Session {
    fn start(recording: Recording, columns: usize, rows: usize) -> Self {
        let mut session = Self {
            host: ReplayHost::new(recording, columns, rows),
            screen: TerminalScreen::new(columns, rows),
        };
        session.pump();
        session
    }

    fn pump(&mut self) {
        while self.host.has_output() {
            let output = self.host.take_output(7);
            assert!(!output.is_empty() && output.len() <= 7);
            self.screen.feed(&output);
        }
    }

    fn send(&mut self, input: &str) {
        self.host.receive(input);
        self.pump();
    }

    fn resize(&mut self, columns: usize, rows: usize) {
        self.screen.resize(columns, rows);
        self.host.resized(columns, rows);
        self.pump();
    }

    fn cursor_row(&self) -> String {
        self.screen
            .row_text(self.screen.cursor().expect("游標在畫面上").0)
    }

    fn rows(&self) -> Vec<String> {
        (0..self.screen.rows())
            .map(|row| self.screen.row_text(row))
            .collect()
    }
}

#[test]
fn typed_text_is_echoed_after_the_prompt() {
    let mut session = Session::start(Recording::Colors, 80, 24);
    session.send("echo 你好");
    assert_eq!(session.cursor_row(), "demo:~$ echo 你好");
}

#[test]
fn backspace_erases_a_whole_wide_character_but_not_the_prompt() {
    let mut session = Session::start(Recording::Colors, 80, 24);
    session.send("a你好");
    session.send("\x7f");
    assert_eq!(session.cursor_row(), "demo:~$ a你");
    session.send("\x7f\x7f\x7f\x7f");
    assert_eq!(session.cursor_row(), "demo:~$");
    assert_eq!(session.screen.cursor().map(|(_, column)| column), Some(8));
}

#[test]
fn enter_starts_a_new_line() {
    let mut session = Session::start(Recording::Colors, 80, 24);
    session.send("你好\r");
    session.send("\x7f");
    session.send("再見");
    assert_eq!(session.cursor_row(), "再見");
}

#[test]
fn control_keys_are_echoed_visibly() {
    let mut session = Session::start(Recording::Colors, 80, 24);
    session.send("\x1b[A\x03");
    assert_eq!(session.cursor_row(), "demo:~$ ^[[A^C");
}

#[test]
fn the_redrawing_program_fills_any_size() {
    let mut session = Session::start(Recording::Redrawing, 60, 16);
    for (columns, rows) in [(60, 16), (100, 30), (44, 12), (60, 16)] {
        session.resize(columns, rows);
        assert!(session.screen.is_full_screen());
        let lines = session.rows();
        assert!(lines[0].contains("全螢幕程式"), "{lines:#?}");
        assert!(
            lines[rows - 1].contains(&format!("{columns}×{rows}")),
            "{lines:#?}"
        );
        assert_eq!(
            lines.iter().filter(|line| line.contains("×")).count(),
            1,
            "舊畫面沒有殘留:{lines:#?}"
        );
        let borders: Vec<_> = session
            .screen
            .cells()
            .into_iter()
            .filter(|cell| "┌└│├┐┘┤".contains(&cell.text))
            .map(|cell| cell.column)
            .collect();
        assert!(borders.contains(&0) && borders.contains(&(columns - 1)));
        assert!(session.cursor_row().starts_with("輸入:"));
    }
}

#[test]
fn the_redrawing_program_keeps_typed_text_when_resized() {
    let mut session = Session::start(Recording::Redrawing, 60, 16);
    session.send("你好x");
    session.send("\x7f");
    session.resize(50, 14);
    assert_eq!(session.cursor_row(), "輸入:你好");
    session.send("\r");
    assert_eq!(session.cursor_row(), "輸入:");
}
#[test]
fn a_tiny_window_does_not_break_the_redrawing_program() {
    let mut session = Session::start(Recording::Redrawing, 60, 16);
    session.send("你好你好你好");
    for (columns, rows) in [(2, 1), (3, 2), (10, 4), (60, 16)] {
        session.resize(columns, rows);
    }
    assert_eq!(session.cursor_row(), "輸入:你好你好你好");
}
