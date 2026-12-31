use std::time::Duration;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, Entity, FontWeight, Role, Task, Window, div};
use jiff::{Timestamp, ZonedDateTime};
use purrdr_desktop_core::{
    Action, AgentRun, AgentStop, AgentStopTold, BackgroundAgent, BackgroundWork, Blocked, Chat,
    ChatKey, ChatView, Desktop, Page, PanelPlace, PanelSection, State, Text, Token, ViewAct,
    Viewer, WorkToStop, WorkflowPhaseNow, told_time,
};

use crate::chat_panel_view::section;
use crate::controls::ButtonLook as _;
use crate::parts::{
    Command, UPDATE, Words, beside_info, heading, labelled, small_note, stop_square,
    title_bar_button,
};
use crate::system_panels::Question;
use crate::{app, layout, theme};

const MINUTE: Duration = Duration::from_secs(60);

pub struct Ticks {
    every: Duration,
    ticking: Option<Task<()>>,
}

impl Ticks {
    pub fn new(every: Duration) -> Self {
        Self {
            every,
            ticking: None,
        }
    }

    pub fn follow<V: 'static>(&mut self, is_needed: bool, cx: &mut Context<V>) {
        if !is_needed {
            self.ticking = None;
            return;
        }
        let every = self.every;
        self.ticking.get_or_insert_with(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(every).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            })
        });
    }
}

pub struct AgentsView {
    desktop: Entity<Desktop>,
    ticks: Ticks,
    place: PanelPlace,
}

impl AgentsView {
    pub fn new(desktop: Entity<Desktop>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |this, _, cx| this.changed(cx))
            .detach();
        let mut this = Self {
            desktop,
            ticks: Ticks::new(MINUTE / 2),
            place: PanelPlace::Beside,
        };
        this.changed(cx);
        this
    }

    pub fn is_put(&mut self, place: PanelPlace) {
        self.place = place;
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let has_running = state.panel(f32::MAX).is_some() && state.background().has_running();
        self.ticks.follow(has_running, cx);
        cx.notify();
    }
}

impl Render for AgentsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let work = state.background();
        let Some(chat) = state.chat_in(&Viewer::Main) else {
            return div();
        };
        let running = (work.under_way() > 0).then(|| {
            let told = words.counted(Text::RunningCount, work.under_way());
            small_note(&told, cx).into_any_element()
        });
        let agents = work.agents.iter().enumerate();
        let page = state.view(&Viewer::Main).and_then(ChatView::page);
        let opened = page.and_then(|page| match page {
            Page::Agent(agent) => Some(&agent.work.call),
            Page::Workflow(workflow) => Some(&workflow.work.call),
            Page::Output(_) => None,
        });
        let rows = agents.map(|(nth, agent)| {
            let look = RowLook {
                is_open: agent.call.is_some() && agent.call.as_ref() == opened,
                place: self.place,
            };
            row(nth, agent, look, work, chat, &words, cx)
        });
        let list = (!work.agents.is_empty()).then(|| {
            v_flex()
                .id("background-agents")
                .role(Role::List)
                .aria_label(words.get(Text::BackgroundAgents))
                .test_support()
                .gap(layout::BARELY)
                .children(rows)
        });
        let blocked = work
            .blocked
            .filter(|_| {
                let mut agents = work.agents.iter();
                work.running() > 0 || agents.any(|agent| work.stops(agent).is_some())
            })
            .map(|blocked| small_note(&why(blocked, chat, &words), cx));
        let body = v_flex()
            .gap(layout::GAP)
            .children(list)
            .children(work.stop.as_ref().and_then(|stop| {
                let told = stop.told?;
                Some(message(stop, told, &Viewer::Main, chat, &words, cx))
            }))
            .when(work.can_stop_all, |body| {
                body.child(h_flex().child(stop_all(work, chat, words, cx)))
            })
            .children(blocked)
            .when(work.host_is_too_old, |body| {
                body.child(too_old(&chat.host, &words, cx))
            });
        section(words.get(Text::BackgroundAgents), running, body, cx)
    }
}

