use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, FontWeight, Role, SharedString,
    Subscription, Window, div,
};
use purrdr_desktop_core::{
    Action, AddingHost, AddingWay, ConnectionKind, Content, Desktop, FirstStep, Host, HostId,
    HostStatus, HostTrouble, LinkProblem, PairingFailure, PairingLink, SshTrouble, StartHere,
    State, Text, Token, Typed, VerificationCode,
};

use crate::add_ssh::{self, AddSsh};
use crate::controls::{ButtonLook as _, outlined};
use crate::enter_address::{EnterAddress, confirm_fingerprint, other_ways};
use crate::fingerprint::Answers;
use crate::host_status::{about_herdr, method};
use crate::parts::{
    Command, HTTPS_STATUS, PAIR, START, UPDATE, Words, continue_button, heading, labelled, note,
    notices, paragraph, paw, try_again, warning,
};
use crate::system::habits;
use crate::{
    app, ask_about_notifications, first_steps, install_host, join_by_link, layout, theme,
    this_computer,
};

enum Field {
    Link,
    Name(HostId),
}

struct Typing {
    field: Field,
    input: Entity<InputState>,
    _pressed_enter: Subscription,
}

pub struct AddHost {
    desktop: Entity<Desktop>,
    typing: Option<Typing>,
    address: Option<Entity<EnterAddress>>,
    ssh: Option<Entity<AddSsh>>,
    in_front: bool,
    joins_by_link: bool,
    waits_for_a_tool: bool,
    chooses_tool_on: Option<HostId>,
    question: FocusHandle,
    focus: FocusHandle,
}

