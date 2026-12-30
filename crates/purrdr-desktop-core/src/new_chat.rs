use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use purrdr_relay_client as relay;
use relay::{
    AgentLaunch, Connection, Error, LaunchEffort, LaunchModel, Launched, NewTab, OutgoingMessage,
    PaneId, PastSession, PermissionMode, TabId,
};

use crate::cause::Cause;
use crate::folder_picker::{FolderChoice, FolderName, FolderPicker, Listed, Picking, ToList};
use crate::host_book::Hosts;
use crate::launch_choices::{ChoicesRead, Choosing, Chosen, LaunchChoices, ToReadChoices};
use crate::mode_check::{BETWEEN_READS, ModeCheck, ModeRead, ToReadMode};
use crate::past_sessions::{Past, SessionPicker, SessionsRead, ToReadSessions};
use crate::{
    AgentKind, Blocked, ChatKey, HostId, HostStatus, Step, TabTerminal, Typed, WorkspaceId,
};

const BEFORE_CLOSING_AGAIN: Duration = Duration::from_secs(10);
const BEFORE_READING_AGAIN: Duration = Duration::from_secs(10);
const LONGEST_ARRIVAL: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq)]
pub enum NewChatAct {
    ChooseHost(HostId),
    ChooseAgent(AgentKind),
    ChooseOnlyATerminal,
    ChooseWorkspace(WorkspaceId),
    ChooseModel(Option<LaunchModel>),
    ChooseEffort(Option<LaunchEffort>),
    ChooseMode(Option<PermissionMode>),
    PickAFolder,
    OnFolders(FolderAct),
    ShowSessions(bool),
    OnSessions(SessionAct),
    Write(Typed),
    LookAgain,
    Start,
    Leave,
    Abandon,
    Stay,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FolderAct {
    Open(String),
    Select(String),
    Step(Step),
    LookAgain,
    Use,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SessionAct {
    Search(Typed),
    Select(String),
    Step(Step),
}

#[derive(Clone, PartialEq)]
pub struct NewChat {
    pub host: HostId,
    pub hosts: Vec<HostChoice>,
    pub agents: Vec<AgentChoice>,
    pub runs: Option<Runs>,
    pub launch: Option<LaunchChoices>,
    pub workspaces: Vec<WorkspaceChoice>,
    pub place: Option<TabPlace>,
    pub folders: Option<FolderPicker>,
    pub sessions: Option<SessionPicker>,
    pub is_new_worktree: bool,
    pub message: Arc<str>,
    pub is_loading: bool,
    pub barrier: Option<Barrier>,
    pub stage: NewChatStage,
    pub asks_before_leaving: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Runs {
    Agent(AgentKind),
    OnlyATerminal,
}

#[derive(Clone, PartialEq, Eq)]
pub enum TabPlace {
    Workspace(WorkspaceId),
    Folder(FolderChoice),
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
    FolderGone,
    FolderNotAllowed,
    FolderUnreadable,
    SessionGone,
    ChoiceNotOffered,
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
        let is_chosen = match &self.sessions {
            Some(sessions) => sessions.can_resume(),
            None => self.runs.is_some() && self.place.is_some(),
        };
        is_ready && self.barrier.is_none() && !self.is_loading && is_chosen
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
        if let Some(sessions) = &self.sessions {
            return Some(&sessions.chosen()?.agent);
        }
        let mut agents = self.agents.iter();
        let agent = agents.find(|agent| self.runs_agent(&agent.kind))?;
        Some(&agent.name)
    }

    pub fn runs_agent(&self, agent: &AgentKind) -> bool {
        matches!(&self.runs, Some(Runs::Agent(kind)) if kind == agent)
    }

    pub fn is_only_a_terminal(&self) -> bool {
        self.sessions.is_none() && self.runs == Some(Runs::OnlyATerminal)
    }

    pub fn workspace_name(&self) -> Option<&str> {
        let mut workspaces = self.workspaces.iter();
        let workspace = workspaces.find(|workspace| self.is_in(&workspace.id))?;
        Some(&workspace.name)
    }

    pub fn is_in(&self, workspace: &WorkspaceId) -> bool {
        matches!(&self.place, Some(TabPlace::Workspace(id)) if id == workspace)
    }

    pub fn place_name(&self) -> Option<FolderName> {
        if let Some(sessions) = &self.sessions {
            return Some(FolderName::Named(sessions.chosen()?.folder.clone()?));
        }
        let workspace = || Some(FolderName::Named(self.workspace_name()?.to_owned()));
        let folder = self.folder().map(|folder| folder.name.clone());
        folder.or_else(workspace)
    }

    pub fn folder(&self) -> Option<&FolderChoice> {
        match &self.place {
            Some(TabPlace::Folder(folder)) => Some(folder),
            _ => None,
        }
    }
}

impl fmt::Debug for NewChat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewChat")
            .field("runs", &self.runs)
            .field("is_loading", &self.is_loading)
            .field("barrier", &self.barrier)
            .field("stage", &self.stage)
            .field("sessions", &self.sessions)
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

    fn workspaces(&self, built: Option<&WorkspaceId>) -> Vec<WorkspaceChoice> {
        let workspaces = self.workspaces.iter();
        let workspaces = workspaces.filter(|workspace| Some(&workspace.id) != built);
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

    fn tabs_in(&self, place: &TabPlace) -> Vec<TabId> {
        let workspaces = self.workspaces.iter().filter(|kept| match place {
            TabPlace::Workspace(id) => kept.id == *id,
            TabPlace::Folder(_) => true,
        });
        let tabs = workspaces.flat_map(|workspace| &workspace.tabs);
        tabs.map(|tab| tab.id.clone()).collect()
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

pub(crate) fn from_home(folder: &str, home: Option<&str>) -> String {
    let below = home.and_then(|home| folder.strip_prefix(home));
    match below {
        Some(below) if below.is_empty() || below.starts_with(['/', '\\']) => format!("~{below}"),
        _ => folder.to_owned(),
    }
}

pub(crate) struct ToStart {
    ticket: u64,
    place: TabPlace,
    runs: ToRun,
    tab: Option<NewTab>,
    launch: Option<AgentLaunch>,
    is_left: Arc<AtomicBool>,
    keeps_tab: bool,
}

#[derive(Clone, PartialEq, Eq)]
enum ToRun {
    Agent(AgentKind, Chosen),
    Session(Box<PastSession>, Chosen),
    OnlyATerminal,
}

enum Running {
    Agent(Launched),
    AlreadyOpen(PaneId),
    OnlyATerminal,
}

pub(crate) struct Started {
    ticket: u64,
    tab: Option<NewTab>,
    launch: Option<AgentLaunch>,
    result: Result<Running, Error>,
}

impl ToStart {
    pub async fn run(self, connection: &Connection) -> Started {
        let (is_left, keeps_tab) = (self.is_left.clone(), self.keeps_tab);
        let mut started = self.start(connection).await;
        if keeps_tab && is_left.load(Ordering::SeqCst) {
            started.tab = None;
        }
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
        if let ToRun::Session(session, _) = &self.runs {
            match pane_with(connection, session).await {
                Ok(None) => {}
                Ok(Some(pane)) => {
                    return Started {
                        ticket,
                        tab: self.tab,
                        launch: None,
                        result: Ok(Running::AlreadyOpen(pane)),
                    };
                }
                Err(error) => return stopped(self.tab, error),
            }
        }
        let tab = match self.tab.take() {
            Some(tab) => tab,
            None => {
                let created = match &self.place {
                    TabPlace::Workspace(workspace) => connection.create_tab(workspace, None).await,
                    TabPlace::Folder(folder) => {
                        connection.create_workspace(&folder.path, None).await
                    }
                };
                match created {
                    Ok(tab) => tab,
                    Err(error) => return stopped(None, error),
                }
            }
        };
        if self.is_left.load(Ordering::SeqCst) {
            return stopped(Some(tab), Error::PaneGone);
        }
        let (launch, chosen) = match &self.runs {
            ToRun::Agent(agent, chosen) => (AgentLaunch::new(&tab, agent), chosen),
            ToRun::Session(session, chosen) => (AgentLaunch::resume(&tab, session), chosen),
            ToRun::OnlyATerminal => {
                return Started {
                    ticket,
                    tab: Some(tab),
                    launch: None,
                    result: Ok(Running::OnlyATerminal),
                };
            }
        };
        let launch = match self.launch.take() {
            Some(launch) => Ok(launch),
            None => launch.and_then(|launch| chosen.on(launch)),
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
            result: result.map(Running::Agent),
        }
    }
}

async fn pane_with(
    connection: &Connection,
    session: &PastSession,
) -> Result<Option<PaneId>, Error> {
    for mut workspace in connection.workspaces().await? {
        for tab in std::mem::take(&mut workspace.tabs) {
            for pane in &tab.panes {
                let mut only_it = tab.clone();
                only_it.panes.retain(|kept| kept.id == pane.id);
                workspace.tabs = vec![only_it];
                if session.is_open_in(std::slice::from_ref(&workspace)) {
                    return Ok(Some(pane.id.clone()));
                }
            }
        }
    }
    Ok(None)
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
    place: TabPlace,
    runs: ToRun,
    tab: NewTab,
    launch: Option<AgentLaunch>,
}

enum Stage {
    Filling,
    Starting {
        is_left: Arc<AtomicBool>,
        place: TabPlace,
        runs: ToRun,
    },
    Arriving {
        pane: PaneId,
        first: Option<OutgoingMessage>,
        wait: Option<u64>,
    },
    TerminalOpened(NewTab),
    Unsure {
        place: TabPlace,
        tabs_before: Vec<TabId>,
    },
    NotStarted(NotStarted),
}

struct Form {
    host: HostId,
    beside: Option<ChatKey>,
    runs: Option<Runs>,
    choosing: Choosing,
    place: Option<TabPlace>,
    picking: Option<Picking>,
    past: Past,
    shows_past: bool,
    message: Arc<str>,
    offered: Offered,
    look: Look,
    built: Option<Built>,
    worktree: Option<NewTab>,
    stage: Stage,
    ticket: u64,
    leaving: Option<Leaving>,
}

pub(crate) enum Arrived {
    Chat {
        chat: ChatKey,
        text: Arc<str>,
        first: Option<OutgoingMessage>,
    },
    Terminal(TabTerminal),
}

#[derive(Default)]
pub(crate) struct NewChats {
    form: Option<Form>,
    last_ticket: u64,
    unused: Vec<(HostId, NewTab)>,
    to_close_later: Vec<ToCloseLater>,
    mode_check: Option<ModeCheck>,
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

    pub fn open_in(&mut self, host: HostId, worktree: NewTab) {
        if self.is_starting() {
            return;
        }
        let message = self.form.as_ref().map(|form| form.message.clone());
        self.close();
        self.form = Some(Form {
            place: Some(TabPlace::Workspace(worktree.workspace().clone())),
            worktree: Some(worktree),
            message: message.unwrap_or_default(),
            ..Form::new(host, None)
        });
    }

    pub fn close(&mut self) -> Option<Leaving> {
        let form = self.form.take()?;
        let (leaving, unused) = form.close();
        self.unused.extend(unused);
        leaving
    }

    pub fn is_starting(&self) -> bool {
        self.form.as_ref().is_some_and(Form::is_starting)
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
        let built = form.built.take().map(|built| built.tab);
        self.unused.extend(form.unused(built));
        *form = Form {
            message: form.message.clone(),
            past: form.past.on_another_host(),
            shows_past: form.shows_past,
            ..Form::new(host, form.beside.take())
        };
    }

    pub fn choose_agent(&mut self, agent: AgentKind) {
        if let Some(form) = &mut self.form
            && form.can_choose()
            && form.offered.agents.iter().any(|kept| kept.kind == agent)
        {
            form.run(Runs::Agent(agent));
        }
    }

    pub fn choose_only_a_terminal(&mut self) {
        if let Some(form) = &mut self.form
            && form.can_choose()
        {
            form.run(Runs::OnlyATerminal);
        }
    }

    pub fn choose_launch(&mut self, choose: impl FnOnce(&mut Choosing)) {
        if let Some(form) = &mut self.form
            && form.can_choose()
        {
            choose(form.active_choosing());
        }
    }

    pub fn show_sessions(&mut self, shows_past: bool) {
        if let Some(form) = &mut self.form
            && form.can_choose()
            && form.shows_past != shows_past
        {
            form.shows_past = shows_past;
            form.stage = Stage::Filling;
        }
    }

    pub fn act_on_sessions(&mut self, act: SessionAct) {
        if let Some(form) = &mut self.form
            && form.can_choose()
        {
            match act {
                SessionAct::Search(text) => form.past.search(text.into_text()),
                SessionAct::Select(session) => form.past.select(&session),
                SessionAct::Step(step) => form.past.step(step),
            }
        }
    }

    pub fn wants_sessions(&mut self) -> Option<(HostId, ToReadSessions)> {
        let form = self.form.as_mut().filter(|form| form.shows_past)?;
        let to_read = form.past.wants_a_look(self.last_ticket + 1)?;
        self.last_ticket += 1;
        Some((form.host.clone(), to_read))
    }

    pub fn read_sessions(&mut self, read: SessionsRead) {
        if let Some(form) = &mut self.form {
            form.past.read(read);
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
            form.place = Some(TabPlace::Workspace(workspace));
        }
    }

    pub fn pick_a_folder(&mut self) {
        if let Some(form) = &mut self.form
            && form.can_choose()
            && form.look == Look::Done
        {
            let folder = match &form.place {
                Some(TabPlace::Folder(folder)) => Some(folder.path.clone()),
                _ => None,
            };
            form.picking = Some(Picking::new(folder, form.offered.home.clone()));
        }
    }

    pub fn act_on_folders(&mut self, act: FolderAct) {
        let Some(form) = &mut self.form else { return };
        let Some(picking) = &mut form.picking else {
            return;
        };
        match act {
            FolderAct::Open(folder) => picking.open(folder),
            FolderAct::Select(folder) => picking.select(folder),
            FolderAct::Step(step) => picking.step(step),
            FolderAct::LookAgain => picking.look_again(),
            FolderAct::Cancel => form.picking = None,
            FolderAct::Use => {
                if let Some(folder) = picking.chosen() {
                    let home = form.offered.home.as_deref();
                    form.place = Some(TabPlace::Folder(FolderChoice::of(&folder, home)));
                    form.picking = None;
                }
            }
        }
    }

    pub fn wants_folders(&mut self) -> Option<(HostId, ToList)> {
        let form = self.form.as_mut()?;
        let to_list = form.picking.as_mut()?.wants_a_look(self.last_ticket + 1)?;
        self.last_ticket += 1;
        Some((form.host.clone(), to_list))
    }

    pub fn listed(&mut self, listed: Listed) {
        let form = self.form.as_mut();
        if let Some(picking) = form.and_then(|form| form.picking.as_mut()) {
            picking.listed(listed);
        }
    }

    pub fn wants_choices(&mut self) -> Option<(HostId, ToReadChoices)> {
        let form = self.form.as_mut()?;
        let agent = match (&form.runs, form.shows_past) {
            (_, true) => form.past.agent()?.clone(),
            (Some(Runs::Agent(agent)), false) => agent.clone(),
            _ => return None,
        };
        let ticket = self.last_ticket + 1;
        let to_read = form.active_choosing().wants_a_look(ticket, &agent)?;
        self.last_ticket += 1;
        Some((form.host.clone(), to_read))
    }

    pub fn read_choices(&mut self, read: ChoicesRead) {
        if let Some(form) = &mut self.form {
            match form.past.choosing.is_reading(&read) {
                true => form.past.choosing.read(read),
                false => form.choosing.read(read),
            }
        }
    }

    pub fn look_again(&mut self) {
        if let Some(form) = &mut self.form {
            form.look_again();
        }
    }

    pub fn host_changed(&mut self, host: &HostId) {
        let form = self.form.as_mut().filter(|form| form.host == *host);
        if let Some(form) = form {
            form.choosing.host_changed();
            form.past.host_changed();
            if matches!(form.look, Look::Failed(_)) {
                form.look = Look::Wanted;
            }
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
                    past: form.past.on_another_host(),
                    shows_past: form.shows_past,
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
        let (place, runs) = form.what_to_start()?;
        let unused = form.built.take_if(|built| built.place != place);
        self.unused
            .extend(form.unused(unused.map(|built| built.tab)));
        let built = form.built.as_ref();
        let in_worktree = form.worktree_at(&place).cloned();
        let launch = built.filter(|built| built.runs == runs);
        let launch = launch.and_then(|built| built.launch.clone());
        self.last_ticket += 1;
        let is_left = Arc::new(AtomicBool::new(false));
        form.ticket = self.last_ticket;
        form.stage = Stage::Starting {
            is_left: is_left.clone(),
            place: place.clone(),
            runs: runs.clone(),
        };
        let to_start = ToStart {
            ticket: form.ticket,
            place,
            runs,
            tab: built.map(|built| built.tab.clone()).or(in_worktree.clone()),
            launch,
            is_left,
            keeps_tab: in_worktree.is_some(),
        };
        Some((form.host.clone(), to_start))
    }

    pub fn started(&mut self, host: &HostId, started: Started) {
        let form = self.form.as_mut();
        let form = form.filter(|form| {
            form.ticket == started.ticket && matches!(form.stage, Stage::Starting { .. })
        });
        let Some(form) = form else {
            let unused = started.tab.map(|tab| (host.clone(), tab));
            self.unused.extend(unused);
            return;
        };
        let Some(in_use) = form.started(started) else {
            return;
        };
        match form.unused(Some(in_use)) {
            Some((host, in_use)) => self.close_later(host, in_use),
            None => form.worktree = None,
        }
    }

    pub fn arrived(&mut self, hosts: &Hosts) -> Option<Arrived> {
        let form = self.form.as_ref();
        let form = form.filter(|form| form.leaving.is_none())?;
        if let Stage::TerminalOpened(tab) = &form.stage {
            let shown = self.shown(hosts)?;
            let terminal = TabTerminal {
                host: shown.host.clone(),
                host_name: shown.host_name().to_owned(),
                workspace: shown.place_name()?,
                pane: tab.pane().clone(),
            };
            self.form = None;
            return Some(Arrived::Terminal(terminal));
        }
        let Stage::Arriving { pane, .. } = &form.stage else {
            return None;
        };
        let chat = match form.built {
            Some(_) => hosts.listed_in(&form.host, pane)?,
            None => hosts.agent_in(&form.host, pane)?,
        };
        let form = self.form.take()?;
        let Stage::Arriving { first, .. } = form.stage else {
            return None;
        };
        let mode = form.built.and_then(|built| match built.runs {
            ToRun::Agent(_, chosen) => chosen.mode(),
            ToRun::Session(..) | ToRun::OnlyATerminal => None,
        });
        self.mode_check = mode.map(|mode| ModeCheck::new(chat.clone(), mode));
        Some(Arrived::Chat {
            chat,
            text: form.message,
            first,
        })
    }

    pub fn looking_at(&mut self, chat: Option<&ChatKey>) -> Option<PermissionMode> {
        self.mode_check.take_if(|check| Some(check.chat()) != chat);
        self.mode_check.as_ref()?.not_applied()
    }

    pub fn wants_the_mode(&self) -> Option<&ChatKey> {
        let check = self.mode_check.as_ref();
        check
            .filter(|check| check.wants_a_read())
            .map(ModeCheck::chat)
    }

    pub fn read_mode(&mut self, chat: relay::Chat) -> Option<ToReadMode> {
        self.last_ticket += 1;
        let check = self.mode_check.as_mut()?;
        Some(check.start(self.last_ticket, chat))
    }

    pub fn mode_read(&mut self, read: ModeRead) {
        if let Some(check) = &mut self.mode_check {
            check.read(read);
        }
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
        let filling = self.form.as_mut().map(|form| {
            let arriving = match &mut form.stage {
                Stage::Arriving { wait, .. } => Some((wait, LONGEST_ARRIVAL)),
                _ => None,
            };
            let choosing = match form.shows_past {
                true => &mut form.past.choosing,
                false => &mut form.choosing,
            };
            let choices = choosing.wait();
            let choices = choices.map(|wait| (wait, BEFORE_READING_AGAIN));
            [arriving, choices]
        });
        let filling = filling.into_iter().flatten().flatten();
        let mode = self.mode_check.as_mut().and_then(ModeCheck::wait);
        let mode = mode.map(|wait| (wait, BETWEEN_READS));
        let new = to_close
            .chain(filling)
            .chain(mode)
            .filter(|(wait, _)| wait.is_none());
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
        if let Some(check) = &mut self.mode_check {
            check.waited(ticket);
        }
        let Some(form) = &mut self.form else { return };
        form.choosing.waited(ticket);
        form.past.choosing.waited(ticket);
        if let Stage::Arriving { wait, .. } = form.stage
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
            Some(
                Blocked::Offline | Blocked::ChatClosed | Blocked::NotOffered | Blocked::Source(_),
            ) => (!is_connecting).then_some(Barrier::Offline),
            None if form.shows_past && !matches!(form.stage, Stage::Unsure { .. }) => None,
            None => form.barrier(),
        };
        let is_reading = match form.shows_past {
            true => form.past.is_loading() || matches!(form.look, Look::Wanted | Look::UnderWay(_)),
            false => form.look != Look::Done,
        };
        let sessions = form
            .shows_past
            .then(|| form.past.shown(form.offered.home.as_deref()));
        let launch = match (&form.runs, &sessions) {
            (_, Some(sessions)) => sessions.chosen().map(|_| form.past.choosing.shown()),
            (Some(Runs::Agent(_)), None) => Some(form.choosing.shown()),
            _ => None,
        };
        let unread = hosts.may_ask(&form.host).err();
        let unread = unread.filter(|_| !is_connecting);
        Some(NewChat {
            host: form.host.clone(),
            hosts: choices,
            agents: form.offered.agents.clone(),
            runs: form.runs.clone(),
            launch,
            workspaces: form.offered.workspaces(form.built_workspace()),
            place: form.place.clone(),
            folders: form
                .picking
                .as_ref()
                .map(|picking| picking.shown_when(unread)),
            sessions,
            is_new_worktree: form
                .place
                .as_ref()
                .is_some_and(|place| form.worktree_at(place).is_some()),
            message: form.message.clone(),
            is_loading: is_connecting || barrier.is_none() && is_reading,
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
            runs: None,
            choosing: Choosing::default(),
            place: None,
            picking: None,
            past: Past::default(),
            shows_past: false,
            message: Arc::default(),
            offered: Offered::default(),
            look: Look::Wanted,
            built: None,
            worktree: None,
            stage: Stage::Filling,
            ticket: 0,
            leaving: None,
        }
    }

    fn is_starting(&self) -> bool {
        matches!(
            self.stage,
            Stage::Starting { .. } | Stage::Arriving { .. } | Stage::TerminalOpened(_)
        )
    }

    fn run(&mut self, runs: Runs) {
        if self.runs.as_ref() != Some(&runs) {
            self.choosing = Choosing::default();
            self.runs = Some(runs);
        }
    }

    fn active_choosing(&mut self) -> &mut Choosing {
        match self.shows_past {
            true => &mut self.past.choosing,
            false => &mut self.choosing,
        }
    }

    fn what_to_start(&self) -> Option<(TabPlace, ToRun)> {
        if self.shows_past {
            let session = self.past.selected()?.clone();
            let folder = session.folder.as_deref()?;
            let folder = FolderChoice::of(folder, self.offered.home.as_deref());
            let chosen = self.past.choosing.chosen().clone();
            return Some((
                TabPlace::Folder(folder),
                ToRun::Session(Box::new(session), chosen),
            ));
        }
        let runs = match self.runs.clone()? {
            Runs::Agent(agent) => ToRun::Agent(agent, self.choosing.chosen().clone()),
            Runs::OnlyATerminal => ToRun::OnlyATerminal,
        };
        Some((self.place.clone()?, runs))
    }

    fn worktree_at(&self, place: &TabPlace) -> Option<&NewTab> {
        let worktree = self.worktree.as_ref()?;
        let is_there = matches!(place, TabPlace::Workspace(id) if id == worktree.workspace());
        is_there.then_some(worktree)
    }

    fn unused(&self, tab: Option<NewTab>) -> Option<(HostId, NewTab)> {
        let kept = self.worktree.as_ref().map(NewTab::pane);
        let unused = tab.filter(|tab| Some(tab.pane()) != kept);
        unused.map(|tab| (self.host.clone(), tab))
    }

    fn built_workspace(&self) -> Option<&WorkspaceId> {
        let built = self.built.as_ref()?;
        matches!(built.place, TabPlace::Folder(_)).then(|| built.tab.workspace())
    }

    fn would_lose_something(&self) -> bool {
        self.is_starting() || !self.message.trim().is_empty()
    }

    fn can_choose(&self) -> bool {
        matches!(self.stage, Stage::Filling | Stage::NotStarted(_))
    }

    fn look_again(&mut self) {
        if self.shows_past {
            self.past.look_again();
        }
        if !matches!(self.look, Look::UnderWay(_)) {
            self.look = Look::Wanted;
        }
    }

    fn barrier(&self) -> Option<Barrier> {
        match self.look {
            Look::Wanted | Look::UnderWay(_) => None,
            Look::Done if self.runs.is_none() => Some(Barrier::NoAgents),
            Look::Done if self.place.is_none() => Some(Barrier::NoWorkspaces),
            Look::Done => None,
            Look::Failed(error) => Some(match Cause::from(error) {
                Cause::HostTooOld => Barrier::HostTooOld,
                Cause::Herdr(_) => Barrier::Herdr,
                _ => Barrier::Unreadable,
            }),
        }
    }

    fn close(mut self) -> (Option<Leaving>, Option<(HostId, NewTab)>) {
        if let Stage::Starting { is_left, .. } = &self.stage {
            is_left.store(true, Ordering::SeqCst);
        }
        let unused = match &self.stage {
            Stage::Starting { .. } | Stage::Arriving { .. } => None,
            Stage::TerminalOpened(tab) => Some(tab.clone()),
            _ => self.built.take().map(|built| built.tab),
        };
        let unused = self.unused(unused);
        (self.leaving, unused)
    }

    fn found(&mut self, offered: Offered) {
        let agents = &offered.agents;
        let is_offered = |runs: &Runs| match runs {
            Runs::Agent(kind) => agents.iter().any(|agent| agent.kind == *kind),
            Runs::OnlyATerminal => true,
        };
        if !self.runs.as_ref().is_some_and(is_offered) {
            self.choosing = Choosing::default();
            let first = agents.first().map(|agent| agent.kind.clone());
            self.runs = first.map(Runs::Agent);
        }
        let workspaces = &offered.workspaces;
        let exists = |place: &TabPlace| match place {
            TabPlace::Workspace(id) => workspaces.iter().any(|kept| kept.id == *id),
            TabPlace::Folder(_) => true,
        };
        let beside = self.beside.as_ref();
        let beside = beside.and_then(|chat| offered.workspace_with(chat).cloned());
        let first = workspaces.first().map(|workspace| workspace.id.clone());
        let chosen = self.place.take().filter(exists);
        self.place = chosen.or(beside.or(first).map(TabPlace::Workspace));
        self.look = Look::Done;
        self.offered = offered;
        if let Stage::Unsure { place, tabs_before } = &self.stage {
            self.stage = self.settled(place, tabs_before);
        }
    }

    fn settled(&self, place: &TabPlace, tabs_before: &[TabId]) -> Stage {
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
        let mut tabs = self.offered.tabs_in(place).into_iter();
        not_found(tabs.any(|tab| !tabs_before.contains(&tab)))
    }

    fn did_not_arrive(&mut self) {
        let Some(built) = &self.built else {
            self.stage = Stage::NotStarted(NotStarted::Unknown);
            return;
        };
        self.stage = Stage::Unsure {
            place: built.place.clone(),
            tabs_before: Vec::new(),
        };
        self.look = Look::Wanted;
    }

    fn started(&mut self, started: Started) -> Option<NewTab> {
        let Stage::Starting { place, runs, .. } = &self.stage else {
            return started.tab;
        };
        let (place, runs) = (place.clone(), runs.clone());
        let pane = started.tab.as_ref().map(|tab| tab.pane().clone());
        if let Ok(Running::AlreadyOpen(pane)) = started.result {
            self.stage = Stage::arriving(pane, None);
            self.built = None;
            return started.tab;
        }
        let built = started.tab.map(|tab| Built {
            place: place.clone(),
            runs,
            tab,
            launch: None,
        });
        match (started.result, pane) {
            (Ok(Running::OnlyATerminal), Some(_)) => {
                self.stage = built.map_or(Stage::Filling, |built| Stage::TerminalOpened(built.tab));
            }
            (Ok(Running::Agent(Launched::Ready(agent))), Some(pane)) => {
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
                    tabs_before: self.offered.tabs_in(&place),
                    place,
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
                if error == Error::OptionNotOffered {
                    self.active_choosing().read_again();
                }
                if error == Error::SessionGone {
                    self.past.look_again();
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
            Self::Starting { .. } | Self::Arriving { .. } | Self::TerminalOpened(_) => {
                NewChatStage::Starting
            }
            Self::Unsure { .. } => NewChatStage::Unsure,
            Self::NotStarted(why) => NewChatStage::NotStarted(*why),
        }
    }
}

impl From<Error> for NotStarted {
    fn from(error: Error) -> Self {
        match error {
            Error::WorkspaceGone => Self::WorkspaceGone,
            Error::FolderNotFound | Error::InvalidFolder => Self::FolderGone,
            Error::FolderNotAllowed => Self::FolderNotAllowed,
            Error::FolderUnreadable => Self::FolderUnreadable,
            Error::SessionGone => Self::SessionGone,
            Error::OptionNotOffered => Self::ChoiceNotOffered,
            Error::AgentUnsupported => Self::AgentUnsupported,
            Error::HerdrRefused | Error::AgentNotReady => Self::AgentRefused,
            Error::PaneGone | Error::PaneBusy | Error::AgentNameTaken => Self::TabInUse,
            Error::HerdrTooOld { .. } => Self::HerdrTooOld,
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