#[derive(Clone, Copy)]
struct RowLook {
    is_open: bool,
    place: PanelPlace,
}

fn row(
    place: usize,
    agent: &BackgroundAgent,
    look: RowLook,
    work: &BackgroundWork,
    chat: &Chat,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let quiet = cx.theme().muted_foreground;
    let name = name(agent, words);
    let told = told_of(agent, words);
    let mark = match agent.run {
        AgentRun::Stopping => Spinner::new().small().into_any_element(),
        AgentRun::Running => Icon::new(IconName::LoaderCircle)
            .size(layout::TROUBLE_MARK)
            .text_color(theme::color(Token::StatusWorking, cx))
            .into_any_element(),
        AgentRun::Stopped(_) => stop_square(cx).bg(quiet).into_any_element(),
    };
    let may_stop = work.may_stop() && agent.run == AgentRun::Running;
    let stop = work.stops(agent).map(|which| {
        let label = words.about(Text::StopNamed, &name);
        let (chat, name, words) = (chat.key.clone(), name.clone(), *words);
        let square = stop_square(cx).when(!may_stop, |square| square.opacity(layout::DIMMED));
        Button::new(("stop-agent", place))
            .ghost()
            .small()
            .accessibility_label(label.clone())
            .child(square)
            .disabled(!may_stop)
            .tooltip(label)
            .on_click(move |_, window, cx| {
                ask_to_stop_one(chat.clone(), which.clone(), &name, words, window, cx);
            })
    });
    let texts = v_flex()
        .flex_1()
        .min_w_0()
        .items_start()
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_size(layout::PANEL_TEXT)
                .child(name.clone()),
        )
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_size(layout::SMALL_TEXT)
                .text_color(quiet)
                .child(told.clone()),
        );
    let opens = agent.call.clone().map(|call| {
        div()
            .id(("opens-agent", place))
            .test_support()
            .flex_none()
            .on_click(move |_, _, cx| open(call.clone(), look.place, cx))
            .child(
                Icon::new(IconName::ChevronRight)
                    .size(layout::TROUBLE_MARK)
                    .text_color(quiet),
            )
    });
    let texts = match agent.call.clone() {
        Some(call) => Button::new(("open-agent", place))
            .ghost()
            .flex_1()
            .min_w_0()
            .h_auto()
            .px(layout::TIGHT_GAP)
            .accessibility_label(words.about(Text::OpenNamed, &name))
            .child(texts)
            .on_click(move |_, _, cx| open(call.clone(), look.place, cx))
            .into_any_element(),
        None => texts.into_any_element(),
    };
    labelled(
        ("background-agent", place),
        Role::ListItem,
        format!("{name}, {told}").into(),
    )
    .flex()
    .items_center()
    .gap(layout::GAP)
    .py(layout::FILE_ROW_TOP)
    .child(
        div()
            .flex_none()
            .w(layout::TROUBLE_MARK)
            .flex()
            .justify_center()
            .child(mark),
    )
    .child(texts)
    .children(stop)
    .children(opens)
    .when(look.is_open, |row| {
        row.rounded(layout::CONTROL_RADIUS)
            .bg(theme::color(Token::SurfaceRaised, cx))
    })
    .into_any_element()
}

fn open(call: String, place: PanelPlace, cx: &mut App) {
    cx.defer(move |cx| {
        let act = ViewAct::OpenWork(call);
        app::apply(Action::InView(Viewer::Main, act), cx);
        if place == PanelPlace::Over {
            app::apply(Action::PutChatPanelAway, cx);
        }
    });
}

pub fn name(agent: &BackgroundAgent, words: &Words) -> String {
    match &*agent.name {
        "" if agent.workflow.is_some() => words.get(Text::WorkflowRun).to_owned(),
        "" => words.get(Text::UnnamedAgent).to_owned(),
        name => name.to_owned(),
    }
}

