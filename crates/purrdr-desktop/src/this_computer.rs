use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Icon, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div};
use purrdr_desktop_core::{Action, PairingFailure, State, Text, ThisComputer, Token};

use crate::add_host::failure_page;
use crate::controls::ButtonLook as _;
use crate::parts::{Command, START, STATUS, UPDATE, Words, bordered_card, heading, note};
use crate::system::{System, running};
use crate::{app, install_host, layout, theme};

const INSTALL_ON_UNIX: &str =
    "curl -fsSL https://github.com/raychiutw/purrdr.host/releases/latest/download/install.sh | sh";
const INSTALL_ON_WINDOWS: &str =
    "irm https://github.com/raychiutw/purrdr.host/releases/latest/download/install.ps1 | iex";

fn look_again(looking: bool, words: &Words, cx: &App) -> Button {
    let label = match looking {
        true => Text::Checking,
        false => Text::CheckAgain,
    };
    Button::new("look-for-this-computer")
        .plain(cx)
        .label(words.get(label))
        .disabled(looking)
        .on_click(|_, _, cx| app::apply_later(Action::LookForThisComputer, cx))
}

pub fn card(state: &State, words: &Words, cx: &App) -> Option<Div> {
    let looking = state.looking_for_this_computer;
    let (told, command, button) = match state.this_computer {
        ThisComputer::NotLookedFor => return None,
        ThisComputer::NotInstalled => {
            let (told, command) = match running(cx) {
                System::Mac => (Text::InstallHereOnMac, INSTALL_ON_UNIX),
                System::Windows => (Text::InstallHereOnWindows, INSTALL_ON_WINDOWS),
                System::Linux => (Text::InstallHereOnLinux, INSTALL_ON_UNIX),
            };
            let command = Command::new("install-command", command, words);
            (told, Some(command), look_again(looking, words, cx))
        }
        ThisComputer::NotRunning => (
            Text::HostServiceStopped,
            Some(Command::new("start-command", START, words)),
            look_again(looking, words, cx),
        ),
        ThisComputer::Ready => (
            Text::WhatJoiningDoes,
            None,
            Button::new("join-this-computer")
                .main(cx)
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
    let card = bordered_card(cx)
        .child(title)
        .child(note(words.get(told), cx))
        .children(command)
        .child(
            h_flex()
                .justify_end()
                .gap(layout::GAP)
                .when(state.this_computer == ThisComputer::NotInstalled, |row| {
                    row.child(
                        install_host::guide(words)
                            .ghost()
                            .text_color(theme::color(Token::AccentText, cx)),
                    )
                })
                .child(button),
        );
    Some(
        v_flex()
            .w_full()
            .gap(layout::GUIDE_GAP)
            .child(card)
            .child(note(words.get(Text::OrAnotherComputer), cx)),
    )
}

pub fn failed(failure: PairingFailure, left_on_host: bool, words: &Words, cx: &App) -> Div {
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
    failure_page(failure, left_on_host, told, command, again, words, cx)
}
