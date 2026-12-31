use std::fmt;

use purrdr_relay_client::{
    Connection, Error, GitProject, NewTab, Workspace, WorkspaceId, WorktreeError,
};

use crate::cause::Cause;
use crate::host_book::Hosts;
use crate::{Blocked, ChatKey, HostId, Typed};

#[derive(Clone, Debug, PartialEq)]
pub enum WorktreeAct {
    Write(Typed),
    Create,
    Dismiss,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewWorktree {
    pub workspace: String,
    pub branch: String,
    pub stage: WorktreeStage,
}

#[derive(Clone, PartialEq, Eq)]
pub enum WorktreeStage {
    Naming,
    UnderWay,
    NotCreated(WorktreeTrouble),
    MayExist,
}

#[derive(Clone, PartialEq, Eq)]
pub enum WorktreeTrouble {
    Refused(Option<String>),
    NotGitProject,
    GitNotInstalled,
    InvalidBranch,
    WorkspaceGone,
    Offline,
    ReadOnly,
    HostTooOld,
    HostBusy,
    Herdr,
    Unknown,
}

impl NewWorktree {
    pub fn can_edit(&self) -> bool {
        match &self.stage {
            WorktreeStage::Naming => true,
            WorktreeStage::NotCreated(trouble) => *trouble != WorktreeTrouble::NotGitProject,
            WorktreeStage::UnderWay | WorktreeStage::MayExist => false,
        }
    }

    pub fn can_create(&self) -> bool {
        self.can_edit() && !self.branch.trim().is_empty()
    }
}

impl fmt::Debug for NewWorktree {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewWorktree")
            .field("stage", &self.stage)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for WorktreeStage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Naming => formatter.write_str("Naming"),
            Self::UnderWay => formatter.write_str("UnderWay"),
            Self::NotCreated(trouble) => {
                formatter.debug_tuple("NotCreated").field(trouble).finish()
            }
            Self::MayExist => formatter.write_str("MayExist"),
        }
    }
}

impl fmt::Debug for WorktreeTrouble {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Refused(_) => "Refused",
            Self::NotGitProject => "NotGitProject",
            Self::GitNotInstalled => "GitNotInstalled",
            Self::InvalidBranch => "InvalidBranch",
            Self::WorkspaceGone => "WorkspaceGone",
            Self::Offline => "Offline",
            Self::ReadOnly => "ReadOnly",
            Self::HostTooOld => "HostTooOld",
            Self::HostBusy => "HostBusy",
            Self::Herdr => "Herdr",
            Self::Unknown => "Unknown",
        })
    }
}

impl From<Blocked> for WorktreeTrouble {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::ChatClosed => Self::WorkspaceGone,
            Blocked::ReadOnly => Self::ReadOnly,
            Blocked::HostTooOld => Self::HostTooOld,
            Blocked::Herdr => Self::Herdr,
            Blocked::Offline => Self::Offline,
            Blocked::NotOffered | Blocked::Source(_) => Self::Unknown,
        }
    }
}

impl From<WorktreeError> for WorktreeTrouble {
    fn from(error: WorktreeError) -> Self {
        match error.reason {
            Error::WorktreeRefused => Self::Refused(error.detail),
            Error::NotGitProject => Self::NotGitProject,
            Error::GitNotInstalled => Self::GitNotInstalled,
            Error::InvalidBranch => Self::InvalidBranch,
            Error::WorkspaceGone => Self::WorkspaceGone,
            Error::ReadOnly => Self::ReadOnly,
            reason => match Cause::from(reason) {
                Cause::Line(_) => Self::Offline,
                Cause::HostTooOld => Self::HostTooOld,
                Cause::HostBusy => Self::HostBusy,
                Cause::Herdr(_) => Self::Herdr,
                _ => Self::Unknown,
            },
        }
    }
}

pub(crate) struct ToCreateWorktree {
    ticket: u64,
    workspace: WorkspaceId,
    branch: String,
}

pub(crate) struct WorktreeCreated {
    ticket: u64,
    result: Result<NewTab, WorktreeError>,
}

impl ToCreateWorktree {
    pub async fn run(self, connection: &Connection) -> WorktreeCreated {
        let created = connection.create_worktree(&self.workspace, &self.branch);
        WorktreeCreated {
            ticket: self.ticket,
            result: created.await,
        }
    }
}

pub(crate) struct ToLookAtProject {
    host: HostId,
    workspace: Workspace,
}

pub(crate) struct ProjectSeen {
    host: HostId,
    workspace: WorkspaceId,
    git: GitProject,
}

impl ToLookAtProject {
    pub async fn run(self, connection: &Connection) -> ProjectSeen {
        let git = connection.git_project(&self.workspace).await;
        ProjectSeen {
            host: self.host,
            workspace: self.workspace.id,
            git: git.unwrap_or(GitProject::Unknown),
        }
    }
}

struct Creating {
    host: HostId,
    workspace: WorkspaceId,
    shown: NewWorktree,
    ticket: u64,
}

