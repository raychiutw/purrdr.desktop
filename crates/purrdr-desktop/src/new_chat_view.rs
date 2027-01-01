use std::sync::Arc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, Hsla, KeyContext, Role, SharedString, Window, div,
};
use purrdr_desktop_core::{
    Action, Barrier, Blocked, Desktop, FolderAct, NewChat, NewChatAct, NewChatStage, NotStarted,
    PermissionMode, Setting, Text, Token, Typed,
};

use crate::add_host::page;
use crate::controls::ButtonLook as _;
use crate::dialogs::OpensDialogs as _;
use crate::folder_view::{self, FolderView, Picks};
use crate::keys::{NextField, PreviousField};
use crate::menu::{Choice, Menu, pop_up_button};
use crate::parts::{Command, UPDATE, Words, card, heading, labelled, note, small_note};
use crate::session_view::SessionView;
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
    sessions: Entity<SessionView>,
    folders: Entity<FolderView>,
    folder_dialog: Option<DialogId>,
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
        let sessions = cx.new(|cx| SessionView::new(desktop.clone(), window, cx));
        let folders = cx.new(|cx| FolderView::new(Picks::WhereToStart, desktop.clone(), cx));
        let mut this = Self {
            desktop: desktop.clone(),
            input,
            message: Arc::default(),
            hint: "",
            is_open: false,
            sessions,
            folders,
            folder_dialog: None,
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
        let shows_sessions = state.new_chat().is_some_and(|it| it.sessions.is_some());
        let hint = Words(state.language).get(match shows_sessions {
            true => Text::NextMessageHint,
            false => Text::FirstMessageHint,
        });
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
        self.folders_changed(&desktop, window, cx);
        cx.notify();
    }

    fn folders_changed(
        &mut self,
        desktop: &Entity<Desktop>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new_chat = desktop.read(cx).state().new_chat();
        let picks = new_chat.is_some_and(|new_chat| new_chat.folders.is_some());
        match (picks, self.folder_dialog.take()) {
            (true, None) => {
                let folders = self.folders.clone();
                let dialog = window.show_dialog(cx, move |dialog, _, _| {
                    dialog
                        .w(layout::ASK_WIDTH)
                        .centered()
                        .close_button(false)
                        .overlay_closable(false)
                        .on_ok(|_, _, cx| {
                            Picks::WhereToStart.tell(FolderAct::Use, cx);
                            false
                        })
                        .on_cancel(|_, _, cx| {
                            Picks::WhereToStart.tell(FolderAct::Cancel, cx);
                            false
                        })
                        .child(folders.clone())
                });
                self.folder_dialog = Some(dialog);
                self.folders
                    .update(cx, |folders, cx| folders.focus(window, cx));
            }
            (false, Some(dialog)) => window.close_dialog_by_id(dialog, cx),
            (_, dialog) => self.folder_dialog = dialog,
        }
    }

    fn choices(new_chat: &NewChat, words: &Words, cx: &App) -> Div {
        let hosts = new_chat.hosts.iter().map(|host| Offer {
            name: host.name.clone(),
            detail: host
                .blocked
                .map(|blocked| words.get(why(blocked)).to_owned()),
            is_chosen: host.id == new_chat.host,
            is_away: matches!(host.blocked, Some(Blocked::Offline | Blocked::ChatClosed)),
            act: NewChatAct::ChooseHost(host.id.clone()).into(),
        });
        let agents = new_chat.agents.iter().map(|agent| {
            let act = NewChatAct::ChooseAgent(agent.kind.clone());
            Offer::new(&agent.name, new_chat.runs_agent(&agent.kind), act)
        });
        let terminal = words.get(Text::TerminalOnly);
        let is_terminal = new_chat.is_only_a_terminal();
        let only_a_terminal = Offer::new(terminal, is_terminal, NewChatAct::ChooseOnlyATerminal);
        let workspaces = new_chat.workspaces.iter().map(|workspace| Offer {
            name: workspace.name.clone(),
            detail: workspace.folder.clone(),
            is_chosen: new_chat.is_in(&workspace.id),
            is_away: false,
            act: NewChatAct::ChooseWorkspace(workspace.id.clone()).into(),
        });
        let another = words.asking(Text::ChooseAnotherFolder, cx);
        let another = Offer::new(&another, false, NewChatAct::PickAFolder);
        let folder = new_chat
            .folder()
            .map(|folder| folder_view::name(&folder.name, words));
        let nothing = match new_chat.is_loading {
            true => Text::Loading,
            false => Text::NoneToChoose,
        };
        let nothing = words.get(nothing);
        let is_starting = new_chat.stage == NewChatStage::Starting;
        let can_choose = new_chat.can_edit() && !new_chat.is_loading;
        let rows = choice_card(cx).child(choice_row(
            Picker {
                id: "new-chat-host",
                name: words.get(Text::Host),
                told: None,
                shown: new_chat.host_name().to_owned(),
                can_choose: !is_starting,
                groups: vec![hosts.collect()],
                last_group: None,
            },
            true,
            cx,
        ));
        if new_chat.sessions.is_some() {
            return rows;
        }
        rows.child(choice_row(
            Picker {
                id: "new-chat-agent",
                name: "Agent",
                told: None,
                shown: match is_terminal {
                    true => terminal.to_owned(),
                    false => new_chat.agent_name().unwrap_or(nothing).to_owned(),
                },
                can_choose,
                groups: vec![agents.collect(), vec![only_a_terminal]],
                last_group: None,
            },
            false,
            cx,
        ))
        .child(choice_row(
            Picker {
                id: "new-chat-workspace",
                name: "Workspace",
                told: Some(words.get(match folder {
                    _ if new_chat.is_new_worktree => Text::JustCreatedWorktree,
                    Some(_) => Text::OpensAWorkspace,
                    None => Text::OpensATab,
                })),
                shown: folder
                    .or(new_chat.workspace_name())
                    .unwrap_or(nothing)
                    .to_owned(),
                can_choose,
                groups: vec![workspaces.collect(), vec![another]],
                last_group: None,
            },
            false,
            cx,
        ))
    }

    fn message(&self, new_chat: &NewChat, words: &Words, cx: &App) -> Div {
        let label = words.get(match new_chat.sessions {
            Some(_) => Text::NextMessage,
            None => Text::FirstMessage,
        });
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
                let name = words.get(match new_chat.sessions {
                    Some(_) => Text::ResumingSession,
                    None => Text::StartingChat,
                });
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
                    .label(words.get(match new_chat.sessions {
                        Some(_) => Text::ResumeSession,
                        None if new_chat.is_only_a_terminal() => Text::StartTerminal,
                        None => Text::StartChat,
                    }))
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
            let sessions = new_chat.sessions.as_ref();
            let has_message = sessions.is_none_or(|shown| shown.chosen().is_some());
            page()
                .my_auto()
                .child(heading(words.get(Text::NewChat), layout::WELCOME_TEXT))
                .child(kinds(new_chat, &words, cx))
                .child(Self::choices(new_chat, &words, cx))
                .children(sessions.map(|_| self.sessions.clone()))
                .children(launch(new_chat, &words, cx))
                .children(has_message.then(|| match new_chat.is_only_a_terminal() {
                    true => div().child(note(words.get(Text::TerminalOnlyTold), cx)),
                    false => self.message(new_chat, &words, cx),
                }))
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

fn kinds(new_chat: &NewChat, words: &Words, cx: &App) -> impl IntoElement + use<> {
    let can_choose = matches!(
        new_chat.stage,
        NewChatStage::Filling | NewChatStage::NotStarted(_)
    );
    let tab = |name| {
        Tab::new()
            .label(words.get(name))
            .flex_1()
            .disabled(!can_choose)
    };
    let name = SharedString::from(words.get(Text::ChatOrSession));
    let tabs = TabBar::new("new-chat-kind")
        .segmented()
        .w_full()
        .when(habits(cx).mac_look, |tabs| tabs.rounded_full())
        .selected_index(usize::from(new_chat.sessions.is_some()))
        .on_click(|place, _, cx| tell(NewChatAct::ShowSessions(*place == 1), cx))
        .child(tab(Text::ANewChat))
        .child(tab(Text::OldSession));
    labelled("new-chat-kinds", Role::Group, name)
        .mx_auto()
        .w(layout::KINDS_WIDTH)
        .child(tabs)
}

fn launch(new_chat: &NewChat, words: &Words, cx: &App) -> Option<Div> {
    let launch = new_chat.launch.as_ref()?;
    let host = new_chat.host_name();
    let can_choose = new_chat.can_edit();
    let models = setting(
        &launch.models,
        ("new-chat-model", words.get(Text::Model)),
        can_choose,
        words,
        |model| Some((model.name.clone(), None)),
        NewChatAct::ChooseModel,
    );
    let efforts = match launch.models {
        Setting::Loading => None,
        _ => setting(
            &launch.efforts,
            ("new-chat-effort", words.get(Text::ReasoningEffort)),
            can_choose,
            words,
            |effort| Some((effort_name(&effort.id, &effort.name, words), None)),
            NewChatAct::ChooseEffort,
        ),
    };
    let efforts = efforts.map(|picker| match launch.effort_may_be_ignored {
        true => Picker {
            told: Some(words.get(Text::EffortMayBeIgnored)),
            ..picker
        },
        false => picker,
    });
    let modes = match launch.modes {
        Setting::Loading => None,
        _ => setting(
            &launch.modes,
            ("new-chat-mode", words.get(Text::PermissionMode)),
            can_choose,
            words,
            |mode| {
                let (name, told) = mode_told(*mode)?;
                Some((words.get(name).to_owned(), Some(words.get(told).to_owned())))
            },
            NewChatAct::ChooseMode,
        ),
    };
    let modes = modes.map(|mut picker| {
        let mut offers = picker.groups.iter_mut().flatten();
        if let Some(default) = offers.next() {
            default.detail = Some(words.about(Text::HostSetting, host));
        }
        picker
    });
    let rows: Vec<_> = [models, efforts, modes].into_iter().flatten().collect();
    if rows.is_empty() {
        return None;
    }
    let rows = rows.into_iter().enumerate();
    Some(choice_card(cx).children(rows.map(|(place, picker)| choice_row(picker, place == 0, cx))))
}

pub(crate) fn setting<T: Clone + PartialEq + 'static, A: Into<Action>>(
    offered: &Setting<T>,
    (id, name): (&'static str, &'static str),
    can_choose: bool,
    words: &Words,
    told: impl Fn(&T) -> Option<(String, Option<String>)>,
    act: impl Fn(Option<T>) -> A,
) -> Option<Picker> {
    let fixed = |told, shown| Picker {
        id,
        name,
        told,
        shown: words.get(shown).to_owned(),
        can_choose: false,
        groups: Vec::new(),
        last_group: None,
    };
    let name_of = |choice: &T| told(choice).map(|(name, _)| name);
    let (choices, default, chosen) = match offered {
        Setting::NotOffered => return None,
        Setting::Loading => return Some(fixed(None, Text::Loading)),
        Setting::HostTooOld => {
            let update = words.get(Text::UpdateToChoose);
            return Some(fixed(Some(update), Text::HostDefault));
        }
        Setting::Unreadable { chosen } => {
            let cannot = words.get(Text::CannotReadChoices);
            let host = fixed(Some(cannot), Text::HostDefault);
            let Some(kept) = chosen.as_ref().and_then(name_of) else {
                return Some(host);
            };
            let first = Offer::new(&host.shown, false, act(None));
            let offer = Offer::new(&kept, true, act(chosen.clone()));
            return Some(Picker {
                shown: kept,
                can_choose,
                groups: vec![vec![first], vec![offer]],
                ..host
            });
        }
        Setting::Known {
            choices,
            default,
            chosen,
        } => (choices, default, chosen),
    };
    let default = match default.as_ref().and_then(name_of) {
        Some(name) => words.about(Text::HostChoosesNamed, &name),
        None => words.get(Text::HostChooses).to_owned(),
    };
    let offers = choices.iter().filter_map(|choice| {
        let (name, detail) = told(choice)?;
        let is_chosen = chosen.as_ref() == Some(choice);
        let offer = Offer::new(&name, is_chosen, act(Some(choice.clone())));
        Some(Offer { detail, ..offer })
    });
    let shown = chosen.as_ref().and_then(name_of);
    let first = Offer::new(&default, chosen.is_none(), act(None));
    Some(Picker {
        id,
        name,
        told: None,
        shown: shown.unwrap_or(default),
        can_choose,
        groups: vec![vec![first], offers.collect()],
        last_group: None,
    })
}

