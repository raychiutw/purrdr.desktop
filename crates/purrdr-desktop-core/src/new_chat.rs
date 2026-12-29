use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use purrdr_relay_client as relay;
use relay::{AgentLaunch, Connection, Error, Launched, NewTab, OutgoingMessage, PaneId, TabId};

use crate::cause::Cause;
use crate::host_book::Hosts;
use crate::{AgentKind, Blocked, ChatKey, HostId, HostStatus, Typed, WorkspaceId};

const BEFORE_CLOSING_AGAIN: Duration = Duration::from_secs(10);
const LONGEST_ARRIVAL: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq)]
pub enum NewChatAct {
    ChooseHost(HostId),
    ChooseAgent(AgentKind),
    ChooseWorkspace(WorkspaceId),
    Write(Typed),
    LookAgain,
    Start,
    Leave,
    Abandon,
    Stay,
}

#[derive(Clone, PartialEq)]
pub struct NewChat {
    pub host: HostId,
    pub hosts: Vec<HostChoice>,
    pub agents: Vec<AgentChoice>,
    pub agent: Option<AgentKind>,
    pub workspaces: Vec<WorkspaceChoice>,
    pub workspace: Option<WorkspaceId>,
    pub message: Arc<str>,
    pub is_loading: bool,
    pub barrier: Option<Barrier>,
    pub stage: NewChatStage,
    pub asks_before_leaving: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostChoice {
    pub id: HostId,
    pub name: String,
    pub blocked: Option<Blocked>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentChoice {
    pub kind: AgentKind,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceChoice {
    pub id: WorkspaceId,
    pub name: String,
    pub folder: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Barrier {
    ReadOnly,
    HostTooOld,
    Offline,
    Herdr,
    Unreadable,
    NoAgents,
    NoWorkspaces,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewChatStage {
    Filling,
    Starting,
    NotStarted(NotStarted),
    Unsure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotStarted {
    Offline,
    ReadOnly,
    HostTooOld,
    HostBusy,
    Herdr,
    HerdrTooOld,
    WorkspaceGone,
    AgentUnsupported,
    AgentRefused,
    TabInUse,
    NotFound { may_have_left_a_tab: bool },
    Unknown,
}

impl NewChat {
    pub fn can_edit(&self) -> bool {
        !matches!(self.stage, NewChatStage::Starting) && !self.is_blocked()
    }

    pub fn can_start(&self) -> bool {
        let is_ready = matches!(
            self.stage,
            NewChatStage::Filling | NewChatStage::NotStarted(_)
        );
        is_ready
            && self.barrier.is_none()
            && !self.is_loading
            && self.agent.is_some()
            && self.workspace.is_some()
    }

    fn is_blocked(&self) -> bool {
        matches!(
            self.barrier,
            Some(Barrier::ReadOnly | Barrier::HostTooOld | Barrier::Herdr | Barrier::Offline)
        )
    }

    pub fn host_name(&self) -> &str {
        let mut hosts = self.hosts.iter();
        let host = hosts.find(|host| host.id == self.host);
        host.map(|host| host.name.as_str()).unwrap_or_default()
    }

    pub fn agent_name(&self) -> Option<&str> {
        let mut agents = self.agents.iter();
        let agent = agents.find(|agent| Some(&agent.kind) == self.agent.as_ref())?;
        Some(&agent.name)
    }

    pub fn workspace_name(&self) -> Option<&str> {
        let mut workspaces = self.workspaces.iter();
        let chosen = self.workspace.as_ref();
        let workspace = workspaces.find(|workspace| Some(&workspace.id) == chosen)?;
        Some(&workspace.name)
    }
}

impl fmt::Debug for NewChat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewChat")
            .field("agent", &self.agent)
            .field("is_loading", &self.is_loading)
            .field("barrier", &self.barrier)
            .field("stage", &self.stage)
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
pub(crate) struct Offered {
    agents: Vec<AgentChoice>,
    workspaces: Vec<relay::Workspace>,
    home: Option<String>,
}

pub(crate) struct ToLook {
    ticket: u64,
}

pub(crate) struct Looked {
    ticket: u64,
    offered: Result<Offered, Error>,
}

impl ToLook {
    pub async fn run(self, connection: &Connection) -> Looked {
        Looked {
            ticket: self.ticket,
            offered: Offered::read(connection).await,
        }
    }
}

impl Offered {
    async fn read(connection: &Connection) -> Result<Self, Error> {
        let (agents, workspaces, home) = tokio::join!(
            connection.agents(),
            connection.workspaces(),
            connection.folders(None),
        );
        let agents = agents?.into_iter().map(|agent| AgentChoice {
            kind: agent.kind,
            name: agent.name,
        });
        Ok(Self {
            agents: agents.collect(),
            workspaces: workspaces?,
            home: home.ok().map(|home| home.path),
        })
    }

    fn workspaces(&self) -> Vec<WorkspaceChoice> {
        let workspaces = self.workspaces.iter();
        let choices = workspaces.map(|workspace| {
            let mut panes = workspace.tabs.iter().flat_map(|tab| &tab.panes);
            let folder = panes.find_map(|pane| pane.folder.as_deref());
            WorkspaceChoice {
                id: workspace.id.clone(),
                name: workspace.name.clone(),
                folder: folder.map(|folder| from_home(folder, self.home.as_deref())),
            }
        });
        choices.collect()
    }

    fn tabs_of(&self, workspace: &WorkspaceId) -> Vec<TabId> {
        let mut workspaces = self.workspaces.iter();
        let workspace = workspaces.find(|kept| kept.id == *workspace);
        let tabs = workspace.map(|workspace| workspace.tabs.iter().map(|tab| tab.id.clone()));
        tabs.into_iter().flatten().collect()
    }

    fn workspace_with(&self, chat: &ChatKey) -> Option<&WorkspaceId> {
        let mut workspaces = self.workspaces.iter();
        let has_it = |workspace: &&relay::Workspace| {
            let mut tabs = workspace.tabs.iter();
            tabs.any(|tab| chat.is_tab(&tab.id))
        };
        Some(&workspaces.find(has_it)?.id)
    }

    fn pane(&self, pane: &PaneId) -> Option<&relay::Pane> {
        let tabs = self.workspaces.iter().flat_map(|workspace| &workspace.tabs);
        tabs.flat_map(|tab| &tab.panes)
            .find(|kept| kept.id == *pane)
    }
}

fn from_home(folder: &str, home: Option<&str>) -> String {
    let below = home.and_then(|home| folder.strip_prefix(home));
    match below {
        Some(below) if below.is_empty() || below.starts_with(['/', '\\']) => format!("~{below}"),
        _ => folder.to_owned(),
    }
}

pub(crate) struct ToStart {
    ticket: u64,
    workspace: WorkspaceId,
    agent: AgentKind,
    tab: Option<NewTab>,
    launch: Option<AgentLaunch>,
    is_left: Arc<AtomicBool>,
}

pub(crate) struct Started {
    ticket: u64,
    tab: Option<NewTab>,
    launch: Option<AgentLaunch>,
    result: Result<Launched, Error>,
}

impl ToStart {
    pub async fn run(self, connection: &Connection) -> Started {
        let is_left = self.is_left.clone();
        let started = self.start(connection).await;
        if let Some(tab) = &started.tab
            && is_left.load(Ordering::SeqCst)
        {
            connection.discard(tab).await.ok();
        }
        started
    }

    async fn start(mut self, connection: &Connection) -> Started {
        let ticket = self.ticket;
        let stopped = |tab, error| Started {
            ticket,
            tab,
            launch: None,
            result: Err(error),
        };
        let tab = match self.tab.take() {
            Some(tab) => tab,
            None => match connection.create_tab(&self.workspace, None).await {
                Ok(tab) => tab,
                Err(error) => return stopped(None, error),
            },
        };
        if self.is_left.load(Ordering::SeqCst) {
            return stopped(Some(tab), Error::PaneGone);
        }
        let launch = match self.launch.take() {
            Some(launch) => Ok(launch),
            None => AgentLaunch::new(&tab, &self.agent),
        };
        let launch = match launch {
            Ok(launch) => launch,
            Err(error) => return stopped(Some(tab), error),
        };
        let result = connection.start_agent(&launch).await;
        Started {
            ticket,
            tab: Some(tab),
            launch: Some(launch),
            result,
        }
    }
}

#[derive(Clone)]
pub(crate) enum Leaving {
    ToChat(ChatKey),
    ToWhereItWas,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Wanted,
    UnderWay(u64),
    Done,
    Failed(Error),
}

struct Built {
    workspace: WorkspaceId,
    agent: AgentKind,
    tab: NewTab,
    launch: Option<AgentLaunch>,
}

enum Stage {
    Filling,
    Starting(Arc<AtomicBool>),
    Arriving {
        pane: PaneId,
        first: Option<OutgoingMessage>,
        wait: Option<u64>,
    },
    Unsure {
        workspace: WorkspaceId,
        tabs_before: Vec<TabId>,
    },
    NotStarted(NotStarted),
}

struct Form {
    host: HostId,
    beside: Option<ChatKey>,
    agent: Option<AgentKind>,
    workspace: Option<WorkspaceId>,
    message: Arc<str>,
    offered: Offered,
    look: Look,
    built: Option<Built>,
    stage: Stage,
    ticket: u64,
    leaving: Option<Leaving>,
}

pub(crate) struct Arrived {
    pub chat: ChatKey,
    pub text: Arc<str>,
    pub first: Option<OutgoingMessage>,
}

#[derive(Default)]
pub(crate) struct NewChats {
    form: Option<Form>,
    last_ticket: u64,
    unused: Vec<(HostId, NewTab)>,
    to_close_later: Vec<ToCloseLater>,
}

struct ToCloseLater {
    host: HostId,
    tab: NewTab,
    wait: Option<u64>,
}

impl NewChats {
    pub fn open(&mut self, host: HostId, beside: Option<ChatKey>) {
        if self.form.is_none() {
            self.form = Some(Form::new(host, beside));
        }
    }

    pub fn close(&mut self) -> Option<Leaving> {
        let form = self.form.take()?;
        let (leaving, unused) = form.close();
        self.unused.extend(unused);
        leaving
    }

    pub fn holds_back(&mut self, leaving: Leaving) -> bool {
        let Some(form) = &mut self.form else {
            return false;
        };
        if !form.would_lose_something() {
            return false;
        }
        form.leaving = Some(leaving);
        true
    }

    pub fn stay(&mut self) {
        if let Some(form) = &mut self.form {
            form.leaving = None;
        }
    }

    pub fn write(&mut self, text: String) {
        if let Some(form) = &mut self.form
            && !form.is_starting()
        {
            form.message = text.into();
        }
    }

    pub fn choose_host(&mut self, host: HostId) {
        let Some(form) = &mut self.form else { return };
        if form.is_starting() {
            return;
        }
        if form.host == host {
            return form.look_again();
        }
        let built = form.built.take();
        self.unused
            .extend(built.map(|built| (form.host.clone(), built.tab)));
        let message = form.message.clone();
        *form = Form {
            message,
            ..Form::new(host, form.beside.take())
        };
    }

    pub fn choose_agent(&mut self, agent: AgentKind) {
        if let Some(form) = &mut self.form
            && form.can_choose()
            && form.offered.agents.iter().any(|kept| kept.kind == agent)
        {
            form.agent = Some(agent);
        }
    }

    pub fn choose_workspace(&mut self, workspace: WorkspaceId) {
        if let Some(form) = &mut self.form
            && form.can_choose()
            && form
                .offered
                .workspaces
                .iter()
                .any(|kept| kept.id == workspace)
        {
            form.workspace = Some(workspace);
        }
    }

    pub fn look_again(&mut self) {
        if let Some(form) = &mut self.form {
            form.look_again();
        }
    }

    pub fn host_changed(&mut self, host: &HostId) {
        if let Some(form) = &mut self.form
            && form.host == *host
            && matches!(form.look, Look::Failed(_))
        {
            form.look = Look::Wanted;
        }
    }

    pub fn forget(&mut self, hosts: &Hosts) {
        self.unused.retain(|(host, _)| hosts.has(host));
        self.to_close_later.retain(|kept| hosts.has(&kept.host));
        let is_gone = |form: &Form| hosts.connections(&form.host).is_none();
        if !self.form.as_ref().is_some_and(is_gone) {
            return;
        }
        let mut left = hosts.shown().into_iter();
        let next = left.find(|host| hosts.connections(&host.id).is_some());
        match (next, &mut self.form) {
            (Some(host), Some(form)) => {
                *form = Form {
                    message: form.message.clone(),
                    leaving: form.leaving.take(),
                    ..Form::new(host.id, None)
                };
            }
            _ => self.form = None,
        }
    }

    pub fn wants_a_look(&mut self) -> Option<(HostId, ToLook)> {
        let form = self.form.as_mut()?;
        if form.look != Look::Wanted {
            return None;
        }
        self.last_ticket += 1;
        form.look = Look::UnderWay(self.last_ticket);
        let ticket = self.last_ticket;
        Some((form.host.clone(), ToLook { ticket }))
    }

    pub fn host(&self) -> Option<&HostId> {
        self.form.as_ref().map(|form| &form.host)
    }

    pub fn looked(&mut self, looked: Looked) {
        let Some(form) = &mut self.form else { return };
        if form.look != Look::UnderWay(looked.ticket) {
            return;
        }
        match looked.offered {
            Ok(offered) => form.found(offered),
            Err(error) => form.look = Look::Failed(error),
        }
    }

    pub fn start(&mut self) -> Option<(HostId, ToStart)> {
        let form = self.form.as_mut()?;
        let (workspace, agent) = (form.workspace.clone()?, form.agent.clone()?);
        let is_other = |built: &Built| built.workspace != workspace;
        let unused = form.built.take_if(|built| is_other(built));
        self.unused
            .extend(unused.map(|built| (form.host.clone(), built.tab)));
        let built = form.built.as_ref();
        let launch = built.filter(|built| built.agent == agent);
        let launch = launch.and_then(|built| built.launch.clone());
        self.last_ticket += 1;
        let is_left = Arc::new(AtomicBool::new(false));
        form.ticket = self.last_ticket;
        form.stage = Stage::Starting(is_left.clone());
        let to_start = ToStart {
            ticket: form.ticket,
            workspace,
            agent,
            tab: built.map(|built| built.tab.clone()),
            launch,
            is_left,
        };
        Some((form.host.clone(), to_start))
    }

    pub fn started(&mut self, host: &HostId, started: Started) {
        let form = self.form.as_mut();
        let form = form.filter(|form| {
            form.ticket == started.ticket && matches!(form.stage, Stage::Starting(_))
        });
        let Some(form) = form else {
            let unused = started.tab.map(|tab| (host.clone(), tab));
            self.unused.extend(unused);
            return;
        };
        if let Some(in_use) = form.started(started) {
            self.close_later(host.clone(), in_use);
        }
    }

    pub fn arrived(&mut self, hosts: &Hosts) -> Option<Arrived> {
        let form = self.form.as_ref();
        let form = form.filter(|form| form.leaving.is_none())?;
        let Stage::Arriving { pane, .. } = &form.stage else {
            return None;
        };
        let mut chats = hosts.chats_of(&form.host).iter();
        let chat = chats.find(|chat| chat.id.pane() == *pane)?;
        let chat = ChatKey::of(&form.host, chat);
        let form = self.form.take()?;
        let Stage::Arriving { first, .. } = form.stage else {
            return None;
        };
        Some(Arrived {
            chat,
            text: form.message,
            first,
        })
    }

    pub fn take_unused(&mut self, may: impl Fn(&HostId) -> bool) -> Vec<(HostId, NewTab)> {
        self.unused.extract_if(.., |(host, _)| may(host)).collect()
    }

    pub fn close_later(&mut self, host: HostId, tab: NewTab) {
        let wait = None;
        self.to_close_later.push(ToCloseLater { host, tab, wait });
    }

    pub fn closes_without_waiting(&mut self) {
        let kept = self.to_close_later.drain(..);
        self.unused.extend(kept.map(|kept| (kept.host, kept.tab)));
    }

    pub fn take_waits(&mut self) -> Vec<(u64, Duration)> {
        let to_close = self.to_close_later.iter_mut();
        let to_close = to_close.map(|kept| (&mut kept.wait, BEFORE_CLOSING_AGAIN));
        let arriving = self.form.as_mut().and_then(|form| match &mut form.stage {
            Stage::Arriving { wait, .. } => Some((wait, LONGEST_ARRIVAL)),
            _ => None,
        });
        let new = to_close.chain(arriving).filter(|(wait, _)| wait.is_none());
        let last_ticket = &mut self.last_ticket;
        new.map(|(wait, time)| {
            *last_ticket += 1;
            *wait = Some(*last_ticket);
            (*last_ticket, time)
        })
        .collect()
    }

    pub fn waited(&mut self, ticket: u64) {
        let is_over = |wait: Option<u64>| wait == Some(ticket);
        let over = self
            .to_close_later
            .extract_if(.., |kept| is_over(kept.wait));
        self.unused.extend(over.map(|kept| (kept.host, kept.tab)));
        if let Some(form) = &mut self.form
            && let Stage::Arriving { wait, .. } = form.stage
            && is_over(wait)
        {
            form.did_not_arrive();
        }
    }

    pub fn shown(&self, hosts: &Hosts) -> Option<NewChat> {
        let form = self.form.as_ref()?;
        let all = hosts.shown().into_iter();
        let all = all.filter(|host| hosts.connections(&host.id).is_some());
        let choices: Vec<_> = all
            .map(|host| HostChoice {
                blocked: hosts.may_change(&host.id).err(),
                id: host.id,
                name: host.name,
            })
            .collect();
        let blocked = hosts.may_change(&form.host).err();
        let is_connecting = hosts.status_of(&form.host) == Some(HostStatus::Connecting);
        let barrier = match blocked {
            Some(Blocked::ReadOnly) => Some(Barrier::ReadOnly),
            Some(Blocked::HostTooOld) => Some(Barrier::HostTooOld),
            Some(Blocked::Herdr) => Some(Barrier::Herdr),
            Some(Blocked::Offline | Blocked::ChatClosed) => {
                (!is_connecting).then_some(Barrier::Offline)
            }
            None => form.barrier(),
        };
        Some(NewChat {
            host: form.host.clone(),
            hosts: choices,
            agents: form.offered.agents.clone(),
            agent: form.agent.clone(),
            workspaces: form.offered.workspaces(),
            workspace: form.workspace.clone(),
            message: form.message.clone(),
            is_loading: is_connecting || barrier.is_none() && form.look != Look::Done,
            barrier,
            stage: form.stage.shown(),
            asks_before_leaving: form.leaving.is_some(),
        })
    }
}

impl Form {
    fn new(host: HostId, beside: Option<ChatKey>) -> Self {
        Self {
            host,
            beside,
            agent: None,
            workspace: None,
            message: Arc::default(),
            offered: Offered::default(),
            look: Look::Wanted,
            built: None,
            stage: Stage::Filling,
            ticket: 0,
            leaving: None,
        }
    }

    fn is_starting(&self) -> bool {
        matches!(self.stage, Stage::Starting(_) | Stage::Arriving { .. })
    }

    fn would_lose_something(&self) -> bool {
        self.is_starting() || !self.message.trim().is_empty()
    }

    fn can_choose(&self) -> bool {
        matches!(self.stage, Stage::Filling | Stage::NotStarted(_))
    }

    fn look_again(&mut self) {
        if !matches!(self.look, Look::UnderWay(_)) {
            self.look = Look::Wanted;
        }
    }

    fn barrier(&self) -> Option<Barrier> {
        match self.look {
            Look::Wanted | Look::UnderWay(_) => None,
            Look::Done if self.offered.agents.is_empty() => Some(Barrier::NoAgents),
            Look::Done if self.offered.workspaces.is_empty() => Some(Barrier::NoWorkspaces),
            Look::Done => None,
            Look::Failed(error) => Some(match Cause::from(error) {
                Cause::HostTooOld => Barrier::HostTooOld,
                Cause::Herdr(_) => Barrier::Herdr,
                _ => Barrier::Unreadable,
            }),
        }
    }

    fn close(self) -> (Option<Leaving>, Option<(HostId, NewTab)>) {
        if let Stage::Starting(is_left) = &self.stage {
            is_left.store(true, Ordering::SeqCst);
        }
        let unused = match self.stage {
            Stage::Starting(_) | Stage::Arriving { .. } => None,
            _ => self.built.map(|built| (self.host, built.tab)),
        };
        (self.leaving, unused)
    }

    fn found(&mut self, offered: Offered) {
        let agents = &offered.agents;
        let is_offered = |kind: &AgentKind| agents.iter().any(|agent| agent.kind == *kind);
        self.agent = self.agent.take().filter(is_offered);
        self.agent = self
            .agent
            .take()
            .or(agents.first().map(|agent| agent.kind.clone()));
        let workspaces = &offered.workspaces;
        let exists = |id: &WorkspaceId| workspaces.iter().any(|kept| kept.id == *id);
        let beside = self.beside.as_ref();
        let beside = beside.and_then(|chat| offered.workspace_with(chat).cloned());
        let first = workspaces.first().map(|workspace| workspace.id.clone());
        let chosen = self.workspace.take().filter(exists);
        self.workspace = chosen.or(beside).or(first);
        self.look = Look::Done;
        self.offered = offered;
        if let Stage::Unsure {
            workspace,
            tabs_before,
        } = &self.stage
        {
            self.stage = self.settled(workspace, tabs_before);
        }
    }

    fn settled(&self, workspace: &WorkspaceId, tabs_before: &[TabId]) -> Stage {
        let not_found = |may_have_left_a_tab| {
            Stage::NotStarted(NotStarted::NotFound {
                may_have_left_a_tab,
            })
        };
        if let Some(built) = &self.built {
            return match self.offered.pane(built.tab.pane()) {
                Some(pane) if pane.agent.is_some() => Stage::arriving(pane.id.clone(), None),
                pane => not_found(pane.is_some()),
            };
        }
        let mut tabs = self.offered.tabs_of(workspace).into_iter();
        not_found(tabs.any(|tab| !tabs_before.contains(&tab)))
    }

    fn did_not_arrive(&mut self) {
        let Some(built) = &self.built else { return };
        self.stage = Stage::Unsure {
            workspace: built.workspace.clone(),
            tabs_before: Vec::new(),
        };
        self.look = Look::Wanted;
    }

    fn started(&mut self, started: Started) -> Option<NewTab> {
        let (Some(workspace), Some(agent)) = (self.workspace.clone(), self.agent.clone()) else {
            return started.tab;
        };
        let pane = started.tab.as_ref().map(|tab| tab.pane().clone());
        let built = started.tab.map(|tab| Built {
            workspace: workspace.clone(),
            agent,
            tab,
            launch: None,
        });
        match (started.result, pane) {
            (Ok(Launched::Ready(agent)), Some(pane)) => {
                let text = self.message.trim();
                let first = OutgoingMessage::first(&agent, text).ok();
                self.stage = Stage::arriving(pane, first.filter(|_| !text.is_empty()));
                self.built = built;
            }
            (Ok(_), Some(pane)) => {
                self.stage = Stage::arriving(pane, None);
                self.built = built;
            }
            (Err(Error::OutcomeUnknown), _) | (Ok(_), None) => {
                self.stage = Stage::Unsure {
                    tabs_before: self.offered.tabs_of(&workspace),
                    workspace,
                };
                self.look = Look::Wanted;
                self.built = built.map(|built| Built {
                    launch: started.launch,
                    ..built
                });
            }
            (Err(error), _) => {
                self.stage = Stage::NotStarted(error.into());
                if matches!(error, Error::WorkspaceGone | Error::PaneGone) {
                    self.look = Look::Wanted;
                }
                let is_in_use = matches!(
                    error,
                    Error::PaneGone | Error::PaneBusy | Error::AgentNameTaken
                );
                if is_in_use {
                    self.built = None;
                    return built.map(|built| built.tab);
                }
                self.built = built;
            }
        }
        None
    }
}

impl Stage {
    fn arriving(pane: PaneId, first: Option<OutgoingMessage>) -> Self {
        let wait = None;
        Self::Arriving { pane, first, wait }
    }

    fn shown(&self) -> NewChatStage {
        match self {
            Self::Filling => NewChatStage::Filling,
            Self::Starting(_) | Self::Arriving { .. } => NewChatStage::Starting,
            Self::Unsure { .. } => NewChatStage::Unsure,
            Self::NotStarted(why) => NewChatStage::NotStarted(*why),
        }
    }
}

impl From<Error> for NotStarted {
    fn from(error: Error) -> Self {
        match error {
            Error::WorkspaceGone => Self::WorkspaceGone,
            Error::AgentUnsupported => Self::AgentUnsupported,
            Error::HerdrRefused | Error::AgentNotReady => Self::AgentRefused,
            Error::PaneGone | Error::PaneBusy | Error::AgentNameTaken => Self::TabInUse,
            Error::HerdrTooOld => Self::HerdrTooOld,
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
