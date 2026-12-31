use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FocusHandle, FontWeight, Role, Subscription, Window, div,
};
use purrdr_desktop_core::{
    Action, ConnectionDraft, ConnectionFields, ConnectionId, Desktop, EditingConnection,
    EditingStep, HostId, NotOnRelay, PairingFailure, RelayAct, SshTrouble, Text, Token, Typed,
    WhyNotChanged,
};

use crate::add_host::verification;
use crate::add_ssh;
use crate::controls::ButtonLook as _;
use crate::dialogs::OpensDialogs as _;
use crate::enter_address::{CODE_EXAMPLE, confirm_fingerprint};
use crate::fingerprint::Answers;
use crate::host_status::trouble_mark;
use crate::menu::{Choice, Menu, pop_up_button};
use crate::parts::{PAIR, START, UPDATE, Words, labelled, note, paragraph, text_button, warning};
use crate::relay_rows::{act, shown_address};
use crate::{app, layout, theme};

const USUAL_PORT: &str = "22";

struct EditConnection {
    desktop: Entity<Desktop>,
    method: ConnectionId,
    fields: Fields,
    in_fields: bool,
    is_changed: bool,
    page_focus: FocusHandle,
    dialog: Option<DialogId>,
    _typing: Vec<Subscription>,
}

enum Fields {
    Https {
        address: Entity<InputState>,
        code: Entity<InputState>,
    },
    Ssh {
        host: Entity<InputState>,
        port: Entity<InputState>,
        user: Entity<InputState>,
    },
    Relay {
        kept: String,
        chosen: String,
    },
}

impl Fields {
    fn new(filled: ConnectionFields, window: &mut Window, cx: &mut App) -> Self {
        let mut field = |value: String, example: &'static str| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(example)
                    .default_value(value)
            })
        };
        match filled {
            ConnectionFields::Https { address } => Self::Https {
                address: field(address, ""),
                code: field(String::new(), CODE_EXAMPLE),
            },
            ConnectionFields::Ssh { host, port, user } => Self::Ssh {
                host: field(host, ""),
                port: field(port, USUAL_PORT),
                user: field(user, ""),
            },
            ConnectionFields::Relay { address } => Self::Relay {
                kept: address.clone(),
                chosen: address,
            },
        }
    }

    fn all(&self) -> Vec<&Entity<InputState>> {
        match self {
            Self::Https { address, code } => vec![address, code],
            Self::Ssh { host, port, user } => vec![host, port, user],
            Self::Relay { .. } => Vec::new(),
        }
    }

    fn first(&self) -> Option<&Entity<InputState>> {
        match self {
            Self::Https { address, .. } => Some(address),
            Self::Ssh { host, .. } => Some(host),
            Self::Relay { .. } => None,
        }
    }

    fn missing(&self, step: &EditingStep) -> Option<&Entity<InputState>> {
        match (self, step) {
            (Self::Https { code, .. }, EditingStep::NotChanged(WhyNotChanged::NeedsCode)) => {
                Some(code)
            }
            _ => self.first(),
        }
    }

    fn draft(&self, cx: &App) -> ConnectionDraft {
        let typed = |field: &Entity<InputState>| Typed::new(field.read(cx).value());
        match self {
            Self::Https { address, code } => ConnectionDraft::Https {
                address: typed(address),
                code: typed(code),
            },
            Self::Ssh { host, port, user } => ConnectionDraft::Ssh {
                host: typed(host),
                port: typed(port),
                user: typed(user),
            },
            Self::Relay { chosen, .. } => ConnectionDraft::Relay {
                address: Typed::new(chosen.as_str()),
            },
        }
    }

    fn title(&self) -> Text {
        match self {
            Self::Https { .. } => Text::EditHttps,
            Self::Ssh { .. } => Text::EditSsh,
            Self::Relay { .. } => Text::EditRelay,
        }
    }
}