pub fn told_of(agent: &BackgroundAgent, words: &Words) -> String {
    match agent.run {
        AgentRun::Stopping => words.get(Text::Stopping).to_owned(),
        AgentRun::Stopped(None) => words.get(Text::AgentStopped).to_owned(),
        AgentRun::Stopped(Some(at)) => {
            let at = told_time(at, &ZonedDateTime::now(), words.0);
            format!("{} · {at}", words.get(Text::AgentStopped))
        }
        AgentRun::Running => {
            let phase = agent.workflow.as_ref().and_then(|run| run.phase);
            if let Some(phase) = phase {
                let kind = words.get(Text::WorkflowRun);
                return format!("{kind} · {}", phase_told(phase, words));
            }
            let is_workflow = agent.workflow.is_some();
            let kind = is_workflow.then(|| words.get(Text::WorkflowRun).to_owned());
            let running = words.get(Text::RunningNow).to_owned();
            let since = agent.since.map(|since| minutes_since(since, words));
            [kind, Some(running), since]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ")
        }
    }
}

fn phase_told(phase: WorkflowPhaseNow, words: &Words) -> String {
    let number = phase.number.to_string();
    let told = match phase.of {
        Some(count) => words.counted(Text::WorkflowPhaseOf, count),
        None => words.get(Text::WorkflowPhaseAlone).to_owned(),
    };
    told.replace("{number}", &number)
}

fn seconds_since(since: Timestamp) -> u64 {
    let passed = Timestamp::now().duration_since(since).as_secs();
    u64::try_from(passed).unwrap_or_default()
}

pub fn minutes_since(since: Timestamp, words: &Words) -> String {
    let minutes = seconds_since(since) / 60;
    match minutes {
        0 => words.get(Text::LessThanAMinute).to_owned(),
        1..60 => words.counted(Text::MinutesInShort, minutes),
        _ => hours(minutes, words),
    }
}

pub fn working_for(since: Timestamp, words: &Words) -> String {
    let seconds = seconds_since(since);
    match seconds {
        0..60 => words.counted(Text::SecondsPassed, seconds),
        60..3600 => {
            let told = words.counted(Text::MinutesAndSecondsPassed, seconds / 60);
            told.replace("{seconds}", &(seconds % 60).to_string())
        }
        _ => hours(seconds / 60, words),
    }
}

fn hours(minutes: u64, words: &Words) -> String {
    let told = words.counted(Text::HoursAndMinutesPassed, minutes / 60);
    told.replace("{minutes}", &(minutes % 60).to_string())
}

fn why(blocked: Blocked, chat: &Chat, words: &Words) -> String {
    let text = match blocked {
        Blocked::ReadOnly => Text::CannotStopReadOnly,
        Blocked::HostTooOld => Text::UpdateToStop,
        Blocked::Herdr => Text::HerdrToStop,
        Blocked::Offline => Text::ReconnectToStop,
        Blocked::ChatClosed | Blocked::NotOffered | Blocked::Source(_) => Text::ChatClosed,
    };
    words.about(text, &chat.host)
}

fn too_old(host: &str, words: &Words, cx: &App) -> Div {
    let title = words.get(Text::UpdateToSeeAgents);
    let told = words.about(Text::RunOnNamedHost, host);
    let said = labelled(
        "update-to-see-agents",
        Role::Status,
        format!("{title}. {told}").into(),
    )
    .flex_1()
    .min_w_0()
    .child(heading(title, layout::PANEL_TEXT))
    .child(small_note(&told, cx));
    v_flex()
        .gap(layout::GAP)
        .child(beside_info(said, cx))
        .child(Command::new("update-for-agents", UPDATE, words))
}

#[derive(Clone, Copy, PartialEq)]
enum Weight {
    Told,
    Warning,
    Trouble,
}

#[derive(Clone, Copy, PartialEq)]
enum Next {
    Nothing,
    Again,
    Terminal,
}

