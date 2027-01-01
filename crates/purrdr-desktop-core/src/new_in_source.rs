use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use purrdr_relay_client as relay;
use relay::{
    AgentChoices, AgentFor, BotChat, BotId, CannotCreateReason, ChatId, ChatOpening, Connection,
    Error, FirstMessage, NewBot, NewBotGroup, NewPlainChat, NewSourceChat, PermissionMode,
    PlainChatCreated, PlainChatField, PlainChatFieldName, PlainChatForm, ProjectId,
    ProjectWorkspaceId, SourceAgents, SourceBot, SourceChatOutcome, SourceId, SourceModel,
    SourceProject,
};

use crate::cause::{Cause, Refusal};
use crate::folder_picker::{FolderName, FolderPicker, Listed, Picking, ToList};
use crate::host_book::Hosts;
use crate::launch_choices::Setting;
use crate::new_chat::{BEFORE_READING_AGAIN, Leaving};
use crate::relay_access::PairingMark;
use crate::tools_here::HostTools;
use crate::{
    AgentChoice, AgentKind, Blocked, ChatKey, FolderAct, HostChoice, HostId, HostStatus, NewItem,
    ToolStanding, Typed,
};

pub const MOST_MEMBERS: usize = 32;
const FIRST_TICKET: u64 = 1 << 32;
const LONGEST_ARRIVAL: Duration = Duration::from_secs(30);
const REMEMBERED_FOR: SignedDuration = SignedDuration::from_hours(23);

