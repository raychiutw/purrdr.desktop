use std::time::Duration;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Role, ScrollHandle, SharedString, Window,
    div, point, px,
};
use purrdr_desktop_core::{
    AgentRun, BackgroundWork, Chat, ChatView, Desktop, OutputPage, OutputShown, OutputState, Page,
    PageAct, PhaseState, Text, Token, ViewAct, Viewer, Work, WorkState, Workflow, WorkflowAgent,
    WorkflowAgentState, WorkflowPage, WorkflowPhase, WorkflowShown,
};

use crate::agents_view::{Ticks, ask_to_stop_one, minutes_since, name, told_without_the_panel};
use crate::controls::{ButtonLook as _, tool_button, tool_group};
use crate::conversation_view::{ConversationView, failure, wrapped_source};
use crate::keys::{LeavePage, PageDown, PageUp};
use crate::parts::{
    Command, CopyButton, CopyLook, UPDATE, Words, beside_info, explained, heading, labelled, note,
    small_note, title_bar_button,
};
use crate::system::habits;
use crate::{app, layout, theme};

pub const CONTEXT: &str = "Page";
const TICKS_EVERY: Duration = Duration::from_secs(30);

pub struct PageView {
    desktop: Entity<Desktop>,
    viewer: Viewer,
    focus: FocusHandle,
    agent: Entity<ConversationView>,
    scroll: ScrollHandle,
    shown: Option<String>,
    ticks: Ticks,
}

impl PageView {
    pub fn new(
        desktop: Entity<Desktop>,
        viewer: Viewer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&desktop, |this, _, cx| this.follow(cx)).detach();
        let focus = cx.focus_handle().tab_stop(true);
        cx.on_focus(&focus, window, |_, _, cx| cx.notify()).detach();
        cx.on_blur(&focus, window, |_, _, cx| cx.notify()).detach();
        let agent = cx.new(|cx| ConversationView::of_an_agent(desktop.clone(), viewer.clone(), cx));
        Self {
            desktop,
            viewer,
            focus,
            agent,
            scroll: ScrollHandle::new(),
            shown: None,
            ticks: Ticks::new(TICKS_EVERY),
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let page = state.view(&self.viewer).and_then(ChatView::page);
        let shown = page.map(|page| match page {
            Page::Agent(agent) => agent.work.call.clone(),
            Page::Workflow(workflow) => workflow.work.call.clone(),
            Page::Output(output) => output.name.clone(),
        });
        let work = page.and_then(work_of);
        let is_running = work.is_some_and(|work| work.state == WorkState::Running);
        let so_far = page.is_some_and(|page| {
            matches!(page, Page::Output(output) if matches!(output.shown, OutputShown::SoFar { .. }))
        });
        let bottom = -self.scroll.max_offset().y;
        let is_at_the_end = self.scroll.offset().y <= bottom + layout::NEAR_THE_END;
        if shown != self.shown {
            self.shown = shown;
            self.scroll.set_offset(point(px(0.), px(0.)));
        } else if so_far && is_at_the_end {
            self.scroll.scroll_to_bottom();
        }
        self.ticks.follow(is_running, cx);
        cx.notify();
    }

    fn turn_page(&mut self, pages: f32, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let page = state.view(&self.viewer).and_then(ChatView::page);
        if matches!(page, Some(Page::Agent(_))) {
            return self
                .agent
                .update(cx, |agent, cx| agent.turn_page(pages, cx));
        }
        let height = self.scroll.bounds().size.height - layout::PAGE_OVERLAP;
        let furthest = -self.scroll.max_offset().y;
        let mut offset = self.scroll.offset();
        offset.y = (offset.y - height * pages).clamp(furthest, px(0.));
        self.scroll.set_offset(offset);
        cx.notify();
    }