impl AddHost {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.prepare_field(window, cx);
            this.goes_on_when_ready(cx);
            this.keep_choosing(cx);
            cx.notify();
        })
        .detach();
        cx.on_focus_lost(window, Self::keep_focus).detach();
        let mut this = Self {
            focus: cx.focus_handle(),
            desktop,
            typing: None,
            address: None,
            ssh: None,
            in_front: false,
            joins_by_link: false,
            waits_for_a_tool: false,
            chooses_tool_on: None,
            question: cx.focus_handle(),
        };
        this.prepare_field(window, cx);
        this
    }

    fn keep_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = window.focus_lost_restore_target(cx);
        if let Some(target) = target.filter(|target| self.focus.contains(target, window)) {
            window.focus(&target, cx);
            window.defer(cx, |window, _| window.refresh());
        }
    }

    fn goes_on_when_ready(&mut self, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let added = match &state.adding_host {
            Some(AddingHost::Added(host)) => state.first_step(host),
            _ => {
                self.waits_for_a_tool = false;
                return;
            }
        };
        let Some(here) = added else { return };
        let waits = here.step != FirstStep::Start;
        if std::mem::replace(&mut self.waits_for_a_tool, waits) && !waits {
            self.go_on(cx);
        }
    }

    fn keep_choosing(&mut self, cx: &App) {
        let here = while_list_is_empty(self.desktop.read(cx).state());
        let chooses = here.filter(|here| matches!(here.step, FirstStep::Choose(_)));
        let host = chooses.map(|here| &here.host.id);
        self.chooses_tool_on.take_if(|on| Some(&*on) != host);
    }

    pub fn question(&self) -> &FocusHandle {
        &self.question
    }

    fn prepare_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let in_front = matches!(state.content(), Content::Guide(_));
        let was_in_front = std::mem::replace(&mut self.in_front, in_front);
        let came_back = in_front && !was_in_front;
        let step = state.adding_host.clone();
        let joins_by_link = in_front && matches!(step, Some(AddingHost::JoinByLink(_)));
        if joins_by_link && !std::mem::replace(&mut self.joins_by_link, joins_by_link) {
            window.focus(&self.focus, cx);
        }
        self.joins_by_link = joins_by_link;
        self.prepare_address(step.as_ref(), came_back, window, cx);
        self.prepare_ssh(step.as_ref(), came_back, window, cx);
        let state = self.desktop.read(cx).state();
        let (field, value) = match &state.adding_host {
            Some(AddingHost::PasteLink { .. }) => {
                if let Some(Typing {
                    field: Field::Link,
                    input,
                    ..
                }) = &self.typing
                {
                    let placeholder = words.get(Text::PasteLink);
                    input.update(cx, |input, cx| {
                        input.set_placeholder(placeholder, window, cx);
                        if came_back {
                            input.focus(window, cx);
                        }
                    });
                    return;
                }
                (Field::Link, String::new())
            }
            Some(AddingHost::Added(host)) => {
                if matches!(&self.typing, Some(Typing { field: Field::Name(named), .. }) if named == host)
                {
                    return;
                }
                let name = state.hosts.iter().find(|kept| kept.id == *host);
                let name = name.map(|host| host.name.clone()).unwrap_or_default();
                (Field::Name(host.clone()), name)
            }
            _ => {
                self.typing = None;
                return;
            }
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(match field {
                    Field::Link => words.get(Text::PasteLink),
                    Field::Name(_) => words.get(Text::HostName),
                })
                .default_value(value)
        });
        if in_front {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        let pressed_enter = cx.subscribe(&input, |this, _, event, cx| match event {
            InputEvent::PressEnter { .. } => this.go_on(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        self.typing = Some(Typing {
            field,
            input,
            _pressed_enter: pressed_enter,
        });
    }

    fn prepare_address(
        &mut self,
        step: Option<&AddingHost>,
        came_back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !EnterAddress::is_needed(step) {
            self.address = None;
            return;
        }
        let desktop = self.desktop.clone();
        let address = self
            .address
            .get_or_insert_with(|| cx.new(|cx| EnterAddress::new(desktop, window, cx)));
        address.update(cx, |address, cx| {
            address.follow(step, came_back, window, cx);
        });
    }

    fn prepare_ssh(
        &mut self,
        step: Option<&AddingHost>,
        came_back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !AddSsh::is_needed(step) {
            self.ssh = None;
            return;
        }
        let desktop = self.desktop.clone();
        let ssh = self
            .ssh
            .get_or_insert_with(|| cx.new(|cx| AddSsh::new(desktop, window, cx)));
        ssh.update(cx, |ssh, cx| ssh.follow(step, came_back, window, cx));
    }

    fn go_on(&self, cx: &mut Context<Self>) {
        let Some(typing) = &self.typing else {
            return;
        };
        let typed = typing.input.read(cx).value();
        match typing.field {
            Field::Link if typed.trim().is_empty() => {}
            Field::Link => app::apply_later(Action::PairHost(Typed::new(typed)), cx),
            Field::Name(_) => app::apply_later(
                Action::FinishAddingHost {
                    name: typed.to_string(),
                },
                cx,
            ),
        }
    }

    fn field(&self, id: &'static str, label: &'static str) -> impl IntoElement + use<> {
        div().w_full().children(
            self.typing
                .as_ref()
                .map(|typing| Input::new(&typing.input).id(id).aria_label(label)),
        )
    }

    fn link_field(&self, words: &Words) -> impl IntoElement + use<> {
        div().w_full().children(self.typing.as_ref().map(|typing| {
            let input = typing.input.clone();
            Input::new(&typing.input)
                .id("pairing-link")
                .aria_label(words.get(Text::PasteLink))
                .on_paste(move |pasted, window, cx| {
                    let link = pasted.text().map(|text| PairingLink::found_in(&text));
                    let Some(Ok(link)) = link else {
                        return false;
                    };
                    let link = link.as_str().to_owned();
                    input.update(cx, |input, cx| input.set_value(link, window, cx));
                    cx.notify(input.entity_id());
                    true
                })
        }))
    }

    fn start(
        &self,
        state: &State,
        problem: Option<LinkProblem>,
        words: &Words,
        cx: &Context<Self>,
    ) -> Div {
        let empty = self
            .typing
            .as_ref()
            .is_none_or(|typing| typing.input.read(cx).value().trim().is_empty());
        page()
            .items_start()
            .map(|page| match adding_to(state) {
                Some(name) => page
                    .child(heading(
                        &words.about(Text::AddConnectionTo, name),
                        layout::WELCOME_TEXT,
                    ))
                    .child(note(&words.about(Text::HowAddingWorks, name), cx)),
                None => page.child(heading(words.get(Text::AddHost), layout::WELCOME_TEXT)),
            })
            .children(this_computer::card(state, words, cx))
            .child(step(
                "1",
                words.get(Text::RunOnHost),
                v_flex()
                    .gap(layout::GAP)
                    .child(Command::new("pair-command", PAIR, words))
                    .child(note(words.get(Text::OlderHost), cx)),
                cx,
            ))
            .child(step(
                "2",
                &words.copying(Text::PasteTheLink, cx),
                self.link_field(words),
                cx,
            ))
            .children(problem.map(|problem| {
                let text = match problem {
                    LinkProblem::NotALink => Text::NotALink,
                    LinkProblem::SeveralLinks => Text::SeveralLinks,
                };
                warning(&words.copying(text, cx), cx)
            }))
            .child(note(words.get(Text::KeepHostScreenOpen), cx))
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(layout::GAP)
                    .child(cancel(words, cx))
                    .child(
                        continue_button("pair-host", empty, words, cx)
                            .on_click(cx.listener(|this, _, _, cx| this.go_on(cx))),
                    ),
            )
            .child(other_ways(words, cx))
    }

    fn added(&self, state: &State, host: &HostId, words: &Words, cx: &Context<Self>) -> Div {
        let here = state.first_step(host);
        let here = here.as_ref();
        let next = here.map(|here| first_steps::after_adding(here, words, cx));
        let next = next.unwrap_or_default();
        let is_ready = next.is_empty();
        let another = adding_to(state);
        let another = another.map(|name| note(&words.about(Text::AddedAsAnotherHost, name), cx));
        let to_pair = here.and_then(|here| Some((here, first_steps::to_pair(here)?)));
        let shown = match to_pair {
            Some((here, known)) => {
                let name = &known.tool.name;
                let told = words.about(Text::PairBeforeChats, name);
                let told = told.replace("{host}", &here.host.name);
                page()
                    .child(heading(
                        &words.about(Text::PairTool, name),
                        layout::WELCOME_TEXT,
                    ))
                    .children(another)
                    .child(note(&told, cx))
            }
            None => page()
                .child(outcome(cx))
                .child(heading(words.get(Text::HostAdded), layout::WELCOME_TEXT))
                .children(another)
                .child(
                    v_flex()
                        .w_full()
                        .gap(layout::GAP)
                        .child(note(words.get(Text::HostName), cx))
                        .child(self.field("host-name", words.get(Text::HostName))),
                ),
        };
        shown.children(next).child(match is_ready {
            true => Button::new("show-chats")
                .main(cx)
                .label(words.get(Text::ShowChats))
                .on_click(cx.listener(|this, _, _, cx| this.go_on(cx))),
            false => Button::new("set-up-later")
                .plain(cx)
                .label(words.get(Text::SetUpLater))
                .on_click(cx.listener(|this, _, _, cx| this.go_on(cx))),
        })
    }
}

fn while_list_is_empty(state: &State) -> Option<StartHere<'_>> {
    let is_empty = matches!(
        state.content(),
        Content::Waiting(_) | Content::NothingSelected
    );
    if !is_empty || state.closed_workspace().is_some() || state.is_chat_gone() {
        return None;
    }
    state.start_here().or_else(|| state.what_needs_you())
}