pub fn told_without_the_panel(
    state: &State,
    viewer: &Viewer,
    words: &Words,
    window: &Window,
    cx: &App,
) -> Option<AnyElement> {
    let width = window.viewport_size().width.as_f32();
    let in_panel = *viewer == Viewer::Main
        && state.panel(width).is_some()
        && state.panel_sections().contains(&PanelSection::Agents);
    if in_panel {
        return None;
    }
    let stop = state.view(viewer)?.background.stop.as_ref()?;
    let chat = state.chat_in(viewer)?;
    Some(message(stop, stop.told?, viewer, chat, words, cx))
}

fn message(
    stop: &AgentStop,
    told: AgentStopTold,
    viewer: &Viewer,
    chat: &Chat,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let (weight, title, told, next) = tells(told);
    let (title, told) = match stop.which {
        Some(WorkToStop::Workflow(_)) => of_a_workflow(title, told),
        _ => (title, told),
    };
    let count = match stop.told {
        Some(AgentStopTold::StoppedLeavingCommands(Some(count))) => count,
        _ => 0,
    };
    let name = stop.name.as_deref().filter(|name| !name.is_empty());
    let title = match (stop.told, name) {
        (Some(AgentStopTold::Gone), Some(name)) => words.about(Text::NamedAgentHadFinished, name),
        (Some(AgentStopTold::CannotTellApart), Some(name)) => {
            words.about(Text::CannotTellWhichIsNamed, name)
        }
        _ => words.counted(title, count),
    };
    let told = words.about(told, &chat.host);
    let quiet = cx.theme().muted_foreground;
    let (icon, color) = match weight {
        Weight::Told => (IconName::Info, quiet),
        Weight::Warning => (
            IconName::TriangleAlert,
            theme::color(Token::StatusNeedsYou, cx),
        ),
        Weight::Trouble => (IconName::TriangleAlert, cx.theme().danger),
    };
    let button = match next {
        Next::Nothing => None,
        Next::Again => {
            let action = stop_it(chat.key.clone(), stop.which.clone());
            let again = Button::new("stop-agent-again")
                .plain(cx)
                .label(words.get(Text::TryAgain))
                .on_click(move |_, _, cx| app::apply_later(action.clone(), cx));
            Some(again)
        }
        Next::Terminal => {
            let viewer = viewer.clone();
            let open = Button::new("open-terminal-to-stop")
                .plain(cx)
                .label(words.get(Text::OpenTerminal))
                .on_click(move |_, _, cx| app::act_later(&viewer, ViewAct::ShowTerminal, cx));
            Some(open)
        }
    };
    let close = {
        let chat = chat.key.clone();
        title_bar_button(
            "dismiss-agent-stop",
            IconName::Close,
            words.get(Text::CloseNotice),
            cx,
        )
        .small()
        .on_click(move |_, _, cx| {
            app::apply_later(Action::DismissAgentStop(chat.clone()), cx);
        })
    };
    let said = labelled(
        "agent-stop-told",
        Role::Status,
        format!("{title}. {told}").into(),
    )
    .flex_1()
    .min_w_0()
    .flex()
    .flex_col()
    .child(
        div()
            .text_size(layout::PANEL_TEXT)
            .font_weight(FontWeight::SEMIBOLD)
            .child(title),
    )
    .child(
        div()
            .text_size(layout::SMALL_TEXT)
            .text_color(quiet)
            .child(told),
    );
    v_flex()
        .gap(layout::GAP)
        .child(
            h_flex()
                .items_start()
                .gap(layout::GAP)
                .child(
                    Icon::new(icon)
                        .small()
                        .flex_none()
                        .mt(layout::TIGHT_GAP)
                        .text_color(color),
                )
                .child(said)
                .child(close),
        )
        .children(button.map(|button| h_flex().child(button)))
        .into_any_element()
}

