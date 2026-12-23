use std::time::Duration;

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::{ClickOptions, TestInput, TestWindowExt};
use gpui_kit::{
    App, Bounds, ElementInputHandler, Entity, Focusable, InputHandler, Pixels, Point,
    TestAppContext, Window, WindowHandle, point, px, size,
};
use purrdr_desktop_validation::terminal_check::{self, TerminalCheck};
use purrdr_desktop_validation::terminal_host::Recording;

const SCREEN: &str = "terminal-screen";
const PROMPT: &str = "demo:~$";

#[cfg(target_os = "macos")]
const COPY: &str = "cmd-c";
#[cfg(not(target_os = "macos"))]
const COPY: &str = "ctrl-shift-c";

struct Tester<'a> {
    cx: &'a mut TestAppContext,
    window: WindowHandle<Root>,
    check: Entity<TerminalCheck>,
}

impl<'a> Tester<'a> {
    fn open(cx: &'a mut TestAppContext) -> Self {
        cx.update(|cx| {
            gpui_kit::init(cx);
            terminal_check::init(cx);
        });
        let mut check = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| TerminalCheck::new(window, cx));
            check = Some(view.clone());
            Root::new(view, window, cx)
        });
        let mut tester = Self {
            cx,
            window,
            check: check.expect("視窗已建立"),
        };
        tester.step(|check, window, cx| {
            window.activate_window();
            check.focus_handle(cx).focus(window, cx);
        });
        tester.finish_replay();
        tester
    }

    fn step<R>(
        &mut self,
        action: impl FnOnce(&Entity<TerminalCheck>, &mut Window, &mut App) -> R,
    ) -> R {
        let check = self.check.clone();
        let result = self
            .cx
            .update_window(self.window.into(), |_, window, cx| {
                window.render_frame(cx);
                let result = action(&check, window, cx);
                window.render_frame(cx);
                result
            })
            .expect("視窗仍開著");
        self.cx.run_until_parked();
        result
    }

    fn finish_replay(&mut self) {
        self.step(|_, _, _| {});
        while self
            .check
            .read_with(self.cx, |check, _| check.is_replaying())
        {
            self.cx.executor().advance_clock(Duration::from_millis(50));
            self.cx.run_until_parked();
        }
        self.step(|_, _, _| {});
    }

    fn replay(&mut self, recording: Recording) {
        self.step(|check, _, cx| check.update(cx, |check, cx| check.replay(recording, cx)));
        self.finish_replay();
    }

    fn type_text(&mut self, text: &str) {
        self.step(|_, window, cx| window.input(text, cx));
    }

    fn press(&mut self, key: &str) {
        self.step(|_, window, cx| window.press(key, cx));
    }

    fn with_ime<R>(&mut self, action: impl FnOnce(&mut TestInput, &mut App) -> R) -> R {
        self.step(|check, window, cx| {
            let bounds = window.find(SCREEN).bounds();
            let handler = ElementInputHandler::new(bounds, check.clone());
            action(&mut TestInput::new(handler, window), cx)
        })
    }

    fn compose(&mut self, text: &str) {
        self.with_ime(|ime, cx| ime.compose_text(None, text, None, cx));
    }

    fn commit(&mut self, text: &str) {
        self.with_ime(|ime, cx| ime.commit_text(text, cx));
    }

    fn candidate_bounds(&mut self) -> Bounds<Pixels> {
        self.step(|check, window, cx| {
            let bounds = window.find(SCREEN).bounds();
            let mut handler = ElementInputHandler::new(bounds, check.clone());
            let marked = handler.marked_text_range(window, cx);
            let selection = handler
                .selected_text_range(true, window, cx)
                .expect("一定要回報插入點,否則系統不知道候選窗的位置");
            let start = marked.map_or(selection.range.end, |range| range.start);
            handler
                .bounds_for_range(start..start, window, cx)
                .expect("插入點有位置")
        })
    }

    fn cursor_line(&self) -> String {
        self.check.read_with(self.cx, |check, _| {
            let screen = check.screen();
            screen.row_text(screen.cursor().expect("游標在畫面上").0)
        })
    }

    fn sent(&self) -> String {
        self.check
            .read_with(self.cx, |check, _| check.sent().to_owned())
    }

    fn composing(&self) -> Option<String> {
        self.check
            .read_with(self.cx, |check, _| check.composing().map(str::to_owned))
    }

    fn blocked_enters(&self) -> usize {
        self.check
            .read_with(self.cx, |check, _| check.blocked_enters())
    }

    fn screen_size(&self) -> (usize, usize) {
        self.check.read_with(self.cx, |check, _| {
            (check.screen().columns(), check.screen().rows())
        })
    }

    fn is_focused(&mut self) -> bool {
        self.step(|check, window, cx| check.focus_handle(cx).is_focused(window))
    }

    fn resize_window(&mut self, width: f32, height: f32) {
        self.cx
            .simulate_window_resize(self.window.into(), size(px(width), px(height)));
        self.finish_replay();
    }

    fn cell_position(&mut self, row: usize, column: usize) -> Point<Pixels> {
        let cell = self.candidate_bounds().size;
        let origin = self.step(|_, window, _| window.find(SCREEN).bounds().origin);
        origin
            + point(
                cell.width * (column as f32 + 0.25),
                cell.height * (row as f32 + 0.5),
            )
    }

    fn row_starting_with(&self, text: &str) -> usize {
        self.check.read_with(self.cx, |check, _| {
            (0..check.screen().rows())
                .find(|row| check.screen().row_text(*row).starts_with(text))
                .unwrap_or_else(|| panic!("畫面上沒有「{text}」開頭的列"))
        })
    }

    fn clipboard(&self) -> Option<String> {
        self.cx.read_from_clipboard().and_then(|item| item.text())
    }
}

