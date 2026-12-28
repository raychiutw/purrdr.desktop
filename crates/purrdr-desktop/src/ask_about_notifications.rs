use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, IconName, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, FocusHandle};
use purrdr_desktop_core::{Action, Text, Token};

use crate::add_host::page;
use crate::parts::{Words, heading, note, small_note};
use crate::system::{System, running};
use crate::{app, layout, theme};

pub fn question(focus: &FocusHandle, words: &Words, cx: &App) -> impl IntoElement + use<> {
    let why = match running(cx) {
        System::Mac => Text::WhyNotificationsOnMac,
        System::Windows | System::Linux => Text::WhyNotifications,
    };
    let answer = |on| move |cx: &mut App| app::apply_later(Action::TurnNotifications(on), cx);
    let (not_now, turn_on) = (answer(false), answer(true));
    let answers = h_flex()
        .gap(layout::GAP)
        .child(
            Button::new("not-now")
                .secondary()
                .label(words.get(Text::NotNow))
                .on_click(move |_, _, cx| not_now(cx)),
        )
        .child(
            Button::new("turn-on")
                .primary()
                .label(words.get(Text::TurnOn))
                .on_click(move |_, _, cx| turn_on(cx)),
        );
    page()
        .max_w(layout::ASK_WIDTH)
        .text_center()
        .track_focus(focus)
        .child(
            Icon::new(IconName::Bell)
                .size(layout::ASK_ICON)
                .text_color(theme::color(Token::AccentText, cx)),
        )
        .child(heading(
            words.get(Text::AskAboutNotifications),
            layout::WELCOME_TEXT,
        ))
        .child(note(words.get(why), cx))
        .child(answers)
        .child(small_note(words.get(Text::ChangeNotificationsLater), cx))
}