fn tells(told: AgentStopTold) -> (Weight, Text, Text, Next) {
    use Weight::{Told, Trouble, Warning};
    match told {
        AgentStopTold::Stopped => (
            Told,
            Text::AgentStopped,
            Text::OtherWorkGoesOn,
            Next::Nothing,
        ),
        AgentStopTold::StoppedLeavingCommands(Some(1)) => (
            Warning,
            Text::OneCommandStillRuns,
            Text::StopItOnHost,
            Next::Nothing,
        ),
        AgentStopTold::StoppedLeavingCommands(Some(_)) => (
            Warning,
            Text::CommandsStillRun,
            Text::StopThemOnHost,
            Next::Nothing,
        ),
        AgentStopTold::StoppedLeavingCommands(None) => (
            Warning,
            Text::CommandsMayStillRun,
            Text::StopThemOnHost,
            Next::Nothing,
        ),
        AgentStopTold::Requested => (
            Told,
            Text::AskedAgentToStop,
            Text::AskedAgentToStopTold,
            Next::Nothing,
        ),
        AgentStopTold::TerminalLeftOnIt => (
            Warning,
            Text::TerminalLeftOnAgent,
            Text::TerminalLeftOnAgentTold,
            Next::Terminal,
        ),
        AgentStopTold::Gone => (
            Told,
            Text::AgentHadFinished,
            Text::AgentHadFinishedTold,
            Next::Nothing,
        ),
        AgentStopTold::Unsupported => (
            Told,
            Text::CannotStopAgentHere,
            Text::CannotStopAgentHereTold,
            Next::Terminal,
        ),
        AgentStopTold::CannotTellApart => (
            Warning,
            Text::CannotTellAgentsApart,
            Text::CannotTellAgentsApartTold,
            Next::Nothing,
        ),
        AgentStopTold::HasDraft => (
            Warning,
            Text::AgentNotStopped,
            Text::TerminalHasDraft,
            Next::Again,
        ),
        AgentStopTold::NeedsAnswer => (
            Warning,
            Text::AgentNotStopped,
            Text::AnswerBeforeStopping,
            Next::Again,
        ),
        AgentStopTold::NotStopped => (
            Trouble,
            Text::AgentNotStopped,
            Text::StopItInTerminal,
            Next::Terminal,
        ),
        AgentStopTold::StillRunning => (
            Trouble,
            Text::AgentNotStopped,
            Text::StopSentStillRunning,
            Next::Again,
        ),
        AgentStopTold::ChatChanged => (
            Warning,
            Text::AgentNotStopped,
            Text::NotStoppedChatChanged,
            Next::Nothing,
        ),
        AgentStopTold::ReadOnly => (
            Told,
            Text::AgentNotStopped,
            Text::CannotStopReadOnly,
            Next::Nothing,
        ),
        AgentStopTold::HostTooOld => (
            Told,
            Text::AgentNotStopped,
            Text::UpdateToStop,
            Next::Nothing,
        ),
        AgentStopTold::NotSent => (
            Warning,
            Text::AgentNotStopped,
            Text::StopNotSent,
            Next::Nothing,
        ),
        AgentStopTold::Unsure => (
            Warning,
            Text::AgentStopUnsure,
            Text::AgentStopUnsureTold,
            Next::Nothing,
        ),
    }
}

fn of_a_workflow(title: Text, told: Text) -> (Text, Text) {
    let title = match title {
        Text::AgentNotStopped => Text::WorkflowNotStopped,
        title => title,
    };
    let told = match told {
        Text::CannotStopAgentHereTold => Text::CannotStopWorkflowHereTold,
        Text::CannotTellAgentsApartTold => Text::CannotTellWorkflowsApartTold,
        told => told,
    };
    (title, told)
}

fn stop_all(work: &BackgroundWork, chat: &Chat, words: Words, cx: &App) -> Button {
    let (chat, count) = (chat.key.clone(), work.running());
    Button::new("stop-all-agents")
        .plain(cx)
        .label(words.asking(Text::StopAllAgents, cx))
        .disabled(!work.may_stop())
        .on_click(move |_, window, cx| {
            ask_to_stop_all(chat.clone(), count, words, window, cx);
        })
}