pub fn open(host: HostId, method: ConnectionId, window: &mut Window, cx: &mut App) {
    app::apply_later(Action::EditConnection(host, method), cx);
    window.defer(cx, |window, cx| {
        let desktop = app::desktop(cx);
        let Some(editing) = desktop.read(cx).state().editing_connection.clone() else {
            return;
        };
        let view = cx.new(|cx| EditConnection::new(desktop.clone(), editing, window, cx));
        let shown = view.clone();
        let dialog = window.show_dialog(cx, move |dialog, _, cx| {
            let words = Words(desktop.read(cx).state().language);
            let title = words.get(shown.read(cx).fields.title());
            let saving = shown.clone();
            dialog
                .title(title)
                .width(layout::EDIT_WIDTH)
                .centered()
                .overlay_closable(false)
                .close_button(false)
                .on_ok(move |_, _, cx| {
                    saving.update(cx, |saving, cx| saving.save(cx));
                    false
                })
                .on_cancel(|_, _, cx| {
                    app::apply_later(Action::CancelEditing, cx);
                    false
                })
                .child(shown.clone())
        });
        view.update(cx, |view, cx| {
            view.dialog = Some(dialog);
            view.focus(&EditingStep::Filling, window, cx);
        });
    });
}

fn takes_input(step: &EditingStep) -> bool {
    matches!(step, EditingStep::Filling | EditingStep::NotChanged(_))
}

