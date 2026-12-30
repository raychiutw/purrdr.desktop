use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{ButtonCustomVariant, ButtonVariant};
use gpui_kit::component::dialog::{DialogButtonProps, DialogId};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, IntoElement, Role, Window, div};
use gpui_kit::{AnyWindowHandle, App, Window};

use crate::layout;
use crate::parts::{heading, labelled, paragraph};
use crate::system::habits;
use crate::system_panels::{Question, QuestionList, panels};

pub struct Shown<T> {
    pub about: T,
    pub window: AnyWindowHandle,
    pub dialog: Option<DialogId>,
}

impl<T: PartialEq> Shown<T> {
    pub fn take_back_old(shown: &mut Option<Self>, now: Option<&T>, cx: &mut App) {
        let windows = cx.windows();
        let old =
            shown.take_if(|shown| Some(&shown.about) != now || !windows.contains(&shown.window));
        if let Some(old) = old
            && let Some(dialog) = old.dialog
        {
            old.window
                .update(cx, |_, window, cx| window.close_dialog_by_id(dialog, cx))
                .ok();
        }
    }
}

impl Question {
    pub fn new(title: impl Into<String>, told: impl Into<String>, yes: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            told: told.into(),
            list: None,
            yes: yes.into(),
            no: None,
            is_destructive: false,
        }
    }

    pub fn or(mut self, no: impl Into<String>) -> Self {
        self.no = Some(no.into());
        self
    }

    pub fn listing(mut self, heading: impl Into<String>, rows: Vec<(String, String)>) -> Self {
        self.list = (!rows.is_empty()).then(|| QuestionList {
            heading: heading.into(),
            rows,
        });
        self
    }

    pub fn destructive(mut self) -> Self {
        self.is_destructive = true;
        self
    }

    pub fn ask(
        self,
        window: &mut Window,
        cx: &mut App,
        on_yes: impl Fn(&mut Window, &mut App) + Clone + 'static,
    ) {
        self.ask_either(window, cx, move |is_yes, window, cx| {
            if is_yes {
                on_yes(window, cx);
            }
        });
    }

    pub fn ask_either(
        self,
        window: &mut Window,
        cx: &mut App,
        on_answer: impl Fn(bool, &mut Window, &mut App) + Clone + 'static,
    ) -> Option<DialogId> {
        if !habits(cx).uses_system_panels {
            return Some(self.ask_ourselves(window, cx, on_answer));
        }
        let answer = panels(cx).ask(&self, window);
        window
            .spawn(cx, async move |cx| {
                let is_yes = answer.recv().await == Ok(true);
                cx.update(|window, cx| {
                    on_answer(is_yes, window, cx);
                    window.refresh();
                })
                .ok();
            })
            .detach();
        None
    }

    fn ask_ourselves(
        self,
        window: &mut Window,
        cx: &mut App,
        on_answer: impl Fn(bool, &mut Window, &mut App) + Clone + 'static,
    ) -> DialogId {
        window.open_alert_dialog(cx, move |dialog, _, cx| {
            let (on_yes, on_no) = (on_answer.clone(), on_answer.clone());
            let mut buttons = DialogButtonProps::default()
                .ok_text(self.yes.clone())
                .cancel_variant(ButtonVariant::Secondary);
            if let Some(no) = &self.no {
                buttons = buttons.cancel_text(no.clone());
            }
            if self.is_destructive {
                buttons = buttons.ok_variant(ButtonVariant::Custom(
                    ButtonCustomVariant::new(cx)
                        .color(cx.theme().secondary)
                        .foreground(cx.theme().danger)
                        .hover(cx.theme().secondary_hover)
                        .active(cx.theme().secondary_active),
                ));
            }
            dialog
                .title(self.title.clone())
                .description(
                    v_flex()
                        .w_full()
                        .gap(layout::GAP)
                        .child(paragraph(&self.told))
                        .children(self.list.as_ref().map(|list| listed(list, cx))),
                )
                .width(layout::DIALOG_WIDTH)
                .centered()
                .when(self.no.is_some(), |dialog| dialog.confirm())
                .button_props(buttons)
                .on_ok(move |_, window, cx| {
                    on_yes(true, window, cx);
                    true
                })
                .on_cancel(move |_, window, cx| {
                    on_no(false, window, cx);
                    true
                })
        })
    }
}

fn listed(list: &QuestionList, cx: &App) -> impl IntoElement + use<> {
    let rows = list.rows.iter().enumerate().map(|(place, (name, aside))| {
        labelled(
            ("question-row", place),
            Role::Label,
            format!("{name}, {aside}").into(),
        )
        .w_full()
        .child(
            h_flex()
                .w_full()
                .gap(layout::GAP)
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .child(
                    div()
                        .flex_none()
                        .text_color(cx.theme().muted_foreground)
                        .child(aside.clone()),
                ),
        )
    });
    v_flex()
        .w_full()
        .gap(layout::TIGHT_GAP)
        .p(layout::GAP)
        .rounded(layout::ROW_RADIUS)
        .bg(cx.theme().secondary)
        .text_size(layout::BODY_TEXT)
        .child(heading(&list.heading, layout::BODY_TEXT))
        .children(rows)
}
