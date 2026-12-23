use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::{TestInput, TestWindowExt};
use gpui_kit::{App, ElementInputHandler, Entity, Focusable, TestAppContext, Window, WindowHandle};
use purrdr_desktop_validation::app::{self, ValidationApp};
use purrdr_desktop_validation::terminal_check::TerminalCheck;

#[gpui_kit::test]
fn the_app_starts_and_draws_its_window(cx: &mut TestAppContext) {
    cx.update(app::init);
    let window = cx.add_window(|window, cx| {
        let app = cx.new(|cx| ValidationApp::new(window, cx));
        Root::new(app, window, cx)
    });
    cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
        .expect("視窗仍開著");
}

#[gpui_kit::test]
fn tabs_switch_between_the_input_box_and_the_long_chat(cx: &mut TestAppContext) {
    cx.update(app::init);
    let window = cx.add_window(|window, cx| {
        let app = cx.new(|cx| ValidationApp::new(window, cx));
        Root::new(app, window, cx)
    });
    let mut shows = |click: Option<usize>, id: &'static str| {
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            if let Some(tab) = click {
                window.within("pages").click(tab, cx);
                window.render_frame(cx);
            }
            window.try_find(id).is_some()
        })
        .expect("視窗仍開著")
    };
    assert!(!shows(None, "long-chat-list"));
    assert!(shows(Some(1), "long-chat-list"));
    assert!(!shows(Some(0), "long-chat-list"));
}

const INPUT: usize = 0;
const LONG_CHAT: usize = 1;
const TERMINAL: usize = 2;

struct Tester<'a> {
    cx: &'a mut TestAppContext,
    window: WindowHandle<Root>,
    app: Entity<ValidationApp>,
}

impl<'a> Tester<'a> {
    fn open(cx: &'a mut TestAppContext) -> Self {
        cx.update(app::init);
        let mut app = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| ValidationApp::new(window, cx));
            app = Some(view.clone());
            Root::new(view, window, cx)
        });
        let mut tester = Self {
            cx,
            window,
            app: app.expect("視窗已建立"),
        };
        tester.step(|window, _| window.activate_window());
        tester
    }

    fn step<R>(&mut self, action: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = self
            .cx
            .update_window(self.window.into(), |_, window, cx| {
                window.render_frame(cx);
                let result = action(window, cx);
                window.render_frame(cx);
                result
            })
            .expect("視窗仍開著");
        self.cx.run_until_parked();
        for _ in 0..3 {
            self.cx
                .update_window(self.window.into(), |_, window, cx| {
                    window.simulate_next_frame(cx);
                    window.render_frame(cx);
                })
                .expect("視窗仍開著");
            self.cx.run_until_parked();
        }
        result
    }

    fn open_page(&mut self, page: usize) {
        self.step(|window, cx| window.within("pages").click(page, cx));
    }

    fn terminal(&self) -> Entity<TerminalCheck> {
        self.app
            .read_with(self.cx, |app, _| app.terminal_check().clone())
    }

    fn compose_in_terminal(&mut self, text: &str) {
        let terminal = self.terminal();
        self.step(|window, cx| {
            let bounds = window.find("terminal-screen").bounds();
            let handler = ElementInputHandler::new(bounds, terminal);
            TestInput::new(handler, window).compose_text(None, text, None, cx);
        });
    }

    fn terminal_state(&self) -> (Option<String>, String) {
        self.terminal().read_with(self.cx, |terminal, _| {
            (
                terminal.composing().map(str::to_owned),
                terminal.sent().to_owned(),
            )
        })
    }

    fn draft(&self) -> String {
        self.app.read_with(self.cx, |app, cx| {
            let composer = app.input_check().read(cx).composer().clone();
            composer.read(cx).value().to_string()
        })
    }
}

#[gpui_kit::test]
fn each_page_takes_the_keyboard_when_opened(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.open_page(TERMINAL);
    let terminal = tester.terminal();
    assert!(tester.step(|window, cx| terminal.focus_handle(cx).is_focused(window)));
    tester.step(|window, cx| window.input("a", cx));
    assert_eq!(tester.terminal_state(), (None, "a".into()));

    tester.open_page(INPUT);
    tester.step(|window, cx| {
        assert!(window.try_find("terminal-screen").is_none());
        window.input("b", cx);
    });
    assert_eq!(tester.draft(), "b");
    assert_eq!(tester.terminal_state(), (None, "a".into()));
}

#[gpui_kit::test]
fn leaving_the_terminal_page_cancels_the_composition(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    for page in [INPUT, LONG_CHAT] {
        tester.open_page(TERMINAL);
        tester.compose_in_terminal("ㄋㄧˇ");
        assert_eq!(tester.terminal_state().0.as_deref(), Some("ㄋㄧˇ"));
        tester.open_page(page);
        assert_eq!(tester.terminal_state(), (None, String::new()));
        tester.open_page(TERMINAL);
        assert_eq!(tester.terminal_state(), (None, String::new()));
    }
    assert_eq!(tester.draft(), "");
}

#[gpui_kit::test]
fn a_composition_ended_by_clicking_a_tab_is_not_sent(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.open_page(TERMINAL);
    tester.compose_in_terminal("ㄋㄧˇ");
    let terminal = tester.terminal();
    tester.step(|window, cx| {
        let bounds = window.find("terminal-screen").bounds();
        let handler = ElementInputHandler::new(bounds, terminal);
        TestInput::new(handler, window).unmark_text(cx);
        window.within("pages").click(INPUT, cx);
    });
    assert_eq!(tester.terminal_state(), (None, String::new()));
    assert_eq!(tester.draft(), "");
}

#[gpui_kit::test]
fn no_page_has_the_keyboard_for_one_frame_while_switching(cx: &mut TestAppContext) {
    let tester = Tester::open(cx);
    let focused = tester
        .cx
        .update_window(tester.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.within("pages").click(TERMINAL, cx);
            [(); 2].map(|_| {
                window.simulate_next_frame(cx);
                window.render_frame(cx);
                window.focused(cx).is_some()
            })
        })
        .expect("視窗仍開著");
    assert_eq!(focused, [false, true]);
}
