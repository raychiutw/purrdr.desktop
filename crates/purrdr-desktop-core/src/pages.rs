use std::fmt;
use std::sync::{Arc, Weak};

use jiff::Timestamp;
use purrdr_relay_client::{
    Connection, ConversationId, DelegatedState, DelegationKind, Error, OutputId, OutputSoFar,
    RunningOutput, TaskId, Workflow, WorkflowAgentState, WorkflowId, WorkflowPhase,
    WorkflowProgress,
};

use crate::background::{HandedOff, handed_off};
use crate::cause::{Cause, Refusal};
use crate::clean::{clean, one_line};
use crate::message::ToolStep;
use crate::requests::Abilities;
use crate::runner::Hold;
use crate::services::{Event, Reporter};
use crate::{Conversation, Language, RowId};

const LONGEST_OUTPUT: usize = 20_000;
const LONGEST_LETTER: u64 = 4;
const BYTES_READ_FROM_THE_END: u64 = LONGEST_OUTPUT as u64 * LONGEST_LETTER;

#[derive(Clone, Debug, PartialEq)]
pub enum PageAct {
    LoadOlderMessages,
    ToggleSteps(RowId),
    OpenWork(String),
    OpenOutput(RowId),
    ReadAgain,
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkState {
    Running,
    Completed,
    Failed,
    Unknown,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Work {
    pub call: String,
    pub name: Option<String>,
    pub state: WorkState,
    pub since: Option<Timestamp>,
    pub task: Option<TaskId>,
    pub in_background: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Agent(Box<AgentPage>),
    Workflow(Box<WorkflowPage>),
    Output(OutputPage),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentPage {
    pub work: Work,
    pub conversation: Conversation,
}

#[derive(Clone, PartialEq, Eq)]
pub struct WorkflowPage {
    pub work: Work,
    pub shown: WorkflowShown,
    pub is_behind: bool,
    number: u64,
    conversation: ConversationId,
    run: Option<WorkflowId>,
}

#[derive(Clone, PartialEq, Eq)]
pub enum WorkflowShown {
    Loading,
    NothingYet,
    Known(Workflow),
    Raw(String),
    Unreadable,
    HostTooOld,
}

#[derive(Clone, PartialEq, Eq)]
pub struct OutputPage {
    pub name: String,
    pub state: OutputState,
    pub in_background: bool,
    pub is_behind: bool,
    pub shown: OutputShown,
    number: u64,
    conversation: ConversationId,
    step: RowId,
    output: Output,
    reads_again: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseState {
    Running,
    Waiting,
    Failed,
    Unknown,
    Completed,
}

impl PhaseState {
    pub fn of(phase: &WorkflowPhase, is_running: bool) -> Self {
        let has = |state| phase.agents.iter().any(|agent| agent.state == state);
        if has(WorkflowAgentState::Running) {
            Self::Running
        } else if phase.agents.is_empty() && is_running {
            Self::Waiting
        } else if has(WorkflowAgentState::Failed) {
            Self::Failed
        } else if has(WorkflowAgentState::Unrecognized) || phase.agents.is_empty() {
            Self::Unknown
        } else {
            Self::Completed
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
enum Output {
    Running(String),
    Whole(OutputId),
    Told,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputState {
    Running,
    Ending,
    Ended,
    Completed,
    Failed,
}

#[derive(Clone, PartialEq, Eq)]
pub enum OutputShown {
    Loading,
    NotYet,
    SoFar {
        text: Arc<str>,
        lines: Option<u64>,
        is_cut: bool,
    },
    Read {
        text: Arc<str>,
        lines: Option<usize>,
        is_cut: bool,
    },
    Gone,
    Failed,
    HostTooOld,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Pages(Vec<Page>);

impl Pages {
    pub fn front(&self) -> Option<&Page> {
        self.0.last()
    }

    pub fn front_mut(&mut self) -> Option<&mut Page> {
        self.0.last_mut()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn leave(&mut self) {
        self.0.pop();
    }

    pub fn conversation_mut(&mut self) -> Option<&mut Conversation> {
        let mut pages = self.0.iter_mut().rev();
        pages.find_map(|page| match page {
            Page::Agent(agent) => Some(&mut agent.conversation),
            _ => None,
        })
    }

    pub fn agent(&self) -> Option<&AgentPage> {
        let mut pages = self.0.iter().rev();
        pages.find_map(|page| match page {
            Page::Agent(agent) => Some(agent.as_ref()),
            _ => None,
        })
    }

    pub fn followed(&self) -> Option<&ConversationId> {
        self.agent()?.conversation.id()
    }

    pub fn open_work(&mut self, call: &str, chat: &Conversation, number: u64) {
        let parent = conversation_in(&self.0).unwrap_or(chat);
        let handed_off = handed_off(parent.messages());
        let handed = handed_off.iter().find(|handed| handed.work.call == call);
        let Some((id, handed)) = parent.id().zip(handed) else {
            return;
        };
        let work = Work::of(handed);
        self.0.push(match handed.work.kind {
            DelegationKind::Workflow => Page::Workflow(Box::new(WorkflowPage {
                work,
                shown: match handed.work.workflow {
                    Some(_) => WorkflowShown::Loading,
                    None => WorkflowShown::NothingYet,
                },
                is_behind: false,
                number,
                conversation: id.clone(),
                run: handed.work.workflow.clone(),
            })),
            _ => Page::Agent(Box::new(AgentPage {
                work,
                conversation: Conversation::of(Some(id.of_agent_called_by(call)), None),
            })),
        });
    }

    pub fn open_output(
        &mut self,
        step: &RowId,
        chat: &Conversation,
        number: u64,
        language: Language,
    ) {
        let parent = conversation_in(&self.0).unwrap_or(chat);
        let Some((id, step)) = parent.id().zip(parent.step(step)) else {
            return;
        };
        let whole = step.result().and_then(|result| result.full.clone());
        let call = step.call().filter(|_| step.may_print_more());
        let (output, state) = match (whole, call) {
            (Some(whole), _) => (Output::Whole(whole), OutputState::of(step)),
            (None, Some(call)) => (Output::Running(call.to_owned()), OutputState::Running),
            (None, None) => return,
        };
        self.0.push(Page::Output(OutputPage {
            name: step.title(language),
            state,
            in_background: step.runs_in_background(),
            is_behind: false,
            shown: OutputShown::Loading,
            number,
            conversation: id.clone(),
            step: step.id().clone(),
            output,
            reads_again: false,
        }));
    }

    pub fn follow(&mut self, chat: &Conversation, last_number: &mut u64) {
        for place in 0..self.0.len() {
            let (before, rest) = self.0.split_at_mut(place);
            let (work, run) = match &mut rest[0] {
                Page::Agent(agent) => (&mut agent.work, None),
                Page::Workflow(workflow) => (&mut workflow.work, Some(&mut workflow.run)),
                Page::Output(output) => {
                    let parent = conversation_in(before).unwrap_or(chat);
                    if let Some(step) = parent.step(&output.step) {
                        output.follow(step, last_number);
                    }
                    continue;
                }
            };
            let parent = conversation_in(before).unwrap_or(chat);
            let handed_off = handed_off(parent.messages());
            let handed = handed_off
                .iter()
                .find(|handed| handed.work.call == work.call);
            if let Some(handed) = handed {
                *work = Work::of(handed);
                if let Some(run) = run {
                    run.clone_from(&handed.work.workflow);
                }
            }
        }
    }

    pub fn heard(&mut self, number: u64, news: PageNews) {
        let page = self.0.iter_mut().find(|page| page.number() == Some(number));
        match (page, news) {
            (Some(Page::Workflow(workflow)), PageNews::Workflow(news)) => workflow.heard(news),
            (Some(Page::Output(output)), PageNews::Output(shown)) => output.read(shown),
            (Some(Page::Output(output)), PageNews::Running(news)) => output.heard(news),
            _ => {}
        }
    }
}

fn conversation_in(pages: &[Page]) -> Option<&Conversation> {
    let mut pages = pages.iter().rev();
    pages.find_map(|page| match page {
        Page::Agent(agent) => Some(&agent.conversation),
        _ => None,
    })
}

impl Page {
    pub(crate) fn number(&self) -> Option<u64> {
        match self {
            Self::Agent(_) => None,
            Self::Workflow(workflow) => Some(workflow.number),
            Self::Output(output) => Some(output.number),
        }
    }

    pub(crate) fn wanted(&self) -> Option<WantedPage> {
        match self {
            Self::Workflow(workflow) if workflow.goes_on() => Some(WantedPage::Workflow(
                workflow.conversation.clone(),
                workflow.run.clone()?,
            )),
            Self::Output(output) => output.wanted(),
            _ => None,
        }
    }

    pub(crate) fn lost_the_line(&mut self) {
        match self {
            Self::Workflow(workflow) if workflow.shown == WorkflowShown::Loading => {
                workflow.shown = WorkflowShown::Unreadable;
            }
            Self::Output(output) => output.lost_the_line(),
            _ => {}
        }
    }

    pub(crate) fn learn_ability(&mut self, abilities: Abilities) {
        match self {
            Self::Workflow(workflow) => {
                let is_old = workflow.shown == WorkflowShown::HostTooOld;
                if !abilities.workflows && !workflow.has_content() {
                    workflow.shown = WorkflowShown::HostTooOld;
                } else if abilities.workflows && is_old {
                    workflow.shown = WorkflowShown::Loading;
                }
            }
            Self::Output(output) => {
                let is_able = match output.output {
                    Output::Running(_) => abilities.running_output,
                    Output::Whole(_) => abilities.outputs,
                    Output::Told => true,
                };
                match (is_able, &output.shown) {
                    (false, shown) if shown.goes_on() => output.shown = OutputShown::HostTooOld,
                    (true, OutputShown::HostTooOld) => output.shown = OutputShown::Loading,
                    _ => {}
                }
            }
            Self::Agent(_) => {}
        }
    }
}

impl Work {
    fn of(handed: &HandedOff) -> Self {
        let HandedOff { work, since } = handed;
        let name = work.title.as_deref().or(work.agent.as_deref());
        let name = name.map(one_line).filter(|name| !name.is_empty());
        Self {
            call: work.call.clone(),
            name,
            state: match work.state {
                DelegatedState::Running => WorkState::Running,
                DelegatedState::Completed => WorkState::Completed,
                DelegatedState::Failed => WorkState::Failed,
                _ => WorkState::Unknown,
            },
            since: *since,
            task: work.task.clone(),
            in_background: work.in_background,
        }
    }
}

impl WorkflowPage {
    fn has_content(&self) -> bool {
        matches!(self.shown, WorkflowShown::Known(_) | WorkflowShown::Raw(_))
    }

    fn goes_on(&self) -> bool {
        match &self.shown {
            WorkflowShown::Known(known) => known.is_running,
            WorkflowShown::HostTooOld => false,
            _ => true,
        }
    }

    fn heard(&mut self, news: Result<WorkflowProgress, Cause>) {
        self.is_behind = news.is_err() && self.has_content();
        self.shown = match news {
            Ok(WorkflowProgress::Known(workflow)) => WorkflowShown::Known(workflow),
            Ok(WorkflowProgress::Raw(raw)) => WorkflowShown::Raw(raw),
            Ok(_) => WorkflowShown::Unreadable,
            Err(_) if self.has_content() => return,
            Err(Cause::Refused(Refusal::NoConversation)) => WorkflowShown::NothingYet,
            Err(Cause::HostTooOld) => WorkflowShown::HostTooOld,
            Err(Cause::Line(_)) => return,
            Err(_) => WorkflowShown::Unreadable,
        };
    }
}

impl OutputState {
    fn of(step: &ToolStep) -> Self {
        match step.has_failed() {
            true => Self::Failed,
            false => Self::Completed,
        }
    }
}

impl OutputShown {
    fn goes_on(&self) -> bool {
        matches!(self, Self::Loading | Self::NotYet | Self::SoFar { .. })
    }

    pub fn is_at_the_limit(&self) -> bool {
        match self {
            Self::SoFar { text, .. } | Self::Read { text, .. } => {
                text.chars().nth(LONGEST_OUTPUT - 1).is_some()
            }
            _ => false,
        }
    }

    fn has_text(&self) -> bool {
        matches!(self, Self::SoFar { .. } | Self::Read { .. })
    }
}

impl OutputPage {
    fn wanted(&self) -> Option<WantedPage> {
        let conversation = self.conversation.clone();
        let goes_on = self.shown.goes_on();
        match &self.output {
            Output::Whole(output) if goes_on || self.reads_again => {
                Some(WantedPage::Output(conversation, output.clone()))
            }
            Output::Running(call) if self.state == OutputState::Running => {
                let is_read = goes_on || self.shown == OutputShown::Failed;
                is_read.then(|| WantedPage::Running(conversation, call.clone()))
            }
            _ => None,
        }
    }

    fn follow(&mut self, step: &ToolStep, last_number: &mut u64) {
        if !matches!(self.output, Output::Running(_)) {
            return;
        }
        self.in_background = step.runs_in_background();
        let mut start_again = || {
            *last_number += 1;
            *last_number
        };
        if self.in_background {
            if self.state == OutputState::Ending {
                self.state = OutputState::Running;
                self.number = start_again();
            }
            return;
        }
        let Some(result) = step.result().filter(|result| !result.is_left_out) else {
            return;
        };
        self.state = OutputState::of(step);
        self.is_behind = false;
        if let Some(whole) = &result.full {
            self.output = Output::Whole(whole.clone());
            self.number = start_again();
            if !self.shown.has_text() {
                self.shown = OutputShown::Loading;
            }
            return;
        }
        self.output = Output::Told;
        self.shown = match result.truncated {
            true => OutputShown::Gone,
            false => end_of(&result.text, Some(result.text.lines().count())),
        };
    }

    pub(crate) fn read_again(&mut self) {
        let has_text = self.shown.has_text();
        match self.output {
            Output::Told => {}
            Output::Running(_) if self.state != OutputState::Running => {}
            Output::Whole(_) => {
                self.reads_again = true;
                if !has_text {
                    self.shown = OutputShown::Loading;
                }
            }
            Output::Running(_) if has_text => {}
            Output::Running(_) => self.shown = OutputShown::Loading,
        }
    }

    fn read(&mut self, shown: OutputShown) {
        self.reads_again = false;
        self.is_behind = matches!(self.shown, OutputShown::Read { .. }) && !shown.has_text();
        if !self.is_behind {
            self.shown = shown;
        }
    }

    fn heard(&mut self, news: RunningNews) {
        if !matches!(self.output, Output::Running(_)) {
            return;
        }
        self.is_behind = false;
        match news {
            RunningNews::SoFar(shown) => self.shown = shown,
            RunningNews::Ended(Some(shown)) => {
                self.shown = shown;
                self.state = OutputState::Ended;
            }
            RunningNews::Ended(None) if self.in_background => {
                self.shown = OutputShown::Gone;
                self.state = OutputState::Ended;
            }
            RunningNews::Ended(None) => {
                self.state = OutputState::Ending;
                if !self.shown.has_text() {
                    self.shown = OutputShown::NotYet;
                }
            }
            RunningNews::NotYet | RunningNews::NotRead if self.shown.has_text() => {
                self.is_behind = true;
            }
            RunningNews::NotYet => self.shown = OutputShown::NotYet,
            RunningNews::NotRead => self.shown = OutputShown::Failed,
        }
    }

    fn lost_the_line(&mut self) {
        match self.shown {
            OutputShown::Loading => self.shown = OutputShown::Failed,
            OutputShown::SoFar { .. } => self.is_behind = true,
            OutputShown::Read { .. } if self.reads_again => self.is_behind = true,
            _ => {}
        }
    }
}

pub(crate) enum WantedPage {
    Workflow(ConversationId, WorkflowId),
    Output(ConversationId, OutputId),
    Running(ConversationId, String),
}

pub(crate) struct ToReadPage {
    pub number: u64,
    pub connection: Arc<Connection>,
    pub wanted: WantedPage,
}

pub(crate) struct PageRead {
    pub number: u64,
    pub connection: Weak<Connection>,
    pub _hold: Hold,
}

pub(crate) enum PageNews {
    Workflow(Result<WorkflowProgress, Cause>),
    Output(OutputShown),
    Running(RunningNews),
}

pub(crate) enum RunningNews {
    SoFar(OutputShown),
    Ended(Option<OutputShown>),
    NotYet,
    NotRead,
}

impl RunningNews {
    fn of(update: Result<RunningOutput, Error>) -> Self {
        match update {
            Ok(RunningOutput::Running(output)) => {
                let (text, is_cut) = kept_of(&output);
                Self::SoFar(OutputShown::SoFar {
                    text,
                    lines: output.lines,
                    is_cut,
                })
            }
            Ok(RunningOutput::Finished(output)) => Self::Ended(output.map(ended)),
            Ok(_) => Self::NotYet,
            Err(_) => Self::NotRead,
        }
    }
}

fn kept_of(output: &OutputSoFar) -> (Arc<str>, bool) {
    let (text, is_cut) = last_of(&clean(&output.text));
    (text, is_cut || output.is_partial)
}

fn ended(output: OutputSoFar) -> OutputShown {
    let (text, is_cut) = kept_of(&output);
    OutputShown::Read {
        text,
        lines: output.lines.and_then(|lines| usize::try_from(lines).ok()),
        is_cut,
    }
}

impl ToReadPage {
    pub async fn run(self, reporter: Reporter) {
        let Self {
            number,
            connection,
            wanted,
        } = self;
        match wanted {
            WantedPage::Workflow(conversation, run) => {
                let mut updates = connection.workflow(&conversation, &run);
                drop(connection);
                while let Some(update) = updates.next().await {
                    let update = update.map(cleaned).map_err(Cause::from);
                    reporter.report(Event::Page(number, PageNews::Workflow(update)));
                }
            }
            WantedPage::Output(conversation, output) => {
                let read = read_output(&connection, &conversation, &output).await;
                let shown = read.unwrap_or_else(|error| match error {
                    Error::OutputGone | Error::ConversationUnavailable => OutputShown::Gone,
                    Error::HostTooOld => OutputShown::HostTooOld,
                    _ => OutputShown::Failed,
                });
                reporter.report(Event::Page(number, PageNews::Output(shown)));
            }
            WantedPage::Running(conversation, call) => {
                let mut updates = connection.running_output(&conversation, &call);
                drop(connection);
                while let Some(update) = updates.next().await {
                    let news = PageNews::Running(RunningNews::of(update));
                    reporter.report(Event::Page(number, news));
                }
            }
        }
    }
}

async fn read_output(
    connection: &Connection,
    conversation: &ConversationId,
    output: &OutputId,
) -> Result<OutputShown, Error> {
    let first = connection.tool_output(conversation, output, 0).await?;
    if first.next.is_none() {
        let text = clean(&first.text);
        let lines = text.lines().count();
        return Ok(end_of(&text, Some(lines)));
    }
    let from = first.total_bytes.saturating_sub(BYTES_READ_FROM_THE_END);
    for inside_a_letter in 0..LONGEST_LETTER {
        let from = from + inside_a_letter;
        match connection.tool_output(conversation, output, from).await {
            Ok(page) => return Ok(end_of(&clean(&page.text), None)),
            Err(Error::OutputGone) => {}
            Err(error) => return Err(error),
        }
    }
    Err(Error::OutputGone)
}

fn last_of(text: &str) -> (Arc<str>, bool) {
    let mut letters = text.char_indices().rev();
    let start = letters.nth(LONGEST_OUTPUT - 1).map_or(0, |(at, _)| at);
    (text[start..].into(), start > 0)
}

fn end_of(text: &str, lines: Option<usize>) -> OutputShown {
    let (text, is_cut) = last_of(text);
    OutputShown::Read {
        text,
        lines,
        is_cut: is_cut || lines.is_none(),
    }
}

fn cleaned(progress: WorkflowProgress) -> WorkflowProgress {
    let line = |text: &mut String| *text = one_line(text);
    match progress {
        WorkflowProgress::Known(mut workflow) => {
            workflow.name.iter_mut().for_each(line);
            workflow.summary.iter_mut().for_each(line);
            workflow.logs.iter_mut().for_each(line);
            for phase in &mut workflow.phases {
                line(&mut phase.title);
                phase.detail.iter_mut().for_each(line);
                for agent in &mut phase.agents {
                    line(&mut agent.label);
                    agent.model.iter_mut().for_each(line);
                    agent.activity.iter_mut().for_each(line);
                    agent.result.iter_mut().for_each(line);
                    agent.error.iter_mut().for_each(line);
                }
            }
            WorkflowProgress::Known(workflow)
        }
        WorkflowProgress::Raw(raw) => WorkflowProgress::Raw(clean(&raw)),
        progress => progress,
    }
}

impl fmt::Debug for Work {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Work")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for WorkflowPage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WorkflowPage")
            .field("work", &self.work)
            .field("shown", &self.shown)
            .field("is_behind", &self.is_behind)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for WorkflowShown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Loading => "Loading",
            Self::NothingYet => "NothingYet",
            Self::Known(_) => "Known(..)",
            Self::Raw(_) => "Raw(..)",
            Self::Unreadable => "Unreadable",
            Self::HostTooOld => "HostTooOld",
        })
    }
}

impl fmt::Debug for OutputPage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OutputPage")
            .field("shown", &self.shown)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for OutputShown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Loading => "Loading",
            Self::NotYet => "NotYet",
            Self::SoFar { .. } => "SoFar(..)",
            Self::Read { .. } => "Read(..)",
            Self::Gone => "Gone",
            Self::Failed => "Failed",
            Self::HostTooOld => "HostTooOld",
        })
    }
}