#[derive(Default)]
pub(crate) struct Worktrees {
    creating: Option<Creating>,
    last_ticket: u64,
    looked_from: Option<ChatKey>,
    not_git: Vec<(HostId, WorkspaceId)>,
}

impl Worktrees {
    pub fn open(&mut self, host: HostId, from: &Workspace) {
        if self.creating.is_none() {
            self.creating = Some(Creating {
                host,
                workspace: from.id.clone(),
                shown: NewWorktree {
                    workspace: from.name.clone(),
                    branch: String::new(),
                    stage: WorktreeStage::Naming,
                },
                ticket: 0,
            });
        }
    }

    pub fn write(&mut self, branch: Typed) {
        if let Some(creating) = &mut self.creating
            && creating.shown.can_edit()
        {
            creating.shown.branch = branch.into_text();
            creating.shown.stage = WorktreeStage::Naming;
        }
    }

    pub fn create(&mut self) -> Option<(HostId, ToCreateWorktree)> {
        let creating = self.creating.as_mut();
        let creating = creating.filter(|creating| creating.shown.can_create())?;
        self.last_ticket += 1;
        creating.ticket = self.last_ticket;
        creating.shown.stage = WorktreeStage::UnderWay;
        let to_create = ToCreateWorktree {
            ticket: creating.ticket,
            workspace: creating.workspace.clone(),
            branch: creating.shown.branch.trim().to_owned(),
        };
        Some((creating.host.clone(), to_create))
    }

    pub fn dismiss(&mut self) {
        self.creating
            .take_if(|creating| creating.shown.stage != WorktreeStage::UnderWay);
    }

    pub fn cannot_reach(&mut self, blocked: Blocked) {
        if let Some(creating) = &mut self.creating {
            creating.shown.stage = WorktreeStage::NotCreated(blocked.into());
        }
    }

    pub fn created(&mut self, created: WorktreeCreated) -> Option<(HostId, NewTab)> {
        let creating = self.creating.as_mut();
        let creating = creating.filter(|creating| {
            creating.ticket == created.ticket && creating.shown.stage == WorktreeStage::UnderWay
        })?;
        match created.result {
            Ok(tab) => return self.creating.take().map(|creating| (creating.host, tab)),
            Err(error) if error.reason == Error::OutcomeUnknown => {
                creating.shown.stage = WorktreeStage::MayExist;
            }
            Err(error) => {
                if error.reason == Error::NotGitProject {
                    let place = (creating.host.clone(), creating.workspace.clone());
                    self.not_git.push(place);
                }
                creating.shown.stage = WorktreeStage::NotCreated(error.into());
            }
        }
        None
    }

    pub fn give_up(&mut self, host: &HostId) {
        let creating = self.creating.as_mut();
        if let Some(creating) = creating.filter(|creating| creating.host == *host)
            && creating.shown.stage == WorktreeStage::UnderWay
        {
            creating.shown.stage = WorktreeStage::MayExist;
        }
    }

    pub fn wants_a_look(
        &mut self,
        from: Option<&ChatKey>,
        hosts: &Hosts,
    ) -> Option<ToLookAtProject> {
        self.looked_from.take_if(|looked| Some(&*looked) != from);
        let from = from.filter(|_| self.looked_from.is_none())?;
        hosts.may_ask(from.host()).ok()?;
        let (workspace, _) = hosts.tab(from)?;
        self.looked_from = Some(from.clone());
        Some(ToLookAtProject {
            host: from.host().clone(),
            workspace: workspace.clone(),
        })
    }

    pub fn seen(&mut self, seen: ProjectSeen) {
        let place = (seen.host, seen.workspace);
        self.not_git.retain(|kept| *kept != place);
        if seen.git == GitProject::No {
            self.not_git.push(place);
        }
    }

    pub fn forget(&mut self, hosts: &Hosts) {
        let is_unused = |creating: &mut Creating| {
            creating.shown.stage == WorktreeStage::Naming && !hosts.has(&creating.host)
        };
        self.creating.take_if(is_unused);
        self.not_git.retain(|(host, workspace)| {
            let mut known = hosts.workspaces(host).unwrap_or_default().iter();
            known.any(|kept| kept.id == *workspace)
        });
    }

    pub fn shown(&self) -> Option<&NewWorktree> {
        self.creating.as_ref().map(|creating| &creating.shown)
    }

    pub fn tabs_not_in_git(&self, hosts: &Hosts) -> Vec<(ChatKey, String)> {
        let places = self.not_git.iter().flat_map(|(host, workspace)| {
            let known = hosts.workspaces(host).unwrap_or_default().iter();
            let known = known.filter(move |kept| kept.id == *workspace);
            known.flat_map(move |kept| {
                let tabs = kept.tabs.iter();
                tabs.map(move |tab| (ChatKey::of_tab(host, &tab.id), kept.name.clone()))
            })
        });
        places.collect()
    }
}