impl EditConnection {
    fn new(
        desktop: Entity<Desktop>,
        editing: EditingConnection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.follow(window, cx);
        })
        .detach();
        cx.on_release(|this, cx| {
            if this.dialog.is_some() {
                app::apply_later(Action::CancelEditing, cx);
            }
        })
        .detach();
        let fields = Fields::new(editing.fields, window, cx);
        let typing = fields.all().into_iter().map(|field| {
            cx.subscribe(field, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.is_changed = true;
                    cx.notify();
                }
            })
        });
        let typing = typing.collect();
        Self {
            desktop,
            method: editing.method,
            fields,
            in_fields: true,
            is_changed: false,
            page_focus: cx.focus_handle(),
            dialog: None,
            _typing: typing,
        }
    }

    fn editing<'a>(&self, cx: &'a App) -> Option<&'a EditingConnection> {
        let editing = self.desktop.read(cx).state().editing_connection.as_ref();
        editing.filter(|editing| editing.method == self.method)
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.editing(cx).map(|editing| editing.step.clone());
        let Some(step) = step else {
            if let Some(dialog) = self.dialog.take() {
                window.close_dialog_by_id(dialog, cx);
            }
            return;
        };
        if takes_input(&step) != self.in_fields {
            self.focus(&step, window, cx);
        }
        cx.notify();
    }

    fn focus(&mut self, step: &EditingStep, window: &mut Window, cx: &mut Context<Self>) {
        self.in_fields = takes_input(step);
        let field = self.fields.missing(step).filter(|_| self.in_fields);
        match field.cloned() {
            Some(field) => field.update(cx, |field, cx| field.focus(window, cx)),
            None => window.focus(&self.page_focus, cx),
        }
    }

    fn may_save_anyway(&self, editing: &EditingConnection) -> bool {
        editing.may_save_anyway && !self.is_changed
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self
            .editing(cx)
            .is_some_and(|editing| takes_input(&editing.step))
        {
            self.is_changed = false;
            app::apply_later(Action::SaveConnection(self.fields.draft(cx)), cx);
        }
    }

    fn form(&self, editing: &EditingConnection, words: &Words, cx: &Context<Self>) -> Div {
        let is_open = takes_input(&editing.step);
        let field = |id: &'static str, name: Text, input: &Entity<InputState>| {
            let input = Input::new(input)
                .id(id)
                .aria_label(words.get(name))
                .disabled(!is_open);
            div()
                .map(|shown| match name {
                    Text::Port => shown.w(layout::PORT_WIDTH),
                    _ => shown.flex_1().min_w_0(),
                })
                .child(input)
        };
        let row = |name: Text, control: Div| {
            h_flex()
                .w_full()
                .gap(layout::GAP)
                .child(
                    div()
                        .flex_none()
                        .w(layout::FIELD_NAME_WIDTH)
                        .text_right()
                        .text_color(cx.theme().muted_foreground)
                        .child(words.get(name)),
                )
                .child(control)
        };
        let typed = |id, name, input| row(name, field(id, name, input));
        let rows = v_flex().w_full().gap(layout::GAP);
        let rows = match &self.fields {
            Fields::Https { address, code } => rows
                .child(typed("edited-address", Text::HostAddress, address))
                .child(typed("edited-code", Text::PairingCode, code))
                .child(note(&running(Text::WhenCodeIsNeeded, PAIR, words), cx)),
            Fields::Ssh { host, port, user } => {
                let key = div().child(paragraph(words.get(Text::SshKey)));
                rows.child(typed("edited-address", Text::HostAddress, host))
                    .child(typed("edited-port", Text::Port, port))
                    .child(typed("edited-user", Text::UserName, user))
                    .child(row(Text::SignInWith, key))
            }
            Fields::Relay { kept, chosen } => rows
                .child(row(
                    Text::RelayMethod,
                    div().child(self.relays(kept, chosen, is_open, words, cx)),
                ))
                .child(note(words.get(Text::AnotherRelayNeedsHost), cx)),
        };
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .child(rows)
            .child(self.outcome(editing, words, cx))
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(layout::GAP)
                    .child(cancel(words, cx).disabled(editing.is_past_cancelling()))
                    .when(self.may_save_anyway(editing), |buttons| {
                        buttons.child(
                            Button::new("save-anyway")
                                .plain(cx)
                                .label(words.get(Text::SaveAnyway))
                                .on_click(|_, _, cx| {
                                    app::apply_later(Action::SaveConnectionAnyway, cx);
                                }),
                        )
                    })
                    .child(
                        Button::new("save-connection")
                            .main(cx)
                            .label(words.get(Text::Save))
                            .disabled(!is_open)
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    ),
            )
    }

    fn relays(
        &self,
        kept: &str,
        chosen: &str,
        is_open: bool,
        words: &Words,
        cx: &Context<Self>,
    ) -> AnyElement {
        let services = self.desktop.read(cx).state().relays.iter();
        let mut choices: Vec<_> = services.map(|service| service.address.clone()).collect();
        if !kept.is_empty() && !choices.iter().any(|address| address == kept) {
            choices.insert(0, kept.to_owned());
        }
        let shown = shown_address(chosen).to_owned();
        let label = format!("{}: {shown}", words.get(Text::RelayMethod));
        let (view, chosen) = (cx.entity().downgrade(), chosen.to_owned());
        let menu = move |_: &mut Window, _: &mut App| {
            choices.iter().fold(Menu::new(), |menu, address| {
                let (view, picked) = (view.clone(), address.clone());
                let choice = Choice::new(shown_address(address).to_owned());
                menu.choice(choice.checked(*address == chosen).on_choose(move |_, cx| {
                    let _ = view.update(cx, |view, cx| view.choose(&picked, cx));
                }))
            })
        };
        pop_up_button("edited-relay", label, shown, !is_open, menu, cx)
    }

    fn choose(&mut self, relay: &str, cx: &mut Context<Self>) {
        if let Fields::Relay { chosen, .. } = &mut self.fields {
            relay.clone_into(chosen);
            self.is_changed = true;
            cx.notify();
        }
    }

    fn set_up(&self, editing: &EditingConnection, words: &Words, cx: &App) -> Option<Button> {
        let Fields::Relay { chosen, .. } = &self.fields else {
            return None;
        };
        let (host, relay) = (editing.host.clone(), chosen.clone());
        let color = theme::color(Token::AccentText, cx);
        let button = text_button("set-host-on-relay", color, cx);
        let button = button.label(words.get(Text::SetUpOnThisHost));
        Some(button.on_click(move |_, _, cx| {
            app::apply_later(Action::CancelEditing, cx);
            app::apply_later(Action::LeaveHostPage, cx);
            act(RelayAct::Show(relay.clone()), cx);
            act(RelayAct::LetUse(Some(host.clone())), cx);
        }))
    }

    fn outcome(&self, editing: &EditingConnection, words: &Words, cx: &App) -> Div {
        let shown = v_flex().w_full().gap(layout::GAP);
        let why = match &editing.step {
            EditingStep::Filling => return shown.child(note(words.get(Text::SaveTestsFirst), cx)),
            EditingStep::NotChanged(why) => *why,
            _ => {
                let text = words.get(match &self.fields {
                    Fields::Relay { .. } => Text::TestingRelay,
                    Fields::Https { .. } | Fields::Ssh { .. } => Text::TestingNewAddress,
                });
                return shown.child(
                    labelled("testing-connection", Role::Status, text.into())
                        .flex()
                        .items_center()
                        .gap(layout::GAP)
                        .child(
                            Spinner::new()
                                .small()
                                .color(theme::color(Token::AccentText, cx)),
                        )
                        .child(text),
                );
            }
        };
        let (title, next) = match self.explain(why, words) {
            Told::Hint(hint) => return shown.child(warning(words.get(hint), cx)),
            Told::Failed(title, next) => (title, next),
        };
        let after_all = match &self.fields {
            Fields::Https { .. } => Some(Text::SavedAnywayHttps),
            Fields::Ssh { .. } => Some(Text::SavedAnywaySsh),
            Fields::Relay { .. } => None,
        };
        let has_changed = matches!(
            why,
            WhyNotChanged::NowOnAnotherRelay
                | WhyNotChanged::RelayNotReady(NotOnRelay::OldMayHaveStopped)
        );
        let is_not_on_it = matches!(
            why,
            WhyNotChanged::NotOnThatRelay | WhyNotChanged::NowOnAnotherRelay
        );
        let told = match has_changed {
            true => next,
            false => words.get(Text::NothingChanged).replace("{next}", &next),
        };
        shown
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap(layout::GAP)
                    .child(trouble_mark(cx).mt(layout::TIGHT_GAP))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(warning(words.get(title), cx)),
                            )
                            .child(note(&told, cx)),
                    ),
            )
            .when(editing.left_on_host, |shown| {
                shown.child(note(words.get(Text::ThisComputerMayRemain), cx))
            })
            .when(is_not_on_it, |shown| {
                shown.children(self.set_up(editing, words, cx))
            })
            .when(self.may_save_anyway(editing), |shown| {
                shown.children(after_all.map(|told| note(words.get(told), cx)))
            })
    }

    fn explain(&self, why: WhyNotChanged, words: &Words) -> Told {
        let failure = match why {
            WhyNotChanged::NotAnAddress => {
                return Told::Hint(match &self.fields {
                    Fields::Https { .. } => Text::NotAnAddress,
                    Fields::Ssh { .. } => Text::CheckSshFields,
                    Fields::Relay { .. } => Text::ChooseRelayFirst,
                });
            }
            WhyNotChanged::NeedsCode => return Told::Hint(Text::NeedsCode),
            WhyNotChanged::AlreadyUsed => return Told::Hint(Text::AlreadyUsed),
            WhyNotChanged::AnotherHost => {
                let next = words.get(Text::AnotherHostNext);
                return Told::Failed(Text::DifferentHost, next.into());
            }
            WhyNotChanged::CannotTell => {
                let next = words.get(Text::CannotTellSameHostNext);
                return Told::Failed(Text::CannotTellSameHost, next.into());
            }
            WhyNotChanged::NotOnThatRelay => {
                let next = words.get(Text::NotOnThatRelayNext);
                return Told::Failed(Text::NotOnThatRelay, next.into());
            }
            WhyNotChanged::NowOnAnotherRelay => {
                let next = words.get(Text::NowOnAnotherRelayNext);
                return Told::Failed(Text::NowOnAnotherRelay, next.into());
            }
            WhyNotChanged::RelayNotReady(why) => {
                let next = words.get(match why {
                    NotOnRelay::ReadOnly => Text::WhyReadOnly,
                    NotOnRelay::ThroughRelay => Text::ConnectFirstNext,
                    NotOnRelay::OldMayHaveStopped => Text::OldRelayMayNotWorkNext,
                    NotOnRelay::Unsettled => Text::TryOnceMore,
                });
                return Told::Failed(Text::MethodNotChanged, next.into());
            }
            WhyNotChanged::Failed(PairingFailure::HostOffline)
                if matches!(self.fields, Fields::Relay { .. }) =>
            {
                let next = words.get(Text::ConnectFirstNext);
                return Told::Failed(Text::MethodNotChanged, next.into());
            }
            WhyNotChanged::Failed(failure) => failure,
        };
        let (title, next) = explain(failure);
        let next = match next {
            Next::Say(text) => words.get(text).to_owned(),
            Next::Run(text, command) => running(text, command, words),
        };
        Told::Failed(title, next)
    }
}

