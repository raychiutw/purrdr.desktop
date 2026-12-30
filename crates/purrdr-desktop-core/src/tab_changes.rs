use std::fmt;

use purrdr_relay_client::{
    self as relay, CloseError, Connection, Error, OpenWorktree, PaneId, TabId, WorkspaceId,
};

use crate::cause::Cause;
use crate::host_book::Hosts;
use crate::{Blocked, ChatKey, HostId, Typed};

#[derive(Clone, Debug, PartialEq)]
pub enum TabAct {
    Write(Typed),
    Rename,
    Answer { question: u64, closes: bool },
    Dismiss,
    WindowClosed,
}

#[derive(Clone, PartialEq, Eq)]
pub enum TabChange {
    Renaming(RenamingTab),
    Asking(ClosingTab),
    MayHaveClosed,
    NotClosed(TabTrouble),
    AskingAboutWorkspace(ClosingWorkspace),
    WorkspaceMayHaveClosed,
    WorkspaceNotClosed { name: String, trouble: TabTrouble },
}

#[derive(Clone, PartialEq, Eq)]
pub enum Renamed {
    TabIn(String),
    Workspace { tabs: usize },
}

#[derive(Clone, PartialEq, Eq)]
pub struct RenamingTab {
    pub what: Renamed,
    pub name: String,
    pub is_changed: bool,
    pub is_under_way: bool,
    pub trouble: Option<TabTrouble>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ClosingTab {
    pub question: u64,
    pub name: String,
    pub workspace: String,
    pub panes: usize,
    pub working: Vec<String>,
    pub waiting: Vec<String>,
    pub closes_workspace: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ClosingWorkspace {
    pub question: u64,
    pub name: String,
    pub tabs: usize,
    pub panes: usize,
    pub working: Vec<WorkingAgent>,
    pub has_changed: bool,
    holds: Vec<(TabId, PaneId)>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct WorkingAgent {
    pub chat: String,
    pub agent: String,
    pane: PaneId,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct OpenWorktrees(Vec<String>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabTrouble {
    Offline,
    ReadOnly,
    HostTooOld,
    HostBusy,
    Herdr,
    Gone,
    InvalidName,
    WorktreesOpen(OpenWorktrees),
    Unsure,
    Unknown,
}

impl OpenWorktrees {
    fn of(open: Option<Vec<OpenWorktree>>) -> Self {
        let names = open.unwrap_or_default().into_iter().map(|open| {
            let name = open.name.trim();
            (!name.is_empty()).then(|| name.to_owned())
        });
        Self(names.collect::<Option<_>>().unwrap_or_default())
    }

    pub fn names(&self) -> &[String] {
        &self.0
    }
}

impl fmt::Debug for OpenWorktrees {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "OpenWorktrees({})", self.0.len())
    }
}

impl RenamingTab {
    pub fn can_rename(&self) -> bool {
        self.is_changed && !self.is_under_way && !self.name.trim().is_empty()
    }
}

impl fmt::Debug for TabChange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Renaming(renaming) => formatter
                .debug_struct("Renaming")
                .field("trouble", &renaming.trouble)
                .finish_non_exhaustive(),
            Self::Asking(closing) => formatter
                .debug_struct("Asking")
                .field("panes", &closing.panes)
                .finish_non_exhaustive(),
            Self::MayHaveClosed => formatter.write_str("MayHaveClosed"),
            Self::NotClosed(trouble) => formatter.debug_tuple("NotClosed").field(trouble).finish(),
            Self::AskingAboutWorkspace(closing) => formatter
                .debug_struct("AskingAboutWorkspace")
                .field("panes", &closing.panes)
                .finish_non_exhaustive(),
            Self::WorkspaceMayHaveClosed => formatter.write_str("WorkspaceMayHaveClosed"),
            Self::WorkspaceNotClosed { trouble, .. } => formatter
                .debug_struct("WorkspaceNotClosed")
                .field("trouble", trouble)
                .finish_non_exhaustive(),
        }
    }
}

impl fmt::Debug for Renamed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::TabIn(_) => "TabIn",
            Self::Workspace { .. } => "Workspace",
        })
    }
}

