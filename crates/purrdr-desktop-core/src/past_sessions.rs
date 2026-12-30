use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use purrdr_relay_client::{AgentKind, Connection, Error, PastSession, PastSessions, SessionId};

use crate::Step;
use crate::launch_choices::Choosing;
use crate::new_chat::from_home;

#[derive(Clone, PartialEq)]
pub struct SessionPicker {
    pub search: Arc<str>,
    pub stage: SessionsStage,
    pub selected: Option<String>,
    pub some_may_be_open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionsStage {
    Loading,
    Shown(Vec<SessionChoice>),
    NothingFound,
    NoneOnHost,
    Unreadable,
    HostTooOld,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SessionChoice {
    pub id: String,
    pub title: Option<String>,
    pub agent: String,
    pub folder: Option<String>,
    pub last_active: Option<Timestamp>,
}

impl SessionPicker {
    pub fn sessions(&self) -> &[SessionChoice] {
        match &self.stage {
            SessionsStage::Shown(sessions) => sessions,
            _ => &[],
        }
    }

    pub fn chosen(&self) -> Option<&SessionChoice> {
        let mut sessions = self.sessions().iter();
        sessions.find(|session| Some(&session.id) == self.selected.as_ref())
    }

    pub fn can_resume(&self) -> bool {
        self.chosen().is_some_and(|chosen| chosen.folder.is_some())
    }
}

impl fmt::Debug for SessionPicker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SessionPicker")
            .field("stage", &self.stage)
            .field("selected", &self.selected)
            .field("some_may_be_open", &self.some_may_be_open)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for SessionChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SessionChoice")
            .field("id", &self.id)
            .field("agent", &self.agent)
            .finish_non_exhaustive()
    }
}

pub(crate) struct ToReadSessions {
    ticket: u64,
}

pub(crate) struct SessionsRead {
    ticket: u64,
    listed: Result<PastSessions, Error>,
}

impl ToReadSessions {
    pub async fn run(self, connection: &Connection) -> SessionsRead {
        SessionsRead {
            ticket: self.ticket,
            listed: connection.recent_sessions().await,
        }
    }
}

#[derive(Default)]
enum Look {
    #[default]
    Wanted,
    UnderWay(u64),
    Done(PastSessions),
    Failed(Error),
}

#[derive(Default)]
pub(crate) struct Past {
    look: Look,
    search: Arc<str>,
    selected: Option<SessionId>,
    agent: Option<AgentKind>,
    pub choosing: Choosing,
}

impl Past {
    pub fn on_another_host(&self) -> Self {
        Self {
            search: self.search.clone(),
            ..Self::default()
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.look, Look::Wanted | Look::UnderWay(_))
    }

    pub fn wants_a_look(&mut self, ticket: u64) -> Option<ToReadSessions> {
        if !matches!(self.look, Look::Wanted) {
            return None;
        }
        self.look = Look::UnderWay(ticket);
        Some(ToReadSessions { ticket })
    }

    pub fn look_again(&mut self) {
        if !matches!(self.look, Look::UnderWay(_)) {
            self.look = Look::Wanted;
        }
    }

    pub fn host_changed(&mut self) {
        self.choosing.host_changed();
        if matches!(self.look, Look::Failed(_)) {
            self.look = Look::Wanted;
        }
    }

    pub fn read(&mut self, read: SessionsRead) {
        if matches!(self.look, Look::UnderWay(ticket) if ticket == read.ticket) {
            self.look = match read.listed {
                Ok(listed) => Look::Done(listed),
                Err(error) => Look::Failed(error),
            };
            self.keep_choices();
        }
    }

    pub fn search(&mut self, search: String) {
        self.search = search.into();
        self.keep_choices();
    }

    pub fn select(&mut self, id: &str) {
        let found = self.found().into_iter();
        let mut found = found.filter(|session| session.id.as_str() == id);
        if let Some(session) = found.next() {
            self.selected = Some(session.id.clone());
            self.keep_choices();
        }
    }

    pub fn step(&mut self, step: Step) {
        let found = self.found();
        let selected = self.selected();
        let place = found.iter().position(|session| Some(*session) == selected);
        let next = match (place, step) {
            (None, _) => 0,
            (Some(place), Step::Previous) => place.saturating_sub(1),
            (Some(place), Step::Next) => place + 1,
        };
        if let Some(session) = found.get(next) {
            self.selected = Some(session.id.clone());
            self.keep_choices();
        }
    }

    pub fn selected(&self) -> Option<&PastSession> {
        let found = self.found();
        let kept = found
            .iter()
            .find(|session| Some(&session.id) == self.selected.as_ref());
        kept.or(found.first()).copied()
    }

    pub fn agent(&self) -> Option<&AgentKind> {
        self.agent.as_ref()
    }

    pub fn shown(&self, home: Option<&str>) -> SessionPicker {
        let found = self.found();
        let stage = match &self.look {
            Look::Wanted | Look::UnderWay(_) => SessionsStage::Loading,
            Look::Failed(Error::HostTooOld) => SessionsStage::HostTooOld,
            Look::Failed(_) => SessionsStage::Unreadable,
            Look::Done(listed) if listed.sessions.is_empty() => SessionsStage::NoneOnHost,
            Look::Done(_) if found.is_empty() => SessionsStage::NothingFound,
            Look::Done(_) => {
                let found = found.into_iter().map(|session| SessionChoice {
                    id: session.id.as_str().to_owned(),
                    title: session.summary.clone(),
                    agent: session.agent_name.clone(),
                    folder: session
                        .folder
                        .as_deref()
                        .map(|folder| from_home(folder, home)),
                    last_active: session.modified_at.parse().ok(),
                });
                SessionsStage::Shown(found.collect())
            }
        };
        let selected = self.selected();
        SessionPicker {
            search: self.search.clone(),
            stage,
            selected: selected.map(|session| session.id.as_str().to_owned()),
            some_may_be_open: self
                .listed()
                .is_some_and(|listed| listed.may_include_running),
        }
    }

    fn listed(&self) -> Option<&PastSessions> {
        match &self.look {
            Look::Done(listed) => Some(listed),
            _ => None,
        }
    }

    fn found(&self) -> Vec<&PastSession> {
        let listed = self.listed().map(|listed| listed.sessions.as_slice());
        let listed = listed.unwrap_or_default().iter();
        let search = self.search.to_lowercase();
        let found = listed.filter(|session| {
            let looked_at = [
                session.summary.as_deref(),
                Some(&session.agent_name),
                session.folder.as_deref(),
            ];
            let looked_at = looked_at.map(|text| text.unwrap_or_default().to_lowercase());
            let mut words = search.split_whitespace();
            words.all(|word| looked_at.iter().any(|text| text.contains(word)))
        });
        found.collect()
    }

    fn keep_choices(&mut self) {
        let agent = self.selected().map(|session| session.agent.clone());
        if agent.is_some() && agent != self.agent {
            self.agent = agent;
            self.choosing = Choosing::to_resume();
        }
    }
}