fn stop_it(chat: ChatKey, which: Option<WorkToStop>) -> Action {
    match which {
        Some(WorkToStop::Agent(task)) => Action::StopAgent(chat, task),
        Some(WorkToStop::Workflow(run)) => Action::StopWorkflow(chat, run),
        None => Action::StopAgents(chat),
    }
}

pub fn ask_to_stop_one(
    chat: ChatKey,
    which: WorkToStop,
    name: &str,
    words: Words,
    window: &mut Window,
    cx: &mut App,
) {
    let told = match which {
        WorkToStop::Agent(_) => Text::StopAgentTold,
        WorkToStop::Workflow(_) => Text::StopWorkflowTold,
    };
    Question::new(
        words.about(Text::StopAgentAsked, name),
        words.get(told),
        words.get(Text::Stop),
    )
    .or(words.get(Text::Cancel))
    .destructive()
    .ask(window, cx, move |_, cx| {
        let (chat, which) = (chat.clone(), which.clone());
        app::apply_later(stop_it(chat, Some(which)), cx);
    });
}

fn ask_to_stop_all(chat: ChatKey, count: usize, words: Words, window: &mut Window, cx: &mut App) {
    let title = match count {
        1 => words.get(Text::StopOnlyAgentAsked).to_owned(),
        _ => words.counted(Text::StopAllAgentsAsked, count),
    };
    Question::new(
        title,
        words.get(Text::StopAllAgentsTold),
        words.get(Text::Stop),
    )
    .or(words.get(Text::Cancel))
    .destructive()
    .ask(window, cx, move |_, cx| {
        app::apply_later(Action::StopAgents(chat.clone()), cx);
    });
}

pub fn ask_from_menu(
    viewer: &Viewer,
    which: Option<&WorkToStop>,
    window: &mut Window,
    cx: &mut App,
) {
    let desktop = app::desktop(cx);
    let state = desktop.read(cx).state();
    let words = Words(state.language);
    let (Some(view), Some(chat)) = (state.view(viewer), state.chat_in(viewer)) else {
        return;
    };
    let (work, chat) = (&view.background, chat.key.clone());
    let Some(which) = which else {
        let count = work.running();
        return ask_to_stop_all(chat, count, words, window, cx);
    };
    let mut agents = work.agents.iter();
    if let Some(agent) = agents.find(|agent| work.stops(agent).as_ref() == Some(which)) {
        let name = name(agent, &words);
        ask_to_stop_one(chat, which.clone(), &name, words, window, cx);
    }
}

pub fn at_work(
    agents: u64,
    doing: Option<String>,
    since: Option<Timestamp>,
    words: &Words,
    cx: &App,
) -> Div {
    let text = words.get(Text::Working);
    let (one, more) = (Text::OneBackgroundAgent, Text::BackgroundAgentCount);
    let agents = (agents > 0).then(|| words.one_or_more(one, more, agents));
    let since = since.map(|since| working_for(since, words));
    let more = [
        ("doing-now", doing),
        ("working-for", since),
        ("working-with", agents),
    ];
    let more = more.into_iter().filter_map(|(id, told)| {
        let told = told?;
        let shown = labelled(id, Role::Label, told.clone().into())
            .min_w_0()
            .truncate()
            .child(format!("· {told}"));
        Some(shown)
    });
    h_flex()
        .min_w_0()
        .max_w_full()
        .gap(layout::TAG_GAP)
        .text_color(theme::color(Token::StatusWorking, cx))
        .child(
            labelled("at-work", Role::Status, text.into())
                .flex()
                .items_center()
                .gap(layout::GAP)
                .child(Icon::new(IconName::LoaderCircle).size(layout::BADGE_ICON))
                .child(text),
        )
        .children(more)
}