    fn scrolled(&self, id: &'static str, child: impl IntoElement) -> AnyElement {
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                v_flex()
                    .id(id)
                    .test_support()
                    .size_full()
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .child(child),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn too_old(&self, text: Text, words: &Words, cx: &App) -> AnyElement {
        let state = self.desktop.read(cx).state();
        let host = state.chat_in(&self.viewer).map(|chat| chat.host.as_str());
        let told = words.about(Text::RunOnNamedHost, host.unwrap_or_default());
        v_flex()
            .flex_1()
            .w_full()
            .max_w(layout::GUIDE_WIDTH)
            .mx_auto()
            .justify_center()
            .gap(layout::GAP)
            .px(layout::PAGE_INSET)
            .child(beside_info(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(heading(words.get(text), layout::BODY_TEXT))
                    .child(note(&told, cx)),
                cx,
            ))
            .child(Command::new("update-for-page", UPDATE, words))
            .into_any_element()
    }

    fn workflow(&self, page: &WorkflowPage, words: &Words, cx: &App) -> AnyElement {
        let body = match &page.shown {
            WorkflowShown::Loading => return waits(Text::LoadingWorkflow, words, cx),
            WorkflowShown::NothingYet => {
                return middle(
                    MoreIcons::Clock,
                    words.get(Text::WorkflowNotStarted),
                    Some(words.get(Text::WorkflowNotStartedTold)),
                    None,
                    cx,
                );
            }
            WorkflowShown::Unreadable => {
                return middle(
                    IconName::TriangleAlert,
                    words.get(Text::WorkflowUnreadable),
                    None,
                    Some(self.read_again(words, cx)),
                    cx,
                );
            }
            WorkflowShown::HostTooOld => return self.too_old(Text::UpdateToSeeWorkflow, words, cx),
            WorkflowShown::Known(workflow) => stages(workflow, words, cx),
            WorkflowShown::Raw(raw) => v_flex()
                .gap(layout::GAP)
                .child(heading(words.get(Text::RawWorkflow), layout::BODY_TEXT))
                .child(wrapped_source("raw-workflow".into(), raw, cx)),
        };
        let behind = page
            .is_behind
            .then(|| small_note(words.get(Text::WorkflowBehind), cx));
        let body = v_flex()
            .w_full()
            .px(layout::PAGE_INSET)
            .py(layout::PAGE_INSET)
            .gap(layout::MESSAGE_GAP)
            .children(behind)
            .child(body);
        self.scrolled("workflow", body)
    }

    fn output(&self, page: &OutputPage, words: &Words, cx: &App) -> AnyElement {
        let (text, is_cut) = match &page.shown {
            OutputShown::Loading if page.state == OutputState::Running => {
                return waits(Text::LoadingOutputSoFar, words, cx);
            }
            OutputShown::Loading => return waits(Text::LoadingWholeOutput, words, cx),
            OutputShown::NotYet => {
                return middle(
                    MoreIcons::Clock,
                    words.get(Text::OutputNotReadYet),
                    Some(words.get(Text::OutputNotReadYetTold)),
                    None,
                    cx,
                );
            }
            OutputShown::Gone => {
                return middle(
                    MoreIcons::File,
                    words.get(Text::OutputGone),
                    Some(words.get(Text::OutputGoneTold)),
                    Some(back_to_chat(&self.viewer, words, cx)),
                    cx,
                );
            }
            OutputShown::Failed => {
                let title = match page.state {
                    OutputState::Running => Text::OutputSoFarNotRead,
                    _ => Text::OutputNotRead,
                };
                return middle(
                    IconName::TriangleAlert,
                    words.get(title),
                    Some(words.get(Text::OutputNotReadTold)),
                    Some(self.read_again(words, cx)),
                    cx,
                );
            }
            OutputShown::HostTooOld => return self.too_old(Text::UpdateToReadOutput, words, cx),
            OutputShown::Read { text, is_cut, .. } | OutputShown::SoFar { text, is_cut, .. } => {
                (text, *is_cut)
            }
        };
        let cut = is_cut.then(|| {
            explained(
                IconName::Info,
                cx.theme().muted_foreground,
                words.get(match page.shown.is_at_the_limit() {
                    true => Text::OutputCut,
                    false => Text::OutputPartLeftOut,
                }),
                words.get(Text::OutputCutTold),
                None,
                cx,
            )
        });
        let shown = match text.trim() {
            "" => note(words.get(Text::OutputIsEmpty), cx).into_any_element(),
            _ => wrapped_source("whole-output".into(), text, cx).into_any_element(),
        };
        let body = v_flex()
            .w_full()
            .px(layout::PAGE_INSET)
            .py(layout::MESSAGE_GAP)
            .gap(layout::MESSAGE_GAP)
            .children(cut)
            .child(shown)
            .children(how_it_goes(page, words, cx));
        self.scrolled("output", body)
    }

    fn read_again(&self, words: &Words, cx: &App) -> Button {
        let viewer = self.viewer.clone();
        Button::new("read-page-again")
            .plain(cx)
            .label(words.get(Text::TryAgain))
            .on_click(move |_, _, cx| {
                app::act_later(&viewer, ViewAct::InPage(PageAct::ReadAgain), cx);
            })
    }
}

impl Render for PageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let page = state.view(&self.viewer).and_then(ChatView::page);
        let viewer = self.viewer.clone();
        let is_agent = matches!(page, Some(Page::Agent(_)));
        let stopped = told_without_the_panel(state, &viewer, &words, window, cx);
        let content = page.map(|page| match page {
            Page::Agent(_) => div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(self.agent.clone())
                .into_any_element(),
            Page::Workflow(workflow) => self.workflow(workflow, &words, cx),
            Page::Output(output) => self.output(output, &words, cx),
        });
        v_flex()
            .id("page")
            .test_support()
            .size_full()
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.turn_page(-1., cx)))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.turn_page(1., cx)))
            .on_action(move |_: &LeavePage, _, cx| leave(&viewer, cx))
            .bg(cx.theme().background)
            .when(!is_agent, |page| {
                page.pt(habits(cx).title_bar_height).child(
                    div()
                        .flex_none()
                        .w_full()
                        .border_t_1()
                        .border_color(cx.theme().border),
                )
            })
            .children(content)
            .children(stopped.map(|stopped| {
                div()
                    .flex_none()
                    .w_full()
                    .px(layout::PAGE_INSET)
                    .py(layout::GAP)
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(stopped)
            }))
    }
}

