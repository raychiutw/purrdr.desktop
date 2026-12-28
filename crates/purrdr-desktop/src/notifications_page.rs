use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, div};
use purrdr_desktop_core::{Action, State, Text};

use crate::parts::{Words, card, small_note};
use crate::{app, layout};

pub fn page(state: &State, words: &Words, cx: &App) -> Div {
    let notify = Choice {
        id: "notify",
        name: Text::Notifications,
        told: Text::HowNotificationsWork,
        is_on: state.notifies,
        action: Action::TurnNotifications,
    };
    card(cx).p_0().child(notify.element(words, cx))
}

struct Choice {
    id: &'static str,
    name: Text,
    told: Text,
    is_on: bool,
    action: fn(bool) -> Action,
}

impl Choice {
    fn element(self, words: &Words, cx: &App) -> Div {
        let (name, action) = (words.get(self.name), self.action);
        h_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .px(layout::WIDE_GAP)
            .py(layout::GAP)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(name)
                    .child(small_note(words.get(self.told), cx)),
            )
            .child(
                div().flex_none().child(
                    Switch::new(self.id)
                        .checked(self.is_on)
                        .accessibility_label(name)
                        .on_change(move |is_on, _, cx| app::apply_later(action(*is_on), cx)),
                ),
            )
    }
}