#[gpui_kit::test]
fn typed_text_shows_up_in_the_terminal(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.type_text("ls");
    assert_eq!(tester.sent(), "ls");
    assert_eq!(tester.cursor_line(), format!("{PROMPT} ls"));
    tester.press("enter");
    assert_eq!(tester.sent(), "ls\r");
    assert_eq!(tester.cursor_line(), "");
}

#[gpui_kit::test]
fn composing_text_is_not_sent_until_it_is_confirmed(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.compose("ㄋ");
    tester.compose("ㄋㄧˇ");
    assert_eq!(tester.composing().as_deref(), Some("ㄋㄧˇ"));
    assert_eq!(tester.sent(), "");
    assert_eq!(tester.cursor_line(), PROMPT);

    tester.commit("你");
    assert_eq!(tester.composing(), None);
    assert_eq!(tester.sent(), "你");
    assert_eq!(tester.cursor_line(), format!("{PROMPT} 你"));
}

#[gpui_kit::test]
fn enter_while_composing_does_not_send_a_new_line(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.compose("ㄋㄧˇ");
    tester.press("enter");
    assert_eq!(tester.sent(), "");
    assert_eq!(tester.composing().as_deref(), Some("ㄋㄧˇ"));
    assert_eq!(tester.blocked_enters(), 1);
    tester.press("backspace");
    assert_eq!(tester.sent(), "");

    tester.commit("你");
    tester.press("enter");
    assert_eq!(tester.sent(), "你\r");
    assert_eq!(tester.blocked_enters(), 1);
}

#[gpui_kit::test]
fn a_cancelled_composition_leaves_nothing_behind(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.compose("ㄋㄧˇ");
    tester.compose("");
    assert_eq!(tester.composing(), None);
    tester.compose("ㄋ");
    tester.commit("");
    assert_eq!(tester.composing(), None);
    assert_eq!(tester.sent(), "");
    assert_eq!(tester.cursor_line(), PROMPT);
}

#[gpui_kit::test]
fn a_composition_the_input_method_ends_itself_is_sent_once(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.compose("ㄋㄧˇ");
    tester.with_ime(|ime, cx| ime.unmark_text(cx));
    assert_eq!(tester.composing(), None);
    assert_eq!(tester.sent(), "ㄋㄧˇ");
    tester.with_ime(|ime, cx| {
        ime.compose_text(None, "ㄏㄠˇ", None, cx);
        ime.unmark_text(cx);
        ime.commit_text("好", cx);
    });
    assert_eq!(tester.sent(), "ㄋㄧˇㄏㄠˇ好");
}

#[gpui_kit::test]
fn losing_focus_cancels_the_composition(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.compose("ㄏㄠˇ");
    tester.step(|_, window, cx| {
        let elsewhere = cx.focus_handle();
        elsewhere.focus(window, cx);
    });
    assert_eq!(tester.composing(), None);
    assert_eq!(tester.sent(), "");
    assert_eq!(tester.cursor_line(), PROMPT);
}

#[gpui_kit::test]
fn clicking_inside_the_terminal_keeps_the_composition(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.compose("ㄋㄧˇ");
    let position = tester.cell_position(0, 0);
    tester.step(|check, window, cx| {
        let bounds = window.find(SCREEN).bounds();
        let handler = ElementInputHandler::new(bounds, check.clone());
        TestInput::new(handler, window).unmark_text(cx);
        window.drag(position, position, cx);
    });
    assert_eq!(tester.sent(), "ㄋㄧˇ");
}