fn leave(viewer: &Viewer, cx: &mut App) {
    app::act_later(viewer, ViewAct::InPage(PageAct::Leave), cx);
}

fn work_of(page: &Page) -> Option<&Work> {
    match page {
        Page::Agent(agent) => Some(&agent.work),
        Page::Workflow(workflow) => Some(&workflow.work),
        Page::Output(_) => None,
    }
}

pub fn middle(
    icon: impl Into<Icon>,
    title: &str,
    told: Option<&str>,
    next: Option<Button>,
    cx: &App,
) -> AnyElement {
    v_flex()
        .size_full()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .text_center()
        .gap(layout::GAP)
        .px(layout::PAGE_INSET)
        .child(
            icon.into()
                .size(layout::STEP_SIZE)
                .text_color(cx.theme().muted_foreground),
        )
        .child(heading(title, layout::BODY_TEXT))
        .children(told.map(|told| note(told, cx)))
        .children(next)
        .into_any_element()
}

pub fn back_to_chat(viewer: &Viewer, words: &Words, cx: &App) -> Button {
    let viewer = viewer.clone();
    Button::new("back-to-chat")
        .plain(cx)
        .label(words.get(Text::BackToChat))
        .on_click(move |_, _, cx| leave(&viewer, cx))
}

fn waits(text: Text, words: &Words, cx: &App) -> AnyElement {
    h_flex()
        .flex_1()
        .w_full()
        .items_center()
        .justify_center()
        .gap(layout::GAP)
        .child(Spinner::new().small())
        .child(note(&words.asking(text, cx), cx))
        .into_any_element()
}

fn told_so_far(page: &OutputPage, lines: Option<u64>, words: &Words) -> String {
    match (page.state, lines) {
        _ if page.is_behind => words.get(Text::OutputBehind).to_owned(),
        (OutputState::Running, Some(1)) => words.get(Text::OneLineSoFar).to_owned(),
        (OutputState::Running, Some(count)) => words.counted(Text::LinesSoFar, count),
        (OutputState::Running, None) => words.get(Text::RunningNow).to_owned(),
        _ => words.get(Text::OutputEnds).to_owned(),
    }
}

fn how_it_goes(page: &OutputPage, words: &Words, cx: &App) -> Option<AnyElement> {
    let told = match page.shown {
        OutputShown::SoFar { lines, .. } => told_so_far(page, lines, words),
        OutputShown::Read { .. } if page.is_behind => words.get(Text::OutputNotNewest).to_owned(),
        _ => return None,
    };
    let is_running = page.state == OutputState::Running && !page.is_behind;
    let color = match is_running {
        true => theme::color(Token::StatusWorking, cx),
        false => cx.theme().muted_foreground,
    };
    let shown = labelled("output-so-far", Role::Status, told.clone().into())
        .flex()
        .items_center()
        .gap(layout::GAP)
        .text_size(layout::SMALL_TEXT)
        .text_color(color)
        .when(is_running, |line| {
            line.child(Spinner::new().small().color(color))
        })
        .child(told);
    Some(shown.into_any_element())
}

