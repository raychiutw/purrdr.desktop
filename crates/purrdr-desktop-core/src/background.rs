use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Weak};

use jiff::Timestamp;
use purrdr_relay_client::{
    self as relay, Connection, ConversationId, Delegated, DelegatedState, DelegationKind,
    DelegationResult, Error, Message, Part, StopOneOutcome, StopOutcome, StopReport, TaskId,
    WorkflowId, WorkflowProgress, delegated,
};

use crate::cause::{Cause, Refusal};
use crate::clean::one_line;
use crate::message::Prepared;
use crate::runner::{Held, Hold};
use crate::services::{Event, Reporter};
use crate::{Blocked, ChatKey, ChatStatus, HostId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentRun {
    Running,
    Stopping,
    Stopped(Option<Timestamp>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkToStop {
    Agent(TaskId),
    Workflow(WorkflowId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkflowPhaseNow {
    pub number: u64,
    pub of: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowRun {
    pub id: WorkflowId,
    pub can_stop: bool,
    pub phase: Option<WorkflowPhaseNow>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct BackgroundAgent {
    pub name: String,
    pub kind: Option<String>,
    pub task: Option<TaskId>,
    pub call: Option<String>,
    pub since: Option<Timestamp>,
    pub run: AgentRun,
    pub workflow: Option<WorkflowRun>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentStopTold {
    Stopped,
    StoppedLeavingCommands(Option<u64>),
    Requested,
    TerminalLeftOnIt,
    Gone,
    Unsupported,
    CannotTellApart,
    HasDraft,
    NeedsAnswer,
    NotStopped,
    StillRunning,
    ChatChanged,
    ReadOnly,
    HostTooOld,
    NotSent,
    Unsure,
}

#[derive(Clone, PartialEq, Eq)]
pub struct AgentStop {
    pub which: Option<WorkToStop>,
    pub name: Option<String>,
    pub told: Option<AgentStopTold>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackgroundWork {
    pub agents: Vec<BackgroundAgent>,
    pub can_stop_one: bool,
    pub can_stop_all: bool,
    pub blocked: Option<Blocked>,
    pub stop: Option<AgentStop>,
    pub host_is_too_old: bool,
}

impl fmt::Debug for BackgroundAgent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BackgroundAgent")
            .field("run", &self.run)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for AgentStop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AgentStop")
            .field("told", &self.told)
            .finish_non_exhaustive()
    }
}

impl BackgroundWork {
    pub fn running(&self) -> usize {
        let agents = self.agents.iter();
        agents
            .filter(|agent| agent.workflow.is_none() && !matches!(agent.run, AgentRun::Stopped(_)))
            .count()
    }

    pub fn has_running(&self) -> bool {
        let mut agents = self.agents.iter();
        agents.any(|agent| !matches!(agent.run, AgentRun::Stopped(_)))
    }

    pub fn is_empty(&self) -> bool {
        self.agents.is_empty() && self.stop.is_none() && !self.host_is_too_old
    }

    pub fn under_way(&self) -> usize {
        let agents = self.agents.iter();
        agents
            .filter(|agent| !matches!(agent.run, AgentRun::Stopped(_)))
            .count()
    }

    pub fn stops(&self, agent: &BackgroundAgent) -> Option<WorkToStop> {
        if matches!(agent.run, AgentRun::Stopped(_)) {
            return None;
        }
        match &agent.workflow {
            Some(run) => run.can_stop.then(|| WorkToStop::Workflow(run.id.clone())),
            None => {
                let task = agent.task.clone().filter(|_| self.can_stop_one);
                task.map(WorkToStop::Agent)
            }
        }
    }

    pub fn may_stop(&self) -> bool {
        let is_stopping = self.stop.as_ref().is_some_and(|stop| stop.told.is_none());
        self.blocked.is_none() && !is_stopping
    }
}

pub(crate) fn about_delegation(message: &Message) -> Option<Message> {
    let is_about = |part: &Part| {
        matches!(
            part,
            Part::Delegation { .. } | Part::ToolResult { .. } | Part::TaskEnded { .. }
        )
    };
    if !message.parts.iter().any(is_about) {
        return None;
    }
    let parts = message.parts.iter().filter(|part| is_about(part)).cloned();
    let parts = parts.map(|part| match part {
        Part::ToolResult {
            call,
            failed,
            truncated,
            full,
            delegation,
            ..
        } => Part::ToolResult {
            call,
            text: String::new(),
            failed,
            truncated,
            full,
            delegation,
        },
        part => part,
    });
    Some(Message {
        id: message.id.clone(),
        role: message.role,
        sent_at: None,
        parts: parts.collect(),
    })
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct HandedOff {
    pub work: Delegated,
    pub since: Option<Timestamp>,
}

pub(crate) fn handed_off(messages: &[Arc<Prepared>]) -> Vec<HandedOff> {
    let about = messages
        .iter()
        .filter_map(|message| message.delegation.as_ref());
    let mut began: HashMap<&str, Option<Timestamp>> = HashMap::new();
    let mut resumed: HashMap<&TaskId, Option<Timestamp>> = HashMap::new();
    for message in messages {
        for part in message.delegation.iter().flat_map(|about| &about.parts) {
            match part {
                Part::Delegation {
                    call: Some(call), ..
                } => {
                    began.entry(call).or_insert(message.at);
                }
                Part::ToolResult {
                    failed: false,
                    delegation: Some(DelegationResult::Resumed { task: Some(task) }),
                    ..
                } => {
                    resumed.insert(task, message.at);
                }
                _ => {}
            }
        }
    }
    let work = delegated(about).into_iter().map(|work| {
        let again = work.task.as_ref().and_then(|task| resumed.get(task));
        let since = again.or(began.get(&*work.call)).copied().flatten();
        HandedOff { work, since }
    });
    work.collect()
}

fn is_background_agent(handed: &&HandedOff) -> bool {
    handed.work.kind == DelegationKind::Agent
        && handed.work.in_background
        && handed.work.state == DelegatedState::Running
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    One,
    All,
    Nothing,
}

pub(crate) struct Wanted {
    pub chat: ChatKey,
    pub known: relay::Chat,
    pub status: ChatStatus,
    pub handed_off: Vec<HandedOff>,
    pub reach: Option<Reach>,
    pub can_read: bool,
}

pub(crate) struct ToReadAgents {
    chat: ChatKey,
    known: relay::Chat,
    turn: u64,
}

pub(crate) struct AgentsRead {
    chat: ChatKey,
    turn: u64,
    result: Result<Option<Vec<relay::BackgroundAgent>>, Error>,
}

pub(crate) struct ToStopAgents {
    chat: ChatKey,
    known: relay::Chat,
    which: Option<WorkToStop>,
    turn: u64,
}

pub(crate) struct ToFollowWorkflow {
    number: u64,
    connection: Arc<Connection>,
    conversation: ConversationId,
    run: WorkflowId,
}

#[derive(Clone, Copy)]
pub(crate) struct WorkflowSeen {
    is_running: bool,
    can_stop: bool,
    phase: Option<WorkflowPhaseNow>,
}

pub(crate) struct AgentsStopped {
    chat: ChatKey,
    turn: u64,
    told: AgentStopTold,
}

impl ToReadAgents {
    pub fn host(&self) -> &HostId {
        self.chat.host()
    }

    pub async fn run(self, connection: &Connection) -> AgentsRead {
        AgentsRead {
            result: connection.background_agents(&self.known).await,
            chat: self.chat,
            turn: self.turn,
        }
    }
}

impl ToStopAgents {
    pub async fn run(self, connection: &Connection) -> AgentsStopped {
        let told = match &self.which {
            Some(WorkToStop::Agent(task)) => {
                connection.stop_one(&self.known, task).await.map(one_told)
            }
            Some(WorkToStop::Workflow(run)) => {
                let stopped = connection.stop_workflow(&self.known, run).await;
                stopped.map(one_told)
            }
            None => connection.stop_background(&self.known).await.map(all_told),
        };
        AgentsStopped {
            chat: self.chat,
            turn: self.turn,
            told: told.unwrap_or_else(|error| why_not(Cause::from(error))),
        }
    }
}

impl ToFollowWorkflow {
    pub async fn run(self, reporter: Reporter) {
        let mut updates = self.connection.workflow(&self.conversation, &self.run);
        drop(self.connection);
        while let Some(update) = updates.next().await {
            if let Ok(progress) = update {
                let seen = WorkflowSeen::of(&progress);
                reporter.report(Event::Workflow(self.number, seen));
            }
        }
    }
}

impl WorkflowSeen {
    fn of(progress: &WorkflowProgress) -> Self {
        match progress {
            WorkflowProgress::Known(workflow) => Self {
                is_running: workflow.is_running,
                can_stop: workflow.can_stop,
                phase: workflow.current_phase.map(|number| WorkflowPhaseNow {
                    number,
                    of: workflow.phase_count,
                }),
            },
            _ => Self {
                is_running: true,
                can_stop: false,
                phase: None,
            },
        }
    }
}

fn one_told(outcome: StopOneOutcome) -> AgentStopTold {
    match outcome {
        StopOneOutcome::Stopped => AgentStopTold::Stopped,
        StopOneOutcome::StoppedLeavingCommands(left) => AgentStopTold::StoppedLeavingCommands(left),
        StopOneOutcome::TerminalLeftOnIt => AgentStopTold::TerminalLeftOnIt,
        StopOneOutcome::Gone => AgentStopTold::Gone,
        StopOneOutcome::Unsupported => AgentStopTold::Unsupported,
        StopOneOutcome::CannotTellApart => AgentStopTold::CannotTellApart,
        StopOneOutcome::HasDraft => AgentStopTold::HasDraft,
        StopOneOutcome::NeedsAnswer => AgentStopTold::NeedsAnswer,
        StopOneOutcome::NotStopped => AgentStopTold::NotStopped,
        _ => AgentStopTold::Unsure,
    }
}

fn all_told(report: StopReport) -> AgentStopTold {
    let commands = report.background_commands.filter(|left| *left > 0);
    let agents = report.background_agents.filter(|left| *left > 0);
    match report.outcome {
        StopOutcome::Stopped if agents.is_some() => AgentStopTold::StillRunning,
        StopOutcome::Stopped if commands.is_some() => {
            AgentStopTold::StoppedLeavingCommands(commands)
        }
        StopOutcome::Stopped => AgentStopTold::Stopped,
        StopOutcome::Requested => AgentStopTold::Requested,
        StopOutcome::NothingRunning => AgentStopTold::Gone,
        StopOutcome::NeedsAnswer => AgentStopTold::NeedsAnswer,
        StopOutcome::OnlyBackground | StopOutcome::NotStopped => AgentStopTold::StillRunning,
        StopOutcome::Unsupported => AgentStopTold::Unsupported,
    }
}

fn why_not(cause: Cause) -> AgentStopTold {
    match cause {
        Cause::OutcomeUnknown => AgentStopTold::Unsure,
        Cause::HostTooOld => AgentStopTold::HostTooOld,
        Cause::Refused(Refusal::ReadOnly) => AgentStopTold::ReadOnly,
        Cause::Refused(Refusal::ChatChanged) => AgentStopTold::ChatChanged,
        Cause::Refused(Refusal::NeedsAnswer) => AgentStopTold::NeedsAnswer,
        Cause::Line(_) => AgentStopTold::NotSent,
        _ => AgentStopTold::NotStopped,
    }
}

struct Target {
    which: Option<WorkToStop>,
    agent: Option<BackgroundAgent>,
    name: Option<String>,
    told: Option<AgentStopTold>,
}

struct Followed {
    number: u64,
    connection: Weak<Connection>,
    _hold: Hold,
}

#[derive(Default)]
struct Run {
    call: String,
    followed: Option<Followed>,
    seen: Option<WorkflowSeen>,
}

struct Seen {
    conversation: Option<ConversationId>,
    is_wanted: bool,
    is_busy: bool,
    handed_off: Vec<HandedOff>,
    reach: Reach,
    listed: Option<Option<Vec<relay::BackgroundAgent>>>,
    turn: u64,
    is_reading: bool,
    is_due: bool,
    stop: Option<Target>,
    stopped: Vec<BackgroundAgent>,
    runs: HashMap<WorkflowId, Run>,
}

impl Seen {
    fn new(conversation: Option<ConversationId>, reach: Reach, turn: u64) -> Self {
        Self {
            conversation,
            is_wanted: true,
            is_busy: false,
            handed_off: Vec::new(),
            reach,
            listed: None,
            turn,
            is_reading: false,
            is_due: true,
            stop: None,
            stopped: Vec::new(),
            runs: HashMap::new(),
        }
    }

    fn may_change(&self) -> bool {
        let has_work = matches!(&self.listed, Some(Some(listed)) if !listed.is_empty());
        self.reach == Reach::One && (self.is_busy || has_work)
    }

    fn stops_one(&self) -> bool {
        self.reach == Reach::One && !matches!(self.listed, Some(None))
    }

    fn is_stopping(&self, is_this: impl Fn(Option<&WorkToStop>) -> bool) -> bool {
        let stop = self.stop.as_ref().filter(|stop| stop.told.is_none());
        stop.is_some_and(|stop| is_this(stop.which.as_ref()))
    }

    fn running(&self) -> Vec<BackgroundAgent> {
        let run = |task: Option<&TaskId>| {
            let is_this = self.is_stopping(|which| match which {
                Some(WorkToStop::Agent(wanted)) => Some(wanted) == task,
                Some(WorkToStop::Workflow(_)) => false,
                None => true,
            });
            match is_this {
                true => AgentRun::Stopping,
                false => AgentRun::Running,
            }
        };
        if let Some(Some(listed)) = &self.listed {
            let agents = listed.iter().map(|agent| {
                let mut handed_off = self.handed_off.iter().rev();
                let handed = handed_off
                    .find(|handed| agent.task.is_some() && handed.work.task == agent.task);
                BackgroundAgent {
                    name: one_line(&agent.name),
                    kind: agent.kind.as_deref().map(one_line),
                    task: agent.task.clone(),
                    call: handed.map(|handed| handed.work.call.clone()),
                    since: handed.and_then(|handed| handed.since),
                    run: run(agent.task.as_ref()),
                    workflow: None,
                }
            });
            return agents.collect();
        }
        let agents = self.handed_off.iter().filter(is_background_agent);
        let agents = agents.map(|handed| {
            let work = &handed.work;
            let name = work.title.as_deref().or(work.agent.as_deref());
            BackgroundAgent {
                name: name.map(one_line).unwrap_or_default(),
                kind: work.agent.as_deref().map(one_line),
                task: None,
                call: Some(work.call.clone()),
                since: handed.since,
                run: run(None),
                workflow: None,
            }
        });
        agents.collect()
    }

    fn workflows(&self) -> impl Iterator<Item = BackgroundAgent> {
        self.handed_off.iter().filter_map(|handed| {
            let HandedOff { work, since } = handed;
            let id = work.workflow.as_ref()?;
            let is_latest = self.latest_start(id) == Some(&work.call);
            let seen = self.runs.get(id).and_then(|run| run.seen);
            let has_ended = seen.is_some_and(|seen| !seen.is_running);
            let is_running = work.kind == DelegationKind::Workflow
                && work.state == DelegatedState::Running
                && is_latest
                && !has_ended
                && !self.has_stopped(Some(&work.call), None);
            let is_this =
                |which: Option<&WorkToStop>| matches!(which, Some(WorkToStop::Workflow(run)) if run == id);
            is_running.then(|| BackgroundAgent {
                name: work.title.as_deref().map(one_line).unwrap_or_default(),
                kind: None,
                task: None,
                call: Some(work.call.clone()),
                since: *since,
                run: match self.is_stopping(is_this) {
                    true => AgentRun::Stopping,
                    false => AgentRun::Running,
                },
                workflow: Some(WorkflowRun {
                    id: id.clone(),
                    can_stop: seen.is_some_and(|seen| seen.can_stop),
                    phase: seen.and_then(|seen| seen.phase),
                }),
            })
        })
    }

    fn latest_start(&self, run: &WorkflowId) -> Option<&String> {
        let mut handed_off = self.handed_off.iter().rev();
        let latest = handed_off.find(|handed| handed.work.workflow.as_ref() == Some(run))?;
        Some(&latest.work.call)
    }

    fn forget_earlier_runs(&mut self) {
        let mut runs = std::mem::take(&mut self.runs);
        runs.retain(|id, run| self.latest_start(id) == Some(&run.call));
        self.runs = runs;
    }

    fn workflow_name(&self, which: &WorkToStop) -> Option<String> {
        let WorkToStop::Workflow(run) = which else {
            return None;
        };
        let mut handed_off = self.handed_off.iter();
        let handed = handed_off.find(|handed| handed.work.workflow.as_ref() == Some(run))?;
        handed.work.title.as_deref().map(one_line)
    }

    fn has_stopped(&self, call: Option<&String>, task: Option<&TaskId>) -> bool {
        self.stopped.iter().any(|ended| {
            call.is_some() && ended.call.as_ref() == call
                || task.is_some() && ended.task.as_ref() == task
        })
    }

    fn at_work(&self, which: Option<&WorkToStop>) -> Vec<BackgroundAgent> {
        let mut running = self.running();
        match which {
            None => {}
            Some(WorkToStop::Agent(task)) => {
                running.retain(|agent| agent.task.as_ref() == Some(task));
            }
            Some(WorkToStop::Workflow(run)) => {
                let is_this = |agent: &BackgroundAgent| {
                    agent.workflow.as_ref().is_some_and(|work| work.id == *run)
                };
                running = self.workflows().filter(is_this).collect();
            }
        }
        running
    }

    fn follow_runs(
        &mut self,
        connection: Option<&Arc<Connection>>,
        last_number: &mut u64,
    ) -> Vec<(ToFollowWorkflow, Held)> {
        let (Some(connection), Some(conversation)) = (connection, self.conversation.clone()) else {
            for run in self.runs.values_mut() {
                run.followed = None;
            }
            return Vec::new();
        };
        let running = self.workflows();
        let running = running.filter_map(|work| Some((work.workflow?.id, work.call?)));
        let running: Vec<_> = running.collect();
        for (id, run) in &mut self.runs {
            if running.iter().all(|(running, _)| running != id) {
                run.followed = None;
            }
        }
        let line = Arc::downgrade(connection);
        let mut to_follow = Vec::new();
        for (id, call) in running {
            let run = self.runs.entry(id.clone()).or_default();
            run.call = call;
            let followed = run.followed.as_ref();
            if followed.is_some_and(|followed| followed.connection.ptr_eq(&line)) {
                continue;
            }
            *last_number += 1;
            let hold = Hold::new();
            let held = hold.held();
            run.followed = Some(Followed {
                number: *last_number,
                connection: line.clone(),
                _hold: hold,
            });
            let follow = ToFollowWorkflow {
                number: *last_number,
                connection: connection.clone(),
                conversation: conversation.clone(),
                run: id,
            };
            to_follow.push((follow, held));
        }
        to_follow
    }

    fn settle(&mut self) {
        let Some(stop) = &self.stop else { return };
        let is_over = self.at_work(stop.which.as_ref()).is_empty();
        let clears = matches!(
            stop.told,
            Some(
                AgentStopTold::Unsure
                    | AgentStopTold::NotStopped
                    | AgentStopTold::StillRunning
                    | AgentStopTold::Requested
                    | AgentStopTold::NotSent
            )
        );
        if is_over && clears {
            self.stop = None;
        }
    }
}

#[derive(Default)]
pub(crate) struct Background {
    seen: HashMap<ChatKey, Seen>,
    last_run: u64,
}

impl Background {
    pub fn follow(&mut self, wanted: Vec<Wanted>) -> Vec<ToReadAgents> {
        self.seen.retain(|chat, seen| {
            seen.is_wanted = wanted.iter().any(|kept| kept.chat == *chat);
            if !seen.is_wanted {
                seen.runs.clear();
            }
            seen.is_wanted || seen.is_stopping(|_| true)
        });
        let to_read = wanted.into_iter().filter_map(|wanted| {
            let conversation = &wanted.known.conversation;
            let seen = self.seen.entry(wanted.chat.clone());
            let seen = seen.or_insert_with(|| Seen::new(conversation.clone(), Reach::All, 0));
            if seen.conversation != *conversation {
                *seen = Seen::new(conversation.clone(), seen.reach, seen.turn + 1);
            }
            if let Some(reach) = wanted.reach.filter(|reach| *reach != seen.reach) {
                seen.reach = reach;
                seen.listed = None;
                seen.is_due = true;
            }
            let is_busy = matches!(wanted.status, ChatStatus::Working | ChatStatus::NeedsYou);
            let has_changed = seen.is_busy != is_busy || seen.handed_off != wanted.handed_off;
            seen.is_due |= has_changed;
            if is_busy && !seen.is_busy {
                seen.stopped.clear();
            }
            seen.is_busy = is_busy;
            seen.handed_off = wanted.handed_off;
            seen.forget_earlier_runs();
            seen.settle();
            let may_read = wanted.can_read && seen.reach == Reach::One;
            if !may_read || !seen.is_due || seen.is_reading {
                return None;
            }
            seen.is_due = false;
            seen.is_reading = true;
            Some(ToReadAgents {
                chat: wanted.chat,
                known: wanted.known,
                turn: seen.turn,
            })
        });
        to_read.collect()
    }

    pub fn follow_workflows(
        &mut self,
        chat: &ChatKey,
        connection: Option<&Arc<Connection>>,
    ) -> Vec<(ToFollowWorkflow, Held)> {
        match self.seen.get_mut(chat) {
            Some(seen) => seen.follow_runs(connection, &mut self.last_run),
            None => Vec::new(),
        }
    }

    pub fn forget_workflows(&mut self, chat: &ChatKey) {
        if let Some(seen) = self.seen.get_mut(chat) {
            seen.runs.clear();
        }
    }

    pub fn heard(&mut self, number: u64, news: WorkflowSeen) {
        let is_this = |run: &&mut Run| {
            let followed = run.followed.as_ref();
            followed.is_some_and(|followed| followed.number == number)
        };
        for seen in self.seen.values_mut() {
            if let Some(run) = seen.runs.values_mut().find(is_this) {
                run.seen = Some(news);
                return seen.settle();
            }
        }
    }

    pub fn waited(&mut self) {
        for seen in self.seen.values_mut() {
            seen.is_due |= seen.may_change();
        }
    }

    pub fn has_more_to_read(&self) -> bool {
        let mut seen = self.seen.values();
        seen.any(|seen| seen.is_wanted && seen.may_change())
    }

    pub fn read(&mut self, read: AgentsRead) {
        let Some(seen) = self.seen.get_mut(&read.chat) else {
            return;
        };
        if seen.turn != read.turn {
            return;
        }
        seen.is_reading = false;
        if let Ok(listed) = read.result {
            seen.listed = Some(listed);
            seen.settle();
        }
    }

    pub fn stop(
        &mut self,
        chat: &ChatKey,
        known: &relay::Chat,
        which: Option<WorkToStop>,
    ) -> Option<ToStopAgents> {
        let seen = self.seen.get_mut(chat)?;
        if seen.is_stopping(|_| true) {
            return None;
        }
        let target = seen.at_work(which.as_ref()).into_iter().next();
        let cannot = match (&which, &target) {
            (_, None) => Some(AgentStopTold::Gone),
            (Some(WorkToStop::Agent(_)), _) if !seen.stops_one() => Some(AgentStopTold::Gone),
            (Some(WorkToStop::Workflow(_)), Some(agent)) => {
                let can_stop = agent.workflow.as_ref().is_some_and(|run| run.can_stop);
                (!can_stop).then_some(AgentStopTold::Unsupported)
            }
            _ => None,
        };
        let agent = which.as_ref().and(target);
        let name = agent.as_ref().map(|agent| agent.name.clone());
        seen.stop = Some(Target {
            which: which.clone(),
            agent,
            name: name.or_else(|| seen.workflow_name(which.as_ref()?)),
            told: cannot,
        });
        if cannot.is_some() {
            return None;
        }
        seen.turn += 1;
        seen.is_reading = false;
        Some(ToStopAgents {
            chat: chat.clone(),
            known: known.clone(),
            which,
            turn: seen.turn,
        })
    }

    pub fn cannot_stop(&mut self, chat: &ChatKey, which: Option<WorkToStop>, blocked: Blocked) {
        if let Some(seen) = self.seen.get_mut(chat) {
            let told = match blocked {
                Blocked::ReadOnly => AgentStopTold::ReadOnly,
                Blocked::HostTooOld => AgentStopTold::HostTooOld,
                Blocked::ChatClosed => AgentStopTold::ChatChanged,
                Blocked::Herdr | Blocked::Offline | Blocked::NotOffered | Blocked::Source(_) => {
                    AgentStopTold::NotSent
                }
            };
            seen.stop = Some(Target {
                which,
                agent: None,
                name: None,
                told: Some(told),
            });
        }
    }

    pub fn stopped(&mut self, stopped: AgentsStopped, now: Option<Timestamp>) {
        let Some(seen) = self.seen.get_mut(&stopped.chat) else {
            return;
        };
        let which = seen.stop.as_ref().and_then(|stop| stop.which.clone());
        let running = seen.at_work(which.as_ref());
        let Some(stop) = seen.stop.as_mut().filter(|stop| stop.told.is_none()) else {
            return;
        };
        if seen.turn != stopped.turn {
            return;
        }
        stop.told = Some(stopped.told);
        let at_work = stop.agent.take().map_or(running, |agent| vec![agent]);
        let has_stopped = matches!(
            stopped.told,
            AgentStopTold::Stopped | AgentStopTold::StoppedLeavingCommands(_)
        );
        if has_stopped {
            seen.stopped
                .extend(at_work.into_iter().map(|agent| BackgroundAgent {
                    run: AgentRun::Stopped(now),
                    ..agent
                }));
            if let Some(Some(listed)) = &mut seen.listed {
                match &which {
                    None => listed.clear(),
                    Some(WorkToStop::Agent(task)) => {
                        listed.retain(|agent| agent.task.as_ref() != Some(task));
                    }
                    Some(WorkToStop::Workflow(_)) => {}
                }
            }
            if stopped.told == AgentStopTold::Stopped {
                seen.stop = None;
            }
        }
        seen.turn += 1;
        seen.is_reading = false;
        seen.is_due = true;
    }

    pub fn dismiss(&mut self, chat: &ChatKey) {
        if let Some(seen) = self.seen.get_mut(chat) {
            seen.stop.take_if(|stop| stop.told.is_some());
        }
    }

    pub fn shown(&self, chat: &ChatKey, blocked: Option<Blocked>) -> BackgroundWork {
        let Some(seen) = self.seen.get(chat) else {
            return BackgroundWork::default();
        };
        let mut agents = seen.running();
        agents.retain(|agent| !seen.has_stopped(agent.call.as_ref(), agent.task.as_ref()));
        let can_stop_one = seen.stops_one();
        let of_agents = |stop: &&Target| !matches!(stop.which, Some(WorkToStop::Workflow(_)));
        let told = seen.stop.as_ref().filter(of_agents);
        let told = told.and_then(|stop| stop.told);
        let could_not = matches!(
            told,
            Some(AgentStopTold::Unsupported | AgentStopTold::CannotTellApart)
        );
        let has_unknown = agents.iter().any(|agent| agent.task.is_none());
        let cannot_alone = !can_stop_one || could_not || has_unknown;
        let can_stop_all = !agents.is_empty() && cannot_alone && seen.reach != Reach::Nothing;
        agents.splice(0..0, seen.stopped.iter().cloned());
        agents.extend(seen.workflows());
        BackgroundWork {
            agents,
            can_stop_one,
            can_stop_all,
            blocked,
            stop: seen.stop.as_ref().map(|stop| AgentStop {
                which: stop.which.clone(),
                name: stop.name.clone(),
                told: stop.told,
            }),
            host_is_too_old: seen.reach == Reach::Nothing,
        }
    }
}

#[derive(Clone, Copy)]
enum Began {
    Idle,
    At(Timestamp),
    Before,
}

#[derive(Default)]
pub(crate) struct WorkClock(HashMap<ChatKey, Began>);

impl WorkClock {
    pub fn follow(
        &mut self,
        chat: &ChatKey,
        status: ChatStatus,
        messages: &[Arc<Prepared>],
        now: Option<Timestamp>,
    ) -> Option<Timestamp> {
        let is_working = status == ChatStatus::Working;
        let was = self.0.get(chat).copied();
        let began = match (was, is_working) {
            (_, false) => Began::Idle,
            (Some(Began::Idle), true) => now.map_or(Began::Before, Began::At),
            (Some(Began::At(at)), true) => Began::At(at),
            (None | Some(Began::Before), true) => {
                let mut messages = messages.iter().rev();
                let asked = messages.find(|message| message.starts_turn());
                let at = asked.and_then(|message| message.at);
                at.map_or(Began::Before, Began::At)
            }
        };
        self.0.insert(chat.clone(), began);
        match began {
            Began::At(at) => Some(at),
            Began::Idle | Began::Before => None,
        }
    }

    pub fn keep(&mut self, chats: &[ChatKey]) {
        self.0.retain(|chat, _| chats.contains(chat));
    }
}