pub fn tells_next_step_of(host: &Host, state: &State) -> bool {
    let herdr = host.herdr_status();
    if state.has_chats_shown() || herdr == HostStatus::Troubled(HostTrouble::HerdrFailed) {
        return false;
    }
    let here = match state.content() {
        Content::Guide(AddingHost::Added(added)) => state.first_step(added),
        _ => while_list_is_empty(state),
    };
    here.filter(|here| here.host.id == host.id)
        .is_some_and(|here| match here.step {
            FirstStep::Start => false,
            FirstStep::Choose(ref tools) => {
                herdr == HostStatus::Troubled(HostTrouble::HerdrMissing)
                    && tools.iter().any(|known| !known.tool.is_herdr())
            }
            FirstStep::SetUp(_) => host.no_tool_works(),
        })
}

impl Render for AddHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let page = match state.content() {
            Content::Waiting(_) | Content::NothingSelected
                if let Some(here) = while_list_is_empty(state) =>
            {
                match &here.step {
                    FirstStep::Choose(tools)
                        if self.chooses_tool_on.as_ref() == Some(&here.host.id) =>
                    {
                        let back = cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.chooses_tool_on = None;
                            cx.notify();
                        });
                        first_steps::choose_tool(here.host, tools, back, &words, cx)
                    }
                    _ => {
                        let host = here.host.id.clone();
                        let choose = cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.chooses_tool_on = Some(host.clone());
                            cx.notify();
                        });
                        first_steps::empty_list(&here, choose, &words, cx)
                    }
                }
            }
            Content::NoHost => welcome(&words, cx),
            Content::AskAboutNotifications => page().child(ask_about_notifications::question(
                state,
                &self.question,
                &words,
                cx,
            )),
            Content::Waiting(host) => waiting_for(host, &words, cx),
            Content::NothingSelected if let Some(name) = state.closed_workspace() => {
                workspace_closed(name, &words, cx)
            }
            Content::NothingSelected if state.is_chat_gone() => page()
                .max_w(layout::EMPTY_PAGE_WIDTH)
                .text_center()
                .child(heading(words.get(Text::ChatIsGone), layout::TITLE_TEXT))
                .child(note(words.get(Text::ChatIsGoneHelp), cx)),
            Content::NothingSelected
            | Content::Chat(_)
            | Content::NewChat(_)
            | Content::NewInSource(_)
            | Content::Layout(_)
            | Content::Terminal(_) => hint(Text::ChooseAChat, &words, cx),
            Content::Guide(step) => match step {
                AddingHost::PasteLink { problem } => self.start(state, *problem, &words, cx),
                AddingHost::Connecting(way) => {
                    let text = match way {
                        AddingWay::ThisComputer => Text::AddingThisComputer,
                        AddingWay::Link | AddingWay::Address | AddingWay::Ssh => {
                            Text::ConnectingToHost
                        }
                    };
                    waiting(text, *way, &words, cx)
                }
                AddingHost::JoinByLink(host) => join_by_link::page(host, &words, cx),
                AddingHost::EnterAddress { .. } => page().children(self.address.clone()),
                AddingHost::ConfirmFingerprint {
                    address,
                    fingerprint,
                } => {
                    let answers = Answers::while_adding(Action::ConfirmFingerprint, &words, cx);
                    confirm_fingerprint(address, fingerprint, answers, &words, cx)
                }
                AddingHost::EnterSshDestination { .. } => page().children(self.ssh.clone()),
                AddingHost::ConfirmHostKey(key) => {
                    let answers = Answers::while_adding(Action::ConfirmHostKey, &words, cx);
                    add_ssh::confirm(key, answers, &words, cx)
                }
                AddingHost::RelayOffered { reason } => relay_offered(*reason, &words, cx),
                AddingHost::WaitingForApproval(code) => {
                    verification(code, cancel(&words, cx), false, &words, cx)
                }
                AddingHost::SameHost { host, kind } => same_host(state, host, *kind, &words, cx),
                AddingHost::SettingUp(setup) => install_host::shown(setup, &words, cx),
                AddingHost::Saving(way) => waiting(Text::SavingHost, *way, &words, cx),
                AddingHost::Added(host) => self.added(state, host, &words, cx),
                AddingHost::MethodAdded(host) => {
                    let name = host_name(state, host);
                    let note = words.about(Text::ConnectionAddedNote, name);
                    done(state, Text::ConnectionAdded, &note, &words, cx)
                }
                AddingHost::AlreadyHere(_) => {
                    let note = words.get(Text::SignInUpdated);
                    done(state, Text::HostAlreadyHere, note, &words, cx)
                }
                AddingHost::Failed {
                    way: AddingWay::ThisComputer,
                    failure,
                    left_on_host,
                } => this_computer::failed(*failure, *left_on_host, &words, cx),
                AddingHost::Failed {
                    way: AddingWay::Ssh,
                    failure,
                    left_on_host,
                } => add_ssh::failed(*failure, *left_on_host, &words, cx),
                AddingHost::Failed {
                    way,
                    failure,
                    left_on_host,
                } => failed(*way, *failure, *left_on_host, &words, cx),
            },
        };
        let notices = notices(state, &words, cx);
        v_flex()
            .id("content")
            .track_focus(&self.focus)
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .size_full()
            .overflow_y_scroll()
            .bg(cx.theme().background)
            .px(layout::PAGE_INSET)
            .pt(habits(cx).title_bar_height)
            .pb(layout::PAGE_INSET)
            .gap(layout::GUIDE_GAP)
            .items_center()
            .child(page.my_auto())
            .children(
                notices
                    .into_iter()
                    .map(|notice| notice.max_w(layout::GUIDE_WIDTH)),
            )
    }
}

