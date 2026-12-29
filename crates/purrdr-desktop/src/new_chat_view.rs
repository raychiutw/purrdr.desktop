use std::sync::Arc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, Hsla, KeyContext, SharedString, Window, div,
};
use purrdr_desktop_core::{
    Action, Barrier, Blocked, Desktop, NewChat, NewChatAct, NewChatStage, NotStarted, Text, Token,
    Typed,
};

use crate::add_host::page;
use crate::controls::ButtonLook as _;
use crate::keys::{NextField, PreviousField};
use crate::menu::{Choice, Menu, pop_up_button};
use crate::parts::{Command, UPDATE, Words, card, heading, note, small_note};
use crate::system::habits;
use crate::system_panels::Question;
use crate::{app, layout, theme};

const LEAST_LINES: usize = 3;
const MOST_LINES: usize = 8;

pub struct NewChatView {
    desktop: Entity<Desktop>,
    input: Entity<TextareaState>,
    message: Arc<str>,
    hint: &'static str,
    is_open: bool,
}

impl NewChatView {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(LEAST_LINES, MOST_LINES));
        cx.subscribe(&input, |_, _, event, cx| {
            if let InputEvent::PressEnter {
                secondary: true, ..
            } = event
            {
                tell(NewChatAct::Start, cx);
            }
        })
        .detach();
        cx.observe(&input, Self::typed).detach();
        cx.observe_in(&desktop, window, Self::changed).detach();
        let mut this = Self {
            desktop: desktop.clone(),
            input,
            message: Arc::default(),
            hint: "",
            is_open: false,
        };
        this.changed(desktop, window, cx);
        this
    }

    fn typed(&mut self, input: Entity<TextareaState>, cx: &mut Context<Self>) {
        let typed = input.read(cx).value();
        if self.is_open && *typed != *self.message {
            self.message = typed.as_ref().into();
            let written = NewChatAct::Write(Typed::new(typed.to_string()));
            app::apply(Action::OnNewChat(written), cx);
        }
    }

    fn changed(&mut self, desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) {
        let state = desktop.read(cx).state();
        let hint = Words(state.language).get(Text::FirstMessageHint);
        let message = state.new_chat().map(|new_chat| new_chat.message.clone());
        let was_open = std::mem::replace(&mut self.is_open, message.is_some());
        let message = message.unwrap_or_default();
        if std::mem::replace(&mut self.hint, hint) != hint {
            self.input
                .update(cx, |input, cx| input.set_placeholder(hint, window, cx));
        }
        if message != self.message {
            self.message = message.clone();
            self.input.update(cx, |input, cx| {
                input.set_value(SharedString::from(message), window, cx);
            });
        }
        if self.is_open && !was_open {
            self.input.update(cx, |input, cx| input.focus(window, cx));
        }
        cx.notify();
    }

    fn choices(new_chat: &NewChat, words: &Words, cx: &App) -> Div {
        let hosts = new_chat.hosts.iter().map(|host| Offer {
            name: host.name.clone(),
            detail: host
                .blocked
                .map(|blocked| words.get(why(blocked)).to_owned()),
            is_chosen: host.id == new_chat.host,
            is_away: matches!(host.blocked, Some(Blocked::Offline | Blocked::ChatClosed)),
            act: NewChatAct::ChooseHost(host.id.clone()),
        });
        let agents = new_chat.agents.iter().map(|agent| Offer {
            name: agent.name.clone(),
            detail: None,
            is_chosen: Some(&agent.kind) == new_chat.agent.as_ref(),
            is_away: false,
            act: NewChatAct::ChooseAgent(agent.kind.clone()),
        });
        let workspaces = new_chat.workspaces.iter().map(|workspace| Offer {
            name: workspace.name.clone(),
            detail: workspace.folder.clone(),
            is_chosen: Some(&workspace.id) == new_chat.workspace.as_ref(),
            is_away: false,
            act: NewChatAct::ChooseWorkspace(workspace.id.clone()),
        });
        let nothing = match new_chat.is_loading {
            true => Text::Loading,
            false => Text::NoneToChoose,
        };
        let nothing = words.get(nothing);
        let is_starting = new_chat.stage == NewChatStage::Starting;
        let can_choose = |any: bool| any && new_chat.can_edit();
        choice_card(cx)
            .child(choice_row(
                Picker {
                    id: "new-chat-host",
                    name: words.get(Text::Host),
                    told: None,
                    shown: new_chat.host_name(),
                    can_choose: !is_starting,
                    offers: hosts.collect(),
                },
                true,
                cx,
            ))
            .child(choice_row(
                Picker {
                    id: "new-chat-agent",
                    name: "Agent",
                    told: None,
                    shown: new_chat.agent_name().unwrap_or(nothing),
                    can_choose: can_choose(!new_chat.agents.is_empty()),
                    offers: agents.collect(),
                },
                false,
                cx,
            ))
            .child(choice_row(
                Picker {
                    id: "new-chat-workspace",
                    name: "Workspace",
                    told: Some(words.get(Text::OpensATab)),
                    shown: new_chat.workspace_name().unwrap_or(nothing),
                    can_choose: can_choose(!new_chat.workspaces.is_empty()),
                    offers: workspaces.collect(),
                },
                false,
                cx,
            ))
    }

    fn message(&self, new_chat: &NewChat, words: &Words, cx: &App) -> Div {
        let label = words.get(Text::FirstMessage);
        v_flex()
            .w_full()
            .gap(layout::GAP)
            .child(heading(label, layout::BODY_TEXT))
            .child(
                Textarea::new(&self.input)
                    .aria_label(label)
                    .disabled(!new_chat.can_edit())
                    .bg(cx.theme().background)
                    .rounded(habits(cx).card_radius),
            )
    }

    fn buttons(new_chat: &NewChat, words: &Words, cx: &App) -> Div {
        let is_starting = new_chat.stage == NewChatStage::Starting;
        let start = Button::new("start-chat").main(cx).map(|button| {
            if is_starting {
                let name = words.get(Text::StartingChat);
                button
                    .accessibility_label(name)
                    .child(
                        h_flex()
                            .gap(layout::GAP)
                            .child(Spinner::new().small())
                            .child(name),
                    )
                    .disabled(true)
            } else {
                button
                    .label(words.get(Text::StartChat))
                    .disabled(!new_chat.can_start())
            }
        });
        h_flex()
            .w_full()
            .justify_end()
            .gap(layout::GAP)
            .child(
                Button::new("leave-new-chat")
                    .plain(cx)
                    .label(words.get(Text::Cancel))
                    .disabled(new_chat.stage == NewChatStage::Starting)
                    .on_click(|_, _, cx| tell(NewChatAct::Leave, cx)),
            )
            .child(start.on_click(|_, _, cx| tell(NewChatAct::Start, cx)))
    }
}

