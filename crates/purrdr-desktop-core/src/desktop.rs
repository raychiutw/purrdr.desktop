use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};
use std::path::PathBuf;
use std::sync::Weak;

use purrdr_relay_client as relay;
use tokio::sync::{mpsc, oneshot};
use tokio::time::sleep;

use crate::chats::{found, keep_last_messages, merged};
use crate::conversation::Conversation;
use crate::hosts::host_name;
use crate::requests::{ChatPlace, Line, Requests};
use crate::services::{Event, Progress, Reach, Reporter};
use crate::settings::Settings;
use crate::terminal::TerminalPlace;
use crate::watch::{Asked, News, Watching};
use crate::{
    AddingHost, AppearanceChoice, Chat, ChatKey, ChatTerminal, Columns, Host, HostId, HostStatus,
    Language, LanguageChoice, LeftOnHost, LookElsewhere, PairingFailure, PairingLink, Panes, Place,
    RequestAct, RequestCard, RequestKey, RequestNotice, RowId, Services, SettingsPage, Step,
    TerminalSize, TerminalStatus, Text, Update, Updates, WindowPlacement,
};

pub const SIDEBAR_WIDTHS: RangeInclusive<f32> = 240. ..=400.;

const DEFAULT_SIDEBAR_WIDTH: f32 = 290.;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    ChooseLanguage(LanguageChoice),
    ChooseAppearance(AppearanceChoice),
    PlaceWindow(WindowPlacement),
    ResizeSidebar(f32),
    ShowSettingsPage(SettingsPage),
    ToggleSidebar(Columns),
    ShowSidebar(Columns),
    AddHost,
    PairHost(PairingLink),
    PasteAnotherLink,
    CancelAddingHost,
    FinishAddingHost { name: String },
    RenameHost(HostId, String),
    RemoveHost(HostId),
    TryHostAgain(HostId),
    SearchChats(String),
    TogglePin(ChatKey),
    OpenChat(ChatKey),
    OpenSelectedChat,
    MoveSelection(Step),
    StepChat(Step),
    DismissLeftOnHost,
    LoadOlderMessages,
    ToggleSteps(RowId),
    LeaveAt(ChatKey, Option<Place>),
    ShowTerminal,
    ShowConversation,
    SeeTerminal(bool),
    FitTerminal(TerminalSize),
    OpenTerminalAgain,
    TakeOverTerminal,
    OnRequest(RequestKey, RequestAct),
    DismissRequestNotices,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub language_choice: LanguageChoice,
    pub language: Language,
    pub appearance: AppearanceChoice,
    pub window: Option<WindowPlacement>,
    pub sidebar_width: f32,
    pub settings_page: SettingsPage,
    pub settings_saved: bool,
    pub hosts: Vec<Host>,
    pub adding_host: Option<AddingHost>,
    pub left_on_host: Option<LeftOnHost>,
    chats: Vec<Chat>,
    search: String,
    pinned: Vec<ChatKey>,
    selected: Option<ChatKey>,
    conversation: Conversation,
    guide_behind: bool,
    sidebar_hidden: bool,
    sidebar_in_front: bool,
    in_terminal: bool,
    terminal: Option<TerminalStatus>,
    terminal_is_read_only: bool,
    request: Option<RequestCard>,
    request_notices: Vec<RequestNotice>,
    look_elsewhere: Option<LookElsewhere>,
}