#[gpui_kit::test]
fn the_candidate_window_follows_the_cursor(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    let start = tester.candidate_bounds();
    let screen = tester.step(|_, window, _| window.find(SCREEN).bounds());
    assert!(screen.contains(&start.origin));

    tester.type_text("ab");
    let after_ascii = tester.candidate_bounds();
    assert_eq!(
        after_ascii.origin,
        start.origin + point(start.size.width * 2., px(0.))
    );

    tester.compose("ㄋㄧˇ");
    assert_eq!(tester.candidate_bounds().origin, after_ascii.origin);

    tester.commit("你");
    assert_eq!(
        tester.candidate_bounds().origin,
        start.origin + point(start.size.width * 4., px(0.))
    );
}

#[gpui_kit::test]
fn composing_brings_the_cursor_back_into_view(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.resize_window(500., 300.);
    tester.step(|check, _, cx| {
        check.update(cx, |check, _| check.scroll(5));
    });
    let hidden = tester
        .check
        .read_with(tester.cx, |check, _| check.screen().cursor());
    assert_eq!(hidden, None);
    tester.compose("ㄋ");
    assert_eq!(tester.cursor_line(), PROMPT);
}

#[gpui_kit::test]
fn special_keys_reach_the_terminal_instead_of_the_window(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    for key in ["tab", "shift-tab", "escape", "up", "ctrl-c", "backspace"] {
        tester.press(key);
    }
    assert_eq!(tester.sent(), "\t\x1b[Z\x1b\x1b[A\x03\x7f");
    assert!(tester.is_focused());

    tester.replay(Recording::Vim);
    tester.press("up");
    assert!(tester.sent().ends_with("\x1bOA"));
}

#[gpui_kit::test]
fn dragging_selects_text_that_can_be_copied(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    let row = tester.row_starting_with("│ 注音輸入");
    let from = tester.cell_position(row, 2);
    let to = tester.cell_position(row, 10);
    tester.step(|_, window, cx| window.drag(from, to, cx));
    tester.press(COPY);
    assert_eq!(tester.clipboard().as_deref(), Some("注音輸入"));
    assert_eq!(tester.sent(), "");
}

#[gpui_kit::test]
fn a_double_click_selects_a_word(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    let row = tester.row_starting_with("│ abcdefgh");
    let position = tester.cell_position(row, 15);
    tester.step(|_, window, cx| {
        let offset = position - window.find(SCREEN).bounds().origin;
        let options = ClickOptions::new().with_offset(offset).with_count(2);
        window.click_with_options(SCREEN, options, cx);
    });
    tester.press(COPY);
    assert_eq!(tester.clipboard().as_deref(), Some("0123456789"));
}

#[gpui_kit::test]
fn resizing_the_window_changes_the_grid_and_keeps_the_composition(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.resize_window(1000., 700.);
    let wide = tester.screen_size();
    tester.type_text("x");
    tester.compose("ㄋㄧˇ");
    tester.resize_window(500., 400.);
    let narrow = tester.screen_size();
    assert!(
        narrow.0 < wide.0 && narrow.1 < wide.1,
        "{wide:?} → {narrow:?}"
    );
    assert_eq!(tester.composing().as_deref(), Some("ㄋㄧˇ"));
    assert_eq!(tester.sent(), "x");
    tester.commit("你");
    assert_eq!(tester.cursor_line(), format!("{PROMPT} x你"));
}

#[gpui_kit::test]
fn full_screen_programs_follow_or_keep_their_size(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.replay(Recording::Redrawing);
    for (width, height) in [(1000., 700.), (520., 420.)] {
        tester.resize_window(width, height);
        let (columns, rows) = tester.screen_size();
        let status = tester
            .check
            .read_with(tester.cx, |check, _| check.screen().row_text(rows - 1));
        assert_eq!(status, format!("大小 {columns}×{rows}"));
    }
    tester.replay(Recording::Vim);
    assert_eq!(tester.screen_size(), (80, 24));
    tester.resize_window(1000., 700.);
    assert_eq!(tester.screen_size(), (80, 24));
    tester.replay(Recording::Colors);
    assert_ne!(tester.screen_size(), (80, 24));
}

#[gpui_kit::test]
fn typing_during_the_replay_waits_for_the_recorded_output(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.step(|check, _, cx| check.update(cx, |check, cx| check.replay(Recording::Colors, cx)));
    tester.commit("你");
    assert!(
        tester
            .check
            .read_with(tester.cx, |check, _| check.is_replaying())
    );
    tester.finish_replay();
    assert_eq!(tester.cursor_line(), format!("{PROMPT} 你"));
}