impl Render for NewChatView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let mut context = KeyContext::default();
        context.add("NewChat");
        let page = state.new_chat().map(|new_chat| {
            page()
                .my_auto()
                .child(heading(words.get(Text::NewChat), layout::WELCOME_TEXT))
                .child(Self::choices(new_chat, &words, cx))
                .child(self.message(new_chat, &words, cx))
                .children(told(new_chat, &words, cx))
                .child(Self::buttons(new_chat, &words, cx))
        });
        v_flex()
            .id("new-chat")
            .key_context(context)
            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
            .on_action(|_: &PreviousField, window, cx| window.focus_prev(cx))
            .size_full()
            .overflow_y_scroll()
            .bg(cx.theme().background)
            .px(layout::PAGE_INSET)
            .pt(habits(cx).title_bar_height)
            .pb(layout::PAGE_INSET)
            .items_center()
            .children(page)
    }
}

pub fn ask_before_leaving(words: Words, window: &mut Window, cx: &mut App) {
    Question::new(
        words.get(Text::DiscardNewChat),
        words.get(Text::DiscardNewChatTold),
        words.get(Text::Discard),
    )
    .or(words.get(Text::KeepEditing))
    .destructive()
    .ask_either(window, cx, |is_yes, _, cx| match is_yes {
        true => app::open_to_write(Action::OnNewChat(NewChatAct::Abandon), cx),
        false => tell(NewChatAct::Stay, cx),
    });
}