fn stages(workflow: &Workflow, words: &Words, cx: &App) -> Div {
    let summary = workflow.summary.as_deref();
    let summary = summary.filter(|summary| !summary.is_empty());
    let phases = workflow.phases.iter().enumerate();
    let phases = phases.map(|(place, phase)| stage(place, phase, workflow.is_running, words, cx));
    let log = (!workflow.logs.is_empty()).then(|| {
        v_flex()
            .gap(layout::GAP)
            .child(heading(words.get(Text::WorkflowLog), layout::BODY_TEXT))
            .child(wrapped_source(
                "workflow-log".into(),
                &workflow.logs.join("\n"),
                cx,
            ))
    });
    v_flex()
        .gap(layout::MESSAGE_GAP)
        .children(summary.map(|summary| note(summary, cx)))
        .children(phases)
        .children(log)
}

fn stage(
    place: usize,
    phase: &WorkflowPhase,
    is_running: bool,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let agents = match phase.agents.len() {
        0 => None,
        1 => Some(words.get(Text::OneSubagent).to_owned()),
        count => Some(words.counted(Text::SubagentCount, count)),
    };
    let state = words
        .get(told_state(PhaseState::of(phase, is_running)))
        .to_owned();
    let told = [agents, Some(state)].into_iter().flatten();
    let told = told.collect::<Vec<_>>().join(" · ");
    let title = format!("{}. {}", place + 1, phase.title);
    let detail = phase.detail.as_deref().filter(|detail| !detail.is_empty());
    let last = phase.agents.len().saturating_sub(1);
    let rows = phase.agents.iter().enumerate();
    let rows = rows.map(|(nth, agent)| agent_row((place, nth), agent, nth == last, words, cx));
    let list = (!phase.agents.is_empty()).then(|| {
        v_flex()
            .id(("workflow-agents", place))
            .role(Role::List)
            .aria_label(title.clone())
            .test_support()
            .px(layout::CARD_INSET)
            .rounded(habits(cx).card_radius)
            .bg(theme::color(Token::SurfaceRaised, cx))
            .children(rows)
    });
    v_flex()
        .gap(layout::GAP)
        .child(
            h_flex()
                .gap(layout::GAP)
                .child(heading(&title, layout::BODY_TEXT))
                .child(small_note(&told, cx)),
        )
        .children(detail.map(|detail| small_note(detail, cx)))
        .children(list)
        .into_any_element()
}

fn told_state(state: PhaseState) -> Text {
    match state {
        PhaseState::Running => Text::RunningNow,
        PhaseState::Waiting => Text::WorkWaits,
        PhaseState::Failed => Text::WorkFailed,
        PhaseState::Unknown => Text::WorkUnknown,
        PhaseState::Completed => Text::WorkCompleted,
    }
}

fn agent_row(
    (stage, place): (usize, usize),
    agent: &WorkflowAgent,
    is_last: bool,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let quiet = cx.theme().muted_foreground;
    let (state, mark, said) = match agent.state {
        WorkflowAgentState::Running => (
            Text::RunningNow,
            Icon::new(IconName::LoaderCircle).text_color(theme::color(Token::StatusWorking, cx)),
            &agent.activity,
        ),
        WorkflowAgentState::Completed => (
            Text::WorkCompleted,
            Icon::new(IconName::Check).text_color(theme::color(Token::AccentText, cx)),
            &agent.result,
        ),
        WorkflowAgentState::Failed => (Text::WorkFailed, failure(cx), &agent.error),
        _ => (
            Text::WorkUnknown,
            Icon::new(MoreIcons::Clock).text_color(quiet),
            &agent.activity,
        ),
    };
    let state = words.get(state);
    let said = said.as_ref().filter(|said| !said.is_empty());
    let label = [Some(&*agent.label), Some(state), said.map(String::as_str)];
    let label = label.into_iter().flatten().collect::<Vec<_>>().join(", ");
    let id = SharedString::from(format!("workflow-agent-{stage}-{place}"));
    labelled(id, Role::ListItem, label.into())
        .flex()
        .items_center()
        .gap(layout::GAP)
        .py(layout::GAP)
        .when(!is_last, |row| {
            row.border_b_1().border_color(cx.theme().border)
        })
        .text_size(layout::PANEL_TEXT)
        .child(mark.size(layout::TROUBLE_MARK).flex_none())
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(agent.label.clone())
                .children(said.map(|said| {
                    div()
                        .truncate()
                        .text_size(layout::SMALL_TEXT)
                        .text_color(quiet)
                        .child(said.clone())
                })),
        )
        .child(div().flex_none().text_color(quiet).child(state))
        .into_any_element()
}

