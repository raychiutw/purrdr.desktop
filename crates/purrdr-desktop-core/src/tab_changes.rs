use std::fmt;

use purrdr_relay_client::{self as relay, Connection, Error, TabId};

use crate::cause::Cause;
use crate::host_book::Hosts;
use crate::{Blocked, ChatKey, HostId, Typed};

#[derive(Clone, Debug, PartialEq)]
pub enum TabAct {
    Write(Typed),
    Rename,
    Answer { question: u64, closes: bool },
    Dismiss,
}

#[derive(Clone, PartialEq, Eq)]
pub enum TabChange {
    Renaming(RenamingTab),
    Asking(ClosingTab),
    MayHaveClosed,
    NotClosed(TabTrouble),
}

#[derive(Clone, PartialEq, Eq)]
pub struct RenamingTab {
    pub workspace: String,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabTrouble {
    Offline,
    ReadOnly,
    HostTooOld,
    HostBusy,
    Herdr,
    Gone,
    InvalidName,
    Unsure,
    Unknown,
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
        }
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
        }
    }
}

impl From<Error> for TabTrouble {
    fn from(error: Error) -> Self {
        match error {
            Error::TabGone => Self::Gone,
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

enum Doing {
    Look,
    Close(ClosingTab),
    Rename(String),
}

enum Outcome {
    Asks(ClosingTab),
    Closed,
    Renamed,
}

pub(crate) struct ToChangeTab {
    ticket: u64,
    tab: TabId,
    doing: Doing,
}

pub(crate) struct TabChanged {
    ticket: u64,
    outcome: Result<Outcome, Error>,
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

    async fn change(self, connection: &Connection) -> Result<Outcome, Error> {
        match self.doing {
            Doing::Look => {
                let found = ClosingTab::look(connection, &self.tab).await?;
                Ok(Outcome::Asks(found))
            }
            Doing::Close(said) => {
                let now = ClosingTab::look(connection, &self.tab).await?;
                if !said.says_enough_for(&now) {
                    return Ok(Outcome::Asks(now));
                }
                connection.close_tab(&self.tab).await?;
                Ok(Outcome::Closed)
            }
            Doing::Rename(name) => {
                connection.rename_tab(&self.tab, &name).await?;
                Ok(Outcome::Renamed)
            }
        }
    }
}

enum Stage {
    Renaming { renaming: RenamingTab, was: String },
    Looking,
    Asking(ClosingTab),
    Closing,
    MayHaveClosed,
    NotClosed(TabTrouble),
}

struct Change {
    chat: ChatKey,
    tab: TabId,
    stage: Stage,
    ticket: u64,
}

#[derive(Default)]
pub(crate) struct TabChanges {
    change: Option<Change>,
    may_have_closed: Option<ChatKey>,
    last_ticket: u64,
}

impl TabChanges {
    pub fn rename(&mut self, chat: ChatKey, known: &relay::Chat) {
        if self.is_open() {
            return;
        }
        let renaming = RenamingTab {
            workspace: known.workspace.clone(),
            name: known.name.clone(),
            is_changed: false,
            is_under_way: false,
            trouble: None,
        };
        self.change = Some(Change {
            chat,
            tab: known.tab.clone(),
            stage: Stage::Renaming {
                renaming,
                was: known.name.clone(),
            },
            ticket: 0,
        });
    }

    pub fn close(&mut self, chat: ChatKey, known: &relay::Chat) -> Option<ToChangeTab> {
        if self.is_open() {
            return None;
        }
        self.change = Some(Change {
            chat,
            tab: known.tab.clone(),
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
        if said.question != question {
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

    pub fn changed(&mut self, changed: TabChanged) -> Option<ChatKey> {
        let change = self.change.as_mut();
        let change = change.filter(|change| change.ticket == changed.ticket)?;
        let is_closing = matches!(change.stage, Stage::Closing);
        match changed.outcome {
            Ok(Outcome::Renamed) => self.change = None,
            Ok(Outcome::Asks(found)) => {
                change.stage = Stage::Asking(ClosingTab {
                    question: change.ticket,
                    ..found
                });
            }
            Ok(Outcome::Closed) => return self.change.take().map(|change| change.chat),
            Err(Error::TabGone) if is_closing => {
                return self.change.take().map(|change| change.chat);
            }
            Err(Error::OutcomeUnknown) if is_closing => {
                self.may_have_closed = Some(change.chat.clone());
                change.stage = Stage::MayHaveClosed;
            }
            Err(error) => self.cannot_reach(error.into()),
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
            Stage::Closing => {
                self.may_have_closed = Some(change.chat.clone());
                change.stage = Stage::MayHaveClosed;
            }
            _ => {}
        }
    }

    pub fn has_closed(&mut self, hosts: &Hosts) -> Option<ChatKey> {
        self.may_have_closed.take_if(|chat| hosts.is_closed(chat))
    }

    pub fn forget(&mut self, hosts: &Hosts) {
        self.change.take_if(|change| {
            let is_told = matches!(
                change.stage,
                Stage::Asking(_) | Stage::MayHaveClosed | Stage::NotClosed(_)
            );
            !is_told && !hosts.has(change.chat.host())
        });
        self.may_have_closed.take_if(|chat| !hosts.has(chat.host()));
    }

    pub fn shown(&self) -> Option<TabChange> {
        match &self.change.as_ref()?.stage {
            Stage::Renaming { renaming, .. } => Some(TabChange::Renaming(renaming.clone())),
            Stage::Asking(closing) => Some(TabChange::Asking(closing.clone())),
            Stage::MayHaveClosed => Some(TabChange::MayHaveClosed),
            Stage::NotClosed(trouble) => Some(TabChange::NotClosed(*trouble)),
            Stage::Looking | Stage::Closing => None,
        }
    }

    fn stage(&mut self) -> Option<&mut Stage> {
        self.change.as_mut().map(|change| &mut change.stage)
    }

    fn is_open(&self) -> bool {
        let stage = self.change.as_ref().map(|change| &change.stage);
        stage.is_some_and(|stage| !matches!(stage, Stage::Looking))
    }

    fn start(&mut self, doing: Doing) -> Option<ToChangeTab> {
        let change = self.change.as_mut()?;
        self.last_ticket += 1;
        change.ticket = self.last_ticket;
        Some(ToChangeTab {
            ticket: change.ticket,
            tab: change.tab.clone(),
            doing,
        })
    }
}