pub fn page() -> Div {
    v_flex()
        .w_full()
        .max_w(layout::GUIDE_WIDTH)
        .flex_none()
        .items_center()
        .gap(layout::GUIDE_GAP)
}

fn hint(text: Text, words: &Words, cx: &App) -> Div {
    page()
        .max_w(layout::EMPTY_PAGE_WIDTH)
        .text_center()
        .child(note(words.get(text), cx))
}

fn workspace_closed(name: &str, words: &Words, cx: &App) -> Div {
    let title = words.about(Text::ClosedWorkspace, name);
    page()
        .max_w(layout::EMPTY_PAGE_WIDTH)
        .text_center()
        .child(heading(&title, layout::TITLE_TEXT))
        .child(note(words.get(Text::ChooseOnTheLeft), cx))
}

pub fn waiting_for(host: &Host, words: &Words, cx: &App) -> Div {
    let told = about_herdr(host);
    let text = match host.herdr_status() {
        HostStatus::Connecting | HostStatus::Connected => Text::LoadingChats,
        _ => told.help,
    };
    let text = SharedString::from(words.get(text));
    page()
        .max_w(layout::EMPTY_PAGE_WIDTH)
        .text_center()
        .child(
            labelled("waiting-for-host", Role::Label, text.clone())
                .text_size(layout::BODY_TEXT)
                .text_color(cx.theme().muted_foreground)
                .child(text),
        )
        .when(told.can_retry, |page| {
            page.child(try_again("try-waited-host", host, words, cx))
        })
}