impl From<Blocked> for TabTrouble {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::ChatClosed => Self::Gone,
            Blocked::ReadOnly => Self::ReadOnly,
            Blocked::HostTooOld => Self::HostTooOld,
            Blocked::Herdr => Self::Herdr,
            Blocked::Offline => Self::Offline,
            Blocked::NotOffered | Blocked::Source(_) => Self::Unknown,
        }
    }
}

impl From<Error> for TabTrouble {
    fn from(error: Error) -> Self {
        match error {
            Error::TabGone | Error::WorkspaceGone => Self::Gone,
            Error::WorktreesOpen => Self::WorktreesOpen(OpenWorktrees::default()),
            Error::InvalidName => Self::InvalidName,
            Error::OutcomeUnknown => Self::Unsure,
            Error::ReadOnly => Self::ReadOnly,
            error => match Cause::from(error) {
                Cause::Line(_) => Self::Offline,
                Cause::HostTooOld => Self::HostTooOld,
                Cause::HostBusy => Self::HostBusy,
                Cause::Herdr(_) => Self::Herdr,
                _ => Self::Unknown,
            },
        }
    }
}

impl From<CloseError> for TabTrouble {
    fn from(error: CloseError) -> Self {
        match error.reason {
            Error::WorktreesOpen => Self::WorktreesOpen(OpenWorktrees::of(error.open_worktrees)),
            reason => reason.into(),
        }
    }
}

impl ClosingTab {
    async fn look(connection: &Connection, id: &TabId) -> Result<Self, Error> {
        let workspaces = connection.workspaces().await?;
        let found = workspaces.iter().find_map(|workspace| {
            let mut tabs = workspace.tabs.iter();
            Some((workspace, tabs.find(|tab| tab.id == *id)?))
        });
        let (workspace, tab) = found.ok_or(Error::TabGone)?;
        let agents = |status| {
            let agents = tab.panes.iter().filter_map(|pane| pane.agent.as_ref());
            let agents = agents.filter(|agent| agent.status == status);
            let names = agents.map(|agent| agent.name.clone().unwrap_or_else(|| "Agent".into()));
            names.collect()
        };
        let name = [&tab.name, &workspace.name];
        let name = name.into_iter().find(|name| !name.is_empty());
        Ok(Self {
            question: 0,
            name: name.cloned().unwrap_or_default(),
            workspace: workspace.name.clone(),
            panes: tab.panes.len(),
            working: agents(relay::ChatStatus::Working),
            waiting: agents(relay::ChatStatus::NeedsYou),
            closes_workspace: workspace.tabs.len() == 1,
        })
    }

    fn says_enough_for(&self, now: &Self) -> bool {
        let count = |agents: &[String], agent: &String| {
            let same = agents.iter().filter(|kept| *kept == agent);
            same.count()
        };
        let busy = |tab: &Self, agent| count(&tab.working, agent) + count(&tab.waiting, agent);
        now.panes <= self.panes
            && now
                .working
                .iter()
                .all(|agent| count(&now.working, agent) <= count(&self.working, agent))
            && now
                .waiting
                .iter()
                .all(|agent| busy(now, agent) <= busy(self, agent))
            && (self.closes_workspace || !now.closes_workspace)
    }
}

impl ClosingWorkspace {
    async fn look(connection: &Connection, id: &WorkspaceId) -> Result<Self, Error> {
        let workspaces = connection.workspaces().await?;
        let mut workspaces = workspaces.into_iter();
        let workspace = workspaces.find(|kept| kept.id == *id);
        let workspace = workspace.ok_or(Error::WorkspaceGone)?;
        let tabs = workspace.tabs.iter();
        let holds = tabs.flat_map(|tab| {
            let panes = tab.panes.iter();
            panes.map(|pane| (tab.id.clone(), pane.id.clone()))
        });
        let holds: Vec<_> = holds.collect();
        let working = holds.iter().filter_map(|(_, pane)| {
            let chat = workspace.chat(pane)?;
            (chat.status == relay::ChatStatus::Working).then(|| WorkingAgent {
                chat: chat.name,
                agent: chat.agent.unwrap_or_else(|| "Agent".into()),
                pane: pane.clone(),
            })
        });
        Ok(Self {
            question: 0,
            tabs: workspace.tabs.len(),
            panes: holds.len(),
            working: working.collect(),
            has_changed: false,
            name: workspace.name.clone(),
            holds,
        })
    }

