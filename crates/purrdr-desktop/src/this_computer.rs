use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div};
use purrdr_desktop_core::{Action, PairingFailure, State, Text, ThisComputer, Token};

use crate::add_host::failure_page;
use crate::parts::{Command, START, STATUS, UPDATE, Words, heading, note};
use crate::{app, layout, theme};

pub fn card(state: &State, words: &Words, cx: &App) -> Option<Div> {
    let looking = state.looking_for_this_computer;
    let (told, command, button) = match state.this_computer {
        ThisComputer::NotInstalled => return None,
        ThisComputer::NotRunning => (
            Text::HostServiceStopped,
            Some(Command::new("start-command", START, words)),
            Button::new("look-for-this-computer")
                .secondary()
                .label(words.get(if looking {
                    Text::Checking
                } else {
                    Text::CheckAgain
                }))
                .disabled(looking)
                .on_click(|_, _, cx| app::apply_later(Action::LookForThisComputer, cx)),
        ),
        ThisComputer::Ready => (
            Text::WhatJoiningDoes,
            None,
            Button::new("join-this-computer")
                .primary()
                .label(words.get(Text::Join))
                .accessibility_label(words.get(Text::JoinThisComputer))
                .on_click(|_, _, cx| app::apply_later(Action::JoinThisComputer, cx)),
        ),
    };
    let title = h_flex()
        .gap(layout::GAP)
        .child(
            Icon::new(MoreIcons::Monitor)
                .flex_none()
                .text_color(theme::color(Token::AccentText, cx)),
        )
        .child(heading(words.get(Text::ThisComputer), layout::BODY_TEXT));
    let card = v_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .p(layout::CARD_INSET)
        .rounded(layout::CARD_RADIUS)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
        .child(title)
        .child(note(words.get(told), cx))
        .children(command)
        .child(h_flex().justify_end().child(button));
    Some(
        v_flex()
            .w_full()
            .gap(layout::GUIDE_GAP)
            .child(card)
            .child(note(words.get(Text::OrAnotherComputer), cx)),
    )
}

pub fn failed(failure: PairingFailure, words: &Words, cx: &App) -> Div {
    let (told, command) = match failure {
        PairingFailure::HostTooOld => ((Text::HostTooOld, Text::UpdateHereNext), Some(UPDATE)),
        PairingFailure::HostBusy => ((Text::HostBusy, Text::BusyHereNext), None),
        PairingFailure::NoSecureStorage => {
            ((Text::NoSecureStorage, Text::NoSecureStorageNext), None)
        }
        PairingFailure::NotSaved { .. } => ((Text::HostNotSaved, Text::NotSavedHereNext), None),
        _ => ((Text::PairingFailed, Text::FailedHereNext), Some(STATUS)),
    };
    let again = Button::new("join-again")
        .label(words.get(Text::TryAgain))
        .on_click(|_, _, cx| app::apply_later(Action::JoinThisComputer, cx));
    failure_page(failure, told, command, again, words, cx)
}
