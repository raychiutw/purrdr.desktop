use std::collections::{HashMap, HashSet};
use std::ops::{Range, RangeInclusive};
use std::path::PathBuf;
use std::sync::Weak;

use purrdr_relay_client as relay;
use tokio::sync::{mpsc, oneshot};
use tokio::time::sleep;

use crate::cause::{Cause, LineTrouble, Refusal};
use crate::chats::{found, keep_last_messages, merged};
use crate::conversation::Conversation;
use crate::hosts::host_name;
use crate::outbox::Outbox;
use crate::requests::{ChatPlace, Requests};
use crate::services::{Event, Progress, Reach, Reporter};
use crate::settings::Settings;
use crate::settings_file::{self, Keeper, Opened};
use crate::terminal::TerminalPlace;
use crate::watch::{News, ToRead, Watching};
use crate::{
    AddingHost, AppearanceChoice, Blocked, Chat, ChatKey, ChatStatus, ChatTerminal, Columns,
    Composer, ConversationPhase, Host, HostId, HostStatus, HostTrouble, Language, LanguageChoice,
    LeftOnHost, LookElsewhere, OutgoingId, PairingFailure, PairingLink, Panes, Place, RequestAct,
    RequestCard, RequestKey, RequestNotice, RowId, Services, SettingsPage, SettingsTrouble, Step,
    TerminalSize, TerminalStatus, Text, Typed, Update, Updates, WindowPlacement,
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
    SearchChats(Typed),
    TogglePin(ChatKey),
    OpenChat(ChatKey),
    OpenSelectedChat,
    MoveSelection(Step),
    StepChat(Step),
    DismissLeftOnHost,
    DismissSettingsTrouble,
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
    Write(ChatKey, Typed),
    Send(ChatKey),
    SendAgain(ChatKey, OutgoingId),
    EditOutgoing(ChatKey, OutgoingId),
    DismissOutgoing(ChatKey, OutgoingId),
    Stop(ChatKey),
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
    pub settings_trouble: Option<SettingsTrouble>,
    pub hosts: Vec<Host>,
    pub adding_host: Option<AddingHost>,
    pub left_on_host: Option<LeftOnHost>,
    chats: Vec<Chat>,
    search: Typed,
    hosts_read: HashSet<HostId>,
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
    composer: Composer,
    closed: Option<Chat>,
}

impl State {
    pub fn is_searching(&self) -> bool {
        !self.search().trim().is_empty()
    }

    pub fn search(&self) -> &str {
        self.search.text()
    }

    pub fn found_in(&self, name: &str) -> Vec<Range<usize>> {
        found(self.search(), name)
    }

    pub fn listed_chats(&self) -> Vec<&Chat> {
        let chats = self.chats.iter();
        if self.is_searching() {
            return chats.filter(|chat| chat.matches(self.search())).collect();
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
        let selected = self.selected.as_ref()?;
        let closed = self.closed.as_ref().filter(|chat| chat.key == *selected);
        self.chat(selected).or(closed)
    }

    pub fn content(&self) -> Content<'_> {
        match (&self.adding_host, self.selected_chat()) {
            (Some(adding), _) if !self.guide_behind => Content::Guide(adding),
            _ if self.hosts.is_empty() => Content::NoHost,
            (_, Some(chat)) => Content::Chat(chat),
            (_, None) => self
                .waited_host()
                .map_or(Content::NothingSelected, Content::Waiting),
        }
    }