    fn says_enough_for(&self, now: &Self) -> bool {
        let is_told =
            |agent: &WorkingAgent| self.working.iter().any(|kept| kept.pane == agent.pane);
        now.name == self.name
            && now.holds.iter().all(|held| self.holds.contains(held))
            && now.working.iter().all(is_told)
    }
}

#[derive(Clone)]
enum Target {
    Tab(TabId),
    Workspace(WorkspaceId, String),
}

#[derive(Clone)]
enum Asked {
    Tab(ClosingTab),
    Workspace(ClosingWorkspace),
}

impl Asked {
    async fn look(connection: &Connection, target: &Target) -> Result<Self, Error> {
        Ok(match target {
            Target::Tab(id) => Self::Tab(ClosingTab::look(connection, id).await?),
            Target::Workspace(id, _) => {
                Self::Workspace(ClosingWorkspace::look(connection, id).await?)
            }
        })
    }

    fn says_enough_for(&self, now: &Self) -> bool {
        match (self, now) {
            (Self::Tab(said), Self::Tab(now)) => said.says_enough_for(now),
            (Self::Workspace(said), Self::Workspace(now)) => said.says_enough_for(now),
            _ => false,
        }
    }

    fn after_a_change(mut self) -> Self {
        if let Self::Workspace(closing) = &mut self {
            closing.has_changed = true;
        }
        self
    }

    fn question(&self) -> u64 {
        match self {
            Self::Tab(closing) => closing.question,
            Self::Workspace(closing) => closing.question,
        }
    }

    fn asked_as(mut self, question: u64) -> Self {
        match &mut self {
            Self::Tab(closing) => closing.question = question,
            Self::Workspace(closing) => closing.question = question,
        }
        self
    }
}

pub(crate) struct Closed {
    pub tabs: Vec<ChatKey>,
    pub workspace: Option<String>,
}

enum Doing {
    Look,
    Close(Asked),
    Rename(String),
}

enum Outcome {
    Asks(Asked),
    Closed,
    Renamed,
}

pub(crate) struct ToChangeTab {
    ticket: u64,
    target: Target,
    doing: Doing,
}

pub(crate) struct TabChanged {
    ticket: u64,
    outcome: Result<Outcome, CloseError>,
}

impl ToChangeTab {
    pub fn leaves_something(&self) -> bool {
        !matches!(self.doing, Doing::Look)
    }

    pub async fn run(self, connection: &Connection) -> TabChanged {
        TabChanged {
            ticket: self.ticket,
            outcome: self.change(connection).await,
        }
    }

    async fn change(self, connection: &Connection) -> Result<Outcome, CloseError> {
        match self.doing {
            Doing::Look => {
                let found = Asked::look(connection, &self.target).await?;
                Ok(Outcome::Asks(found))
            }
            Doing::Close(said) => {
                let now = Asked::look(connection, &self.target).await?;
                if !said.says_enough_for(&now) {
                    return Ok(Outcome::Asks(now.after_a_change()));
                }
                match &self.target {
                    Target::Tab(tab) => connection.close_tab(tab).await?,
                    Target::Workspace(workspace, _) => {
                        connection.close_workspace(workspace).await?;
                    }
                }
                Ok(Outcome::Closed)
            }
            Doing::Rename(name) => {
                match &self.target {
                    Target::Tab(tab) => connection.rename_tab(tab, &name).await?,
                    Target::Workspace(workspace, _) => {
                        connection.rename_workspace(workspace, &name).await?;
                    }
                }
                Ok(Outcome::Renamed)
            }
        }
    }
}

enum Stage {
    Renaming { renaming: RenamingTab, was: String },
    Looking,
    Asking(Asked),
    Closing,
    MayHaveClosed,
    NotClosed(TabTrouble),
}

struct Change {
    chat: ChatKey,
    target: Target,
    closes: Vec<ChatKey>,
    stage: Stage,
    ticket: u64,
}

impl Change {
    fn closed(&self) -> Closed {
        Closed {
            tabs: self.closes.clone(),
            workspace: match &self.target {
                Target::Tab(_) => None,
                Target::Workspace(_, name) => Some(name.clone()),
            },
        }
    }
}