enum Told {
    Hint(Text),
    Failed(Text, String),
}

enum Next {
    Say(Text),
    Run(Text, &'static str),
}

fn running(text: Text, command: &str, words: &Words) -> String {
    words.get(text).replace("{command}", command)
}

fn explain(failure: PairingFailure) -> (Text, Next) {
    use Next::{Run, Say};
    use PairingFailure::*;
    match failure {
        LinkNotAccepted | CodeNotAccepted => (Text::CodeNotAccepted, Run(Text::GetNewCode, PAIR)),
        Denied => (Text::PairingDenied, Run(Text::GetNewCode, PAIR)),
        NoApprover => (Text::NoApprover, Run(Text::GetNewCode, PAIR)),
        DifferentHost | StoppedHalfway | HostNotTrusted => {
            (Text::HostNotTrusted, Say(Text::CheckNetwork))
        }
        HostTooOld => (Text::HostTooOld, Run(Text::RunThenTryAgain, UPDATE)),
        HostNotRunning => (Text::HostNotRunning, Run(Text::RunThenTryAgain, START)),
        HostNotInstalled => (Text::NoHostService, Say(Text::NoHostServiceNext)),
        HostOffline | HostUnreachable => (Text::CannotReachAddress, Say(Text::CheckAddress)),
        AddressNotListed => (Text::AddressNotListed, Say(Text::CheckAddress)),
        TooManyDevices => (Text::TooManyDevices, Say(Text::BusyHereNext)),
        HostBusy => (Text::HostBusy, Say(Text::BusyHereNext)),
        Ssh(SshTrouble::Unreachable) => (Text::CannotReachAddress, Say(Text::SshUnreachableNext)),
        Ssh(trouble) => {
            let (title, next) = add_ssh::explain(trouble);
            (title, Say(next))
        }
        NoSecureStorage => (Text::NoSecureStorage, Say(Text::NoSecureStorageNext)),
        NotSaved { .. } => (Text::MethodNotChanged, Say(Text::NotSavedHereNext)),
        RelayUnreachable | RelayBusy | Unknown => (Text::MethodNotChanged, Say(Text::TryOnceMore)),
    }
}

fn cancel(words: &Words, cx: &App) -> Button {
    Button::new("cancel-editing")
        .plain(cx)
        .label(words.get(Text::Cancel))
        .on_click(|_, _, cx| app::apply_later(Action::CancelEditing, cx))
}

impl Render for EditConnection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = Words(self.desktop.read(cx).state().language);
        let answers = || Answers {
            confirm: Action::ConfirmWhileEditing,
            cancel: cancel(&words, cx),
        };
        let shown = self.editing(cx).map(|editing| match &editing.step {
            EditingStep::ConfirmHostKey(key) => add_ssh::confirm(key, answers(), &words, cx),
            EditingStep::ConfirmFingerprint {
                address,
                fingerprint,
            } => confirm_fingerprint(address, fingerprint, answers(), &words, cx),
            EditingStep::WaitingForApproval(code) => {
                verification(code, cancel(&words, cx), true, &words, cx)
            }
            EditingStep::Filling
            | EditingStep::Testing
            | EditingStep::Saving
            | EditingStep::NotChanged(_) => self.form(editing, &words, cx),
        });
        div()
            .id("edit-connection")
            .track_focus(&self.page_focus)
            .w_full()
            .pt(layout::TAG_GAP)
            .text_size(layout::BODY_TEXT)
            .children(shown)
    }
}