    pub fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    pub fn composer(&self) -> &Composer {
        &self.composer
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

    fn waited_host(&self) -> Option<&Host> {
        let host = &self.selected.as_ref()?.host;
        let mut hosts = self.hosts.iter();
        hosts.find(|kept| kept.id == *host && !self.hosts_read.contains(host))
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
    Waiting(&'a Host),
    Chat(&'a Chat),
}

struct HostLine {
    connection: Weak<relay::Connection>,
    read_only: bool,
    lost: bool,
}

impl HostLine {
    fn is_up(&self) -> bool {
        !self.lost && self.connection.strong_count() > 0
    }
}

pub struct Desktop {
    keeper: Keeper,
    kept: Option<Settings>,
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
    outboxes: HashMap<ChatKey, Outbox>,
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
        let opened = settings_file.as_deref().map(settings_file::open);
        let Opened {
            settings,
            trouble,
            may_write,
        } = opened.unwrap_or_default();
        let mut state = State {
            language_choice: settings.language,
            language: settings.language.language(&system_languages),
            appearance: settings.appearance,
            window: settings.window,
            sidebar_width: sidebar_width(settings.sidebar_width.unwrap_or(DEFAULT_SIDEBAR_WIDTH)),
            settings_page: settings.settings_page,
            settings_saved: true,
            settings_trouble: trouble,
            hosts: settings.hosts,
            adding_host: None,
            left_on_host: None,
            chats: Vec::new(),
            search: Typed::default(),
            hosts_read: HashSet::new(),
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
            composer: Composer::default(),
            closed: None,
        };
        state.sidebar_in_front = state.has_nothing_open();
        let (reporter, updates) = mpsc::unbounded_channel();
        let reporter = Reporter(reporter);
        let hosts: Vec<_> = state.hosts.iter().map(|host| host.id.clone()).collect();
        let keeper = Keeper::new(
            settings_file.filter(|_| may_write),
            services.handle.clone(),
            reporter.clone(),
        );
        let mut desktop = Self {
            keeper,
            kept: None,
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
            outboxes: HashMap::new(),
            generation: 0,
            attempt: 0,
            pairing: None,
            reading: settings.open_chat,
        };
        for host in hosts {
            desktop.watch(host);
        }
        if let Some(chat) = desktop.reading.clone() {
            desktop.outbox(&chat).open();
        }
        desktop.kept = Some(desktop.settings());
        desktop
    }

    pub fn take_updates(&mut self) -> Option<Updates> {
        self.updates.take()
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn finish_saving(&mut self) {
        self.state.settings_saved = self.keeper.finish();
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
        self.show_composer();
        self.keep_settings();
        self.keeper.try_again();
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
            }
            Action::ToggleSidebar(Columns::Two) => {
                self.state.sidebar_hidden = !self.state.sidebar_hidden;
            }
            Action::ShowSidebar(Columns::One) => self.state.sidebar_in_front = true,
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
            }
            Action::PairHost(link) => self.pair_host(link),
            Action::PasteAnotherLink => {
                if matches!(self.state.adding_host, Some(AddingHost::Failed(_))) {
                    self.state.adding_host = Some(AddingHost::PasteLink { not_a_link: false });
                }
            }
            Action::CancelAddingHost => {
                self.pairing = None;
                self.state.adding_host = None;
                self.state.sidebar_in_front = self.state.has_nothing_open();
            }
            Action::FinishAddingHost { name } => {
                let added = self.state.adding_host.take();
                self.state.sidebar_in_front = true;
                if let Some(AddingHost::Added(host)) = added {
                    self.rename(&host, &name);
                }
            }
            Action::RenameHost(host, name) => self.rename(&host, &name),
            Action::RemoveHost(host) => self.remove_host(host),
            Action::TryHostAgain(host) => self.try_again(host),
            Action::SearchChats(typed) => self.state.search = typed,
            Action::TogglePin(chat) => {
                let pinned = &mut self.state.pinned;
                match pinned.iter().position(|pin| *pin == chat) {
                    Some(index) => drop(pinned.remove(index)),
                    None => pinned.push(chat),
                }
            }
            Action::OpenChat(chat) => self.open_chat(chat),
            Action::OpenSelectedChat => {
                let shown = self.state.shown_keys();
                let selected = shown.iter().find(|chat| self.state.is_selected(chat));
                if let Some(chat) = selected.or(shown.first()) {
                    self.open_chat(chat.clone());
                }
            }
            Action::MoveSelection(step) => {
                if let Some(chat) = self.next_chat(step, false) {
                    self.select(chat);
                }
            }
            Action::StepChat(step) => {
                if let Some(chat) = self.next_chat(step, true) {
                    self.open_chat(chat);
                }
            }
            Action::LeaveAt(chat, place) => {
                if self.state.is_selected(&chat) {
                    self.state.conversation.place = place;
                }
            }
            Action::DismissLeftOnHost => self.state.left_on_host = None,
            Action::DismissSettingsTrouble => {
                let trouble = self.state.settings_trouble.take();
                if matches!(trouble, Some(SettingsTrouble::Damaged { .. })) {
                    self.kept = None;
                }
            }
            Action::LoadOlderMessages => {
                if self.state.conversation.wants_older() {
                    self.ask(ToRead::Older);
                }
            }
            Action::ToggleSteps(steps) => self.state.conversation.toggle_steps(&steps),
            Action::ShowTerminal => self.switch_to_terminal(true),
            Action::ShowConversation => self.switch_to_terminal(false),
            Action::SeeTerminal(in_sight) => self.terminal.see(in_sight),
            Action::FitTerminal(size) => self.terminal.fit(size),
            Action::OpenTerminalAgain => self.terminal.open_again(false),
            Action::TakeOverTerminal => self.terminal.open_again(true),
            Action::OnRequest(key, act) => self.act_on_request(key, act),
            Action::DismissRequestNotices => {
                if let Some(place) = self.chat_place() {
                    self.requests.dismiss(&place);
                }
            }
            Action::Write(chat, text) => self.outbox(&chat).write(text.into_text()),
            Action::EditOutgoing(chat, id) => self.outbox(&chat).edit(id),
            Action::DismissOutgoing(chat, id) => self.outbox(&chat).dismiss(id),
            Action::Stop(chat) => self.stop(&chat),
            Action::Send(chat) => {
                if self.blocked(&chat).is_none() {
                    self.outbox(&chat).send();
                    self.send_next(&chat);
                }
            }
            Action::SendAgain(chat, id) => {
                if self.blocked(&chat).is_none() {
                    self.outbox(&chat).send_again(id);
                    self.send_next(&chat);
                }
            }
        }
    }

    pub fn receive(&mut self, update: Update) {
        self.take_in(update.0);
        self.keep_terminal();
        self.keep_requests();
        self.show_composer();
        self.keep_settings();
    }

    fn take_in(&mut self, event: Event) {
        match event {
            Event::SettingsWritten => self.state.settings_saved = self.keeper.is_saved(),
            Event::Terminal(number, news) => self.terminal.heard(number, news),
            Event::Request(news) => {
                self.requests.heard(news);
                self.show_chats();
            }
            Event::Stopped(chat, result) => {
                if let Some(outbox) = self.outboxes.get_mut(&chat) {
                    outbox.stopped(result);
                }
            }
            Event::Sent(chat, id, result) => {
                let delivered = result.is_ok();
                if let Some(outbox) = self.outboxes.get_mut(&chat) {
                    outbox.finished(id, result);
                    self.send_next(&chat);
                }
                if delivered && self.reading.as_ref() == Some(&chat) {
                    self.look_for_first_words();
                }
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
                self.state.hosts_read.remove(&host.id);
                self.requests.forget(&host.id);
                self.outboxes.retain(|chat, _| chat.host != host.id);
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
                self.keep_settings_now();
            }
            Event::Removed(host, Err(_)) => {
                if let Some(host) = self.host(&host) {
                    host.status = HostStatus::NotRemoved;
                }
                self.show_chats();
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
                self.keep_settings_now();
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
        for (chat, outbox) in &mut self.outboxes {
            if chat.host == host {
                outbox.give_up();
            }
        }
        self.start(|reach, reporter| reach.remove(host, reporter));
        self.show_chats();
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
            asks.send(ToRead::Read(Some(id.clone()))).ok();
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
                let was = self.status_here();
                let before = self.known_chats.remove(&id).unwrap_or_default();
                keep_last_messages(&mut chats, &before);
                self.requests.follow(&id, &chats);
                self.state.hosts_read.insert(id.clone());
                self.known_chats.insert(id, chats);
                self.show_chats();
                let is = self.status_here();
                if was.is_some() && is.is_some() && was != is {
                    self.look_for_first_words();
                }
                return;
            }
            News::Conversation(id, change) => {
                let conversation = &mut self.state.conversation;
                if conversation.id() == Some(&id) {
                    match change {
                        Ok(change) => {
                            let wants_older = conversation.change(change);
                            if let Some(chat) = &self.reading {
                                let outbox = self.outboxes.entry(chat.clone()).or_default();
                                outbox.read(&id, conversation.messages());
                            }
                            if wants_older {
                                self.ask(ToRead::Older);
                            }
                        }
                        Err(error) => {
                            conversation.failed(error);
                            if conversation.phase == ConversationPhase::NothingYet
                                && let Some(chat) = self.reading.clone()
                            {
                                self.outbox(&chat).nothing_said_yet();
                            }
                        }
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
            self.ask(ToRead::Read(None));
            if let Some(left) = self.reading.take() {
                self.outbox(&left).leave();
            }
        }
        self.reading = selected;
        if let Some(chat) = self.reading.clone() {
            let outbox = self.outbox(&chat);
            outbox.open();
            if id.is_none() {
                outbox.nothing_said_yet();
            }
        }
        let conversation = &mut self.state.conversation;
        let is_first = same_chat && conversation.id().is_none();
        let place = conversation.place.take().filter(|_| is_first);
        *conversation = Conversation::of(id.clone(), place);
        self.ask(ToRead::Read(id));
    }

    fn status_here(&self) -> Option<(ChatKey, relay::ChatStatus)> {
        let chat = self.reading.as_ref()?;
        Some((chat.clone(), self.known_chat(chat)?.status))
    }

    fn look_for_first_words(&self) {
        let conversation = &self.state.conversation;
        if conversation.phase == ConversationPhase::NothingYet && conversation.id().is_some() {
            self.ask(ToRead::ReadAgain);
        }
    }

    fn ask(&self, asked: ToRead) {
        let host = self.reading.as_ref().map(|chat| &chat.host);
        if let Some(watching) = host.and_then(|host| self.watching.get(host)) {
            watching.asks.send(asked).ok();
        }
    }

    fn open_chat(&mut self, chat: ChatKey) {
        self.select(chat);
        self.state.sidebar_in_front = false;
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
        let selected = self.state.selected.as_ref();
        let may_answer = selected.is_some_and(|chat| self.blocked(chat).is_none());
        if !act.is_writing() && !may_answer {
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

    fn keep_requests(&mut self) {
        let place = self.chat_place();
        let in_view = matches!(self.state.content(), Content::Chat(_)) && !self.state.in_terminal;
        let looked_at = place.as_ref().filter(|_| in_view);
        self.requests.look(looked_at, !self.state.sidebar_in_front);
        let place = place.as_ref();
        let selected = self.state.selected.as_ref();
        let blocked = selected.and_then(|chat| self.blocked(chat));
        self.state.request = place.and_then(|place| self.requests.card(place, blocked));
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
        known(&self.known_chats, chat)
    }

    fn terminal_place(&self, chat: &ChatKey) -> Option<TerminalPlace> {
        let line = self
            .connections
            .get(&chat.host)
            .filter(|line| line.is_up())?;
        Some(TerminalPlace {
            target: self.known_chat(chat)?.id.clone(),
            connection: line.connection.clone(),
        })
    }

    fn outbox(&mut self, chat: &ChatKey) -> &mut Outbox {
        self.outboxes.entry(chat.clone()).or_default()
    }

    fn send_next(&mut self, chat: &ChatKey) {
        let known = self.known_chat(chat).cloned();
        let line = self.connections.get(&chat.host);
        let connection = line.and_then(|line| line.connection.upgrade());
        let compose = |text: &str| {
            let known = known.as_ref().ok_or(Cause::Refused(Refusal::ChatChanged))?;
            relay::OutgoingMessage::to(known, text).map_err(Cause::from)
        };
        let Some((id, message)) = self.outbox(chat).start_next(compose) else {
            return;
        };
        let Some(connection) = connection else {
            let failed = Err(Cause::Line(LineTrouble::Lost));
            return self.outbox(chat).finished(id, failed);
        };
        let (key, reporter) = (chat.clone(), self.reporter.clone());
        let work = self.services.handle.spawn(async move {
            let result = connection.send(&message).await.map_err(Cause::from);
            reporter.report(Event::Sent(key, id, result));
        });
        self.outbox(chat).started(work.abort_handle());
    }

    fn stop(&mut self, chat: &ChatKey) {
        let shown = self.state.chat(chat);
        let is_working = shown.is_some_and(|chat| chat.status == ChatStatus::Working);
        let may_stop = is_working && self.blocked(chat).is_none() && self.outbox(chat).may_stop();
        let line = self.connections.get(&chat.host);
        let connection = line.and_then(|line| line.connection.upgrade());
        let Some((connection, known)) = connection.zip(self.known_chat(chat).cloned()) else {
            return;
        };
        if !may_stop {
            return;
        }
        self.outbox(chat)
            .stops(known.status == relay::ChatStatus::Working);
        let (key, reporter) = (chat.clone(), self.reporter.clone());
        self.services.handle.spawn(async move {
            let result = connection.stop(&known).await.map_err(Cause::from);
            reporter.report(Event::Stopped(key, result));
        });
    }

    fn blocked(&self, chat: &ChatKey) -> Option<Blocked> {
        let host = self.state.hosts.iter().find(|host| host.id == chat.host);
        let line = self.connections.get(&chat.host);
        match host.map(|host| host.status) {
            Some(HostStatus::Connected) if self.known_chat(chat).is_none() => {
                Some(Blocked::ChatClosed)
            }
            _ if line.is_some_and(|line| line.read_only) => Some(Blocked::ReadOnly),
            Some(HostStatus::Troubled(HostTrouble::TooOld)) => Some(Blocked::HostTooOld),
            Some(HostStatus::Troubled(
                HostTrouble::HerdrMissing | HostTrouble::HerdrStopped | HostTrouble::HerdrFailed,
            )) => Some(Blocked::Herdr),
            Some(HostStatus::Connected) if line.is_some_and(HostLine::is_up) => None,
            _ => Some(Blocked::Offline),
        }
    }

    fn show_composer(&mut self) {
        self.state.composer = match &self.state.selected {
            Some(chat) => {
                let blocked = self.blocked(chat);
                match self.outboxes.get(chat) {
                    Some(outbox) => outbox.composer(blocked),
                    None => Outbox::default().composer(blocked),
                }
            }
            None => Composer::default(),
        };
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
        let shown = self.state.selected_chat().cloned();
        self.state.chats = merged(&self.state.hosts, &self.known_chats, &self.requests);
        for chat in &self.state.chats {
            if let Some(outbox) = self.outboxes.get_mut(&chat.key) {
                let host_says = known(&self.known_chats, &chat.key).map(|chat| chat.status);
                outbox.works(
                    chat.status == ChatStatus::Working
                        && host_says == Some(relay::ChatStatus::Working),
                );
            }
        }
        self.keep_closed(shown);
        self.read_selected();
    }

    fn keep_closed(&mut self, shown: Option<Chat>) {
        let selected = self.state.selected.as_ref();
        let is_closed = |chat: &Chat| {
            selected == Some(&chat.key) && self.state.chats.iter().all(|kept| kept.key != chat.key)
        };
        self.state.closed = shown.filter(is_closed).map(|mut chat| {
            chat.status = ChatStatus::Unknown;
            chat
        });
        if self.state.closed.is_some() {
            self.state.in_terminal = false;
        }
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

    fn keep_settings(&mut self) {
        if self.has_kept_settings() {
            return;
        }
        let settings = self.settings();
        self.keeper.later(settings.clone());
        self.kept = Some(settings);
        self.state.settings_saved = self.keeper.is_saved();
    }

    fn keep_settings_now(&mut self) {
        let settings = self.settings();
        self.state.settings_saved = self.keeper.now(settings.clone());
        self.kept = Some(settings);
    }

    fn has_kept_settings(&self) -> bool {
        let Some(Settings {
            language,
            appearance,
            window,
            sidebar_width,
            sidebar_hidden,
            settings_page,
            hosts,
            pinned_chats,
            open_chat,
            place,
        }) = &self.kept
        else {
            return false;
        };
        let state = &self.state;
        *language == state.language_choice
            && *appearance == state.appearance
            && *window == state.window
            && *sidebar_width == Some(state.sidebar_width)
            && *sidebar_hidden == state.sidebar_hidden
            && *settings_page == state.settings_page
            && hosts
                .iter()
                .map(Host::kept)
                .eq(state.hosts.iter().map(Host::kept))
            && *pinned_chats == state.pinned
            && *open_chat == state.selected
            && *place == state.conversation.place
    }

    fn settings(&self) -> Settings {
        Settings {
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
        }
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.keeper.finish();
    }
}

fn known<'a>(
    chats: &'a HashMap<HostId, Vec<relay::Chat>>,
    key: &ChatKey,
) -> Option<&'a relay::Chat> {
    chats.get(&key.host)?.iter().find(|chat| key.names(chat))
}

fn sidebar_width(width: f32) -> f32 {
    width.clamp(*SIDEBAR_WIDTHS.start(), *SIDEBAR_WIDTHS.end())
}