fn welcome(words: &Words, cx: &App) -> Div {
    page()
        .max_w(layout::EMPTY_PAGE_WIDTH)
        .text_center()
        .child(paw(layout::WELCOME_PAW))
        .child(heading(words.get(Text::NoHosts), layout::WELCOME_TEXT))
        .child(note(words.get(Text::WhyAddAHost), cx))
        .child(
            Button::new("add-host")
                .main(cx)
                .label(words.asking(Text::AddHostEllipsis, cx))
                .on_click(|_, _, cx| app::apply_later(Action::AddHost, cx)),
        )
}

fn done(state: &State, title: Text, told: &str, words: &Words, cx: &App) -> Div {
    let (id, next) = match adding_to(state) {
        Some(_) => ("back-to-connections", Text::BackToConnections),
        None => ("show-chats", Text::ShowChats),
    };
    page()
        .text_center()
        .child(outcome(cx))
        .child(heading(words.get(title), layout::WELCOME_TEXT))
        .child(note(told, cx))
        .child(
            Button::new(id)
                .main(cx)
                .label(words.get(next))
                .on_click(|_, _, cx| {
                    let name = String::new();
                    app::leave_guide(Action::FinishAddingHost { name }, cx);
                }),
        )
}

fn outcome(cx: &App) -> Icon {
    Icon::new(IconName::Check)
        .size(layout::OUTCOME_ICON)
        .text_color(theme::color(Token::AccentText, cx))
}

fn adding_to(state: &State) -> Option<&str> {
    let host = state.adding_connection_to.as_ref()?;
    Some(host_name(state, host))
}

fn host_name<'a>(state: &'a State, host: &HostId) -> &'a str {
    let host = state.hosts.iter().find(|kept| kept.id == *host);
    host.map(|host| host.name.as_str()).unwrap_or_default()
}

