use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, Subscription, Window};
use purrdr_desktop_core::{
    Action, AddingHost, AddingWay, Desktop, PairingFailure, PresentedHostKey, SshTrouble, Text,
    Typed,
};

use crate::add_host::{failure_page, page};
use crate::controls::ButtonLook as _;
use crate::fingerprint::{Answers, Comparison};
use crate::parts::{
    Command, Copies, START, UPDATE, Words, continue_button, heading, note, paragraph, warning,
};
use crate::{app, layout};

const EXAMPLE: &str = "user@host";

pub struct AddSsh {
    desktop: Entity<Desktop>,
    destination: Entity<InputState>,
    is_shown: bool,
    _typing: Subscription,
}

impl AddSsh {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let destination = cx.new(|cx| InputState::new(window, cx).placeholder(EXAMPLE));
        let typing = cx.subscribe(&destination, |this, _, event, cx| match event {
            InputEvent::PressEnter { .. } => this.go_on(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        Self {
            desktop,
            destination,
            is_shown: false,
            _typing: typing,
        }
    }

    pub fn follow(
        &mut self,
        step: Option<&AddingHost>,
        came_back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shows = matches!(step, Some(AddingHost::EnterSshDestination { .. }));
        let appears = shows && !self.is_shown;
        self.is_shown = shows;
        if appears || (shows && came_back) {
            self.destination
                .update(cx, |field, cx| field.focus(window, cx));
        }
    }

    pub fn is_needed(step: Option<&AddingHost>) -> bool {
        use AddingHost::*;
        match step {
            Some(EnterSshDestination { .. } | ConfirmHostKey(_)) => true,
            Some(Connecting(way) | Saving(way) | Failed { way, .. }) => *way == AddingWay::Ssh,
            _ => false,
        }
    }

    fn is_empty(&self, cx: &App) -> bool {
        self.destination.read(cx).value().trim().is_empty()
    }

    fn go_on(&self, cx: &mut Context<Self>) {
        if !self.is_empty(cx) {
            let destination = Typed::new(self.destination.read(cx).value());
            app::apply_later(Action::JoinOverSsh(destination), cx);
        }
    }
}

impl Render for AddSsh {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let not_a_destination = matches!(
            state.adding_host,
            Some(AddingHost::EnterSshDestination {
                not_a_destination: true
            })
        );
        let is_empty = self.is_empty(cx);
        let label = words.get(Text::SshDestination);
        page()
            .items_start()
            .child(heading(words.get(Text::AddWithSsh), layout::WELCOME_TEXT))
            .child(
                v_flex()
                    .w_full()
                    .gap(layout::GAP)
                    .child(paragraph(label))
                    .child(
                        Input::new(&self.destination)
                            .id("ssh-destination")
                            .aria_label(label),
                    )
                    .child(note(words.get(Text::WhatSshDestinationIs), cx))
                    .when(not_a_destination, |field| {
                        field.child(warning(words.get(Text::NotAnSshDestination), cx))
                    }),
            )
            .child(note(words.get(Text::HowSshSignsIn), cx))
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(layout::GAP)
                    .child(
                        Button::new("back-to-link")
                            .plain(cx)
                            .label(words.get(Text::Back))
                            .on_click(|_, _, cx| app::apply_later(Action::PasteAnotherLink, cx)),
                    )
                    .child(
                        continue_button("join-over-ssh", is_empty, &words, cx)
                            .on_click(cx.listener(|this, _, _, cx| this.go_on(cx))),
                    ),
            )
    }
}

pub fn choice(words: &Words, cx: &App) -> Button {
    Button::new("use-ssh")
        .plain(cx)
        .label(words.get(Text::UseSsh))
        .on_click(|_, _, cx| app::apply_later(Action::EnterSshDestination, cx))
}

struct KeyKind {
    name: &'static str,
    on_unix: &'static str,
    on_windows: &'static str,
}

const ED25519: KeyKind = KeyKind {
    name: "ED25519",
    on_unix: "ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub",
    on_windows: r"ssh-keygen -lf $env:ProgramData\ssh\ssh_host_ed25519_key.pub",
};
const ECDSA: KeyKind = KeyKind {
    name: "ECDSA",
    on_unix: "ssh-keygen -lf /etc/ssh/ssh_host_ecdsa_key.pub",
    on_windows: r"ssh-keygen -lf $env:ProgramData\ssh\ssh_host_ecdsa_key.pub",
};
const RSA: KeyKind = KeyKind {
    name: "RSA",
    on_unix: "ssh-keygen -lf /etc/ssh/ssh_host_rsa_key.pub",
    on_windows: r"ssh-keygen -lf $env:ProgramData\ssh\ssh_host_rsa_key.pub",
};

impl KeyKind {
    fn of(algorithm: &str) -> Option<Self> {
        match algorithm {
            "ssh-ed25519" => Some(ED25519),
            "ssh-rsa" | "rsa-sha2-256" | "rsa-sha2-512" => Some(RSA),
            ecdsa if ecdsa.starts_with("ecdsa-sha2-") => Some(ECDSA),
            _ => None,
        }
    }
}

