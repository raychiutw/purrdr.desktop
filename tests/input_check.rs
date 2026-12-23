use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::{TestInput, TestWindowExt};
use gpui_kit::{App, ElementId, ElementInputHandler, Entity, TestAppContext, Window, WindowHandle};
use purrdr_desktop_validation::input_check::InputCheck;

struct Tester<'a> {
    cx: &'a mut TestAppContext,
    window: WindowHandle<Root>,
    check: Entity<InputCheck>,
}

impl<'a> Tester<'a> {
    fn open(cx: &'a mut TestAppContext) -> Self {
        cx.update(gpui_kit::init);
        let mut check = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| InputCheck::new(window, cx));
            check = Some(view.clone());
            Root::new(view, window, cx)
        });
        let mut tester = Self {
            cx,
            window,
            check: check.expect("視窗已建立"),
        };
        tester.step(|_, window, cx| {
            window.activate_window();
            window.render_frame(cx);
        });
        tester
    }

    fn step(&mut self, action: impl FnOnce(&Entity<InputCheck>, &mut Window, &mut App)) {
        let check = self.check.clone();
        self.cx
            .update_window(self.window.into(), |_, window, cx| {
                action(&check, window, cx)
            })
            .expect("視窗仍開著");
        self.cx.run_until_parked();
    }

    fn type_text(&mut self, text: &str) {
        self.step(|_, window, cx| window.input(text, cx));
    }

    fn press(&mut self, key: &str) {
        self.step(|_, window, cx| window.press(key, cx));
    }

    fn with_ime(&mut self, action: impl FnOnce(&mut TestInput, &mut App)) {
        self.step(|check, window, cx| {
            let composer = check.read(cx).composer().clone();
            let id: ElementId = ("input", composer.entity_id()).into();
            let bounds = window.find(id).bounds();
            let handler = ElementInputHandler::new(bounds, composer);
            action(&mut TestInput::new(handler, window), cx);
        });
    }

    fn compose(&mut self, text: &str) {
        self.with_ime(|ime, cx| ime.compose_text(None, text, None, cx));
    }

    fn commit(&mut self, text: &str) {
        self.with_ime(|ime, cx| ime.commit_text(text, cx));
    }

    fn messages(&self) -> Vec<String> {
        self.check.read_with(self.cx, |check, _| {
            check.messages().iter().map(ToString::to_string).collect()
        })
    }

    fn blocked_enters(&self) -> usize {
        self.check
            .read_with(self.cx, |check, _| check.blocked_enters())
    }

    fn other_text(&self) -> String {
        self.check.read_with(self.cx, |check, cx| {
            check.other_field().read(cx).value().to_string()
        })
    }

    fn is_composing(&self) -> bool {
        self.check.read_with(self.cx, |check, cx| {
            check.composer().read(cx).is_composing()
        })
    }

    fn ime_resets(&self) -> usize {
        self.check.read_with(self.cx, |check, _| check.ime_resets())
    }

    fn click_other_field(&mut self) {
        self.step(|check, window, cx| {
            let id: ElementId = ("input", check.read(cx).other_field().entity_id()).into();
            window.click(id, cx);
        });
        self.step(|_, window, cx| window.render_frame(cx));
    }

    fn draft(&self) -> String {
        self.check.read_with(self.cx, |check, cx| {
            check.composer().read(cx).value().to_string()
        })
    }
}

#[gpui_kit::test]
fn enter_moves_the_draft_into_the_messages(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.type_text("你好");
    tester.press("enter");
    assert_eq!(tester.messages(), ["你好"]);
    assert_eq!(tester.draft(), "");
}

#[gpui_kit::test]
fn enter_while_composing_does_not_send(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.compose("ㄋㄧˇ");
    tester.press("enter");
    assert_eq!(tester.messages(), Vec::<String>::new());
    assert_eq!(tester.draft(), "ㄋㄧˇ");
    assert_eq!(tester.blocked_enters(), 1);

    tester.commit("你");
    tester.press("enter");
    assert_eq!(tester.messages(), ["你"]);
    assert_eq!(tester.draft(), "");
}

#[gpui_kit::test]
fn enter_on_a_blank_draft_adds_nothing(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.type_text("  ");
    tester.press("enter");
    assert_eq!(tester.messages(), Vec::<String>::new());
}

#[gpui_kit::test]
fn leaving_the_composer_while_composing_keeps_the_text_once(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.type_text("A");
    tester.compose("ㄋㄧˇ");
    tester.click_other_field();
    tester.type_text("B");
    assert!(!tester.is_composing());
    assert_eq!(tester.ime_resets(), 1);
    assert_eq!(tester.draft(), "Aㄋㄧˇ");
    assert_eq!(tester.other_text(), "B");
    assert_eq!(tester.messages(), Vec::<String>::new());
}