pub(crate) fn effort_name(id: &str, name: &str, words: &Words) -> String {
    let known = match id {
        "low" => Text::EffortLow,
        "medium" => Text::EffortMedium,
        "high" => Text::EffortHigh,
        "xhigh" => Text::EffortExtraHigh,
        "max" => Text::EffortMax,
        _ => return name.to_owned(),
    };
    words.get(known).to_owned()
}

pub(crate) fn mode_told(mode: PermissionMode) -> Option<(Text, Text)> {
    Some(match mode {
        PermissionMode::Manual => (Text::ModeNormal, Text::ModeNormalTold),
        PermissionMode::AcceptEdits => (Text::ModeAcceptEdits, Text::ModeAcceptEditsTold),
        PermissionMode::Plan => (Text::ModePlan, Text::ModePlanTold),
        PermissionMode::Auto => (Text::ModeAuto, Text::ModeAutoTold),
        PermissionMode::BypassPermissions => (Text::ModeBypass, Text::ModeBypassTold),
        _ => return None,
    })
}

pub(crate) struct Offer {
    pub name: String,
    pub detail: Option<String>,
    pub is_chosen: bool,
    pub is_away: bool,
    pub act: Action,
}

impl Offer {
    pub(crate) fn new(name: &str, is_chosen: bool, act: impl Into<Action>) -> Self {
        Self {
            name: name.to_owned(),
            detail: None,
            is_chosen,
            is_away: false,
            act: act.into(),
        }
    }

