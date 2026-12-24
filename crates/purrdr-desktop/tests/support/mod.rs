#![allow(dead_code)]

use gpui_kit::test::{ElementSnapshot, TestQueryExt, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ElementId, TestAppContext, Window, px, size,
};
use purrdr_desktop::start;
use purrdr_desktop_core::{Action, Desktop};
use purrdr_desktop_testing::Computer;

const HAND_OVERS: usize = 3;

pub struct Screen<'a> {
    pub cx: &'a mut TestAppContext,
    pub main: AnyWindowHandle,
    pub computer: Computer,
}

impl<'a> Screen<'a> {
    pub fn open(cx: &'a mut TestAppContext) -> Self {
        Self::open_after(None, cx)
    }

    pub fn open_after(last_time: Option<Action>, cx: &'a mut TestAppContext) -> Self {
        let computer = Computer::new();
        if let Some(action) = last_time {
            computer.open("en-US").apply(action);
        }
        Self::open_on(computer, cx)
    }

    pub fn open_on(computer: Computer, cx: &'a mut TestAppContext) -> Self {
        let desktop = computer.open("en-US");
        cx.update(|cx| cx.set_reduce_motion(true));
        cx.update(|cx| start(desktop, cx));
        cx.run_until_parked();
        let main = *cx.windows().first().expect("主視窗已開啟");
        let mut screen = Self { cx, main, computer };
        screen.settle();
        screen
    }

    pub fn settle(&mut self) {
        for _ in 0..HAND_OVERS {
            self.computer.settle();
            self.cx.run_until_parked();
        }
    }

    pub fn saved(&self) -> Desktop {
        self.computer.open("en-US")
    }

    pub fn resize(&mut self, width: f32) {
        self.cx
            .simulate_window_resize(self.main, size(px(width), px(600.)));
        self.cx.run_until_parked();
    }

    pub fn other_window(&self) -> Option<AnyWindowHandle> {
        self.cx
            .windows()
            .into_iter()
            .find(|window| *window != self.main)
    }

    pub fn step<R>(
        &mut self,
        window: AnyWindowHandle,
        action: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        let result = self
            .cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                let result = action(window, cx);
                window.render_frame(cx);
                result
            })
            .expect("視窗仍開著");
        self.settle();
        result
    }

    pub fn click(&mut self, window: AnyWindowHandle, id: impl Into<ElementId>) {
        self.step(window, |window, cx| window.click(id, cx));
    }

    pub fn click_label(&mut self, window: AnyWindowHandle, label: &str) {
        self.step(window, |window, cx| {
            let found = window.find_by_label(label);
            let id = found.path().last().expect("元件有識別碼").clone();
            window.click(id, cx);
        });
    }

    pub fn press(&mut self, keys: &str) {
        let window = self.other_window().unwrap_or(self.main);
        self.step(window, |window, _| window.activate_window());
        self.cx.simulate_keystrokes(window, keys);
        self.settle();
    }

    pub fn find(&mut self, window: AnyWindowHandle, id: impl Into<ElementId>) -> ElementSnapshot {
        self.step(window, |window, _| window.find(id))
    }

    pub fn shows(&mut self, window: AnyWindowHandle, label: &str) -> bool {
        self.step(window, |window, _| {
            window.try_find_by_label(label).is_some()
        })
    }
}
