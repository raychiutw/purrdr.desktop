use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, Focusable, ScrollHandle, SharedString, Subscription, Window, div, px,
};

use crate::platform_ime;

pub struct InputCheck {
    composer: Entity<TextareaState>,
    other_field: Entity<InputState>,
    messages: Vec<SharedString>,
    blocked_enters: usize,
    ime_resets: usize,
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 4],
}

impl InputCheck {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .submit_on_enter(true)
                .placeholder("在這裡打字,按 Enter 送出,Shift+Enter 換行")
        });
        let other_field =
            cx.new(|cx| InputState::new(window, cx).placeholder("點這裡測試切換焦點"));
        composer.update(cx, |composer, cx| composer.focus(window, cx));
        let composer_focus = composer.focus_handle(cx);
        let other_focus = other_field.focus_handle(cx);
        let subscriptions = [
            cx.on_blur(&composer_focus, window, Self::on_field_blur),
            cx.on_blur(&other_focus, window, Self::on_field_blur),
            cx.subscribe_in(&composer, window, Self::on_composer_event),
            cx.observe(&composer, |_, _, cx| cx.notify()),
        ];
        Self {
            composer,
            other_field,
            messages: Vec::new(),
            blocked_enters: 0,
            ime_resets: 0,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    pub fn composer(&self) -> &Entity<TextareaState> {
        &self.composer
    }

    pub fn other_field(&self) -> &Entity<InputState> {
        &self.other_field
    }

    pub fn messages(&self) -> &[SharedString] {
        &self.messages
    }

    pub fn blocked_enters(&self) -> usize {
        self.blocked_enters
    }

    pub fn ime_resets(&self) -> usize {
        self.ime_resets
    }

    fn on_field_blur(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        platform_ime::cancel_composition(window, cx);
        self.ime_resets += 1;
        cx.notify();
    }

    fn on_composer_event(
        &mut self,
        composer: &Entity<TextareaState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::PressEnter { shift: false, .. }) {
            return;
        }
        if composer.read(cx).is_composing() {
            self.blocked_enters += 1;
            cx.notify();
            return;
        }
        let text = composer.read(cx).value();
        if text.trim().is_empty() {
            return;
        }
        self.messages.push(text);
        self.scroll.scroll_to_bottom();
        composer.update(cx, |composer, cx| composer.set_value("", window, cx));
        cx.notify();
    }
}

impl Render for InputCheck {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let composing = if self.composer.read(cx).is_composing() {
            "是"
        } else {
            "否"
        };
        let theme = cx.theme();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .id("messages")
                    .flex_1()
                    .min_h_0()
                    .p_3()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .border_1()
                    .border_color(theme.border)
                    .rounded(theme.radius)
                    .children(self.messages.iter().enumerate().map(|(index, message)| {
                        div().py_1().child(format!("{}. {message}", index + 1))
                    })),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "組字中:{composing} · 組字中收到並擋下的 Enter:{} 次 · 離開輸入框時結束組字:{} 次",
                        self.blocked_enters, self.ime_resets
                    )),
            )
            .child(
                Textarea::new(&self.composer)
                    .h(px(88.))
                    .aria_label("訊息輸入框"),
            )
            .child(Input::new(&self.other_field).aria_label("切換焦點用的輸入框"))
    }
}