fn tell(act: NewChatAct, cx: &mut App) {
    app::apply_later(Action::OnNewChat(act), cx);
}

struct Offer {
    name: String,
    detail: Option<String>,
    is_chosen: bool,
    is_away: bool,
    act: NewChatAct,
}

impl Offer {
    fn choice(&self) -> Choice {
        let act = self.act.clone();
        let choice = Choice::new(self.name.clone())
            .checked(self.is_chosen)
            .disabled(self.is_away)
            .on_choose(move |_, cx| tell(act.clone(), cx));
        match &self.detail {
            Some(detail) => choice.detail(detail.clone()),
            None => choice,
        }
    }
}

struct Picker<'a> {
    id: &'static str,
    name: &'static str,
    told: Option<&'static str>,
    shown: &'a str,
    can_choose: bool,
    offers: Vec<Offer>,
}

fn choice_card(cx: &App) -> Div {
    card(cx).flex().flex_col().py(layout::TIGHT_GAP)
}

fn choice_row(picker: Picker, is_first: bool, cx: &App) -> Div {
    let Picker {
        id,
        name,
        told,
        shown,
        can_choose,
        offers,
    } = picker;
    let menu = move |_: &mut Window, _: &mut App| {
        let menu = Menu::new();
        offers
            .iter()
            .fold(menu, |menu, offer| menu.choice(offer.choice()))
    };
    let label = format!("{name}: {shown}");
    let button = pop_up_button(id, label, shown.to_owned(), !can_choose, menu, cx);
    h_flex()
        .w_full()
        .min_h(layout::CHOICE_ROW_HEIGHT)
        .py(layout::GAP)
        .justify_between()
        .gap(layout::WIDE_GAP)
        .when(!is_first, |row| {
            row.border_t_1().border_color(cx.theme().border)
        })
        .child(
            v_flex()
                .min_w_0()
                .gap(layout::TIGHT_GAP)
                .child(name)
                .children(told.map(|told| small_note(told, cx))),
        )
        .child(button)
}

fn why(blocked: Blocked) -> Text {
    match blocked {
        Blocked::ReadOnly => Text::OnlyWatching,
        Blocked::HostTooOld => Text::NeedsUpdate,
        Blocked::Herdr => Text::HerdrNotReady,
        Blocked::Offline | Blocked::ChatClosed => Text::Offline,
    }
}

fn told(new_chat: &NewChat, words: &Words, cx: &App) -> Option<AnyElement> {
    let host = new_chat.host_name();
    let caution = theme::color(Token::StatusNeedsYou, cx);
    let failed = cx.theme().danger;
    match (new_chat.barrier, new_chat.stage) {
        (barrier, NewChatStage::Unsure) => {
            let unsure = explain(
                Icon::new(IconName::TriangleAlert),
                caution,
                words.get(Text::MayHaveStarted),
                words.get(Text::MayHaveStartedTold),
                cx,
            );
            let stopped = barrier.map(|barrier| stopped(barrier, host, words, cx));
            Some(
                v_flex()
                    .w_full()
                    .gap(layout::WIDE_GAP)
                    .child(unsure)
                    .children(stopped)
                    .into_any_element(),
            )
        }
        (Some(barrier), _) => Some(stopped(barrier, host, words, cx)),
        (None, NewChatStage::NotStarted(why)) => {
            let told = words.get(not_started(why)).replace("{host}", host);
            let told = told.replace("{agent}", new_chat.agent_name().unwrap_or("Agent"));
            let told = told.replace("{workspace}", new_chat.workspace_name().unwrap_or_default());
            Some(
                explain(
                    Icon::new(IconName::TriangleAlert),
                    failed,
                    words.get(Text::ChatNotStarted),
                    &told,
                    cx,
                )
                .into_any_element(),
            )
        }
        (None, NewChatStage::Filling | NewChatStage::Starting) => None,
    }
}