    fn choice(&self) -> Choice {
        let act = self.act.clone();
        let choice = Choice::new(self.name.clone())
            .checked(self.is_chosen)
            .disabled(self.is_away)
            .on_choose(move |_, cx| app::apply_later(act.clone(), cx));
        match &self.detail {
            Some(detail) => choice.detail(detail.clone()),
            None => choice,
        }
    }
}

pub(crate) struct Picker {
    pub id: &'static str,
    pub name: &'static str,
    pub told: Option<&'static str>,
    pub shown: String,
    pub can_choose: bool,
    pub groups: Vec<Vec<Offer>>,
    pub last_group: Option<&'static str>,
}

pub(crate) fn choice_card(cx: &App) -> Div {
    card(cx).flex().flex_col().py(layout::TIGHT_GAP)
}

pub(crate) fn choice_row(picker: Picker, is_first: bool, cx: &App) -> Div {
    let Picker {
        id,
        name,
        told,
        shown,
        can_choose,
        groups,
        last_group,
    } = picker;
    let control = if groups.is_empty() {
        note(&shown, cx).into_any_element()
    } else {
        let menu = move |_: &mut Window, _: &mut App| {
            let groups = groups.iter().filter(|group| !group.is_empty());
            let last = groups.clone().count().saturating_sub(1);
            groups
                .enumerate()
                .fold(Menu::new(), |menu, (place, group)| {
                    let menu = if place > 0 { menu.separator() } else { menu };
                    let menu = match last_group.filter(|_| place == last) {
                        Some(name) => menu.heading(name),
                        None => menu,
                    };
                    let offers = group.iter();
                    offers.fold(menu, |menu, offer| menu.choice(offer.choice()))
                })
        };
        let label = format!("{name}: {shown}");
        pop_up_button(id, label, shown, !can_choose, menu, cx)
    };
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
        .child(control)
}