impl State {
    pub fn is_searching(&self) -> bool {
        !self.search.trim().is_empty()
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn found_in(&self, name: &str) -> Vec<Range<usize>> {
        found(&self.search, name)
    }

    pub fn listed_chats(&self) -> Vec<&Chat> {
        let chats = self.chats.iter();
        if self.is_searching() {
            return chats.filter(|chat| chat.matches(&self.search)).collect();
        }
        chats.filter(|chat| !self.is_pinned(&chat.key)).collect()
    }

    pub fn pinned_chats(&self) -> Vec<&Chat> {
        if self.is_searching() {
            return Vec::new();
        }
        let pins = self.pinned.iter();
        pins.filter_map(|key| self.chat(key)).collect()
    }

    pub fn has_chats(&self) -> bool {
        !self.chats.is_empty()
    }

    pub fn is_pinned(&self, chat: &ChatKey) -> bool {
        self.pinned.contains(chat)
    }

    pub fn is_selected(&self, chat: &ChatKey) -> bool {
        self.selected.as_ref() == Some(chat)
    }

    pub fn selected_chat(&self) -> Option<&Chat> {
        self.chat(self.selected.as_ref()?)
    }

    pub fn content(&self) -> Content<'_> {
        match (&self.adding_host, self.selected_chat()) {
            (Some(adding), _) if !self.guide_behind => Content::Guide(adding),
            _ if self.hosts.is_empty() => Content::NoHost,
            (_, Some(chat)) => Content::Chat(chat),
            (_, None) => Content::NothingSelected,
        }
    }

    pub fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    pub fn terminal(&self) -> Option<TerminalStatus> {
        self.terminal
    }

    pub fn terminal_is_read_only(&self) -> bool {
        self.terminal_is_read_only
    }

    pub fn request(&self) -> Option<&RequestCard> {
        self.request.as_ref()
    }

    pub fn request_notices(&self) -> &[RequestNotice] {
        &self.request_notices
    }

    pub fn look_elsewhere(&self) -> Option<LookElsewhere> {
        self.look_elsewhere
    }

    fn has_nothing_open(&self) -> bool {
        !self.hosts.is_empty() && self.selected.is_none()
    }

    fn chat(&self, key: &ChatKey) -> Option<&Chat> {
        self.chats.iter().find(|chat| chat.key == *key)
    }

    fn shown_keys(&self) -> Vec<ChatKey> {
        let shown = self.pinned_chats().into_iter().chain(self.listed_chats());
        shown.map(|chat| chat.key.clone()).collect()
    }

    pub fn panes(&self, columns: Columns) -> Panes {
        match columns {
            Columns::One => Panes {
                sidebar: self.sidebar_in_front,
                content: !self.sidebar_in_front,
            },
            Columns::Two => Panes {
                sidebar: !self.sidebar_hidden,
                content: true,
            },
        }
    }
}