#[derive(Default)]
pub(crate) struct TabChanges {
    change: Option<Change>,
    may_have_closed: Option<Closed>,
    last_ticket: u64,
}

impl TabChanges {
    pub fn rename(&mut self, chat: ChatKey, known: &relay::Chat) {
        let what = Renamed::TabIn(known.workspace.clone());
        self.asks_for_name(chat, Target::Tab(known.tab.clone()), what, &known.name);
    }

    pub fn rename_workspace(&mut self, chat: ChatKey, known: &relay::Workspace) {
        let target = Target::Workspace(known.id.clone(), known.name.clone());
        let tabs = known.tabs.len();
        self.asks_for_name(chat, target, Renamed::Workspace { tabs }, &known.name);
    }

    fn asks_for_name(&mut self, chat: ChatKey, target: Target, what: Renamed, name: &str) {
        if self.is_open() {
            return;
        }
        let renaming = RenamingTab {
            what,
            name: name.to_owned(),
            is_changed: false,
            is_under_way: false,
            trouble: None,
        };
        self.change = Some(Change {
            chat,
            target,
            closes: Vec::new(),
            stage: Stage::Renaming {
                renaming,
                was: name.to_owned(),
            },
            ticket: 0,
        });
    }

    pub fn close(&mut self, chat: ChatKey, known: &relay::Chat) -> Option<ToChangeTab> {
        self.looks_before_closing(chat, Target::Tab(known.tab.clone()))
    }

    pub fn close_workspace(
        &mut self,
        chat: ChatKey,
        known: &relay::Workspace,
    ) -> Option<ToChangeTab> {
        let target = Target::Workspace(known.id.clone(), known.name.clone());
        self.looks_before_closing(chat, target)
    }

    fn looks_before_closing(&mut self, chat: ChatKey, target: Target) -> Option<ToChangeTab> {
        if self.is_open() {
            return None;
        }
        self.change = Some(Change {
            closes: vec![chat.clone()],
            chat,
            target,
            stage: Stage::Looking,
            ticket: 0,
        });
        self.start(Doing::Look)
    }

    pub fn write(&mut self, typed: Typed) {
        if let Some(Stage::Renaming { renaming, was }) = self.stage()
            && !renaming.is_under_way
        {
            renaming.name = typed.into_text();
            renaming.is_changed = renaming.name != *was;
            renaming.trouble = None;
        }
    }

    pub fn send_name(&mut self) -> Option<ToChangeTab> {
        let Some(Stage::Renaming { renaming, .. }) = self.stage() else {
            return None;
        };
        if !renaming.can_rename() {
            return None;
        }
        renaming.is_under_way = true;
        renaming.trouble = None;
        let name = renaming.name.trim().to_owned();
        self.start(Doing::Rename(name))
    }

    pub fn answer(&mut self, question: u64, closes: bool) -> Option<ToChangeTab> {
        let stage = self.stage()?;
        let Stage::Asking(said) = stage else {
            return None;
        };
        if said.question() != question {
            return None;
        }
        if !closes {
            self.change = None;
            return None;
        }
        let said = said.clone();
        *stage = Stage::Closing;
        self.start(Doing::Close(said))
    }

    pub fn dismiss(&mut self) {
        self.change.take_if(|change| match &change.stage {
            Stage::Renaming { renaming, .. } => !renaming.is_under_way,
            Stage::MayHaveClosed | Stage::NotClosed(_) => true,
            Stage::Looking | Stage::Asking(_) | Stage::Closing => false,
        });
    }

    pub fn window_closed(&mut self) {
        self.dismiss();
        self.change
            .take_if(|change| matches!(change.stage, Stage::Looking | Stage::Asking(_)));
    }

    pub fn cannot_reach(&mut self, trouble: TabTrouble) {
        if let Some(stage) = self.stage() {
            match stage {
                Stage::Renaming { renaming, .. } => {
                    renaming.is_under_way = false;
                    renaming.trouble = Some(trouble);
                }
                _ => *stage = Stage::NotClosed(trouble),
            }
        }
    }

    pub fn host(&self) -> Option<&HostId> {
        self.change.as_ref().map(|change| change.chat.host())
    }