fn stopped(barrier: Barrier, host: &str, words: &Words, cx: &App) -> AnyElement {
    let (icon, title, told) = match barrier {
        Barrier::ReadOnly => (
            Icon::new(MoreIcons::Lock),
            Text::NewChatOnlyWatching,
            Text::PairAgainToStart,
        ),
        Barrier::HostTooOld => (
            Icon::new(IconName::Info),
            Text::UpdateToStartChat,
            Text::RunToUpdate,
        ),
        Barrier::Offline => (
            Icon::new(IconName::Info),
            Text::NamedHostIsOffline,
            Text::NewChatOffline,
        ),
        Barrier::Herdr => (
            Icon::new(IconName::Info),
            Text::HerdrNotAnswering,
            Text::NewChatHerdr,
        ),
        Barrier::Unreadable => (
            Icon::new(IconName::Info),
            Text::NewChatUnreadable,
            Text::NewChatUnreadableTold,
        ),
        Barrier::NoAgents => (
            Icon::new(IconName::Info),
            Text::NoAgents,
            Text::NoAgentsTold,
        ),
        Barrier::NoWorkspaces => (
            Icon::new(IconName::Info),
            Text::NoWorkspaces,
            Text::NoWorkspacesTold,
        ),
    };
    let looks_again = matches!(
        barrier,
        Barrier::Herdr | Barrier::Unreadable | Barrier::NoAgents | Barrier::NoWorkspaces
    );
    let quiet = cx.theme().muted_foreground;
    let (title, told) = (words.about(title, host), words.about(told, host));
    v_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(explain(icon, quiet, &title, &told, cx))
        .when(barrier == Barrier::HostTooOld, |this| {
            this.child(Command::new("new-chat-update", UPDATE, words))
        })
        .when(looks_again, |this| {
            this.child(
                h_flex().child(
                    Button::new("look-again")
                        .plain(cx)
                        .label(words.get(Text::TryAgain))
                        .on_click(|_, _, cx| tell(NewChatAct::LookAgain, cx)),
                ),
            )
        })
        .into_any_element()
}

fn explain(icon: Icon, color: Hsla, title: &str, told: &str, cx: &App) -> Div {
    let is_failure = color == cx.theme().danger;
    h_flex()
        .w_full()
        .items_start()
        .gap(layout::GAP)
        .child(icon.small().flex_none().text_color(color))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(layout::TIGHT_GAP)
                .child(
                    div()
                        .when(is_failure, |this| this.text_color(color))
                        .child(heading(title, layout::BODY_TEXT)),
                )
                .child(note(told, cx)),
        )
}

fn not_started(why: NotStarted) -> Text {
    match why {
        NotStarted::Offline => Text::NotStartedOffline,
        NotStarted::ReadOnly => Text::TerminalReadOnly,
        NotStarted::HostTooOld => Text::NotStartedTooOld,
        NotStarted::HostBusy => Text::HostBusyHelp,
        NotStarted::Herdr => Text::NotStartedHerdr,
        NotStarted::HerdrTooOld => Text::NotStartedHerdrTooOld,
        NotStarted::WorkspaceGone => Text::NotStartedNoWorkspace,
        NotStarted::AgentUnsupported => Text::NotStartedUnsupported,
        NotStarted::AgentRefused => Text::NotStartedRefused,
        NotStarted::TabInUse => Text::NotStartedInUse,
        NotStarted::NotFound {
            may_have_left_a_tab: false,
        } => Text::NotStartedNotFound,
        NotStarted::NotFound {
            may_have_left_a_tab: true,
        } => Text::NotStartedLeftATab,
        NotStarted::Unknown => Text::NotStartedUnknown,
    }
}