pub enum Content<'a> {
    NoHost,
    Guide(&'a AddingHost),
    NothingSelected,
    Chat(&'a Chat),
}

struct HostLine {
    connection: Weak<relay::Connection>,
    read_only: bool,
    lost: bool,
}

pub struct Desktop {
    settings_file: Option<PathBuf>,
    system_languages: Vec<String>,
    state: State,
    services: Services,
    reporter: Reporter,
    updates: Option<Updates>,
    known_chats: HashMap<HostId, Vec<relay::Chat>>,
    watching: HashMap<HostId, Watching>,
    connections: HashMap<HostId, HostLine>,
    terminal: ChatTerminal,
    requests: Requests,
    generation: u64,
    attempt: u64,
    pairing: Option<oneshot::Sender<()>>,
    reading: Option<ChatKey>,
}

impl Desktop {
    pub fn open(
        settings_file: Option<PathBuf>,
        system_languages: Vec<String>,
        services: Services,
    ) -> Self {
        let settings = settings_file
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        let mut state = State {
            language_choice: settings.language,
            language: settings.language.language(&system_languages),
            appearance: settings.appearance,
            window: settings.window,
            sidebar_width: sidebar_width(settings.sidebar_width.unwrap_or(DEFAULT_SIDEBAR_WIDTH)),
            settings_page: settings.settings_page,
            settings_saved: true,
            hosts: settings.hosts,
            adding_host: None,
            left_on_host: None,
            chats: Vec::new(),
            search: String::new(),
            pinned: settings.pinned_chats,
            selected: settings.open_chat.clone(),
            conversation: Conversation::of(None, settings.place),
            guide_behind: false,
            sidebar_hidden: settings.sidebar_hidden,
            sidebar_in_front: false,
            in_terminal: false,
            terminal: None,
            terminal_is_read_only: false,
            request: None,
            request_notices: Vec::new(),
            look_elsewhere: None,
        };
        state.sidebar_in_front = state.has_nothing_open();
        let (reporter, updates) = mpsc::unbounded_channel();
        let reporter = Reporter(reporter);
        let hosts: Vec<_> = state.hosts.iter().map(|host| host.id.clone()).collect();
        let mut desktop = Self {
            settings_file,
            system_languages,
            state,
            services,
            reporter,
            updates: Some(Updates(updates)),
            known_chats: HashMap::new(),
            watching: HashMap::new(),
            connections: HashMap::new(),
            terminal: ChatTerminal::default(),
            requests: Requests::default(),
            generation: 0,
            attempt: 0,
            pairing: None,
            reading: settings.open_chat,
        };
        for host in hosts {
            desktop.watch(host);
        }
        desktop
    }

    pub fn take_updates(&mut self) -> Option<Updates> {
        self.updates.take()
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn terminal(&self) -> &ChatTerminal {
        &self.terminal
    }

    pub fn terminal_mut(&mut self) -> &mut ChatTerminal {
        &mut self.terminal
    }

    pub fn apply(&mut self, action: Action) {
        self.act(action);
        self.keep_terminal();
        self.keep_requests();
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::ChooseLanguage(choice) => {
                self.state.language_choice = choice;
                self.state.language = choice.language(&self.system_languages);
            }
            Action::ChooseAppearance(choice) => self.state.appearance = choice,
            Action::PlaceWindow(placement) => self.state.window = Some(placement),
            Action::ResizeSidebar(width) => self.state.sidebar_width = sidebar_width(width),
            Action::ShowSettingsPage(page) => self.state.settings_page = page,
            Action::ToggleSidebar(Columns::One) => {
                self.state.sidebar_in_front = !self.state.sidebar_in_front;
                return;
            }
            Action::ToggleSidebar(Columns::Two) => {
                self.state.sidebar_hidden = !self.state.sidebar_hidden;
            }
            Action::ShowSidebar(Columns::One) => {
                self.state.sidebar_in_front = true;
                return;
            }
            Action::ShowSidebar(Columns::Two) => self.state.sidebar_hidden = false,
            Action::AddHost => {
                if matches!(
                    self.state.adding_host,
                    None | Some(AddingHost::Added(_) | AddingHost::AlreadyHere(_))
                ) {
                    self.state.adding_host = Some(AddingHost::PasteLink { not_a_link: false });
                }
                self.state.sidebar_in_front = false;
                self.state.guide_behind = false;
                return;
            }
            Action::PairHost(link) => return self.pair_host(link),
            Action::PasteAnotherLink => {
                if matches!(self.state.adding_host, Some(AddingHost::Failed(_))) {
                    self.state.adding_host = Some(AddingHost::PasteLink { not_a_link: false });
                }
                return;
            }
            Action::CancelAddingHost => {
                self.pairing = None;
                self.state.adding_host = None;
                self.state.sidebar_in_front = self.state.has_nothing_open();
                return;
            }
            Action::FinishAddingHost { name } => {
                let added = self.state.adding_host.take();
                self.state.sidebar_in_front = true;
                let Some(AddingHost::Added(host)) = added else {
                    return;
                };
                self.rename(&host, &name);
            }
            Action::RenameHost(host, name) => self.rename(&host, &name),
            Action::RemoveHost(host) => return self.remove_host(host),
            Action::TryHostAgain(host) => return self.try_again(host),
            Action::SearchChats(typed) => {
                self.state.search = typed;
                return;
            }
            Action::TogglePin(chat) => {
                let pinned = &mut self.state.pinned;
                match pinned.iter().position(|pin| *pin == chat) {
                    Some(index) => drop(pinned.remove(index)),
                    None => pinned.push(chat),
                }
            }
            Action::OpenChat(chat) => {
                self.select(chat);
                self.state.sidebar_in_front = false;
            }
            Action::OpenSelectedChat => {
                let shown = self.state.shown_keys();
                let selected = shown.iter().find(|chat| self.state.is_selected(chat));
                let Some(chat) = selected.or(shown.first()) else {
                    return;
                };
                self.select(chat.clone());
                self.state.sidebar_in_front = false;
            }
            Action::MoveSelection(step) => {
                let Some(chat) = self.next_chat(step, false) else {
                    return;
                };
                self.select(chat);
            }
            Action::StepChat(step) => {
                let Some(chat) = self.next_chat(step, true) else {
                    return;
                };
                self.select(chat);
                self.state.sidebar_in_front = false;
            }
            Action::LeaveAt(chat, place) => {
                if !self.state.is_selected(&chat) {
                    return;
                }
                self.state.conversation.place = place;
            }
            Action::DismissLeftOnHost => {
                self.state.left_on_host = None;
                return;
            }
            Action::LoadOlderMessages => {
                if self.state.conversation.wants_older() {
                    self.ask(Asked::Older);
                }
                return;
            }
            Action::ToggleSteps(steps) => return self.state.conversation.toggle_steps(&steps),
            Action::ShowTerminal => return self.switch_to_terminal(true),
            Action::ShowConversation => return self.switch_to_terminal(false),
            Action::SeeTerminal(in_sight) => return self.terminal.see(in_sight),
            Action::FitTerminal(size) => return self.terminal.fit(size),
            Action::OpenTerminalAgain => return self.terminal.open_again(false),
            Action::TakeOverTerminal => return self.terminal.open_again(true),
            Action::OnRequest(key, act) => return self.act_on_request(key, act),
            Action::DismissRequestNotices => {
                if let Some(place) = self.chat_place() {
                    self.requests.dismiss(&place);
                }
                return;
            }
        }
        self.state.settings_saved = self.save();
    }

    pub fn receive(&mut self, update: Update) {
        self.take_in(update.0);
        self.keep_terminal();
        self.keep_requests();
    }

    fn take_in(&mut self, event: Event) {
        match event {
            Event::Terminal(number, news) => self.terminal.heard(number, news),
            Event::Request(news) => {
                self.requests.heard(news);
                self.show_chats();
            }
            Event::Pairing(attempt, Progress::Replaced(host)) => self.replaced(attempt, host),
            Event::Pairing(attempt, progress) if attempt == self.attempt && self.is_pairing() => {
                self.pairing_went_on(progress);
            }
            Event::Pairing(_, Progress::Saved(host)) => {
                self.start(|reach, reporter| reach.discard(host, reporter));
            }
            Event::Pairing(
                _,
                Progress::Failed(PairingFailure::NotSaved { left_on_host: true }),
            )
            | Event::LeftBehind(None) => self.state.left_on_host = Some(LeftOnHost { name: None }),
            Event::LeftBehind(Some(host)) => {
                let name = self.host(&host).map(|host| host.name.clone());
                self.state.left_on_host = Some(LeftOnHost { name });
            }
            Event::Pairing(..) => {}
            Event::Watched(host, generation, news) => {
                let watching = self.watching.get(&host);
                if watching.is_some_and(|watching| watching.generation == generation) {
                    self.heard(host, news);
                }
            }
            Event::Removed(host, Ok(still_on_host)) => {
                let Some(index) = self.state.hosts.iter().position(|kept| kept.id == host) else {
                    return;
                };
                let host = self.state.hosts.remove(index);
                self.known_chats.remove(&host.id);
                self.requests.forget(&host.id);
                self.state.pinned.retain(|chat| chat.host != host.id);
                if let Some(chat) = &self.state.selected
                    && chat.host == host.id
                {
                    self.state.selected = None;
                }
                self.show_chats();
                if still_on_host {
                    self.state.left_on_host = Some(LeftOnHost {
                        name: Some(host.name),
                    });
                }
                if let Some(AddingHost::Added(added) | AddingHost::AlreadyHere(added)) =
                    &self.state.adding_host
                    && *added == host.id
                {
                    self.state.adding_host = None;
                }
                self.state.settings_saved = self.save();
            }
            Event::Removed(host, Err(_)) => {
                if let Some(host) = self.host(&host) {
                    host.status = HostStatus::NotRemoved;
                }
            }
        }
    }

    fn is_pairing(&self) -> bool {
        matches!(
            self.state.adding_host,
            Some(AddingHost::Connecting | AddingHost::WaitingForApproval(_) | AddingHost::Saving)
        )
    }

    fn pair_host(&mut self, link: PairingLink) {
        if !matches!(self.state.adding_host, Some(AddingHost::PasteLink { .. })) {
            return;
        }
        self.state.adding_host = Some(AddingHost::Connecting);
        self.attempt += 1;
        let attempt = self.attempt;
        let (pairing, cancelled) = oneshot::channel();
        self.pairing = Some(pairing);
        let hosts = self.state.hosts.iter();
        let known = hosts
            .filter(|host| host.status != HostStatus::Removing)
            .map(|host| host.id.clone())
            .collect();
        self.start(|reach, reporter| reach.pair(attempt, link, known, cancelled, reporter));
    }

    fn pairing_went_on(&mut self, progress: Progress) {
        self.state.adding_host = Some(match progress {
            Progress::NotALink => AddingHost::PasteLink { not_a_link: true },
            Progress::WaitingForApproval(code) => AddingHost::WaitingForApproval(code),
            Progress::Saving => AddingHost::Saving,
            Progress::Failed(failure) => AddingHost::Failed(failure),
            Progress::Replaced(host) => AddingHost::AlreadyHere(host),
            Progress::Saved(host) => {
                self.state.hosts.push(Host {
                    id: host.clone(),
                    name: self.unused_name(),
                    status: HostStatus::Connecting,
                });
                self.state.settings_saved = self.save();
                if !self.state.settings_saved {
                    self.state.hosts.pop();
                    let attempt = self.attempt;
                    self.start(|reach, reporter| reach.undo(attempt, host, reporter));
                    return;
                }
                self.watch(host.clone());
                AddingHost::Added(host)
            }
        });
    }

    fn replaced(&mut self, attempt: u64, id: HostId) {
        match self.host(&id) {
            Some(host) if host.status != HostStatus::Removing => {
                host.status = HostStatus::Connecting;
                self.watch(id.clone());
            }
            _ => {
                self.start(|reach, reporter| reach.discard(id, reporter));
                return;
            }
        }
        if attempt == self.attempt && self.is_pairing() {
            self.pairing_went_on(Progress::Replaced(id));
        }
    }

    fn unused_name(&self) -> String {
        let name = Text::Host.in_language(self.state.language);
        let taken = |name: &str| self.state.hosts.iter().any(|host| host.name == name);
        if !taken(name) {
            return name.to_owned();
        }
        (2..)
            .map(|number| format!("{name} {number}"))
            .find(|name| !taken(name))
            .unwrap_or_default()
    }

    fn rename(&mut self, host: &HostId, name: &str) {
        if let Some(name) = host_name(name)
            && let Some(host) = self.host(host)
        {
            host.name = name;
            self.show_chats();
        }
    }

    fn remove_host(&mut self, host: HostId) {
        let Some(removing) = self.host(&host) else {
            return;
        };
        if removing.status == HostStatus::Removing {
            return;
        }
        removing.status = HostStatus::Removing;
        self.watching.remove(&host);
        self.connections.remove(&host);
        let selected = self.state.selected.as_ref();
        if selected.is_some_and(|chat| chat.host == host) {
            self.terminal.leave();
        }
        self.start(|reach, reporter| reach.remove(host, reporter));
    }

    fn try_again(&mut self, id: HostId) {
        let Some(host) = self.host(&id) else {
            return;
        };
        if matches!(
            host.status,
            HostStatus::Troubled(_)
                | HostStatus::CredentialsUnreadable
                | HostStatus::CredentialsMissing
        ) {
            host.status = HostStatus::Reconnecting;
            self.watch(id);
        }
    }

    fn watch(&mut self, host: HostId) {
        self.generation += 1;
        self.connections.remove(&host);
        let generation = self.generation;
        let (reach, reporter) = (self.services.reach.clone(), self.reporter.clone());
        let (asks, asked) = mpsc::unbounded_channel();
        let work = reach.watch(host.clone(), generation, asked, reporter);
        let task = self.services.handle.spawn(work).abort_handle();
        let reads_here = self.reading.as_ref().is_some_and(|chat| chat.host == host);
        if reads_here && let Some(id) = self.state.conversation.id() {
            asks.send(Asked::Read(Some(id.clone()))).ok();
        }
        let watching = Watching {
            generation,
            task,
            asks,
        };
        self.watching.insert(host, watching);
    }

    fn heard(&mut self, id: HostId, news: News) {
        match news {
            News::Status(status) => {
                if let Some(host) = self.host(&id) {
                    host.status = status;
                }
            }
            News::Chats(mut chats) => {
                let before = self.known_chats.remove(&id).unwrap_or_default();
                keep_last_messages(&mut chats, &before);
                self.requests.follow(&id, &chats);
                self.known_chats.insert(id, chats);
            }
            News::Conversation(id, change) => {
                let conversation = &mut self.state.conversation;
                if conversation.id() == Some(&id) {
                    match change {
                        Ok(change) => {
                            if conversation.change(change) {
                                self.ask(Asked::Older);
                            }
                        }
                        Err(error) => conversation.failed(error),
                    }
                }
                return;
            }
            News::Reached {
                connection,
                read_only,
                abilities,
            } => {
                self.requests.reached(&id, abilities);
                let connection = HostLine {
                    connection,
                    read_only,
                    lost: false,
                };
                self.connections.insert(id, connection);
                return;
            }
            News::Request(change) => self.requests.change(&id, change),
            News::LineLost(lost) => {
                if let Some(line) = self.connections.get_mut(&id) {
                    line.lost = lost;
                }
                return;
            }
        }
        self.show_chats();
    }

    fn read_selected(&mut self) {
        let selected = self.state.selected.clone();
        let chat = selected.as_ref().and_then(|chat| self.known_chat(chat));
        let id = chat.and_then(|chat| chat.conversation.clone());
        let same_chat = self.reading == selected;
        if same_chat && (id.is_none() || self.state.conversation.id() == id.as_ref()) {
            return;
        }
        if !same_chat {
            self.ask(Asked::Read(None));
        }
        self.reading = selected;
        let conversation = &mut self.state.conversation;
        let is_first = same_chat && conversation.id().is_none();
        let place = conversation.place.take().filter(|_| is_first);
        *conversation = Conversation::of(id.clone(), place);
        self.ask(Asked::Read(id));
    }

    fn ask(&self, asked: Asked) {
        let host = self.reading.as_ref().map(|chat| &chat.host);
        if let Some(watching) = host.and_then(|host| self.watching.get(host)) {
            watching.asks.send(asked).ok();
        }
    }

    fn select(&mut self, chat: ChatKey) {
        if self.state.selected.as_ref() != Some(&chat) {
            self.state.in_terminal = false;
        }
        self.state.selected = Some(chat);
        self.state.guide_behind = true;
        self.read_selected();
    }

    fn switch_to_terminal(&mut self, in_terminal: bool) {
        if matches!(self.state.content(), Content::Chat(_)) {
            self.state.in_terminal = in_terminal;
            self.state.sidebar_in_front = false;
        }
    }

    fn keep_terminal(&mut self) {
        let chat = match self.state.content() {
            Content::Chat(chat) if self.state.in_terminal => Some(chat.key.clone()),
            _ => None,
        };
        match chat {
            Some(chat) => {
                let place = self.terminal_place(&chat);
                let line = self.connections.get(&chat.host);
                let lost = line.is_some_and(|line| line.lost);
                self.state.terminal_is_read_only = line.is_some_and(|line| line.read_only);
                let handle = &self.services.handle;
                self.terminal
                    .keep(chat, place, lost, handle, &self.reporter);
            }
            None => {
                self.state.terminal_is_read_only = false;
                self.terminal.leave();
            }
        }
        self.state.terminal = self.terminal.status();
    }

    fn act_on_request(&mut self, key: RequestKey, act: RequestAct) {
        let line = self.chat_place().map(|place| self.line(&place.host));
        let writes = act.is_writing();
        if !writes && !matches!(line, Some(Line::Up)) {
            return;
        }
        let Some(answer) = self.requests.act(key, act) else {
            return;
        };
        let line = self.connections.get(answer.host());
        let connection = line.map(|line| line.connection.clone()).unwrap_or_default();
        let reporter = self.reporter.clone();
        self.services.handle.spawn(async move {
            reporter.report(Event::Request(answer.send(connection).await));
        });
    }

    fn chat_place(&self) -> Option<ChatPlace> {
        let chat = self.state.selected.as_ref()?;
        Some(ChatPlace {
            host: chat.host.clone(),
            chat: self.known_chat(chat)?.id.clone(),
        })
    }

    fn line(&self, host: &HostId) -> Line {
        match self.connections.get(host) {
            Some(line) if line.lost || line.connection.strong_count() == 0 => Line::Down,
            Some(line) if line.read_only => Line::ReadOnly,
            Some(_) => Line::Up,
            None => Line::Down,
        }
    }

    fn keep_requests(&mut self) {
        let place = self.chat_place();
        let in_view = matches!(self.state.content(), Content::Chat(_)) && !self.state.in_terminal;
        let looked_at = place.as_ref().filter(|_| in_view);
        self.requests.look(looked_at, !self.state.sidebar_in_front);
        let place = place.as_ref();
        let line = place.map(|place| self.line(&place.host));
        self.state.request = place
            .zip(line)
            .and_then(|(place, line)| self.requests.card(place, &line));
        self.state.request_notices = place
            .map(|place| self.requests.notices(place))
            .unwrap_or_default();
        self.state.look_elsewhere = place.and_then(|place| self.requests.look_elsewhere(place));
        for (after, news) in self.requests.timers() {
            let reporter = self.reporter.clone();
            self.services.handle.spawn(async move {
                sleep(after).await;
                reporter.report(Event::Request(news));
            });
        }
    }

    fn known_chat(&self, chat: &ChatKey) -> Option<&relay::Chat> {
        let mut known = self.known_chats.get(&chat.host)?.iter();
        known.find(|known| chat.names(known))
    }

    fn terminal_place(&self, chat: &ChatKey) -> Option<TerminalPlace> {
        let line = self.connections.get(&chat.host)?;
        let target = self.known_chat(chat)?.id.clone();
        (line.connection.strong_count() > 0).then(|| TerminalPlace {
            target,
            connection: line.connection.clone(),
        })
    }

    fn next_chat(&self, step: Step, around: bool) -> Option<ChatKey> {
        let shown = self.state.shown_keys();
        let last = shown.len().checked_sub(1)?;
        let now = shown.iter().position(|chat| self.state.is_selected(chat));
        let next = match (step, now) {
            (Step::Next, None) => 0,
            (Step::Previous, None) => last,
            (Step::Next, Some(now)) if now < last => now + 1,
            (Step::Previous, Some(now)) if now > 0 => now - 1,
            (Step::Next, Some(_)) if around => 0,
            (Step::Previous, Some(_)) if around => last,
            (_, Some(now)) => now,
        };
        shown.into_iter().nth(next)
    }

    fn show_chats(&mut self) {
        self.state.chats = merged(&self.state.hosts, &self.known_chats, &self.requests);
        self.read_selected();
    }

    fn host(&mut self, id: &HostId) -> Option<&mut Host> {
        self.state.hosts.iter_mut().find(|host| host.id == *id)
    }

    fn start<F: Future<Output = ()> + Send + 'static>(
        &self,
        work: impl FnOnce(Reach, Reporter) -> F,
    ) {
        let work = work(self.services.reach.clone(), self.reporter.clone());
        self.services.handle.spawn(work);
    }

    fn save(&self) -> bool {
        let settings = Settings {
            language: self.state.language_choice,
            appearance: self.state.appearance,
            window: self.state.window.clone(),
            sidebar_width: Some(self.state.sidebar_width),
            sidebar_hidden: self.state.sidebar_hidden,
            settings_page: self.state.settings_page,
            hosts: self.state.hosts.clone(),
            pinned_chats: self.state.pinned.clone(),
            open_chat: self.state.selected.clone(),
            place: self.state.conversation.place.clone(),
        };
        self.settings_file
            .as_deref()
            .is_some_and(|file| settings.save(file).is_ok())
    }
}

fn sidebar_width(width: f32) -> f32 {
    width.clamp(*SIDEBAR_WIDTHS.start(), *SIDEBAR_WIDTHS.end())
}
