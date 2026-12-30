use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use purrdr_relay_client::{TaskId, Workflow};

use crate::{Conversation, Place, RowId};

#[derive(Clone, Debug, PartialEq)]
pub enum PageAct {
    LoadOlderMessages,
    ToggleSteps(RowId),
    LeaveAt(Option<Place>),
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
    Agent(AgentPage),
    Workflow(WorkflowPage),
    Output(OutputPage),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentPage {
    pub work: Work,
    pub conversation: Conversation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowPage {
    pub work: Work,
    pub shown: WorkflowShown,
    pub is_behind: bool,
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
    pub failed: bool,
    pub shown: OutputShown,
}

#[derive(Clone, PartialEq, Eq)]
pub enum OutputShown {
    Loading,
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
}

impl fmt::Debug for Work {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Work")
            .field("state", &self.state)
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
            Self::Read { .. } => "Read(..)",
            Self::Gone => "Gone",
            Self::Failed => "Failed",
            Self::HostTooOld => "HostTooOld",
        })
    }
}
