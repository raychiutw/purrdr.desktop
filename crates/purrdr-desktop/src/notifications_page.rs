use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, div};
use purrdr_desktop_core::{Action, State, Text};

use crate::parts::{Words, card, small_note};
use crate::{app, layout};

pub fn page(state: &State, words: &Words, cx: &App) -> Div {
    let name = words.get(Text::Notifications);
    let told = small_note(words.get(Text::HowNotificationsWork), cx);
    let notify = Switch::new("notify")
        .checked(state.notifies)
        .accessibility_label(name)
        .on_change(|is_on, _, cx| app::apply_later(Action::TurnNotifications(*is_on), cx));
    card(cx).p_0().child(
        h_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .px(layout::WIDE_GAP)
            .py(layout::GAP)
            .child(v_flex().flex_1().min_w_0().child(name).child(told))
            .child(div().flex_none().child(notify)),
    )
}
