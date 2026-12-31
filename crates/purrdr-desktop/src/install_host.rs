use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Hsla, Role};
use purrdr_desktop_core::{
    Action, HostChange, HostSetup, InstallStep, SetupNext, SetupStopped, SetupTrouble, Text, Token,
};

use crate::add_host::{cancel, page};
use crate::add_ssh::explain;
use crate::controls::ButtonLook as _;
use crate::parts::{Command, START, Words, card, heading, labelled, note, small_note};
use crate::upkeep_parts::{group, steps};
use crate::{app, layout, theme};

const GUIDE: &str = "https://github.com/raychiutw/purrdr.host#readme";

pub fn shown(setup: &HostSetup, words: &Words, cx: &App) -> Div {
    match setup {
        HostSetup::Offered {
            destination,
            changes,
        } => offer(destination, changes, words, cx),
        HostSetup::UnderWay {
            destination,
            step,
            was_cut_off,
        } => under_way(destination, *step, *was_cut_off, words, cx),
        HostSetup::Installed { warnings } => installed(warnings, words, cx),
        HostSetup::Stopped(why) => stopped(why, words, cx),
    }
}

pub fn guide(words: &Words) -> Button {
    Button::new("install-guide")
        .label(words.get(Text::InstallGuide))
        .on_click(|_, _, cx| cx.open_url(GUIDE))
}

pub fn host_says(detail: Option<&str>, words: &Words) -> Option<String> {
    detail.map(|detail| words.about(Text::TheHostSays, detail))
}

fn go_on(id: &'static str, label: Text, words: &Words, cx: &App) -> Button {
    Button::new(id)
        .main(cx)
        .label(words.get(label))
        .on_click(|_, _, cx| app::apply_later(Action::GoOnSettingUp, cx))
}

fn changed(change: &HostChange, words: &Words) -> (String, Text) {
    let (title, told) = match change {
        HostChange::ServiceFolder(folder) => {
            let title = words.about(Text::InstallsInFolder, folder);
            return (title, Text::ForThisAccountOnly);
        }
        HostChange::StartAtLogin => (Text::StartsAtLogin, Text::ComesBackAfterRestart),
        HostChange::AutomaticUpdates => (Text::UpdatesByItself, Text::CanBeTurnedOffLater),
        HostChange::CommandPath => (Text::AddsTheCommand, Text::ChangesTheShellPath),
        HostChange::HerdrShortcut => (Text::AddsAHerdrShortcut, Text::ShortcutOpensPairing),
        _ => (Text::OtherChangesToo, Text::SeeTheGuideForThem),
    };
    (words.get(title).to_owned(), told)
}

fn offer(destination: &str, changes: &[HostChange], words: &Words, cx: &App) -> Div {
    let accent = theme::color(Token::AccentText, cx);
    let changes = changes.iter().map(|change| changed(change, words));
    let rows = changes.map(|(title, told)| {
        let label = format!("{title}, {}", words.get(told));
        h_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .child(
                Icon::new(IconName::Plus)
                    .small()
                    .flex_none()
                    .text_color(accent),
            )
            .child(
                labelled(title.clone(), Role::ListItem, label.into())
                    .flex_1()
                    .min_w_0()
                    .child(title)
                    .child(small_note(words.get(told), cx)),
            )
            .into_any_element()
    });
    page()
        .items_start()
        .child(heading(
            words.get(Text::InstallHostService),
            layout::WELCOME_TEXT,
        ))
        .child(note(&words.about(Text::HostHasNoService, destination), cx))
        .child(group(rows, cx))
        .child(note(words.get(Text::WhatStaysTheSame), cx))
        .child(
            h_flex()
                .w_full()
                .justify_end()
                .gap(layout::GAP)
                .child(cancel(words, cx))
                .child(go_on("install-host-service", Text::Install, words, cx)),
        )
}

fn name_of(step: InstallStep) -> Text {
    match step {
        InstallStep::Checking => Text::LooksAtTheHost,
        InstallStep::Installing => Text::DownloadsAndInstalls,
        InstallStep::Confirming => Text::ChecksItStarted,
    }
}