fn same_host(state: &State, host: &HostId, kind: ConnectionKind, words: &Words, cx: &App) -> Div {
    let question = words
        .about(Text::AskToAddMethod, host_name(state, host))
        .replace("{method}", method(kind, words));
    page()
        .text_center()
        .child(heading(
            words.get(Text::HostAlreadyHere),
            layout::WELCOME_TEXT,
        ))
        .child(note(&question, cx))
        .child(
            h_flex().gap(layout::GAP).child(cancel(words, cx)).child(
                Button::new("add-connection-method")
                    .main(cx)
                    .label(words.get(Text::AddAsConnection))
                    .on_click(|_, _, cx| app::apply_later(Action::AddAsConnectionMethod, cx)),
            ),
        )
}

fn waiting(text: Text, way: AddingWay, words: &Words, cx: &App) -> Div {
    page()
        .child(Spinner::new().color(cx.theme().muted_foreground))
        .child(heading(words.get(text), layout::WELCOME_TEXT))
        .when(
            matches!(way, AddingWay::Link | AddingWay::Address),
            |page| page.child(note(words.get(Text::KeepHostScreenOpen), cx)),
        )
        .child(cancel(words, cx))
}

fn relay_offered(reason: PairingFailure, words: &Words, cx: &App) -> Div {
    let reason = match reason {
        PairingFailure::HostNotTrusted | PairingFailure::DifferentHost => Text::DirectNotConfirmed,
        PairingFailure::HostNotRunning => Text::DirectNotRunning,
        _ => Text::DirectUnreachable,
    };
    page()
        .text_center()
        .child(heading(
            words.get(Text::CannotConnectDirectly),
            layout::WELCOME_TEXT,
        ))
        .child(note(words.get(reason), cx))
        .child(note(words.get(Text::AskToUseRelay), cx))
        .child(
            h_flex().gap(layout::GAP).child(cancel(words, cx)).child(
                Button::new("use-relay")
                    .main(cx)
                    .label(words.get(Text::UseRelay))
                    .on_click(|_, _, cx| app::apply_later(Action::UseRelay, cx)),
            ),
        )
}

pub fn verification(
    code: &VerificationCode,
    cancel: Button,
    is_in_dialog: bool,
    words: &Words,
    cx: &App,
) -> Div {
    let digits: Vec<char> = code.digits().chars().collect();
    let half = digits.len() / 2;
    let boxes = |digits: &[char]| {
        h_flex()
            .gap(layout::GAP)
            .children(digits.iter().map(|digit| {
                h_flex()
                    .justify_center()
                    .w(layout::DIGIT_WIDTH)
                    .h(layout::DIGIT_HEIGHT)
                    .rounded(habits(cx).card_radius)
                    .bg(cx.theme().secondary)
                    .when(is_in_dialog, |digit| outlined(digit, cx))
                    .text_size(layout::DIGIT_TEXT)
                    .font_weight(FontWeight::BOLD)
                    .child(digit.to_string())
            }))
    };
    page()
        .text_center()
        .child(heading(
            words.get(Text::EnterCodeOnHost),
            layout::WELCOME_TEXT,
        ))
        .child(
            labelled(
                "verification-code",
                Role::Label,
                format!("{}: {}", words.get(Text::VerificationCode), code.digits()).into(),
            )
            .flex()
            .gap(layout::DIGIT_GROUP_GAP)
            .child(boxes(&digits[..half]))
            .child(boxes(&digits[half..])),
        )
        .child(note(words.get(Text::WhereToEnterCode), cx))
        .child(cancel)
}

fn failed(
    way: AddingWay,
    failure: PairingFailure,
    left_on_host: bool,
    words: &Words,
    cx: &App,
) -> Div {
    let command_line = match failure {
        PairingFailure::NoSecureStorage => None,
        PairingFailure::HostTooOld => Some(UPDATE),
        PairingFailure::HostNotRunning => Some(START),
        PairingFailure::AddressNotListed => Some(HTTPS_STATUS),
        _ => Some(PAIR),
    };
    let next = Button::new("paste-new-link")
        .label(words.get(match failure {
            PairingFailure::NoSecureStorage => Text::PasteLink,
            _ => Text::PasteNewLink,
        }))
        .on_click(|_, _, cx| app::apply_later(Action::PasteAnotherLink, cx));
    let next = match way {
        AddingWay::Address => Button::new("enter-again")
            .label(words.get(Text::EnterAgain))
            .on_click(|_, _, cx| app::apply_later(Action::EnterAddress, cx)),
        _ => next,
    };
    let told = match (way, failure) {
        (AddingWay::Address, PairingFailure::HostUnreachable) => {
            (Text::HostUnreachable, Text::AddressUnreachableNext)
        }
        _ => explain(failure),
    };
    failure_page(failure, left_on_host, told, command_line, next, words, cx)
}

