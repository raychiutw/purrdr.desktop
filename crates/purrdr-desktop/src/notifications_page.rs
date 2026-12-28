use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, div};
use purrdr_desktop_core::{Action, State, Text};

use crate::parts::{Words, card, heading, small_note};
use crate::permission_note::permission_note;
use crate::system::habits;
use crate::{app, layout};

pub fn page(state: &State, words: &Words, cx: &App) -> Div {
    let notify = switch(
        "notify",
        Text::Notifications,
        state.notifies,
        Action::TurnNotifications,
        words,
    );
    let notify = choice(
        Text::Notifications,
        Text::HowNotificationsWork,
        notify,
        words,
        cx,
    );
    v_flex()
        .gap(layout::WIDE_GAP)
        .children(permission_note(state, words, cx))
        .child(card(cx).p_0().child(notify))
        .when(habits(cx).can_hide_tray_icon, |page| {
            let show = switch(
                "show-in-menu-bar",
                Text::ShowInMenuBar,
                !state.menu_bar_icon_hidden,
                Action::ShowInMenuBar,
                words,
            );
            let show = choice(Text::ShowInMenuBar, Text::StillInTheDock, show, words, cx);
            page.child(
                div()
                    .pt(layout::GAP)
                    .px(layout::WIDE_GAP)
                    .child(heading(words.get(Text::InBackground), layout::BODY_TEXT)),
            )
            .child(card(cx).p_0().child(show))
        })
}

fn switch(
    id: &'static str,
    name: Text,
    is_on: bool,
    action: fn(bool) -> Action,
    words: &Words,
) -> Switch {
    Switch::new(id)
        .checked(is_on)
        .accessibility_label(words.get(name))
        .on_change(move |is_on, _, cx| app::apply_later(action(*is_on), cx))
}

fn choice(name: Text, told: Text, switch: Switch, words: &Words, cx: &App) -> Div {
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(words.get(name))
                .child(small_note(words.get(told), cx)),
        )
        .child(div().flex_none().child(switch))
}