fn under_way(
    destination: &str,
    step: InstallStep,
    was_cut_off: bool,
    words: &Words,
    cx: &App,
) -> Div {
    let told = match was_cut_off {
        true => Text::LookingAfterCutOff,
        false => Text::KeepThisComputerConnected,
    };
    let named = InstallStep::ALL.map(|step| (step, name_of(step)));
    page()
        .items_start()
        .child(heading(
            words.get(Text::InstallingHostService),
            layout::WELCOME_TEXT,
        ))
        .child(note(destination, cx))
        .child(card(cx).child(steps(Text::InstallSteps, named, step, words, cx)))
        .child(note(words.get(told), cx))
        .child(
            h_flex().w_full().justify_end().child(
                Button::new("stop-waiting-for-install")
                    .plain(cx)
                    .label(words.get(Text::Cancel))
                    .on_click(|_, _, cx| app::apply_later(Action::StopWaitingForInstall, cx)),
            ),
        )
}

fn result(icon: IconName, color: Hsla, title: Text, words: &Words) -> Div {
    page()
        .text_center()
        .child(Icon::new(icon).size(layout::OUTCOME_ICON).text_color(color))
        .child(heading(words.get(title), layout::WELCOME_TEXT))
}

fn installed(warnings: &[String], words: &Words, cx: &App) -> Div {
    let accent = theme::color(Token::AccentText, cx);
    result(IconName::Check, accent, Text::HostServiceInstalled, words)
        .child(note(words.get(Text::NextAddTheHost), cx))
        .children(warnings.iter().map(|warning| {
            let warning = words.about(Text::TheHostSays, warning);
            v_flex().w_full().child(note(&warning, cx))
        }))
        .child(go_on("add-installed-host", Text::Continue, words, cx))
}

fn stopped(stopped: &SetupStopped, words: &Words, cx: &App) -> Div {
    use SetupTrouble::*;
    let trouble = stopped.trouble;
    let (title, told) = match trouble {
        NotAllowedHere => (Text::CannotInstallHere, Text::FollowTheGuideThere),
        NotDownloaded => (Text::WasNotInstalled, Text::InstallerNotDownloaded),
        NotVerified => (Text::WasNotInstalled, Text::InstallerNotVerified),
        CannotStartAtLogin => (Text::WasNotInstalled, Text::CouldNotStartAtLogin),
        Failed | AnotherHost | HostNotConfirmed | NothingInstalled => {
            (Text::WasNotInstalled, Text::InstallerStopped)
        }
        StillMissing => (Text::WasNotInstalled, Text::HostStillHasNoService),
        NotThereYet => (Text::NoServiceThereYet, Text::MayStillBeInstalling),
        CutOff => (Text::WasNotInstalled, Text::InstallCutOff),
        NotStarted => (Text::HostServiceDidNotStart, Text::InstalledButNotStarted),
        NoLongerWaiting => (Text::StoppedWaiting, Text::InstallMayGoOn),
        Unsure => (Text::NotSureItWasInstalled, Text::CheckingDoesNotInstall),
        Ssh(trouble) => explain(trouble),
    };
    let (icon, color) = match trouble {
        NoLongerWaiting | NotThereYet => (IconName::Info, cx.theme().muted_foreground),
        Unsure => (
            IconName::TriangleAlert,
            theme::color(Token::StatusNeedsYou, cx),
        ),
        _ => (IconName::TriangleAlert, cx.theme().danger),
    };
    let next = match trouble.next() {
        SetupNext::FollowTheGuide => guide(words).main(cx),
        SetupNext::LookAgain => go_on("check-install", Text::CheckAgain, words, cx),
        SetupNext::TryAgain => go_on("try-install-again", Text::TryAgain, words, cx),
    };
    let detail = host_says(stopped.detail.as_deref(), words);
    result(icon, color, title, words)
        .child(note(words.get(told), cx))
        .children(detail.map(|detail| note(&detail, cx)))
        .children((trouble == NotStarted).then(|| Command::new("start-command", START, words)))
        .child(
            h_flex()
                .gap(layout::GAP)
                .child(cancel(words, cx))
                .child(next),
        )
}