    pub fn changed(&mut self, changed: TabChanged) -> Option<Closed> {
        let change = self.change.as_mut();
        let change = change.filter(|change| change.ticket == changed.ticket)?;
        let is_closing = matches!(change.stage, Stage::Closing);
        match changed.outcome {
            Ok(Outcome::Renamed) => self.change = None,
            Ok(Outcome::Asks(found)) => {
                if let Asked::Workspace(closing) = &found {
                    let host = change.chat.host();
                    let tabs = closing.holds.iter().map(|(tab, _)| tab);
                    change.closes = tabs.map(|tab| ChatKey::of_tab(host, tab)).collect();
                    change.closes.dedup();
                }
                change.stage = Stage::Asking(found.asked_as(change.ticket));
            }
            Ok(Outcome::Closed) => return self.change.take().map(|change| change.closed()),
            Err(error) => match error.reason {
                Error::TabGone | Error::WorkspaceGone if is_closing => {
                    return self.change.take().map(|change| change.closed());
                }
                Error::OutcomeUnknown if is_closing => self.is_unsure_if_closed(),
                _ => self.cannot_reach(error.into()),
            },
        }
        None
    }

    pub fn give_up(&mut self, host: &HostId) {
        let Some(change) = self.change.as_mut() else {
            return;
        };
        if change.chat.host() != host {
            return;
        }
        match &mut change.stage {
            Stage::Renaming { renaming, .. } if renaming.is_under_way => {
                self.cannot_reach(TabTrouble::Unsure);
            }
            Stage::Looking => self.change = None,
            Stage::Closing => self.is_unsure_if_closed(),
            _ => {}
        }
    }

    fn is_unsure_if_closed(&mut self) {
        if let Some(change) = &mut self.change {
            self.may_have_closed = Some(change.closed());
            change.stage = Stage::MayHaveClosed;
        }
    }

    pub fn has_closed(&mut self, hosts: &Hosts) -> Option<Closed> {
        self.may_have_closed
            .take_if(|closed| closed.tabs.iter().all(|tab| hosts.is_closed(tab)))
    }

    pub fn forget(&mut self, hosts: &Hosts) {
        self.change.take_if(|change| {
            let is_told = matches!(
                change.stage,
                Stage::Asking(_) | Stage::MayHaveClosed | Stage::NotClosed(_)
            );
            !is_told && !hosts.has(change.chat.host())
        });
        self.may_have_closed
            .take_if(|closed| closed.tabs.iter().any(|tab| !hosts.has(tab.host())));
    }

    pub fn shown(&self) -> Option<TabChange> {
        let change = self.change.as_ref()?;
        Some(match (&change.stage, &change.target) {
            (Stage::Renaming { renaming, .. }, _) => TabChange::Renaming(renaming.clone()),
            (Stage::Asking(Asked::Tab(closing)), _) => TabChange::Asking(closing.clone()),
            (Stage::Asking(Asked::Workspace(closing)), _) => {
                TabChange::AskingAboutWorkspace(closing.clone())
            }
            (Stage::MayHaveClosed, Target::Tab(_)) => TabChange::MayHaveClosed,
            (Stage::MayHaveClosed, Target::Workspace(..)) => TabChange::WorkspaceMayHaveClosed,
            (Stage::NotClosed(trouble), Target::Tab(_)) => TabChange::NotClosed(trouble.clone()),
            (Stage::NotClosed(trouble), Target::Workspace(_, name)) => {
                TabChange::WorkspaceNotClosed {
                    name: name.clone(),
                    trouble: trouble.clone(),
                }
            }
            (Stage::Looking | Stage::Closing, _) => return None,
        })
    }

    fn stage(&mut self) -> Option<&mut Stage> {
        self.change.as_mut().map(|change| &mut change.stage)
    }

    pub fn is_open(&self) -> bool {
        let stage = self.change.as_ref().map(|change| &change.stage);
        stage.is_some_and(|stage| !matches!(stage, Stage::Looking))
    }

    fn start(&mut self, doing: Doing) -> Option<ToChangeTab> {
        let change = self.change.as_mut()?;
        self.last_ticket += 1;
        change.ticket = self.last_ticket;
        Some(ToChangeTab {
            ticket: change.ticket,
            target: change.target.clone(),
            doing,
        })
    }
}