pub fn confirm(key: &PresentedHostKey, answers: Answers, words: &Words, cx: &App) -> Div {
    let kind = KeyKind::of(&key.algorithm);
    let name = kind
        .as_ref()
        .map_or(key.algorithm.as_str(), |kind| kind.name);
    let look = v_flex().gap(layout::GAP).map(|look| match &kind {
        Some(kind) => look
            .child(
                Command::new("unix-host-key", kind.on_unix, words)
                    .told_as(Copies::CommandFor(Text::OnMacAndLinux)),
            )
            .child(note(words.get(Text::OnWindowsHost), cx))
            .child(
                Command::new("windows-host-key", kind.on_windows, words)
                    .told_as(Copies::CommandFor(Text::OnWindows)),
            ),
        None => look,
    });
    let where_to_look = match kind {
        Some(_) => Text::RunOnHostItself,
        None => Text::LookUpHostKey,
    };
    Comparison {
        why: words.about(Text::NewToSsh, &key.destination),
        where_to_look,
        look: look
            .child(note(words.get(Text::WhoKnowsHostKey), cx))
            .into_any_element(),
        what_to_compare: Text::CompareHostKey,
        label: words.about(Text::SshFingerprint, name),
        fingerprint: &key.fingerprint,
        if_it_differs: Text::IfHostKeyDiffers,
        answers,
    }
    .page(words, cx)
}

pub fn failed(failure: PairingFailure, left_on_host: bool, words: &Words, cx: &App) -> Div {
    use PairingFailure::*;
    let (told, command) = match failure {
        Ssh(trouble) => (explain(trouble), None),
        HostNotInstalled => ((Text::NoHostService, Text::NoHostServiceNext), None),
        HostNotRunning => ((Text::HostNotRunning, Text::StartOverSshNext), Some(START)),
        HostTooOld => ((Text::HostTooOld, Text::UpdateOverSshNext), Some(UPDATE)),
        HostBusy => ((Text::HostBusy, Text::BusyHereNext), None),
        NoSecureStorage => ((Text::NoSecureStorage, Text::NoSecureStorageNext), None),
        NotSaved { .. } => ((Text::HostNotSaved, Text::NotSavedHereNext), None),
        _ => ((Text::PairingFailed, Text::FailedOverSshNext), None),
    };
    let again = Button::new("try-ssh-again")
        .label(words.get(Text::EnterAgain))
        .on_click(|_, _, cx| app::apply_later(Action::EnterSshDestination, cx));
    failure_page(failure, left_on_host, told, command, again, words, cx)
}

pub fn explain(trouble: SshTrouble) -> (Text, Text) {
    use SshTrouble::*;
    match trouble {
        NotInstalled => (Text::NoSsh, Text::NoSshNext),
        Unreachable => (Text::SshUnreachable, Text::SshUnreachableNext),
        PasswordRequired => (Text::SshNeedsPassword, Text::SshNeedsPasswordNext),
        KeyRefused => (Text::SshKeyRefused, Text::SshKeyRefusedNext),
        HostKeyUnknown => (Text::SshRecordMissing, Text::SshRecordMissingNext),
        HostKeyChanged => (Text::SshHostKeyChanged, Text::SshHostKeyChangedNext),
        TailscaleSignInNeeded => (Text::TailscaleSignInNeeded, Text::TailscaleSignInNeededNext),
        TailscaleSignInTimedOut => (
            Text::TailscaleSignInNotFinished,
            Text::TailscaleSignInNotFinishedNext,
        ),
        TailscaleNotAllowed => (Text::TailscaleNotAllowed, Text::TailscaleNotAllowedNext),
        TailscaleOffline => (Text::CannotReachOverTailscale, Text::CheckTailscaleIsOn),
    }
}

pub fn help(trouble: SshTrouble) -> (Text, Text) {
    use SshTrouble::*;
    match trouble {
        NotInstalled => (Text::NameUnreachable, Text::NoSshHelp),
        Unreachable => (Text::NameUnreachable, Text::SshUnreachableHelp),
        PasswordRequired => (Text::NameNotSignedIn, Text::SshNeedsPasswordHelp),
        KeyRefused => (Text::NameNotSignedIn, Text::SshKeyRefusedHelp),
        HostKeyUnknown => (Text::NameNotSignedIn, Text::SshHostKeyUnknownHelp),
        HostKeyChanged => (Text::NameNotSignedIn, Text::SshHostKeyChangedHelp),
        TailscaleSignInNeeded => (Text::NameNotSignedIn, Text::TailscaleSignInNeededNext),
        TailscaleSignInTimedOut => (Text::NameNotSignedIn, Text::TailscaleSignInNotFinishedNext),
        TailscaleNotAllowed => (Text::NameNotSignedIn, Text::TailscaleNotAllowedNext),
        TailscaleOffline => (Text::NameUnreachable, Text::CheckTailscaleIsOn),
    }
}