pub fn failure_page(
    failure: PairingFailure,
    left_on_host: bool,
    (title, next): (Text, Text),
    command_line: Option<&'static str>,
    go_on: Button,
    words: &Words,
    cx: &App,
) -> Div {
    let is_a_warning = matches!(failure, PairingFailure::Ssh(SshTrouble::HostKeyChanged));
    let go_on = if is_a_warning {
        go_on.plain(cx)
    } else {
        go_on.main(cx)
    };
    page()
        .text_center()
        .child(
            Icon::new(IconName::TriangleAlert)
                .size(layout::OUTCOME_ICON)
                .text_color(cx.theme().danger),
        )
        .child(heading(words.get(title), layout::WELCOME_TEXT))
        .child(note(words.get(next), cx))
        .when(left_on_host, |page| {
            page.child(note(words.get(Text::ThisComputerMayRemain), cx))
        })
        .children(command_line.map(|line| Command::new("failed-command", line, words)))
        .child(
            h_flex()
                .gap(layout::GAP)
                .child(cancel(words, cx))
                .child(go_on),
        )
}

fn explain(failure: PairingFailure) -> (Text, Text) {
    use PairingFailure::*;
    match failure {
        LinkNotAccepted => (Text::LinkNotAccepted, Text::LinkNotAcceptedNext),
        CodeNotAccepted => (Text::CodeNotAccepted, Text::CodeNotAcceptedNext),
        Denied => (Text::PairingDenied, Text::PairingDeniedNext),
        NoApprover => (Text::NoApprover, Text::NoApproverNext),
        DifferentHost => (Text::DifferentHost, Text::DifferentHostNext),
        StoppedHalfway => (Text::HostNotTrusted, Text::StoppedHalfwayNext),
        HostTooOld => (Text::HostTooOld, Text::HostTooOldNext),
        HostOffline => (Text::HostOffline, Text::HostOfflineNext),
        HostNotRunning => (Text::HostNotRunning, Text::HostNotRunningNext),
        HostUnreachable => (Text::HostUnreachable, Text::HostUnreachableNext),
        HostNotTrusted => (Text::HostNotTrusted, Text::HostNotTrustedNext),
        AddressNotListed => (Text::AddressNotListed, Text::AddressNotListedNext),
        RelayUnreachable => (Text::RelayUnreachable, Text::RelayUnreachableNext),
        RelayBusy => (Text::RelayBusy, Text::RelayBusyNext),
        TooManyDevices => (Text::TooManyDevices, Text::TooManyDevicesNext),
        HostBusy => (Text::HostBusy, Text::HostBusyNext),
        NoSecureStorage => (Text::NoSecureStorage, Text::NoSecureStorageNext),
        NotSaved { .. } => (Text::HostNotSaved, Text::HostNotSavedNext),
        HostNotInstalled | Ssh(_) | Unknown => (Text::PairingFailed, Text::PairingFailedNext),
    }
}

pub fn step(number: &'static str, text: &str, control: impl IntoElement, cx: &App) -> AnyElement {
    h_flex()
        .w_full()
        .items_start()
        .gap(layout::WIDE_GAP)
        .child(
            h_flex()
                .flex_none()
                .justify_center()
                .size(layout::STEP_SIZE)
                .rounded_full()
                .bg(theme::color(Token::Accent, cx))
                .text_color(theme::color(Token::OnAccent, cx))
                .font_weight(FontWeight::SEMIBOLD)
                .child(number),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(layout::GAP)
                .child(paragraph(text))
                .child(control),
        )
        .into_any_element()
}

pub fn cancel(words: &Words, cx: &App) -> Button {
    Button::new("cancel-adding-host")
        .plain(cx)
        .label(words.get(Text::Cancel))
        .on_click(|_, _, cx| app::leave_guide(Action::CancelAddingHost, cx))
}