pub(crate) fn why(blocked: Blocked) -> Text {
    match blocked {
        Blocked::ReadOnly => Text::OnlyWatching,
        Blocked::HostTooOld => Text::NeedsUpdate,
        Blocked::Herdr => Text::HerdrNotReady,
        Blocked::Offline | Blocked::ChatClosed | Blocked::NotOffered | Blocked::Source(_) => {
            Text::Offline
        }
    }
}

fn told(new_chat: &NewChat, words: &Words, cx: &App) -> Option<AnyElement> {
    let host = new_chat.host_name();
    let caution = theme::color(Token::StatusNeedsYou, cx);
    let failed = cx.theme().danger;
    let is_told_in_the_list = |barrier: &Barrier| {
        let is_told = matches!(
            barrier,
            Barrier::ReadOnly | Barrier::HostTooOld | Barrier::Offline
        );
        is_told && new_chat.sessions.is_some()
    };
    let barrier = new_chat.barrier.filter(|it| !is_told_in_the_list(it));
    match (barrier, new_chat.stage) {
        (barrier, NewChatStage::Unsure) => {
            let unsure = explain(
                Icon::new(IconName::TriangleAlert),
                caution,
                words.get(Text::MayHaveStarted),
                words.get(Text::MayHaveStartedTold),
                cx,
            );
            let stopped = barrier.map(|barrier| stopped(barrier, new_chat, words, cx));
            Some(
                v_flex()
                    .w_full()
                    .gap(layout::WIDE_GAP)
                    .child(unsure)
                    .children(stopped)
                    .into_any_element(),
            )
        }
        (Some(barrier), _) => Some(stopped(barrier, new_chat, words, cx)),
        (None, NewChatStage::NotStarted(why)) => {
            let told = words.get(not_started(why)).replace("{host}", host);
            let told = told.replace("{agent}", new_chat.agent_name().unwrap_or("Agent"));
            let place = new_chat.place_name();
            let place = place.as_ref().map(|place| folder_view::name(place, words));
            let told = told.replace("{workspace}", place.unwrap_or_default());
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

fn stopped(barrier: Barrier, new_chat: &NewChat, words: &Words, cx: &App) -> AnyElement {
    let host = new_chat.host_name();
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
        Barrier::NoTool => (
            Icon::new(IconName::Info),
            Text::NameHasNoWorkingTool,
            Text::NewChatNoTool,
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
        .when(barrier == Barrier::NoTool, |this| {
            let host = new_chat.host.clone();
            this.child(
                h_flex().child(
                    Button::new("choose-a-tool")
                        .plain(cx)
                        .label(words.asking(Text::ChooseToolEllipsis, cx))
                        .on_click(move |_, _, cx| app::show_host_page(host.clone(), cx)),
                ),
            )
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
        NotStarted::FolderGone => Text::FolderGone,
        NotStarted::FolderNotAllowed => Text::FolderNotAllowed,
        NotStarted::FolderUnreadable => Text::FolderUnreadable,
        NotStarted::SessionGone => Text::NotStartedSessionGone,
        NotStarted::ChoiceNotOffered => Text::NotStartedChoice,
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