pub fn back(viewer: &Viewer, words: &Words, cx: &App) -> Div {
    let (viewer, label) = (viewer.clone(), words.get(Text::BackToChat));
    let button = title_bar_button("leave-page", IconName::ChevronLeft, label, cx)
        .tooltip(label)
        .on_click(move |_, _, cx| leave(&viewer, cx));
    tool_group([button], cx)
}

pub fn title(page: &Page, words: &Words) -> (String, String) {
    let (name, parts) = match page {
        Page::Agent(agent) => {
            let kind = match agent.work.in_background {
                true => Text::BackgroundAgent,
                false => Text::Subagent,
            };
            let name = agent.work.name.clone();
            let name = name.unwrap_or_else(|| words.get(kind).to_owned());
            (name, told_of(kind, &agent.work, words))
        }
        Page::Workflow(page) => {
            let known = match &page.shown {
                WorkflowShown::Known(workflow) => workflow.name.clone(),
                _ => None,
            };
            let name = page.work.name.clone().or(known);
            let name = name.unwrap_or_else(|| words.get(Text::WorkflowRun).to_owned());
            (name, told_of(Text::WorkflowRun, &page.work, words))
        }
        Page::Output(output) => {
            let is_so_far = match output.shown {
                OutputShown::SoFar { .. } | OutputShown::NotYet => true,
                OutputShown::Read { .. } => false,
                _ => matches!(output.state, OutputState::Running | OutputState::Ending),
            };
            let kind = match is_so_far {
                true => Text::OutputSoFar,
                false => Text::WholeOutput,
            };
            let lines = match output.shown {
                OutputShown::Read {
                    lines: Some(lines), ..
                } => Some(lines),
                _ => None,
            };
            let lines = lines.map(|lines| match lines {
                1 => words.get(Text::OneOutputLine).to_owned(),
                count => words.counted(Text::OutputLineCount, count),
            });
            let ended = match output.state {
                OutputState::Failed => Text::StepFailed,
                OutputState::Completed => Text::WorkCompleted,
                OutputState::Running => Text::RunningNow,
                OutputState::Ending | OutputState::Ended => Text::OutputHasEnded,
            };
            let parts = [
                Some(words.get(kind).to_owned()),
                lines,
                Some(words.get(ended).to_owned()),
            ];
            (output.name.clone(), parts.into_iter().flatten().collect())
        }
    };
    (name, parts.join(" · "))
}

fn told_of(kind: Text, work: &Work, words: &Words) -> Vec<String> {
    let state = match work.state {
        WorkState::Running => Text::RunningNow,
        WorkState::Completed => Text::WorkCompleted,
        WorkState::Failed => Text::WorkFailed,
        WorkState::Unknown => Text::WorkUnknown,
    };
    let since = work.since.filter(|_| work.state == WorkState::Running);
    let mut told = vec![words.get(kind).to_owned(), words.get(state).to_owned()];
    told.extend(since.map(|since| minutes_since(since, words)));
    told
}

pub fn action(
    view: &ChatView,
    page: &Page,
    chat: &Chat,
    words: &Words,
    cx: &App,
) -> Option<AnyElement> {
    match page {
        Page::Agent(agent) => stop(&view.background, &agent.work, chat, *words, cx),
        Page::Workflow(workflow) => stop(&view.background, &workflow.work, chat, *words, cx),
        Page::Output(output) => {
            let (OutputShown::Read { text, .. } | OutputShown::SoFar { text, .. }) = &output.shown
            else {
                return None;
            };
            let (name, text) = (Text::CopyOutput, text.to_string());
            let look = CopyLook::Beside(name);
            let copy = CopyButton::new("copy-output", name, look, words, move |_| {
                Some(text.clone())
            });
            Some(copy.into_any_element())
        }
    }
}

fn stop(
    background: &BackgroundWork,
    work: &Work,
    chat: &Chat,
    words: Words,
    cx: &App,
) -> Option<AnyElement> {
    let mut agents = background.agents.iter();
    let agent = agents.find(|agent| agent.call.as_ref() == Some(&work.call))?;
    if agent.run != AgentRun::Running || !background.may_stop() {
        return None;
    }
    let which = background.stops(agent)?;
    let (chat, name) = (chat.key.clone(), name(agent, &words));
    let button = Button::new("stop-this-agent").label(words.asking(Text::StopEllipsis, cx));
    let button = tool_button(button, cx)
        .flex_none()
        .on_click(move |_, window, cx| {
            ask_to_stop_one(chat.clone(), which.clone(), &name, words, window, cx);
        });
    Some(button.into_any_element())
}
