use std::fmt;
use std::sync::{Arc, Weak};

use jiff::Timestamp;
use purrdr_relay_client::{
    Connection, ConversationId, DelegatedState, DelegationKind, Error, OutputId, TaskId, Workflow,
    WorkflowId, WorkflowProgress,
};

use crate::background::{HandedOff, handed_off};
use crate::cause::{Cause, Refusal};
use crate::clean::{clean, one_line};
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
    Workflow(WorkflowPage),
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
    output: OutputId,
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
            DelegationKind::Workflow => Page::Workflow(WorkflowPage {
                work,
                shown: match handed.work.workflow {
                    Some(_) => WorkflowShown::Loading,
                    None => WorkflowShown::NothingYet,
                },
                is_behind: false,
                number,
                conversation: id.clone(),
                run: handed.work.workflow.clone(),
            }),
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
        let step = parent.step(step);
        let output = step.and_then(|step| Some((step, step.result()?.full.clone()?)));
        if let Some((id, (step, output))) = parent.id().zip(output) {
            self.0.push(Page::Output(OutputPage {
                name: step.title(language),
                state: match step.has_failed() {
                    true => OutputState::Failed,
                    false => OutputState::Completed,
                },
                in_background: false,
                is_behind: false,
                shown: OutputShown::Loading,
                number,
                conversation: id.clone(),
                output,
            }));
        }
    }

    pub fn follow(&mut self, chat: &Conversation) {
        for place in 0..self.0.len() {
            let (before, rest) = self.0.split_at_mut(place);
            let (work, run) = match &mut rest[0] {
                Page::Agent(agent) => (&mut agent.work, None),
                Page::Workflow(workflow) => (&mut workflow.work, Some(&mut workflow.run)),
                Page::Output(_) => continue,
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
            (Some(Page::Output(output)), PageNews::Output(shown)) => output.shown = shown,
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
            Self::Output(output) if output.shown == OutputShown::Loading => Some(
                WantedPage::Output(output.conversation.clone(), output.output.clone()),
            ),
            _ => None,
        }
    }

    pub(crate) fn lost_the_line(&mut self) {
        match self {
            Self::Workflow(workflow) if workflow.shown == WorkflowShown::Loading => {
                workflow.shown = WorkflowShown::Unreadable;
            }
            Self::Output(output) if output.shown == OutputShown::Loading => {
                output.shown = OutputShown::Failed;
            }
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
            Self::Output(output) => match (abilities.outputs, &output.shown) {
                (false, OutputShown::Loading) => output.shown = OutputShown::HostTooOld,
                (true, OutputShown::HostTooOld) => output.shown = OutputShown::Loading,
                _ => {}
            },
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

pub(crate) enum WantedPage {
    Workflow(ConversationId, WorkflowId),
    Output(ConversationId, OutputId),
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

fn end_of(text: &str, lines: Option<usize>) -> OutputShown {
    let mut letters = text.char_indices().rev();
    let start = letters.nth(LONGEST_OUTPUT - 1).map_or(0, |(at, _)| at);
    OutputShown::Read {
        text: text[start..].into(),
        lines,
        is_cut: start > 0 || lines.is_none(),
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
