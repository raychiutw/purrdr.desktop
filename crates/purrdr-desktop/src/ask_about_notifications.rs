use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{Icon, IconName, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, FocusHandle};
use purrdr_desktop_core::{Action, State, Text, Token};

use crate::add_host::page;
use crate::login_item_note::{WhereItStarts, login_item_note};
use crate::parts::{Words, heading, note, set_apart, small_note};
use crate::system::{System, running};
use crate::{app, layout, theme};

pub fn question(
    state: &State,
    focus: &FocusHandle,
    words: &Words,
    cx: &App,
) -> impl IntoElement + use<> {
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
        .child(open_at_login(state, words, cx))
        .child(answers)
        .child(small_note(words.get(Text::ChangeNotificationsLater), cx))
}

fn open_at_login(state: &State, words: &Words, cx: &App) -> Checkbox {
    let name = match running(cx) {
        System::Mac => Text::OpenPurrdrAtLoginOnMac,
        System::Windows | System::Linux => Text::OpenPurrdrAtLogin,
    };
    let starts = WhereItStarts {
        in_menu_bar: Text::WillRunInMenuBar,
        in_dock: Text::WillRunInDock,
        in_tray: Text::WillRunInTray,
        with_window: Text::WillOpenItsWindow,
    };
    let told = login_item_note(state, starts, cx);
    Checkbox::new("open-at-login")
        .checked(state.login_item.is_on())
        .text_left()
        .text_size(layout::BODY_TEXT)
        .label(words.get(name))
        .child(set_apart("told", small_note(words.get(told), cx)))
        .on_change(|is_on, _, cx| app::open_at_login(*is_on, cx))
}