#[derive(Clone, Debug, PartialEq)]
pub enum NewItemAct {
    ChooseHost(HostId),
    Name(Typed),
    ChooseProject(Option<ProjectId>),
    ChoosePlace(WorkPlace),
    ChooseAgent(AgentKind),
    ChooseOpening(ChatOpening),
    ChooseModel(Option<SourceModel>),
    ChooseEffort(Option<String>),
    ChooseMode(Option<PermissionMode>),
    ChooseMember(BotId, bool),
    Write(Typed),
    AddABot,
    AddProject,
    OnFolders(FolderAct),
    OnNewFolder(NewFolderAct),
    LookAgain,
    Start,
    LookAtList,
    TryAgain,
    OpenChat,
    Leave,
    Abandon,
    Stay,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NewFolderAct {
    Open,
    Name(Typed),
    Create,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkPlace {
    New,
    Existing(ProjectWorkspaceId),
}

#[derive(Clone, PartialEq)]
pub struct NewInSource {
    pub item: NewItem,
    pub tool: String,
    pub host: HostId,
    pub hosts: Vec<HostChoice>,
    pub name: Arc<str>,
    pub projects: Vec<ProjectChoice>,
    pub projects_unread: bool,
    pub project: Option<ProjectId>,
    pub place: Option<WorkPlace>,
    pub must_choose_again: bool,
    pub agents: Vec<AgentChoice>,
    pub agent: Option<AgentKind>,
    pub tried_agent: Option<String>,
    pub openings: Vec<ChatOpening>,
    pub opening: Option<ChatOpening>,
    pub launch: Option<SourceLaunch>,
    pub bots: Vec<BotChoice>,
    pub message: Arc<str>,
    pub takes_first_message: bool,
    pub needs_first_message: bool,
    pub needs_model: bool,
    pub can_try_again: bool,
    pub folders: Option<FolderPicker>,
    pub adding: Option<AddingProject>,
    pub new_folder: Option<NewFolder>,
    pub is_loading: bool,
    pub barrier: Option<ItemBarrier>,
    pub stage: NewItemStage,
    pub asks_before_leaving: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ProjectChoice {
    pub id: ProjectId,
    pub name: String,
    pub folder: String,
    pub can_add_workspace: bool,
    pub workspaces: Vec<ProjectWorkspaceChoice>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ProjectWorkspaceChoice {
    pub id: ProjectWorkspaceId,
    pub name: String,
    pub folder: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct BotChoice {
    pub id: BotId,
    pub name: String,
    pub project: Option<String>,
    pub agent: Option<String>,
    pub is_chosen: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SourceLaunch {
    pub models: Setting<SourceModel>,
    pub efforts: Setting<String>,
    pub modes: Setting<PermissionMode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddingProject {
    UnderWay,
    NotAdded(NotCreated),
    MayBeAdded,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewFolder {
    pub inside: FolderName,
    pub name: Arc<str>,
    pub is_creating: bool,
    pub trouble: Option<NewFolderTrouble>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewFolderTrouble {
    NameTaken,
    InvalidName,
    NotAllowed,
    ReadOnly,
    HostTooOld,
    Offline,
    MayBeCreated,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemBarrier {
    ReadOnly,
    HostTooOld,
    Offline,
    Tool(ToolStanding),
    TurnedOff,
    PurrdrTooOld,
    NotOffered,
    Unreadable,
    NoAgents,
    NoBots,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewItemStage {
    Filling,
    Creating,
    NotCreated(NotCreated),
    AgentNotStarted {
        workspace: Option<String>,
        why: NotCreated,
    },
    MessageLeft {
        may_have_arrived: bool,
    },
    BotNotOpened,
    NotListed,
    MessageLeftUnlisted {
        may_have_arrived: bool,
    },
    Unsure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotCreated {
    NameTaken,
    InvalidName,
    TurnedOff,
    AgentNotInstalled,
    OpeningNotOffered,
    ChoiceNotOffered,
    ProjectGone,
    WorkspaceGone,
    BotGone,
    SetupAsks,
    FolderNotAllowed,
    FolderGone,
    ToolUnavailable,
    ReadOnly,
    HostTooOld,
    HostBusy,
    Offline,
    Refused,
    Unknown,
}

impl NewInSource {
    pub fn can_edit(&self) -> bool {
        matches!(
            self.stage,
            NewItemStage::Filling
                | NewItemStage::NotCreated(_)
                | NewItemStage::AgentNotStarted { .. }
        ) && !self.is_blocked()
    }

    pub fn can_start(&self) -> bool {
        let is_filled = match &self.item {
            NewItem::Chat => false,
            NewItem::PlainChat(_) => {
                let is_written = !self.message.trim().is_empty();
                self.opening.is_some()
                    && !self.needs_model
                    && (is_written || !self.needs_first_message)
            }
            NewItem::InProject(_) => {
                self.project.is_some() && self.place.is_some() && self.opening.is_some()
            }
            NewItem::Bot(_) => !self.name.trim().is_empty(),
            NewItem::BotGroup(_) => {
                let members = self.members();
                !self.name.trim().is_empty() && (1..=MOST_MEMBERS).contains(&members)
            }
        };
        let has_agent = matches!(self.item, NewItem::BotGroup(_)) || self.agent.is_some();
        self.can_edit()
            && self.barrier.is_none()
            && !self.is_loading
            && !self.must_choose_again
            && (self.project.is_none() || self.chosen_project().is_some())
            && is_filled
            && has_agent
    }

    pub fn members(&self) -> usize {
        self.bots.iter().filter(|bot| bot.is_chosen).count()
    }

    pub fn may_have_more_members(&self) -> bool {
        self.members() < MOST_MEMBERS
    }

    fn is_blocked(&self) -> bool {
        self.barrier
            .is_some_and(|barrier| !matches!(barrier, ItemBarrier::NoAgents))
    }

    pub fn host_name(&self) -> &str {
        let mut hosts = self.hosts.iter();
        let host = hosts.find(|host| host.id == self.host);
        host.map(|host| host.name.as_str()).unwrap_or_default()
    }

    pub fn chosen_project(&self) -> Option<&ProjectChoice> {
        let mut projects = self.projects.iter();
        projects.find(|project| Some(&project.id) == self.project.as_ref())
    }

    pub fn chosen_workspace(&self) -> Option<&ProjectWorkspaceChoice> {
        let Some(WorkPlace::Existing(id)) = &self.place else {
            return None;
        };
        let mut workspaces = self.chosen_project()?.workspaces.iter();
        workspaces.find(|workspace| workspace.id == *id)
    }

    pub fn agent_name(&self) -> Option<&str> {
        let mut agents = self.agents.iter();
        let agent = agents.find(|agent| Some(&agent.kind) == self.agent.as_ref());
        agent.map(|agent| agent.name.as_str())
    }
}

impl fmt::Debug for NewInSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewInSource")
            .field("item", &self.item)
            .field("is_loading", &self.is_loading)
            .field("barrier", &self.barrier)
            .field("stage", &self.stage)
            .finish_non_exhaustive()
    }
}

impl From<Error> for NotCreated {
    fn from(error: Error) -> Self {
        match error {
            Error::NameTaken => Self::NameTaken,
            Error::InvalidName => Self::InvalidName,
            Error::FeatureTurnedOff => Self::TurnedOff,
            Error::AgentNotInstalled => Self::AgentNotInstalled,
            Error::ChatOpeningUnavailable => Self::OpeningNotOffered,
            Error::OptionNotOffered => Self::ChoiceNotOffered,
            Error::ProjectGone => Self::ProjectGone,
            Error::WorkspaceGone => Self::WorkspaceGone,
            Error::BotGone => Self::BotGone,
            Error::SetupChoiceRequired => Self::SetupAsks,
            Error::OutsideAllowedRoots | Error::FolderNotAllowed => Self::FolderNotAllowed,
            Error::FolderNotFound | Error::InvalidFolder => Self::FolderGone,
            error => match Cause::from(error) {
                Cause::Line(_) => Self::Offline,
                Cause::HostTooOld => Self::HostTooOld,
                Cause::HostBusy => Self::HostBusy,
                Cause::Refused(Refusal::ReadOnly) => Self::ReadOnly,
                Cause::Refused(Refusal::SourceUnavailable) => Self::ToolUnavailable,
                Cause::Refused(_) => Self::Refused,
                _ => Self::Unknown,
            },
        }
    }
}

impl From<Error> for NewFolderTrouble {
    fn from(error: Error) -> Self {
        match error {
            Error::FileExists | Error::NameTaken => Self::NameTaken,
            Error::InvalidName | Error::InvalidFolder => Self::InvalidName,
            Error::OutsideAllowedRoots | Error::FolderNotAllowed => Self::NotAllowed,
            error => match Cause::from(error) {
                Cause::Line(_) => Self::Offline,
                Cause::HostTooOld => Self::HostTooOld,
                Cause::Refused(Refusal::ReadOnly) => Self::ReadOnly,
                Cause::OutcomeUnknown => Self::MayBeCreated,
                _ => Self::Unknown,
            },
        }
    }
}

impl From<Error> for ItemBarrier {
    fn from(error: Error) -> Self {
        match NotCreated::from(error) {
            NotCreated::TurnedOff => Self::TurnedOff,
            NotCreated::ReadOnly => Self::ReadOnly,
            NotCreated::HostTooOld => Self::HostTooOld,
            NotCreated::Offline => Self::Offline,
            NotCreated::ToolUnavailable => Self::Tool(ToolStanding::Unknown),
            _ => Self::Unreadable,
        }
    }
}

enum Question {
    Projects,
    Agents(Option<ProjectWorkspaceId>),
    AgentsForBots,
    PlainChat,
    PlainChoices(AgentKind),
    Choices(Option<ProjectWorkspaceId>, AgentKind),
    ChoicesForBots(AgentKind),
    Bots,
}

pub(crate) struct ToAskSource {
    ticket: u64,
    source: SourceId,
    question: Question,
}

enum Reply {
    Projects(Result<Vec<SourceProject>, Error>),
    Agents(Result<SourceAgents, Error>),
    PlainChat(Result<PlainChatForm, Error>),
    Choices(Result<AgentChoices, Error>),
    Bots(Result<Vec<SourceBot>, Error>),
}

pub(crate) struct SourceTold {
    ticket: u64,
    reply: Reply,
}

impl ToAskSource {
    pub async fn run(self, connection: &Connection) -> SourceTold {
        let source = &self.source;
        let reply = match &self.question {
            Question::Projects => Reply::Projects(connection.source_projects(source).await),
            Question::Agents(place) => {
                let wanted = AgentFor::Chat(place.as_ref());
                Reply::Agents(connection.source_agents(source, wanted).await)
            }
            Question::AgentsForBots => {
                Reply::Agents(connection.source_agents(source, AgentFor::Bot).await)
            }
            Question::PlainChat => Reply::PlainChat(connection.plain_chat_form(source).await),
            Question::PlainChoices(agent) => {
                Reply::Choices(connection.plain_chat_choices(source, agent).await)
            }
            Question::Choices(place, agent) => {
                let wanted = AgentFor::Chat(place.as_ref());
                Reply::Choices(connection.agent_choices(source, wanted, agent).await)
            }
            Question::ChoicesForBots(agent) => {
                let choices = connection.agent_choices(source, AgentFor::Bot, agent);
                Reply::Choices(choices.await)
            }
            Question::Bots => Reply::Bots(connection.source_bots(source).await),
        };
        SourceTold {
            ticket: self.ticket,
            reply,
        }
    }
}

#[derive(Clone)]
enum Order {
    PlainChat(NewPlainChat),
    Chat(NewSourceChat),
    Bot(NewBot),
    Group(NewBotGroup),
    Project(SourceId, String),
    Folder { inside: String, name: String },
}

pub(crate) struct ToMake {
    ticket: u64,
    order: Order,
}

enum Outcome {
    PlainChat(Result<PlainChatCreated, Error>),
    Chat(Result<SourceChatOutcome, Error>),
    Bot(Result<BotChat, Error>),
    Group(Result<Option<ChatId>, Error>),
    Project(Result<ProjectId, Error>),
    Folder(Result<String, Error>),
}

pub(crate) struct MadeInSource {
    ticket: u64,
    outcome: Outcome,
}

impl ToMake {
    pub async fn run(self, connection: &Connection) -> MadeInSource {
        let outcome = match &self.order {
            Order::PlainChat(new) => Outcome::PlainChat(connection.create_plain_chat(new).await),
            Order::Chat(new) => Outcome::Chat(connection.create_source_chat(new).await),
            Order::Bot(new) => Outcome::Bot(connection.create_bot(new).await),
            Order::Group(new) => Outcome::Group(connection.create_bot_group(new).await),
            Order::Project(source, folder) => {
                Outcome::Project(connection.add_project(source, folder).await)
            }
            Order::Folder { inside, name } => {
                Outcome::Folder(connection.create_folder(inside, name).await)
            }
        };
        MadeInSource {
            ticket: self.ticket,
            outcome,
        }
    }
}

enum Asked {
    Wanted,
    UnderWay(u64),
    Done,
}

struct Look<T> {
    asked: Asked,
    known: Option<Result<T, Error>>,
}

impl<T> Look<T> {
    fn new() -> Self {
        Self {
            asked: Asked::Wanted,
            known: None,
        }
    }

    fn again(&mut self) {
        self.asked = Asked::Wanted;
    }

    fn again_if_failed(&mut self) {
        if matches!(self.known, Some(Err(_))) && matches!(self.asked, Asked::Done) {
            self.again();
        }
    }

    fn ask(&mut self, last_ticket: &mut u64) -> Option<u64> {
        if !matches!(self.asked, Asked::Wanted) {
            return None;
        }
        *last_ticket += 1;
        self.asked = Asked::UnderWay(*last_ticket);
        Some(*last_ticket)
    }

    fn told(&mut self, ticket: u64, known: Result<T, Error>) -> bool {
        let is_awaited = matches!(self.asked, Asked::UnderWay(asked) if asked == ticket);
        if is_awaited {
            self.asked = Asked::Done;
            self.known = Some(known);
        }
        is_awaited
    }

    fn get(&self) -> Option<&T> {
        self.known.as_ref()?.as_ref().ok()
    }

    fn error(&self) -> Option<Error> {
        self.known.as_ref()?.as_ref().err().copied()
    }

    fn is_done(&self) -> bool {
        matches!(self.asked, Asked::Done)
    }
}

struct Left {
    text: Arc<str>,
    may_have_arrived: bool,
}

enum Stage {
    Filling,
    Creating,
    Arriving {
        chat: ChatId,
        left: Option<Left>,
        wait: Option<u64>,
    },
    MessageLeft(ChatKey, Left),
    Opening(ChatKey, Option<Arc<str>>),
    NotCreated(NotCreated),
    AgentNotStarted(ProjectWorkspaceId, NotCreated),
    BotNotOpened,
    NotListed,
    MessageLeftUnlisted(Option<ChatId>, Left),
    Unsure,
}

#[derive(PartialEq)]
struct Filled {
    name: Arc<str>,
    message: Arc<str>,
    project: Option<ProjectId>,
    place: Option<WorkPlace>,
    agent: Option<AgentKind>,
    opening: Option<ChatOpening>,
    model: Option<SourceModel>,
    effort: Option<String>,
    mode: Option<PermissionMode>,
    members: Vec<BotId>,
}

struct Sent {
    order: Order,
    filled: Filled,
    since: Timestamp,
    pairing: Option<PairingMark>,
}

impl Sent {
    fn may_be_repeated(&self, now: Timestamp, pairing: Option<&PairingMark>) -> bool {
        now.duration_since(self.since) <= REMEMBERED_FOR && self.pairing.as_ref() == pairing
    }
}

struct FolderForm {
    name: Arc<str>,
    ticket: Option<u64>,
    trouble: Option<NewFolderTrouble>,
}

enum Adding {
    UnderWay(u64),
    Told(AddingProject),
}

struct Form {
    item: NewItem,
    source: SourceId,
    host: HostId,
    opened_on: HostId,
    name: Arc<str>,
    message: Arc<str>,
    project: Option<ProjectId>,
    place: Option<WorkPlace>,
    must_choose_again: bool,
    new_name: String,
    made: Option<(ProjectId, ProjectWorkspaceId, String)>,
    agent: Option<AgentKind>,
    tried_agent: Option<String>,
    opening: Option<ChatOpening>,
    model: Option<SourceModel>,
    effort: Option<String>,
    mode: Option<PermissionMode>,
    members: Vec<BotId>,
    projects: Look<Vec<SourceProject>>,
    agents: Look<SourceAgents>,
    fields: Vec<PlainChatField>,
    sent: Option<Sent>,
    may_be_made: bool,
    choices: Look<AgentChoices>,
    choices_wait: Option<u64>,
    bots: Look<Vec<SourceBot>>,
    picking: Option<Picking>,
    new_folder: Option<FolderForm>,
    adding: Option<Adding>,
    ticket: u64,
    stage: Stage,
    leaving: Option<Leaving>,
}

pub(crate) struct NewInSources {
    form: Option<Form>,
    last_ticket: u64,
}

impl Default for NewInSources {
    fn default() -> Self {
        Self {
            form: None,
            last_ticket: FIRST_TICKET,
        }
    }
}

pub(crate) struct ArrivedInSource {
    pub chat: ChatKey,
    pub draft: Option<Arc<str>>,
}

impl NewInSources {
    pub fn open(&mut self, host: HostId, item: NewItem) {
        let Some(source) = item.tool().cloned() else {
            return;
        };
        if !self.makes(&host, &item) {
            self.form = Some(Form::new(host, item, source));
        }
    }

    pub fn host(&self) -> Option<&HostId> {
        self.form.as_ref().map(|form| &form.host)
    }

    pub fn makes(&self, host: &HostId, item: &NewItem) -> bool {
        self.form.as_ref().is_some_and(|form| {
            form.item == *item && (form.host == *host || form.opened_on == *host)
        })
    }

    pub fn close(&mut self) -> Option<Leaving> {
        self.form.take()?.leaving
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

    pub fn act(&mut self, act: NewItemAct) {
        let Some(form) = &mut self.form else { return };
        match act {
            NewItemAct::Stay => return form.leaving = None,
            NewItemAct::LookAgain => return form.look_again(),
            NewItemAct::OpenChat => return form.open_chat(),
            _ => {}
        }
        if !form.can_edit() {
            return;
        }
        match act {
            NewItemAct::ChooseHost(host) if form.host != host => {
                *form = Form {
                    opened_on: form.opened_on.clone(),
                    ..form.on_another(host)
                };
            }
            NewItemAct::ChooseHost(_) => form.look_again(),
            NewItemAct::Name(name) => form.name = name.into_text().into(),
            NewItemAct::Write(text) => form.message = text.into_text().into(),
            NewItemAct::ChooseProject(project) => form.choose_project(project),
            NewItemAct::ChoosePlace(place) => form.choose_place(place),
            NewItemAct::ChooseAgent(agent) => form.choose_agent(agent),
            NewItemAct::ChooseOpening(opening) => {
                if form.openings().contains(&opening) {
                    form.opening = Some(opening);
                    form.drop_what_is_not_offered();
                }
            }
            NewItemAct::ChooseModel(model) => {
                form.model = model;
                form.drop_what_is_not_offered();
            }
            NewItemAct::ChooseEffort(effort) => {
                form.effort = effort;
                form.drop_what_is_not_offered();
            }
            NewItemAct::ChooseMode(mode) => {
                form.mode = mode;
                form.drop_what_is_not_offered();
            }
            NewItemAct::ChooseMember(bot, is_in) => form.choose_member(bot, is_in),
            NewItemAct::AddProject => {
                form.picking = Some(Picking::where_allowed());
                form.adding = None;
            }
            NewItemAct::OnFolders(act) => form.act_on_folders(act),
            NewItemAct::OnNewFolder(act) => form.act_on_new_folder(act),
            NewItemAct::Stay
            | NewItemAct::LookAgain
            | NewItemAct::LookAtList
            | NewItemAct::TryAgain
            | NewItemAct::AddABot
            | NewItemAct::OpenChat
            | NewItemAct::Start
            | NewItemAct::Leave
            | NewItemAct::Abandon => {}
        }
    }

    pub fn leaves_for_the_list(&mut self) -> bool {
        let Some(form) = &mut self.form else {
            return false;
        };
        if matches!(form.stage, Stage::Unsure) {
            form.stage = Stage::Filling;
        }
        matches!(form.stage, Stage::NotListed | Stage::BotNotOpened)
    }

    pub fn wants(&mut self, tools: &HostTools) -> Vec<ToAskSource> {
        let Some(form) = &mut self.form else {
            return Vec::new();
        };
        let known = tools.tools(&form.host);
        let tool = known.and_then(|known| known.tool(&form.source));
        if tool.is_none_or(|tool| !tool.creates.contains(&form.item.kind())) {
            return Vec::new();
        }
        let last = &mut self.last_ticket;
        let mut wanted = Vec::new();
        let source = form.source.clone();
        let mut want = |ticket: Option<u64>, question: Question| {
            if let Some(ticket) = ticket {
                wanted.push(ToAskSource {
                    ticket,
                    source: source.clone(),
                    question,
                });
            }
        };
        match form.item {
            NewItem::Chat => {}
            NewItem::PlainChat(_) => {
                want(form.agents.ask(last), Question::PlainChat);
                if form.takes(PlainChatFieldName::Model)
                    && let Some(agent) = form.agent.clone().filter(|_| form.agents.is_done())
                {
                    want(form.choices.ask(last), Question::PlainChoices(agent));
                }
            }
            NewItem::BotGroup(_) => {
                want(form.bots.ask(last), Question::Bots);
                want(form.agents.ask(last), Question::AgentsForBots);
            }
            NewItem::InProject(_) => {
                want(form.projects.ask(last), Question::Projects);
                let place = form.workspace();
                if form.place.is_some() {
                    want(form.agents.ask(last), Question::Agents(place.clone()));
                }
                if let Some(agent) = form.agent.clone().filter(|_| form.agents.is_done()) {
                    want(form.choices.ask(last), Question::Choices(place, agent));
                }
            }
            NewItem::Bot(_) => {
                want(form.projects.ask(last), Question::Projects);
                want(form.agents.ask(last), Question::AgentsForBots);
                if let Some(agent) = form.agent.clone().filter(|_| form.agents.is_done()) {
                    want(form.choices.ask(last), Question::ChoicesForBots(agent));
                }
            }
        }
        wanted
    }

    pub fn wants_folders(&mut self) -> Option<ToList> {
        let picking = self.form.as_mut()?.picking.as_mut()?;
        let to_list = picking.wants_a_look(self.last_ticket + 1)?;
        self.last_ticket += 1;
        Some(to_list)
    }

    pub fn listed(&mut self, listed: Listed) -> Option<Listed> {
        match self.form.as_mut().and_then(|form| form.picking.as_mut()) {
            Some(picking) => {
                picking.listed(listed);
                None
            }
            None => Some(listed),
        }
    }

    pub fn told(&mut self, told: SourceTold) {
        let Some(form) = &mut self.form else { return };
        let ticket = told.ticket;
        match told.reply {
            Reply::Projects(projects) => {
                if form.projects.told(ticket, projects) {
                    form.found_projects();
                }
            }
            Reply::Agents(agents) => {
                if form.agents.told(ticket, agents) {
                    form.found_agents();
                }
            }
            Reply::PlainChat(asked) => {
                let (agents, fields) = match asked {
                    Ok(asked) => (Ok(asked.agents), asked.fields),
                    Err(why) => (Err(why), Default::default()),
                };
                if form.agents.told(ticket, agents) {
                    form.fields = fields;
                    form.found_agents();
                }
            }
            Reply::Choices(choices) => {
                let choices = choices.or_else(|error| form.choices_without_models().ok_or(error));
                let had_read = form.choices.get().is_some();
                if form.choices.told(ticket, choices) {
                    form.found_choices(had_read);
                }
            }
            Reply::Bots(bots) => {
                if form.bots.told(ticket, bots) {
                    form.found_bots();
                }
            }
        }
    }

    pub fn start(&mut self, now: Timestamp, pairing: Option<&PairingMark>) -> Option<ToMake> {
        let form = self.form.as_mut()?;
        if !form.can_edit() {
            return None;
        }
        let filled = form.filled();
        let is_same = |form: &Form| form.sent.as_ref().is_some_and(|it| it.filled == filled);
        let same = form.order_to_repeat(now, pairing).filter(|_| is_same(form));
        let order = match same {
            Some(order) => order,
            None => match form.order(now)? {
                Ok(order) => {
                    form.may_be_made = false;
                    form.sent = Some(Sent {
                        order: order.clone(),
                        filled,
                        since: now,
                        pairing: pairing.cloned(),
                    });
                    order
                }
                Err(error) => {
                    form.stage = Stage::NotCreated(error.into());
                    return None;
                }
            },
        };
        Some(self.makes_order(order))
    }

    pub fn try_again(&mut self, now: Timestamp, pairing: Option<&PairingMark>) -> Option<ToMake> {
        let form = self.form.as_mut()?;
        if !matches!(form.stage, Stage::Unsure) {
            return None;
        }
        let order = form.order_to_repeat(now, pairing)?;
        Some(self.makes_order(order))
    }

    fn makes_order(&mut self, order: Order) -> ToMake {
        self.last_ticket += 1;
        let ticket = self.last_ticket;
        if let Some(form) = &mut self.form {
            form.ticket = ticket;
            form.tried_agent = form.agent.as_ref().map(|agent| form.name_of(agent));
            form.stage = Stage::Creating;
        }
        ToMake { ticket, order }
    }

    pub fn adds_project(&mut self) -> Option<ToMake> {
        let form = self.form.as_mut()?;
        if matches!(form.adding, Some(Adding::UnderWay(_))) {
            return None;
        }
        let folder = form.picking.as_ref()?.chosen()?;
        self.last_ticket += 1;
        form.adding = Some(Adding::UnderWay(self.last_ticket));
        Some(ToMake {
            ticket: self.last_ticket,
            order: Order::Project(form.source.clone(), folder),
        })
    }

    pub fn creates_folder(&mut self) -> Option<ToMake> {
        let form = self.form.as_mut()?;
        let inside = form.picking.as_ref()?.folder()?.to_owned();
        let folder = form.new_folder.as_mut()?;
        let name = folder.name.trim().to_owned();
        if folder.ticket.is_some() || name.is_empty() {
            return None;
        }
        self.last_ticket += 1;
        folder.ticket = Some(self.last_ticket);
        folder.trouble = None;
        Some(ToMake {
            ticket: self.last_ticket,
            order: Order::Folder { inside, name },
        })
    }

    pub fn made(&mut self, made: MadeInSource) {
        let Some(form) = &mut self.form else { return };
        let is_ours = form.ticket == made.ticket && matches!(form.stage, Stage::Creating);
        match made.outcome {
            Outcome::Project(added) => {
                if matches!(form.adding, Some(Adding::UnderWay(ticket)) if ticket == made.ticket) {
                    form.added(added);
                }
            }
            Outcome::Folder(created) => form.created_folder(made.ticket, created),
            _ if !is_ours => {}
            Outcome::PlainChat(created) => {
                form.stage = match created {
                    Ok(created) => form.arriving(created.chat, created.first_message),
                    Err(error) => form.not_created(error),
                };
            }
            Outcome::Chat(created) => form.created_chat(created),
            Outcome::Bot(created) => {
                form.stage = match created {
                    Ok(BotChat::Opened(chat)) => Stage::arriving(chat, None),
                    Ok(BotChat::NotOpened) => Stage::BotNotOpened,
                    Ok(_) => Stage::NotListed,
                    Err(error) => form.not_created(error),
                };
            }
            Outcome::Group(created) => {
                form.stage = match created {
                    Ok(Some(chat)) => Stage::arriving(chat, None),
                    Ok(None) => Stage::NotListed,
                    Err(error) => form.not_created(error),
                };
            }
        }
    }

    pub fn arrived(&mut self, hosts: &Hosts) -> Option<ArrivedInSource> {
        let form = self.form.as_mut()?;
        if let Stage::Arriving { chat, .. } | Stage::MessageLeftUnlisted(Some(chat), _) =
            &form.stage
        {
            let mut others = hosts.others(&form.host)?.all().iter();
            let known = others.find(|other| other.known.id == *chat)?;
            let key = ChatKey::of_other(&form.host, &known.known);
            let left = match std::mem::replace(&mut form.stage, Stage::Filling) {
                Stage::Arriving { left, .. } => left,
                Stage::MessageLeftUnlisted(_, left) => Some(left),
                _ => return None,
            };
            form.stage = match left {
                Some(left) => Stage::MessageLeft(key, left),
                None => Stage::Opening(key, None),
            };
        }
        if form.leaving.is_some() || !matches!(form.stage, Stage::Opening(..)) {
            return None;
        }
        match self.form.take()?.stage {
            Stage::Opening(chat, draft) => Some(ArrivedInSource { chat, draft }),
            _ => None,
        }
    }

    pub fn take_waits(&mut self) -> Vec<(u64, Duration)> {
        let Some(form) = &mut self.form else {
            return Vec::new();
        };
        let reads_again = form.reads_choices_again();
        let arriving = match &mut form.stage {
            Stage::Arriving { wait, .. } => Some((wait, LONGEST_ARRIVAL)),
            _ => None,
        };
        let choices = reads_again.then_some((&mut form.choices_wait, BEFORE_READING_AGAIN));
        let waits = arriving.into_iter().chain(choices);
        let last_ticket = &mut self.last_ticket;
        waits
            .filter(|(wait, _)| wait.is_none())
            .map(|(wait, time)| {
                *last_ticket += 1;
                *wait = Some(*last_ticket);
                (*last_ticket, time)
            })
            .collect()
    }

    pub fn waited(&mut self, ticket: u64) {
        if let Some(form) = &mut self.form
            && form.choices_wait.take_if(|wait| *wait == ticket).is_some()
            && form.reads_choices_again()
        {
            form.choices.again();
        }
        if let Some(form) = &mut self.form
            && matches!(form.stage, Stage::Arriving { wait, .. } if wait == Some(ticket))
        {
            form.stage = match std::mem::replace(&mut form.stage, Stage::NotListed) {
                Stage::Arriving {
                    chat,
                    left: Some(left),
                    ..
                } => Stage::MessageLeftUnlisted(Some(chat), left),
                _ => Stage::NotListed,
            };
        }
    }

    pub fn host_changed(&mut self, host: &HostId) {
        if self.host() == Some(host) {
            self.tools_changed();
        }
    }

    pub fn tools_changed(&mut self) {
        if let Some(form) = &mut self.form {
            form.look_at_failures_again();
        }
    }

    pub fn forget(&mut self, hosts: &Hosts, tools: &HostTools) {
        let is_gone = |form: &mut Form| hosts.connections(&form.host).is_none();
        let form = self.form.take_if(is_gone);
        let Some(form) = form.filter(|form| !form.is_made()) else {
            return;
        };
        let left = hosts.shown().into_iter().map(|host| host.id);
        let left: Vec<_> = left.filter(|id| hosts.connections(id).is_some()).collect();
        let mut offers = left.iter();
        let offers = offers.find(|host| is_offered(&form.source, host, hosts, tools));
        let next = offers.or(left.first()).cloned();
        self.form = next.map(|host| Form {
            leaving: form.leaving.clone(),
            ..form.on_another(host)
        });
    }

    pub fn shown(
        &self,
        hosts: &Hosts,
        tools: &HostTools,
        now: Option<Timestamp>,
    ) -> Option<NewInSource> {
        let form = self.form.as_ref()?;
        let known = tools.tools(&form.host);
        let tool = known.and_then(|known| known.tool(&form.source));
        let blocked = hosts.may_tend(&form.host).err();
        let is_connecting = hosts.status_of(&form.host) == Some(HostStatus::Connecting);
        let is_waiting = is_connecting || known.is_none() && !tools.cannot_tell(&form.host);
        let barrier = match blocked {
            Some(Blocked::ReadOnly) => Some(ItemBarrier::ReadOnly),
            Some(_) => (!is_connecting).then_some(ItemBarrier::Offline),
            None if tools.cannot_tell(&form.host) => Some(ItemBarrier::HostTooOld),
            None if known.is_none() => None,
            None => match tool {
                None => Some(ItemBarrier::Tool(ToolStanding::NotInstalled)),
                Some(known) if known.tool.standing != ToolStanding::Ready => {
                    Some(ItemBarrier::Tool(known.tool.standing))
                }
                Some(known) if !known.creates.contains(&form.item.kind()) => {
                    let mut refused = known.cannot_create.iter();
                    let why = refused.find(|(kind, _)| *kind == form.item.kind());
                    Some(match why {
                        Some((_, CannotCreateReason::TurnedOff)) => ItemBarrier::TurnedOff,
                        Some((_, CannotCreateReason::Outdated)) => {
                            ItemBarrier::Tool(ToolStanding::TooOld)
                        }
                        Some(_) => ItemBarrier::Unreadable,
                        None => ItemBarrier::NotOffered,
                    })
                }
                Some(_) => form.barrier(),
            },
        };
        let named = hosts.others(&form.host).map(|others| others.named());
        let named = named.into_iter().flatten();
        let mut named = named.filter(|(id, _)| *id == form.source).map(|it| it.1);
        let tool = tool.map(|known| known.tool.name.clone());
        let choices = hosts.shown().into_iter();
        let choices = choices.filter(|host| {
            host.id == form.host || is_offered(&form.source, &host.id, hosts, tools)
        });
        let choices = choices.map(|host| HostChoice {
            blocked: hosts.may_tend(&host.id).err(),
            id: host.id,
            name: host.name,
        });
        let unread = blocked.filter(|_| !is_connecting);
        Some(NewInSource {
            item: form.item.clone(),
            tool: tool
                .or_else(|| named.next())
                .unwrap_or_else(|| form.source.as_str().to_owned()),
            host: form.host.clone(),
            hosts: choices.collect(),
            name: form.name.clone(),
            projects: form.project_choices(),
            projects_unread: form.projects.error().is_some(),
            project: form.project.clone(),
            place: form.place.clone(),
            must_choose_again: form.must_choose_again,
            agents: form.agent_choices(),
            agent: form.agent.clone(),
            tried_agent: form.tried_agent.clone(),
            openings: form.openings().to_vec(),
            opening: form.opening,
            launch: form.launch(),
            bots: form.bot_choices(),
            message: form.message.clone(),
            takes_first_message: form.takes(PlainChatFieldName::FirstMessage),
            needs_first_message: form.needs(PlainChatFieldName::FirstMessage),
            needs_model: form.lacks_a_model(),
            can_try_again: matches!(form.stage, Stage::Unsure)
                && form.sent.as_ref().zip(now).is_some_and(|(sent, now)| {
                    sent.may_be_repeated(now, hosts.pairing(&form.host))
                })
                && blocked.is_none(),
            folders: form
                .picking
                .as_ref()
                .map(|picking| picking.shown_when(unread)),
            adding: form.adding.as_ref().map(|adding| match adding {
                Adding::UnderWay(_) => AddingProject::UnderWay,
                Adding::Told(told) => *told,
            }),
            new_folder: form.new_folder_shown(unread),
            is_loading: is_waiting || barrier.is_none() && form.is_loading(),
            barrier,
            stage: form.stage_shown(),
            asks_before_leaving: form.leaving.is_some(),
        })
    }
}

impl Form {
    fn new(host: HostId, item: NewItem, source: SourceId) -> Self {
        Self {
            item,
            source,
            opened_on: host.clone(),
            host,
            name: Arc::default(),
            message: Arc::default(),
            project: None,
            place: None,
            must_choose_again: false,
            new_name: String::new(),
            made: None,
            agent: None,
            tried_agent: None,
            opening: None,
            model: None,
            effort: None,
            mode: None,
            members: Vec::new(),
            projects: Look::new(),
            agents: Look::new(),
            fields: Vec::new(),
            sent: None,
            may_be_made: false,
            choices: Look::new(),
            choices_wait: None,
            bots: Look::new(),
            picking: None,
            new_folder: None,
            adding: None,
            ticket: 0,
            stage: Stage::Filling,
            leaving: None,
        }
    }

    fn on_another(&self, host: HostId) -> Self {
        Self {
            name: self.name.clone(),
            message: self.message.clone(),
            ..Self::new(host, self.item.clone(), self.source.clone())
        }
    }

    fn takes(&self, name: PlainChatFieldName) -> bool {
        match self.item {
            NewItem::PlainChat(_) => self.fields.iter().any(|field| field.name == name),
            NewItem::InProject(_) => true,
            _ => name != PlainChatFieldName::FirstMessage,
        }
    }

    fn needs(&self, name: PlainChatFieldName) -> bool {
        let mut fields = self.fields.iter();
        fields.any(|field| field.name == name && field.is_required)
    }

    fn order_to_repeat(&mut self, now: Timestamp, pairing: Option<&PairingMark>) -> Option<Order> {
        self.sent
            .take_if(|sent| !sent.may_be_repeated(now, pairing));
        self.sent.as_ref().map(|sent| sent.order.clone())
    }

    fn filled(&self) -> Filled {
        Filled {
            name: self.name.clone(),
            message: self.message.clone(),
            project: self.project.clone(),
            place: self.place.clone(),
            agent: self.agent.clone(),
            opening: self.opening,
            model: self.model.clone(),
            effort: self.effort.clone(),
            mode: self.mode,
            members: self.members.clone(),
        }
    }

    fn is_made(&self) -> bool {
        matches!(
            self.stage,
            Stage::BotNotOpened
                | Stage::NotListed
                | Stage::Opening(_, None)
                | Stage::Arriving { left: None, .. }
        )
    }

    fn is_creating(&self) -> bool {
        matches!(self.stage, Stage::Creating | Stage::Arriving { .. })
    }

    fn can_edit(&self) -> bool {
        matches!(
            self.stage,
            Stage::Filling | Stage::NotCreated(_) | Stage::AgentNotStarted(..)
        )
    }

    fn would_lose_something(&self) -> bool {
        match self.stage {
            Stage::BotNotOpened | Stage::NotListed | Stage::Opening(..) => false,
            _ if self.is_creating() => true,
            _ => {
                !self.name.trim().is_empty()
                    || !self.message.trim().is_empty()
                    || !self.members.is_empty()
            }
        }
    }

    fn look_again(&mut self) {
        self.projects.again();
        self.agents.again();
        self.choices.again();
        self.bots.again();
    }

    fn choices_without_models(&self) -> Option<AgentChoices> {
        let known = self.choices.get().filter(|known| known.models.is_none());
        known.cloned()
    }

    fn cannot_read_models(&self) -> bool {
        self.choices.error().is_some() || self.choices_without_models().is_some()
    }

    fn reads_choices_again(&self) -> bool {
        let launch = self.launch_of_agent();
        let is_unread = launch.is_some_and(|it| matches!(it.models, Setting::Unreadable { .. }));
        is_unread && self.choices.is_done() && self.can_edit()
    }

    fn look_at_failures_again(&mut self) {
        self.projects.again_if_failed();
        self.agents.again_if_failed();
        self.choices.again_if_failed();
        self.bots.again_if_failed();
        if let Some(picking) = &mut self.picking {
            picking.look_again();
        }
    }

    fn open_chat(&mut self) {
        if !matches!(self.stage, Stage::MessageLeft(..)) {
            return;
        }
        if let Stage::MessageLeft(chat, left) = std::mem::replace(&mut self.stage, Stage::Filling) {
            self.stage = Stage::Opening(chat, Some(left.text));
        }
    }

    fn workspace(&self) -> Option<ProjectWorkspaceId> {
        match &self.place {
            Some(WorkPlace::Existing(id)) => Some(id.clone()),
            _ => None,
        }
    }

    fn known_project(&self) -> Option<&SourceProject> {
        let mut projects = self.projects.get()?.iter();
        projects.find(|project| Some(&project.id) == self.project.as_ref())
    }

    fn made_in(&self, project: &ProjectId) -> Option<&(ProjectId, ProjectWorkspaceId, String)> {
        self.made.as_ref().filter(|(place, ..)| place == project)
    }

    fn choose_project(&mut self, project: Option<ProjectId>) {
        let is_in_project = matches!(self.item, NewItem::InProject(_));
        if is_in_project && (project.is_none() || self.project == project) {
            return;
        }
        self.project = project;
        self.must_choose_again = false;
        if is_in_project {
            let kept = self.place.clone().filter(|place| self.has_place(place));
            self.work_in(kept.or_else(|| self.first_place()));
        }
    }

    fn has_place(&self, place: &WorkPlace) -> bool {
        let Some(project) = self.known_project() else {
            return false;
        };
        match place {
            WorkPlace::New => project.can_add_workspace,
            WorkPlace::Existing(id) => {
                let mut kept = project.workspaces.iter();
                let made = self.made_in(&project.id);
                kept.any(|it| it.id == *id) || made.is_some_and(|(_, made, _)| made == id)
            }
        }
    }

    fn first_place(&self) -> Option<WorkPlace> {
        let project = self.known_project()?;
        if project.can_add_workspace {
            return Some(WorkPlace::New);
        }
        let first = project.workspaces.first()?;
        Some(WorkPlace::Existing(first.id.clone()))
    }

    fn work_in(&mut self, place: Option<WorkPlace>) {
        if self.place != place {
            self.place = place;
            self.agents.again();
            if self.cannot_read_models() {
                self.choices = Look::new();
            }
            self.choices.again();
        }
    }

    fn choose_place(&mut self, place: WorkPlace) {
        if self.has_place(&place) {
            self.must_choose_again = false;
            self.work_in(Some(place));
        }
    }

    fn choose_agent(&mut self, agent: AgentKind) {
        let is_offered = |agents: &SourceAgents| agents.agents.iter().any(|it| it.kind == agent);
        if self.agent.as_ref() != Some(&agent) && self.agents.get().is_some_and(is_offered) {
            self.agent = Some(agent);
            self.starts_over_with_choices();
        }
    }

    fn starts_over_with_choices(&mut self) {
        self.choices = Look::new();
        (self.model, self.effort, self.mode) = (None, None, None);
        let openings = self.openings();
        let kept = self.opening.filter(|kept| openings.contains(kept));
        let chat = openings.iter().find(|it| **it == ChatOpening::Chat);
        self.opening = kept.or(chat.or(openings.first()).copied());
    }

    fn openings(&self) -> &[ChatOpening] {
        if !matches!(self.item, NewItem::InProject(_) | NewItem::PlainChat(_)) {
            return &[];
        }
        let agents = self.agents.get().map(|known| known.agents.as_slice());
        let mut agents = agents.unwrap_or_default().iter();
        let agent = agents.find(|agent| Some(&agent.kind) == self.agent.as_ref());
        agent.map_or(&[], |agent| &agent.opens)
    }

    fn choose_member(&mut self, bot: BotId, is_in: bool) {
        self.members.retain(|kept| *kept != bot);
        if is_in && self.members.len() < MOST_MEMBERS {
            self.members.push(bot);
        }
    }

    fn act_on_folders(&mut self, act: FolderAct) {
        if self.new_folder.is_some() || matches!(self.adding, Some(Adding::UnderWay(_))) {
            return;
        }
        let Some(picking) = &mut self.picking else {
            return;
        };
        self.adding = None;
        match act {
            FolderAct::Open(folder) => picking.open(folder),
            FolderAct::Select(folder) => picking.select(folder),
            FolderAct::Step(step) => picking.step(step),
            FolderAct::LookAgain => picking.look_again(),
            FolderAct::Cancel => self.picking = None,
            FolderAct::Use => {}
        }
    }

    fn act_on_new_folder(&mut self, act: NewFolderAct) {
        let picking = self.picking.as_ref();
        if picking.is_none_or(|picking| picking.folder().is_none()) {
            return;
        }
        let is_creating = matches!(
            self.new_folder,
            Some(FolderForm {
                ticket: Some(_),
                ..
            })
        );
        match act {
            _ if is_creating => {}
            NewFolderAct::Open => {
                self.new_folder = Some(FolderForm {
                    name: Arc::default(),
                    ticket: None,
                    trouble: None,
                });
            }
            NewFolderAct::Name(name) => {
                if let Some(folder) = &mut self.new_folder {
                    folder.name = name.into_text().into();
                    folder.trouble = None;
                }
            }
            NewFolderAct::Cancel => self.new_folder = None,
            NewFolderAct::Create => {}
        }
    }

    fn added(&mut self, added: Result<ProjectId, Error>) {
        match added {
            Ok(project) => {
                self.adding = None;
                self.picking = None;
                self.must_choose_again = false;
                if self.project.as_ref() != Some(&project) {
                    self.project = Some(project);
                    self.work_in(None);
                }
                self.projects.again();
            }
            Err(Error::OutcomeUnknown) => {
                self.adding = Some(Adding::Told(AddingProject::MayBeAdded));
                self.projects.again();
            }
            Err(error) => {
                self.adding = Some(Adding::Told(AddingProject::NotAdded(error.into())));
            }
        }
    }

    fn created_folder(&mut self, ticket: u64, created: Result<String, Error>) {
        let form = self.new_folder.as_mut();
        let Some(folder) = form.filter(|folder| folder.ticket == Some(ticket)) else {
            return;
        };
        folder.ticket = None;
        match (created, &mut self.picking) {
            (Ok(path), Some(picking)) => {
                picking.look_for(path);
                self.new_folder = None;
            }
            (Ok(_), None) => self.new_folder = None,
            (Err(error), picking) => {
                folder.trouble = Some(error.into());
                if let Some(picking) = picking
                    && error == Error::OutcomeUnknown
                {
                    picking.read_again();
                }
            }
        }
    }

    fn found_projects(&mut self) {
        let Some(projects) = self.projects.get() else {
            return;
        };
        let is_gone = |id: &ProjectId| projects.iter().all(|project| project.id != *id);
        if self.project.as_ref().is_some_and(is_gone) {
            self.project = None;
            self.must_choose_again = true;
            return self.work_in(None);
        }
        if !matches!(self.item, NewItem::InProject(_)) {
            return;
        }
        if self.place.as_ref().is_some_and(|it| !self.has_place(it)) {
            self.must_choose_again = true;
            return self.work_in(None);
        }
        if self.must_choose_again {
            return;
        }
        if self.project.is_none() {
            self.project = projects.first().map(|project| project.id.clone());
        }
        if self.place.is_none() {
            self.work_in(self.first_place());
        }
    }

    fn found_agents(&mut self) {
        let Some(known) = self.agents.get() else {
            return;
        };
        let is_offered = |kind: &AgentKind| known.agents.iter().any(|agent| agent.kind == *kind);
        if self.agent.as_ref().is_some_and(is_offered) {
            let openings = self.openings();
            if self.opening.is_none_or(|it| !openings.contains(&it)) {
                self.opening = openings.first().copied();
            }
            return;
        }
        if matches!(
            self.stage,
            Stage::NotCreated(NotCreated::AgentNotInstalled)
                | Stage::AgentNotStarted(_, NotCreated::AgentNotInstalled)
        ) {
            self.agent = None;
            return self.starts_over_with_choices();
        }
        let default = known.default.clone().filter(is_offered);
        let first = known.agents.first().map(|agent| agent.kind.clone());
        self.agent = default.or(first);
        self.starts_over_with_choices();
    }

    fn found_choices(&mut self, had_read: bool) {
        let filled = self.filled();
        let is_as_sent = self.sent.as_ref().is_some_and(|it| it.filled == filled);
        let has_chosen_the_default = had_read && self.mode.is_none();
        self.drop_what_is_not_offered();
        let modes = self.choices.get().map(|known| &known.permission_modes);
        let is_usual = modes.is_some_and(|modes| modes.contains(&PermissionMode::Manual));
        if self.mode.is_none() && is_usual && !has_chosen_the_default {
            self.mode = Some(PermissionMode::Manual);
            self.drop_what_is_not_offered();
        }
        let filled = self.filled();
        if let Some(sent) = self.sent.as_mut().filter(|_| is_as_sent) {
            sent.filled = filled;
        }
    }

    fn found_bots(&mut self) {
        let Some(bots) = self.bots.get() else { return };
        self.members
            .retain(|kept| bots.iter().any(|bot| bot.id == *kept));
    }

    fn not_created(&mut self, error: Error) -> Stage {
        let was_unsure = std::mem::take(&mut self.may_be_made);
        if error == Error::OutcomeUnknown || was_unsure && !refuses_for_sure(error) {
            self.may_be_made = true;
            return Stage::Unsure;
        }
        self.sent = None;
        match error {
            Error::ProjectGone | Error::WorkspaceGone => {
                self.made = None;
                self.projects.again();
            }
            Error::BotGone => self.bots.again(),
            Error::AgentNotInstalled | Error::ChatOpeningUnavailable => self.agents.again(),
            Error::OptionNotOffered => self.choices.again(),
            _ => {}
        }
        Stage::NotCreated(error.into())
    }

    fn arriving(&self, chat: Option<ChatId>, first_message: Option<FirstMessage>) -> Stage {
        let left = first_message.filter(|it| *it != FirstMessage::Delivered);
        let left = left.map(|it| Left {
            text: self.message.clone(),
            may_have_arrived: it != FirstMessage::NotDelivered,
        });
        match (chat, left) {
            (Some(chat), left) => Stage::arriving(chat, left),
            (None, Some(left)) => Stage::MessageLeftUnlisted(None, left),
            (None, None) => Stage::NotListed,
        }
    }

    fn created_chat(&mut self, created: Result<SourceChatOutcome, Error>) {
        self.stage = match created {
            Ok(SourceChatOutcome::Created {
                chat,
                first_message,
                ..
            }) => self.arriving(chat, first_message),
            Ok(SourceChatOutcome::WorkspaceOnly { workspace, reason }) => {
                self.sent = None;
                self.may_be_made = false;
                self.keep_workspace(&workspace);
                match reason {
                    Error::OutcomeUnknown => Stage::Unsure,
                    reason => {
                        self.not_created(reason);
                        Stage::AgentNotStarted(workspace, reason.into())
                    }
                }
            }
            Err(error) => self.not_created(error),
        };
    }

    fn keep_workspace(&mut self, workspace: &ProjectWorkspaceId) {
        if let Some(project) = self.project.clone() {
            self.made = Some((project, workspace.clone(), self.new_name.clone()));
            self.place = Some(WorkPlace::Existing(workspace.clone()));
            self.projects.again();
        }
    }

    fn order(&mut self, now: Timestamp) -> Option<Result<Order, Error>> {
        if !self.can_edit() {
            return None;
        }
        let (model, effort) = (self.model.as_ref(), self.effort.as_deref());
        match &self.item {
            NewItem::Chat => None,
            NewItem::PlainChat(_) => {
                let new = NewPlainChat::new(&self.source, self.agent.as_ref()?, self.opening?);
                let (model, effort) = self.options_to_send();
                let new = new.and_then(|new| new.with_options(model.as_ref(), effort.as_deref()));
                let takes_message = self.takes(PlainChatFieldName::FirstMessage);
                let new = new.and_then(|new| match self.message.trim() {
                    text if takes_message && !text.is_empty() => new.with_first_message(text),
                    _ => Ok(new),
                });
                Some(new.map(Order::PlainChat))
            }
            NewItem::InProject(_) => {
                let (project, agent) = (self.project.clone()?, self.agent.as_ref()?);
                let opening = self.opening?;
                let place = match self.place.clone()? {
                    WorkPlace::Existing(workspace) => relay::ChatPlace::Workspace(workspace),
                    WorkPlace::New => relay::ChatPlace::NewWorkspace(workspace_name(now)),
                };
                if let relay::ChatPlace::NewWorkspace(name) = &place {
                    self.new_name.clone_from(name);
                }
                let new = NewSourceChat::new(&self.source, &project, place, agent, opening);
                let new = new.and_then(|new| new.with_options(model, effort));
                let new = new.and_then(|new| match self.message.trim() {
                    "" => Ok(new),
                    text => new.with_first_message(text),
                });
                Some(new.map(Order::Chat))
            }
            NewItem::Bot(_) => {
                let new = NewBot::new(&self.source, self.name.trim(), self.agent.as_ref()?);
                let new = new.and_then(|new| match &self.project {
                    Some(project) => new.in_project(project),
                    None => Ok(new),
                });
                let new = new.and_then(|new| new.with_options(model, effort, self.mode));
                Some(new.map(Order::Bot))
            }
            NewItem::BotGroup(_) => {
                let new = NewBotGroup::new(&self.source, self.name.trim(), &self.members);
                Some(new.map(Order::Group))
            }
        }
    }

    fn options_to_send(&self) -> (Option<SourceModel>, Option<String>) {
        let (mut model, mut effort) = (self.model.clone(), self.effort.clone());
        if let Some(standing) = self.launch() {
            if self.needs(PlainChatFieldName::Model) {
                model = standing.models.into_standing();
            }
            if self.needs(PlainChatFieldName::Effort) {
                effort = standing.efforts.into_standing();
            }
        }
        (model, effort)
    }

    fn lacks_a_model(&self) -> bool {
        self.needs(PlainChatFieldName::Model) && self.options_to_send().0.is_none()
    }

    fn barrier(&self) -> Option<ItemBarrier> {
        let agents = || {
            let known = self.agents.get().filter(|_| self.agents.is_done());
            let has_none = known.is_some_and(|known| known.agents.is_empty());
            let failed = self.agents.error().map(ItemBarrier::from);
            failed.or(has_none.then_some(ItemBarrier::NoAgents))
        };
        match self.item {
            NewItem::Chat => None,
            NewItem::PlainChat(_) if self.needs(PlainChatFieldName::Unknown) => {
                Some(ItemBarrier::PurrdrTooOld)
            }
            NewItem::PlainChat(_) => agents(),
            NewItem::InProject(_) => {
                let failed = self.projects.error().map(ItemBarrier::from);
                failed.or_else(agents)
            }
            NewItem::Bot(_) => agents(),
            NewItem::BotGroup(_) => {
                let has_none = self.bots.get().is_some_and(Vec::is_empty);
                let failed = self.bots.error().map(ItemBarrier::from);
                failed.or(has_none.then_some(ItemBarrier::NoBots))
            }
        }
    }

    fn is_loading(&self) -> bool {
        let loads_choices =
            self.agent.is_some() && !self.choices.is_done() && !self.cannot_read_models();
        let loads_choices = loads_choices && self.takes(PlainChatFieldName::Model);
        let loads_agent = !self.agents.is_done() || loads_choices;
        match self.item {
            NewItem::Chat => false,
            NewItem::PlainChat(_) => loads_agent,
            NewItem::InProject(_) => {
                !self.projects.is_done() || self.place.is_some() && loads_agent
            }
            NewItem::Bot(_) => loads_agent,
            NewItem::BotGroup(_) => !self.bots.is_done(),
        }
    }

    fn launch(&self) -> Option<SourceLaunch> {
        let known = self.launch_of_agent()?;
        if !matches!(self.item, NewItem::PlainChat(_)) {
            return Some(known);
        }
        Some(SourceLaunch {
            efforts: match self.takes(PlainChatFieldName::Effort) {
                true => known.efforts,
                false => Setting::NotOffered,
            },
            modes: Setting::NotOffered,
            ..known
        })
    }

    fn launch_of_agent(&self) -> Option<SourceLaunch> {
        if matches!(self.item, NewItem::BotGroup(_))
            || self.agent.is_none()
            || !self.takes(PlainChatFieldName::Model)
        {
            return None;
        }
        let known = match &self.choices.known {
            None => {
                return Some(SourceLaunch {
                    models: Setting::Loading,
                    efforts: Setting::Loading,
                    modes: Setting::Loading,
                });
            }
            Some(Err(error)) => {
                return Some(SourceLaunch {
                    models: Setting::missing(*error, None),
                    efforts: Setting::NotOffered,
                    modes: match self.item {
                        NewItem::Bot(_) => Setting::Unreadable { chosen: None },
                        _ => Setting::NotOffered,
                    },
                });
            }
            Some(Ok(known)) => known,
        };
        let Some(models) = &known.models else {
            return Some(SourceLaunch {
                models: Setting::Unreadable { chosen: None },
                efforts: Setting::NotOffered,
                modes: Setting::of(known.permission_modes.clone(), None, self.mode.as_ref()),
            });
        };
        let default = models.iter().find(|model| model.is_default);
        let model = self.model.as_ref().filter(|it| models.contains(it));
        let model = model.or(default);
        let is_chat = self.opening != Some(ChatOpening::Terminal);
        let efforts = model.map(|model| {
            let more = model.chat_efforts.iter().filter(|_| is_chat);
            let efforts = model.efforts.iter().chain(more);
            efforts.cloned().collect::<Vec<_>>()
        });
        let efforts = efforts.unwrap_or_default();
        let effort = model.and_then(|model| model.default_effort.clone());
        let effort = effort.filter(|effort| efforts.contains(effort));
        let modes = known.permission_modes.iter().filter(|mode| {
            model.is_none_or(|model| !model.unavailable_permission_modes.contains(mode))
        });
        Some(SourceLaunch {
            models: Setting::of(models.clone(), default.cloned(), self.model.as_ref()),
            efforts: Setting::of(efforts, effort, self.effort.as_ref()),
            modes: Setting::of(modes.copied().collect(), None, self.mode.as_ref()),
        })
    }

    fn drop_what_is_not_offered(&mut self) {
        let Some(shown) = self.launch() else { return };
        self.model = shown.models.into_chosen();
        self.effort = shown.efforts.into_chosen();
        self.mode = shown.modes.into_chosen();
    }

    fn project_choices(&self) -> Vec<ProjectChoice> {
        let projects = self.projects.get().into_iter().flatten();
        let choices = projects.map(|project| {
            let workspaces = project.workspaces.iter();
            let workspaces = workspaces.map(|workspace| ProjectWorkspaceChoice {
                id: workspace.id.clone(),
                name: workspace.name.clone(),
                folder: workspace.path.clone(),
            });
            let mut workspaces: Vec<_> = workspaces.collect();
            if let Some((_, id, name)) = self.made_in(&project.id)
                && self.workspace().as_ref() == Some(id)
                && workspaces.iter().all(|kept| kept.id != *id)
            {
                workspaces.push(ProjectWorkspaceChoice {
                    id: id.clone(),
                    name: name.clone(),
                    folder: project.path.clone(),
                });
            }
            ProjectChoice {
                id: project.id.clone(),
                name: project.name.clone(),
                folder: project.path.clone(),
                can_add_workspace: project.can_add_workspace,
                workspaces,
            }
        });
        choices.collect()
    }

    fn agent_choices(&self) -> Vec<AgentChoice> {
        let agents = self.agents.get().map(|known| known.agents.as_slice());
        let agents = agents.unwrap_or_default().iter();
        let agents = agents.map(|agent| AgentChoice {
            kind: agent.kind.clone(),
            name: agent.name.clone(),
        });
        agents.collect()
    }

    fn name_of(&self, kind: &AgentKind) -> String {
        let agents = self.agents.get().map(|known| known.agents.as_slice());
        let mut agents = agents.unwrap_or_default().iter();
        let agent = agents.find(|agent| agent.kind == *kind);
        agent.map_or_else(|| kind.as_str().to_owned(), |agent| agent.name.clone())
    }

    fn bot_choices(&self) -> Vec<BotChoice> {
        let bots = self.bots.get().into_iter().flatten();
        let bots = bots.map(|bot| BotChoice {
            id: bot.id.clone(),
            name: bot.name.clone(),
            project: bot.project.clone(),
            agent: bot.agent.as_ref().map(|agent| self.name_of(agent)),
            is_chosen: self.members.contains(&bot.id),
        });
        bots.collect()
    }

    fn new_folder_shown(&self, blocked: Option<Blocked>) -> Option<NewFolder> {
        let folder = self.new_folder.as_ref()?;
        let shown = self.picking.as_ref()?.shown_when(None);
        Some(NewFolder {
            inside: shown.trail.last()?.name.clone(),
            name: folder.name.clone(),
            is_creating: folder.ticket.is_some(),
            trouble: match blocked {
                Some(Blocked::ReadOnly) => Some(NewFolderTrouble::ReadOnly),
                Some(_) => Some(NewFolderTrouble::Offline),
                None => folder.trouble,
            },
        })
    }

    fn stage_shown(&self) -> NewItemStage {
        match &self.stage {
            Stage::Filling => NewItemStage::Filling,
            Stage::Creating | Stage::Arriving { .. } | Stage::Opening(..) => NewItemStage::Creating,
            Stage::NotCreated(why) => NewItemStage::NotCreated(*why),
            Stage::AgentNotStarted(workspace, why) => {
                let projects = self.project_choices();
                let mut workspaces = projects.iter().flat_map(|project| &project.workspaces);
                let named = workspaces.find(|kept| kept.id == *workspace);
                NewItemStage::AgentNotStarted {
                    workspace: named.map(|kept| kept.name.clone()),
                    why: *why,
                }
            }
            Stage::MessageLeft(_, left) => NewItemStage::MessageLeft {
                may_have_arrived: left.may_have_arrived,
            },
            Stage::BotNotOpened => NewItemStage::BotNotOpened,
            Stage::NotListed => NewItemStage::NotListed,
            Stage::MessageLeftUnlisted(_, left) => NewItemStage::MessageLeftUnlisted {
                may_have_arrived: left.may_have_arrived,
            },
            Stage::Unsure => NewItemStage::Unsure,
        }
    }
}

fn is_offered(source: &SourceId, host: &HostId, hosts: &Hosts, tools: &HostTools) -> bool {
    let known = tools.tools(host);
    let is_known = known.is_some_and(|known| known.tool(source).is_some());
    let others = hosts.others(host);
    is_known || others.is_some_and(|it| it.sources().any(|id| id == source.as_str()))
}

impl Stage {
    fn arriving(chat: ChatId, left: Option<Left>) -> Self {
        let wait = None;
        Self::Arriving { chat, left, wait }
    }
}

fn workspace_name(now: Timestamp) -> String {
    let now = now.to_zoned_datetime(TimeZone::system());
    now.strftime("chat-%m%d-%H%M%S").to_string()
}

fn refuses_for_sure(error: Error) -> bool {
    matches!(
        error,
        Error::NameTaken
            | Error::InvalidName
            | Error::FeatureTurnedOff
            | Error::AgentNotInstalled
            | Error::ChatOpeningUnavailable
            | Error::OptionNotOffered
            | Error::ProjectGone
            | Error::WorkspaceGone
            | Error::BotGone
            | Error::SetupChoiceRequired
            | Error::OutsideAllowedRoots
            | Error::FolderNotAllowed
            | Error::FolderNotFound
            | Error::InvalidFolder
    )
}
