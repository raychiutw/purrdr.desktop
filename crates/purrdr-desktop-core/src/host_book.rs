use std::mem::replace;
use std::sync::{Arc, Weak};
use std::time::Duration;

use jiff::Timestamp;
use purrdr_relay_client as relay;
use relay::{Connection, ConversationId, NewDeviceChange, RequestChange, Todos};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::time::Instant;

use crate::absences::Presence;
use crate::adding::is_another_host;
use crate::backup::{self, Backup, Happened, Next};
use crate::cause::Cause;
use crate::chat_view::Reloads;
use crate::chats::keep_last_messages;
use crate::connection_test::Room;
use crate::connections::{ConnectionId, Connections, Left, SignInKey};
use crate::conversation::Change;
use crate::elsewhere::{ChatAbilities, OtherChat, OtherChats, Said};
use crate::host_versions::VersionGap;
use crate::hosts::Reload;
use crate::notes::NoteRights;
use crate::relay_access::PairingMark;
use crate::requests::{Abilities, ChatPlace};
use crate::runner::{Errand, Hold, HostErrand, Work};
use crate::secrets::Asking;
use crate::services::Removing;
use crate::tools_here::Signs;
use crate::watch::{News, Reader, SignedOut, Standing, ToFollow, ToRead, ToWatch};
use crate::{
    Blocked, ChatKey, ConnectionKind, ConnectionMethod, Host, HostIcon, HostId, HostNotes,
    HostNotifications, HostServiceId, HostStatus, HostTrouble, NotReloaded, NotificationKind,
    Viewer,
};

const NEWS_KEPT: usize = 20;

#[derive(Default)]
pub(crate) struct Hosts {
    kept: Vec<Kept>,
    generation: u64,
}

struct Kept {
    id: HostId,
    name: String,
    icon: HostIcon,
    connections: Connections,
    backup: Backup,
    service: Option<HostServiceId>,
    notifications: HostNotifications,
    chats: Option<Vec<relay::Chat>>,
    workspaces: Option<Vec<relay::Workspace>>,
    workspaces_trouble: Option<Cause>,
    agents: Vec<relay::Chat>,
    others: OtherChats,
    abilities: Option<Abilities>,
    read_only: bool,
    last_connected: Option<Timestamp>,
    asks_about_backup: bool,
    backup_declined: bool,
    told_service_news: Vec<String>,
    notes_allowed: bool,
    undo: Undo,
    was_reached: bool,
    reading: Vec<ToFollow>,
    reload: Option<Reload>,
    not_reloaded: Option<NotReloaded>,
    read_at: Option<Timestamp>,
    errands: Hold,
    batch: u64,
    asked_about: Vec<ConnectionId>,
    stage: Stage,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Undo {
    #[default]
    None,
    UnderWay,
    Failed,
    Unsure,
}

enum Stage {
    Watched(Watching),
    Leaving,
    NotRemoved,
}

struct Watched {
    id: HostId,
    method: ConnectionMethod,
    service: Option<HostServiceId>,
    reading: Vec<ToFollow>,
}

struct Watching {
    generation: u64,
    is_paused: bool,
    _stops_when_dropped: Hold,
    asks: UnboundedSender<ToRead>,
    read_only: bool,
    pairing: Option<PairingMark>,
    link: Link,
}

enum Link {
    Waiting(Waiting),
    SignedOut(SignedOut),
    Listing(Weak<Connection>, Waiting),
    Ready(Weak<Connection>),
    Lost(Weak<Connection>, Option<HostTrouble>),
    Refused(Weak<Connection>, HostTrouble),
}

#[derive(Clone, Copy)]
enum Waiting {
    First,
    Again,
    After(HostTrouble),
}

pub(crate) enum Line {
    Up(Arc<Connection>),
    Down(Blocked),
    Unsettled,
}

pub(crate) struct Access<'a> {
    pub connection: Arc<Connection>,
    pub chat: &'a relay::Chat,
    pub other: Option<&'a OtherChat>,
}

pub(crate) struct NotKept;

pub(crate) enum Heard {
    Status(Option<Work>),
    Chats,
    OtherChats,
    Workspaces,
    Conversation(Reader, ConversationId, Result<Change, Cause>),
    Suggestion(Viewer, ConversationId, Option<String>),
    Todos(Reader, Todos),
    Request(RequestChange),
    NewDevices(NewDeviceChange),
}

impl Hosts {
    pub fn shown(&self) -> Vec<Host> {
        self.kept.iter().map(Kept::shown).collect()
    }

    pub fn note_lost(&mut self, now: Timestamp) {
        for host in &mut self.kept {
            let is_reached = host.is_reached();
            if replace(&mut host.was_reached, is_reached) && !is_reached {
                host.last_connected = Some(now);
            }
        }
    }

    pub fn note_closing(&mut self, now: Timestamp) {
        for host in &mut self.kept {
            if host.is_reached() {
                host.last_connected = Some(now);
            }
        }
    }

    pub fn has(&self, host: &HostId) -> bool {
        self.host(host).is_some()
    }

    pub fn add(&mut self, host: Host) -> Work {
        let Host {
            id,
            name,
            icon,
            connections,
            service,
            notifications,
            last_connected,
            backup_declined,
            told_service_news,
            notes_allowed,
            ..
        } = host;
        let method = connections.current().clone();
        let asked_about = vec![method.id.clone()];
        let to_watch = Watched {
            id: id.clone(),
            method,
            service: service.clone(),
            reading: Vec::new(),
        };
        let (watching, work) =
            self.watch(to_watch, Waiting::First, Duration::ZERO, Asking::IfNeeded);
        self.kept.push(Kept {
            id,
            name,
            icon,
            connections,
            backup: Backup::default(),
            service,
            notifications,
            chats: None,
            workspaces: None,
            workspaces_trouble: None,
            agents: Vec::new(),
            others: OtherChats::default(),
            abilities: None,
            read_only: false,
            last_connected,
            asks_about_backup: false,
            backup_declined,
            told_service_news,
            notes_allowed,
            undo: Undo::default(),
            was_reached: false,
            reading: Vec::new(),
            reload: None,
            not_reloaded: None,
            read_at: None,
            errands: Hold::new(),
            batch: 0,
            asked_about,
            stage: Stage::Watched(watching),
        });
        work
    }

    pub fn known_as(&self, service: &HostServiceId) -> Option<&HostId> {
        let mut hosts = self.kept.iter();
        let host = hosts
            .find(|host| host.watching().is_some() && host.service.as_ref() == Some(service))?;
        Some(&host.id)
    }

    pub fn add_method(&mut self, host: &HostId, method: ConnectionMethod) -> Result<(), NotKept> {
        let host = self.host_mut(host).ok_or(NotKept)?;
        host.watching().ok_or(NotKept)?;
        let is_second = !host.connections.has_others();
        host.connections.add(method);
        host.asks_about_backup |= is_second && !host.backup_declined;
        Ok(())
    }

    pub fn note_relay(&mut self, key: &SignInKey, relay: String) {
        if let Some(host) = self.host_mut(&key.host) {
            host.connections.leads_through(&key.connection, relay);
        }
    }

    pub fn decline_backup(&mut self, host: &HostId) {
        if let Some(host) = self.host_mut(host) {
            host.asks_about_backup = false;
            host.backup_declined = true;
        }
    }

    pub fn allow_notes(&mut self, host: &HostId) {
        if let Some(host) = self.host_mut(host).filter(|host| !host.read_only) {
            host.notes_allowed = true;
        }
    }

    pub fn undo_notes(&mut self, host: &HostId) -> bool {
        let Some(host) = self.host_mut(host) else {
            return false;
        };
        let can_undo = matches!(
            host.notes(),
            Some(
                HostNotes::Changed { can_undo: true }
                    | HostNotes::NotUndone { can_undo: true }
                    | HostNotes::MayBeUndone { can_undo: true }
            )
        );
        if can_undo {
            host.undo = Undo::UnderWay;
        }
        can_undo
    }

    pub fn notes_undone(&mut self, host: &HostId, result: Result<(), Cause>) {
        if let Some(host) = self.host_mut(host) {
            host.notes_allowed &= result.is_err();
            host.undo = match result {
                Ok(()) => Undo::None,
                Err(Cause::OutcomeUnknown) => Undo::Unsure,
                Err(_) => Undo::Failed,
            };
        }
    }

    pub fn stop_undoing(&mut self, host: &HostId) {
        if let Some(host) = self.host_mut(host)
            && host.undo == Undo::UnderWay
        {
            host.undo = Undo::Unsure;
        }
    }

    pub fn note_rights(&self, host: &HostId) -> Option<NoteRights> {
        let host = self.host(host)?;
        let abilities = host.abilities.filter(|abilities| abilities.notes)?;
        Some(NoteRights {
            can_handle_all: abilities.note_actions,
            is_read_only: host.read_only,
            can_act: host.blocked(|abilities| abilities.notes).is_none(),
            needs_consent: !host.notes_allowed,
        })
    }

    pub fn rename(&mut self, host: &HostId, name: String) {
        if let Some(host) = self.host_mut(host) {
            host.name = name;
        }
    }

    pub fn choose_icon(&mut self, host: &HostId, icon: HostIcon) {
        if let Some(host) = self.host_mut(host) {
            host.icon = icon;
        }
    }

    pub fn is_kept_and_wants(&self, host: &HostId, kind: NotificationKind) -> bool {
        let host = self.host(host).filter(|host| host.watching().is_some());
        host.is_some_and(|host| {
            let is_too_old = kind.needs_newer_service() && host.service_is_too_old();
            host.notifications.wants(kind) && !is_too_old
        })
    }

    pub fn forget_told(&mut self, host: &HostId, is_over: impl Fn(&str) -> bool) {
        if let Some(host) = self.host_mut(host) {
            host.told_service_news.retain(|told| !is_over(told));
        }
    }

    pub fn is_first_told(&mut self, host: &HostId, news: String) -> bool {
        let Some(host) = self.host_mut(host) else {
            return false;
        };
        let is_new = !host.told_service_news.contains(&news);
        if is_new {
            host.told_service_news.push(news);
            let too_many = host.told_service_news.len().saturating_sub(NEWS_KEPT);
            host.told_service_news.drain(..too_many);
        }
        is_new
    }

    pub fn change_notifications(
        &mut self,
        host: &HostId,
        change: impl FnOnce(&mut HostNotifications),
    ) {
        if let Some(host) = self.host_mut(host) {
            change(&mut host.notifications);
        }
    }

    pub fn starts_over(&mut self, id: &HostId) {
        if let Some(host) = self.host_mut(id) {
            host.service = None;
        }
    }

    pub fn sign_in_again(&mut self, key: &SignInKey) -> Result<Option<Work>, NotKept> {
        let host = self.host_mut(&key.host).ok_or(NotKept)?;
        if matches!(host.stage, Stage::Leaving) || !host.connections.keep(&key.connection) {
            return Err(NotKept);
        }
        if matches!(host.stage, Stage::NotRemoved) {
            host.connections.switch_to(&key.connection);
            host.backup.start_over();
        }
        host.asked_about.clear();
        host.backup.forget_trouble(&key.connection);
        if host.key() != *key {
            return Ok(self.look_again(&key.host));
        }
        Ok(self.watch_again(&key.host, Waiting::First, |_| true))
    }

    pub fn try_again(&mut self, id: &HostId) -> Option<Work> {
        let host = self.host_mut(id)?;
        host.asked_about.clear();
        let is_troubled = host.status().is_trouble() && !host.is_paused();
        if is_troubled {
            host.backup.try_all_again();
        }
        self.watch_again(id, Waiting::Again, |_| is_troubled)
    }

    pub fn make_room(&mut self, key: &SignInKey) -> Room {
        let Some(host) = self.host_mut(&key.host) else {
            return Room::Apart;
        };
        if host.connections.current().kind != ConnectionKind::Relay {
            return Room::Apart;
        }
        let is_in_use = host.key() == *key;
        let Stage::Watched(watching) = &mut host.stage else {
            return Room::Apart;
        };
        match &watching.link {
            Link::SignedOut(_) => return Room::Apart,
            Link::Listing(connection, _)
            | Link::Ready(connection)
            | Link::Refused(connection, _) => {
                if let Some(connection) = connection.upgrade() {
                    return if is_in_use {
                        Room::Shared(connection)
                    } else {
                        Room::Apart
                    };
                }
            }
            Link::Waiting(_) | Link::Lost(..) => {}
        }
        watching.link = Link::Waiting(watching.link.status().waiting());
        watching.hang_up();
        watching.is_paused = true;
        Room::Paused
    }

    pub fn take_up(&mut self, id: &HostId) -> Option<Work> {
        let host = self.host(id)?;
        let is_paused = host.is_paused();
        let waiting = host.status().waiting();
        self.watch_again(id, waiting, |_| is_paused)
    }

    pub fn next_reload(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }

    pub fn reload(&mut self, id: &HostId) -> Vec<Work> {
        let number = self.next_reload();
        let Some(host) = self.host_mut(id) else {
            return Vec::new();
        };
        if host.watching().is_none() || host.reload.is_some() {
            return Vec::new();
        }
        host.reload = Some(Reload::new(number));
        let work = if host.is_reached() {
            host.ask(ToRead::ListAgain);
            None
        } else {
            self.try_again(id)
        };
        let is_slow = Work::ReloadTakesLong(Reloads::Host(id.clone()), number);
        work.into_iter().chain([is_slow]).collect()
    }

    pub fn reload_takes_long(&mut self, id: &HostId, number: u64) {
        let reload = self.host_mut(id).and_then(|host| host.reload.as_mut());
        if let Some(reload) = reload {
            reload.takes_long(number);
        }
    }

    pub fn switch_back(&mut self, id: &HostId) -> Option<Work> {
        let host = self.host_mut(id)?;
        host.watching()?;
        host.asked_about.clear();
        let was = host.key();
        host.backup.go_back(&host.connections);
        let has_moved = host.key() != was;
        self.watch_again(id, Waiting::First, |_| has_moved)
    }

    pub fn resume(&mut self, key: &SignInKey) -> Option<Work> {
        let host = self.host_mut(&key.host)?;
        host.backup.forget_trouble(&key.connection);
        self.look_again(&key.host)
    }

    pub fn look_again(&mut self, id: &HostId) -> Option<Work> {
        let host = self.host_mut(id)?;
        host.asked_about.clear();
        let is_stuck = host.connections.tries_others()
            && host
                .watching()
                .is_some_and(|watching| watching.link.connection().is_none());
        if is_stuck {
            host.backup.begin(&host.connections);
        }
        self.watch_again(id, Waiting::Again, |_| is_stuck)
    }

    pub fn remove(&mut self, id: &HostId) -> Option<Vec<Work>> {
        self.generation += 1;
        let batch = self.generation;
        let host = self.host_mut(id)?;
        if matches!(host.stage, Stage::Leaving) {
            return None;
        }
        host.stage = Stage::Leaving;
        host.reload = None;
        host.batch = batch;
        host.errands = Hold::new();
        let connections = host.connections.remove_all().into_iter();
        let work = connections.map(|connection| {
            let key = SignInKey {
                host: id.clone(),
                connection,
            };
            Work::Remove(key, Removing::Host)
        });
        Some(work.collect())
    }

    pub fn is_last_connection(&self, key: &SignInKey) -> bool {
        let host = self.host(&key.host);
        host.is_some_and(|host| host.connections.is_last(&key.connection))
    }

    pub fn connections(&self, host: &HostId) -> Option<&Connections> {
        let host = self.host(host)?;
        host.watching().map(|_| &host.connections)
    }

    pub fn change_connections(&mut self, id: &HostId, changed: Connections) -> Option<Work> {
        let host = self.host_mut(id)?;
        host.asked_about.clear();
        let was = host.key();
        let before = replace(&mut host.connections, changed);
        host.asks_about_backup &= !host.connections.tries_others();
        host.backup.fit(&before, &host.connections);
        let may_try_more =
            |connections: &Connections| (connections.tries_others(), connections.tries_relay());
        let tries_more = may_try_more(&host.connections) != may_try_more(&before);
        if host.key() != was {
            return self.watch_again(id, Waiting::First, |_| true);
        }
        if tries_more {
            return self.look_again(id);
        }
        None
    }

    pub fn removed(&mut self, key: &SignInKey, is_erased: bool) -> Option<Host> {
        let index = self.kept.iter().position(|kept| kept.id == key.host)?;
        let host = &mut self.kept[index];
        if !is_erased {
            host.connections.not_erased(&key.connection);
        } else if host.connections.erased(&key.connection) == Left::Nothing {
            return Some(self.kept.remove(index).shown());
        }
        host.asks_about_backup &= host.connections.has_others();
        if matches!(host.stage, Stage::Leaving) && !host.connections.is_removing() {
            host.stage = Stage::NotRemoved;
        }
        None
    }

    pub fn heard(
        &mut self,
        id: &HostId,
        generation: u64,
        (now, at): (Instant, Option<Timestamp>),
        news: News,
    ) -> Option<Heard> {
        let host = self.host_mut(id)?;
        let Stage::Watched(watching) = &mut host.stage else {
            return None;
        };
        if watching.generation != generation {
            return None;
        }
        let happened = match news {
            News::SignedOut(why) => {
                watching.link = Link::SignedOut(why);
                Some(Happened::Failed(watching.link.status()))
            }
            News::CredentialsRead => {
                watching.link = Link::Waiting(Waiting::Again);
                None
            }
            News::Reached {
                connection,
                greeting,
                service,
                pairing,
            } => {
                let is_unconfirmed =
                    host.backup.is_instead() && host.service.is_some() && service.is_none();
                if is_unconfirmed || is_another_host(host.service.as_ref(), service.as_ref()) {
                    let trouble = HostTrouble::IdentityChanged;
                    watching.hang_up();
                    watching.link = Link::Waiting(Waiting::After(trouble));
                    Some(Happened::Failed(HostStatus::Troubled(trouble)))
                } else {
                    if !host.backup.is_instead() {
                        host.service = service.or(host.service.take());
                    }
                    host.abilities = Some(greeting.abilities);
                    host.read_only = greeting.read_only;
                    watching.read_only = greeting.read_only;
                    watching.pairing = pairing;
                    watching.link = Link::Listing(connection, watching.link.waiting());
                    host.others.is_on_a_new_line();
                    Some(Happened::Connected)
                }
            }
            News::GreetedAgain(greeting, was_lost) => {
                if was_lost {
                    host.others.is_on_a_new_line();
                }
                host.abilities = Some(greeting.abilities);
                host.read_only = greeting.read_only;
                watching.read_only = greeting.read_only;
                None
            }
            News::Standing(standing) => {
                watching.link.stands(standing);
                if matches!(standing, Standing::Lost(_)) {
                    host.others.is_on_a_new_line();
                }
                match standing {
                    Standing::Lost(Some(trouble)) if trouble.is_a_limit() => {
                        Some(Happened::Failed(HostStatus::Troubled(trouble)))
                    }
                    Standing::Lost(_) => Some(Happened::Dropped),
                    Standing::Ready | Standing::Listing | Standing::Refused(_) => None,
                }
            }
            News::Ended(trouble) => {
                watching.link = Link::Waiting(Waiting::After(trouble));
                Some(Happened::Failed(HostStatus::Troubled(trouble)))
            }
            News::TakesLong => {
                let why = match watching.link.status() {
                    HostStatus::Troubled(trouble) => trouble,
                    _ => HostTrouble::Unknown,
                };
                let happened = Happened::TookLong(HostStatus::Troubled(why));
                let work = self.goes_on(id, happened, now)?;
                if let Some(host) = self.host_mut(id) {
                    host.may_end_reload(true);
                }
                return Some(Heard::Status(Some(work)));
            }
            News::Chats(mut chats) => {
                keep_last_messages(&mut chats, host.chats.as_deref().unwrap_or_default());
                host.chats = Some(chats);
                host.others.forget_missing(now);
                host.was_read(at);
                return Some(Heard::Chats);
            }
            News::OtherChats(listed) => {
                host.others.list(listed, now);
                return Some(Heard::OtherChats);
            }
            News::HostTooOldForSources => {
                host.others.cannot_be_listed();
                return Some(Heard::Status(None));
            }
            News::LastMessagesRead => {
                host.others.has_read_last();
                return Some(Heard::OtherChats);
            }
            News::Workspaces(update) => {
                match update {
                    Ok(workspaces) => {
                        host.agents = agents_in(&workspaces);
                        host.workspaces = Some(workspaces);
                        host.workspaces_trouble = None;
                    }
                    Err(cause) => host.workspaces_trouble = Some(cause),
                }
                return Some(Heard::Workspaces);
            }
            News::Conversation(followed, change) => {
                let is_wanted = host.reading.contains(&followed);
                let (reader, id) = followed;
                return is_wanted.then_some(Heard::Conversation(reader, id, change));
            }
            News::Todos(followed, todos) => {
                let is_wanted = host.reading.contains(&followed);
                return is_wanted.then_some(Heard::Todos(followed.0, todos));
            }
            News::Suggestion(followed, text) => {
                let is_wanted = host.reading.contains(&followed);
                let (Reader::Chat(viewer), id) = followed else {
                    return None;
                };
                return is_wanted.then_some(Heard::Suggestion(viewer, id, text));
            }
            News::Request(change) => return Some(Heard::Request(change)),
            News::NewDevices(change) => return Some(Heard::NewDevices(change)),
            News::ListedAgain(result) => {
                let reads_others = host.others.any_works();
                match (host.reload.take(), result) {
                    (_, Ok(())) => host.was_read(at),
                    (_, Err(Cause::Herdr(_))) if reads_others => host.was_read(at),
                    (Some(_), Err(_)) => host.was_not_reloaded(),
                    (None, Err(_)) => {}
                }
                return None;
            }
        };
        let work = happened.and_then(|happened| self.goes_on(id, happened, now));
        if let Some(host) = self.host_mut(id) {
            let (status, is_reached) = (host.status(), host.is_reached());
            host.backup
                .note_status(status, is_reached, &host.connections);
            host.may_end_reload(work.is_some());
        }
        Some(Heard::Status(work))
    }

    fn goes_on(&mut self, id: &HostId, happened: Happened, now: Instant) -> Option<Work> {
        let host = self.host_mut(id)?;
        let Next::Try { after } = host.backup.happened(happened, now, &host.connections) else {
            return None;
        };
        let waiting = match happened {
            Happened::Dropped => Waiting::Again,
            _ => host.status().waiting(),
        };
        self.watch_after(id, waiting, after)
    }

    pub fn chats(&self) -> impl Iterator<Item = (Host, &[relay::Chat], &[OtherChat])> {
        let kept = self.kept.iter();
        kept.map(|host| {
            let chats = host.chats.as_deref().unwrap_or_default();
            (host.shown(), chats, host.others.all())
        })
    }

    pub fn others(&self, host: &HostId) -> Option<&OtherChats> {
        self.host(host).map(|host| &host.others)
    }

    pub fn other(&self, key: &ChatKey) -> Option<&OtherChat> {
        self.others(key.host())?.chat(key)
    }

    pub fn said_elsewhere(&self, key: &ChatKey) -> Option<Said> {
        Some(self.others(key.host())?.said(self.other(key)?))
    }

    pub fn abilities_of(&self, key: &ChatKey) -> ChatAbilities {
        match key.source() {
            Some(_) => self
                .other(key)
                .map(|other| other.abilities)
                .unwrap_or_default(),
            None => ChatAbilities::IN_HERDR,
        }
    }

    pub fn every_chat(&self, host: &HostId) -> Vec<relay::Chat> {
        let others = self.others(host).into_iter().flat_map(OtherChats::all);
        let mut chats = self.every_agent(host);
        chats.extend(others.map(|other| other.chat.clone()));
        chats
    }

    pub fn shown_as(&self, id: &HostId) -> Option<Host> {
        self.host(id).map(Kept::shown)
    }

    pub fn every_agent(&self, host: &HostId) -> Vec<relay::Chat> {
        let listed = self.chats_of(host);
        let beside = self.host(host).map_or(&[][..], |host| &host.agents);
        let is_listed = |chat: &&relay::Chat| listed.iter().any(|kept| kept.id == chat.id);
        let beside = beside.iter().filter(|chat| !is_listed(chat));
        listed.iter().chain(beside).cloned().collect()
    }

    pub fn listed_in(&self, host: &HostId, pane: &relay::PaneId) -> Option<ChatKey> {
        let mut listed = self.chats_of(host).iter();
        let chat = listed.find(|chat| chat.id.pane() == *pane)?;
        Some(ChatKey::of(host, chat))
    }

    pub fn agent_in(&self, host: &HostId, pane: &relay::PaneId) -> Option<ChatKey> {
        self.listed_in(host, pane).or_else(|| {
            let agents = self.every_agent(host);
            let agent = agents.iter().find(|chat| chat.id.pane() == *pane)?;
            Some(ChatKey::beside(host, agent))
        })
    }

    pub fn workspaces(&self, host: &HostId) -> Option<&[relay::Workspace]> {
        self.host(host)?.workspaces.as_deref()
    }

    pub fn workspaces_trouble(&self, host: &HostId) -> Option<Cause> {
        self.host(host)?.workspaces_trouble
    }

    pub fn tab(&self, key: &ChatKey) -> Option<(&relay::Workspace, &relay::Tab)> {
        self.workspaces(key.host())?.iter().find_map(|workspace| {
            let mut tabs = workspace.tabs.iter();
            Some((workspace, tabs.find(|tab| key.is_tab(&tab.id))?))
        })
    }

    pub fn chats_of(&self, host: &HostId) -> &[relay::Chat] {
        let host = self.host(host);
        host.and_then(|host| host.chats.as_deref())
            .unwrap_or_default()
    }

    pub fn chat(&self, key: &ChatKey) -> Option<&relay::Chat> {
        self.host(key.host())?.chat(key)
    }

    pub fn conversation(&self, key: &ChatKey) -> Option<&relay::ConversationId> {
        self.chat(key)?.conversation.as_ref()
    }

    pub fn is_closed(&self, key: &ChatKey) -> bool {
        let host = self.host(key.host());
        host.is_some_and(|host| {
            if let Some(source) = key.source() {
                return host.others.trouble(source).is_none() && host.others.chat(key).is_none();
            }
            let is_known = !key.is_beside() || host.workspaces.is_some();
            host.chats.is_some() && is_known && host.chat(key).is_none()
        })
    }

    pub fn is_tab_closed(&self, key: &ChatKey) -> bool {
        if key.source().is_some() {
            return self.is_closed(key);
        }
        let is_known = self.host(key.host()).is_some_and(|host| {
            host.workspaces.is_some() || host.workspaces_trouble == Some(Cause::HostTooOld)
        });
        is_known && self.is_closed(key) && self.tab(key).is_none()
    }

    pub fn has_lost(&self, tab: &ChatKey) -> bool {
        let Some(host) = self.host(tab.host()).filter(|host| host.is_reached()) else {
            return false;
        };
        if let Some(source) = tab.source() {
            let mut others = host.others.all().iter();
            return others.any(|chat| chat.known.source.as_str() == source) && self.is_closed(tab);
        }
        let mut workspaces = host.workspaces.iter().flatten();
        let lists_tabs = workspaces.any(|workspace| !workspace.tabs.is_empty());
        let is_listed = host.workspaces_trouble.is_none() && lists_tabs;
        is_listed && self.is_closed(tab) && self.tab(tab).is_none()
    }

    pub fn is_reached(&self, id: &HostId) -> bool {
        self.host(id).is_some_and(Kept::is_reached)
    }

    pub fn is_connected(&self, id: &HostId) -> bool {
        let host = self.host(id);
        host.is_some_and(|host| host.status() == HostStatus::Connected)
    }

    pub fn is_only_refused(&self, id: &HostId) -> bool {
        let watching = self.host(id).and_then(Kept::watching);
        watching.is_some_and(|watching| matches!(watching.link, Link::Refused(..)))
    }

    pub fn presence(&self, id: &HostId) -> Presence {
        self.host(id).map_or(Presence::GivenUp, Kept::presence)
    }

    pub fn is_at(&self, key: &ChatKey, place: &ChatPlace) -> bool {
        let chat = self.chat(key);
        *key.host() == place.host && chat.is_some_and(|chat| chat.id == place.chat)
    }

    pub fn may_act(&self, key: &ChatKey) -> Result<Access<'_>, Blocked> {
        self.access(key, false)
    }

    pub fn cannot_force(&self, id: &HostId) -> Option<Blocked> {
        self.host(id)?.blocked(|abilities| abilities.force_quits)
    }

    pub fn may_change(&self, id: &HostId) -> Result<Arc<Connection>, Blocked> {
        let watching = self.host(id).and_then(Kept::watching);
        let watching = watching.ok_or(Blocked::Offline)?;
        if watching.read_only {
            return Err(Blocked::ReadOnly);
        }
        self.may_ask(id)
    }

    pub fn may_ask(&self, id: &HostId) -> Result<Arc<Connection>, Blocked> {
        let watching = self.host(id).and_then(Kept::watching);
        let ready = watching.ok_or(Blocked::Offline)?.link.ready()?;
        ready.upgrade().ok_or(Blocked::Offline)
    }

    pub fn reached(&self, id: &HostId) -> Option<Arc<Connection>> {
        let host = self.host(id).filter(|host| host.is_reached())?;
        host.watching()?.link.connection()?.upgrade()
    }

    pub fn reads(&self, chat: &ChatKey) -> Option<Arc<Connection>> {
        match chat.source() {
            Some(_) => self.reached(chat.host()),
            None => self.may_ask(chat.host()).ok(),
        }
    }

    pub fn knows_chats_like(&self, chat: &ChatKey) -> bool {
        let host = self.host(chat.host());
        host.is_some_and(|host| match chat.source() {
            Some(source) => host.others.knows_chats_of(source),
            None => host.chats.is_some(),
        })
    }

    pub fn signs(&self, id: &HostId) -> Option<Signs> {
        let host = self.host(id).filter(|host| host.is_reached())?;
        Some(Signs {
            batch: host.batch,
            herdr: host.herdr_trouble(),
            sources: host.others.states(),
        })
    }

    pub fn service(&self, id: &HostId) -> Option<HostServiceId> {
        self.host(id)?.service.clone()
    }

    pub fn may_tend(&self, id: &HostId) -> Result<Arc<Connection>, Blocked> {
        let connection = self.reached(id).ok_or(Blocked::Offline)?;
        if self.is_read_only(id) {
            return Err(Blocked::ReadOnly);
        }
        Ok(connection)
    }

    pub fn list_if_refused(&self, id: &HostId) {
        if let Some(host) = self.host(id)
            && let Some(watching) = host.watching()
            && matches!(watching.link, Link::Refused(..))
        {
            host.ask(ToRead::ListAgain);
        }
    }

    pub fn status_of(&self, id: &HostId) -> Option<HostStatus> {
        self.host(id).map(Kept::status)
    }

    pub fn lacks_herdr(&self, id: &HostId) -> bool {
        let trouble = self.host(id).and_then(Kept::herdr_trouble);
        trouble == Some(HostTrouble::HerdrMissing)
    }

    pub fn waits_for_the_list(&self, chat: &ChatKey) -> bool {
        let host = self.host(chat.host());
        host.is_some_and(|host| match chat.source() {
            Some(_) => host.is_reached() && host.others.waits_for_the_list(),
            None => {
                let link = host.watching().map(|watching| &watching.link);
                matches!(link, Some(Link::Listing(..)))
            }
        })
    }

    pub fn may_look(&self, key: &ChatKey) -> Result<Access<'_>, Blocked> {
        self.access(key, true)
    }

    fn access(&self, key: &ChatKey, only_looks: bool) -> Result<Access<'_>, Blocked> {
        let host = self.host(key.host()).ok_or(Blocked::Offline)?;
        let watching = host.watching().ok_or(Blocked::Offline)?;
        if let Some(source) = key.source() {
            let connection = self.reached(key.host()).ok_or(watching.link.blocked());
            if watching.read_only && !only_looks {
                return Err(Blocked::ReadOnly);
            }
            let connection = connection?;
            if host.others.waits_for_the_list() && !only_looks {
                return Err(Blocked::Offline);
            }
            if let Some(trouble) = host.others.trouble(source) {
                return Err(trouble.into());
            }
            let other = host.others.chat(key).ok_or(Blocked::ChatClosed)?;
            return Ok(Access {
                connection,
                chat: &other.chat,
                other: Some(other),
            });
        }
        let chat = host.chat(key).ok_or(Blocked::ChatClosed);
        if matches!(watching.link, Link::Ready(_)) {
            chat?;
        }
        if watching.read_only && !only_looks {
            return Err(Blocked::ReadOnly);
        }
        Ok(Access {
            connection: self.may_ask(key.host())?,
            chat: chat?,
            other: None,
        })
    }

    pub fn line(&self, host: &HostId) -> Line {
        let Some(watching) = self.host(host).and_then(Kept::watching) else {
            return Line::Down(Blocked::Offline);
        };
        match watching.link.connection() {
            Some(connection) => connection.upgrade().map_or(Line::Unsettled, Line::Up),
            None => Line::Down(watching.link.blocked()),
        }
    }

    pub fn pairing(&self, host: &HostId) -> Option<&PairingMark> {
        self.host(host)?.watching()?.pairing.as_ref()
    }

    pub fn is_over_relay(&self, host: &HostId) -> bool {
        let method = self.host(host).map(Kept::method_in_use);
        method.is_some_and(|method| method.kind == ConnectionKind::Relay)
    }

    pub fn is_read_only(&self, host: &HostId) -> bool {
        let watching = self.host(host).and_then(Kept::watching);
        watching.is_some_and(|watching| watching.read_only)
    }

    pub fn has_lost_line(&self, host: &HostId) -> bool {
        let watching = self.host(host).and_then(Kept::watching);
        watching.is_some_and(|watching| matches!(watching.link, Link::Lost(..)))
    }

    pub fn abilities(&self, host: &HostId) -> Option<Abilities> {
        self.host(host)?.abilities
    }

    pub fn read(&mut self, reader: &Reader, host: &HostId, wanted: Option<ConversationId>) {
        if let Some(host) = self.host_mut(host) {
            let wanted = wanted.map(|id| (reader.clone(), id));
            host.reading.retain(|(known, _)| known != reader);
            host.reading.extend(wanted);
            host.ask(ToRead::Read(host.reading.clone()));
        }
    }

    pub fn read_again(&self, reader: &Reader, host: &HostId) {
        if let Some(host) = self.host(host) {
            host.ask(ToRead::ReadAgain(reader.clone()));
        }
    }

    pub fn read_workspaces_again(&self, host: &HostId) {
        if let Some(host) = self.host(host) {
            host.ask(ToRead::WorkspacesAgain);
        }
    }

    pub fn read_last_messages(&mut self, host: &HostId) {
        if let Some(host) = self.host_mut(host)
            && host.others.starts_reading_last()
        {
            host.ask(ToRead::LastMessages);
        }
    }

    pub fn read_older(&self, reader: &Reader, host: &HostId) {
        if let Some(host) = self.host(host) {
            host.ask(ToRead::Older(reader.clone()));
        }
    }

    pub fn run(&self, host: &HostId, connection: Arc<Connection>, errand: Errand) -> Option<Work> {
        let host = self.host(host)?;
        host.watching()?;
        let errand = HostErrand {
            host: host.id.clone(),
            batch: host.batch,
            connection,
            errand,
        };
        Some(Work::Errand(Box::new(errand), host.errands.held()))
    }

    pub fn awaits(&self, host: &HostId, batch: u64) -> bool {
        self.host(host).is_some_and(|host| host.batch == batch)
    }

    fn watch_again(
        &mut self,
        id: &HostId,
        waiting: Waiting,
        may: impl FnOnce(&Kept) -> bool,
    ) -> Option<Work> {
        if !may(self.host(id)?) {
            return None;
        }
        self.watch_after(id, waiting, Duration::ZERO)
    }

    fn watch_after(&mut self, id: &HostId, waiting: Waiting, after: Duration) -> Option<Work> {
        let index = self.kept.iter().position(|kept| kept.id == *id)?;
        let host = &mut self.kept[index];
        let (id, reading) = (host.id.clone(), host.reading.clone());
        let method = host.method_in_use().clone();
        let service = host.service.clone();
        let asking = host.asking_about(&method.id);
        let to_watch = Watched {
            id,
            method,
            service,
            reading,
        };
        let (watching, work) = self.watch(to_watch, waiting, after, asking);
        self.kept[index].stage = Stage::Watched(watching);
        Some(work)
    }

    fn watch(
        &mut self,
        watched: Watched,
        waiting: Waiting,
        after: Duration,
        asking: Asking,
    ) -> (Watching, Work) {
        self.generation += 1;
        let (asks, asked) = unbounded_channel();
        let to_watch = ToWatch {
            key: SignInKey::of(&watched.id, &watched.method),
            method: watched.method,
            service: watched.service,
            generation: self.generation,
            after,
            asking,
            reading: watched.reading,
            asked,
        };
        let hold = Hold::new();
        let work = Work::Watch(to_watch, hold.held());
        let watching = Watching {
            generation: self.generation,
            is_paused: false,
            _stops_when_dropped: hold,
            asks,
            read_only: false,
            pairing: None,
            link: Link::Waiting(waiting),
        };
        (watching, work)
    }

    fn host(&self, id: &HostId) -> Option<&Kept> {
        self.kept.iter().find(|kept| kept.id == *id)
    }

    fn host_mut(&mut self, id: &HostId) -> Option<&mut Kept> {
        self.kept.iter_mut().find(|kept| kept.id == *id)
    }
}

fn agents_in(workspaces: &[relay::Workspace]) -> Vec<relay::Chat> {
    let agents = workspaces.iter().flat_map(|workspace| {
        let panes = workspace.tabs.iter().flat_map(|tab| &tab.panes);
        panes.filter_map(|pane| workspace.chat(&pane.id))
    });
    agents.collect()
}

impl Watching {
    fn hang_up(&mut self) {
        self.generation = 0;
        self._stops_when_dropped = Hold::new();
    }
}

impl HostStatus {
    fn waiting(self) -> Waiting {
        match self {
            Self::Troubled(trouble) => Waiting::After(trouble),
            _ => Waiting::Again,
        }
    }
}

impl Kept {
    fn key(&self) -> SignInKey {
        SignInKey::of(&self.id, self.method_in_use())
    }

    fn method_in_use(&self) -> &ConnectionMethod {
        let in_use = self.connections.get(self.backup.in_use(&self.connections));
        in_use.unwrap_or_else(|| self.connections.current())
    }

    fn asking_about(&mut self, connection: &ConnectionId) -> Asking {
        if self.asked_about.contains(connection) {
            return Asking::Never;
        }
        self.asked_about.push(connection.clone());
        Asking::IfNeeded
    }

    fn service_is_too_old(&self) -> bool {
        self.abilities.is_some_and(|it| !it.tells_updates)
    }

    fn version_gaps(&self) -> Vec<VersionGap> {
        let watching = self.watching().filter(|_| self.is_reached());
        let connection = watching.and_then(|watching| watching.link.connection()?.upgrade());
        connection.map_or_else(Vec::new, |connection| VersionGap::all(&connection))
    }

    fn shown(&self) -> Host {
        Host {
            id: self.id.clone(),
            name: self.name.clone(),
            icon: self.icon,
            status: self.status(),
            connections: self.connections.clone(),
            service: self.service.clone(),
            troubles: self.backup.troubles(),
            notifications: self.notifications.clone(),
            is_reached: self.is_reached(),
            read_only: self.read_only,
            last_connected: self.last_connected,
            asks_about_backup: self.asks_about_backup,
            backup_declined: self.backup_declined,
            told_service_news: self.told_service_news.clone(),
            notes: self.notes(),
            notes_allowed: self.notes_allowed,
            reloading: self.reload.map(Reload::shown),
            not_reloaded: self.not_reloaded,
            tabs_blocked: self.blocked(|abilities| abilities.changes_tabs),
            workspaces_blocked: self
                .blocked(|abilities| abilities.changes_workspaces)
                .or(self.workspaces.is_none().then_some(Blocked::ChatClosed)),
            lets_devices_in: self.abilities.is_none_or(|it| it.lets_devices_in),
            service_is_too_old: self.service_is_too_old(),
            version_gaps: self.version_gaps(),
            reads_usage: self.abilities.is_none_or(|it| it.reads_usage),
            reads_usage_elsewhere: self.abilities.is_some_and(|it| it.reads_usage_elsewhere),
            instead: self.instead().cloned(),
            chats_known: self.chats.is_some(),
            other_chats_known: self.others.were_listed(),
            herdr_trouble: self.herdr_trouble(),
            has_other_sources: self.others.are_set_up(),
            knows_other_tools: false,
        }
    }

    fn blocked(&self, is_able: fn(Abilities) -> bool) -> Option<Blocked> {
        let Some(watching) = self.watching() else {
            return Some(Blocked::Offline);
        };
        if watching.read_only {
            return Some(Blocked::ReadOnly);
        }
        if self.abilities.is_some_and(|it| !is_able(it)) {
            return Some(Blocked::HostTooOld);
        }
        watching.link.ready().err()
    }

    fn notes(&self) -> Option<HostNotes> {
        if !self.notes_allowed {
            return None;
        }
        let can_undo = self.blocked(|abilities| abilities.notes).is_none();
        Some(match self.undo {
            Undo::None => HostNotes::Changed { can_undo },
            Undo::UnderWay => HostNotes::Undoing,
            Undo::Failed => HostNotes::NotUndone { can_undo },
            Undo::Unsure => HostNotes::MayBeUndone { can_undo },
        })
    }

    fn instead(&self) -> Option<&ConnectionId> {
        let connected = self.watching()?.link.connection().is_some();
        let is_instead = connected && self.backup.is_instead();
        is_instead.then(|| self.backup.in_use(&self.connections))
    }

    fn may_end_reload(&mut self, tries_more: bool) {
        let status = self.status();
        let is_settled = status == HostStatus::Connected || status.is_trouble();
        let has_failed = |method: &ConnectionMethod| self.backup.has_failed(&method.id);
        let all_failed = self.connections.candidates().all(has_failed);
        if !all_failed && (!is_settled || tries_more) {
            return;
        }
        let was_reloading = self.reload.take().is_some();
        if status == HostStatus::Connected {
            self.not_reloaded = None;
        } else if was_reloading {
            self.was_not_reloaded();
        }
    }

    fn was_read(&mut self, at: Option<Timestamp>) {
        self.read_at = at.or(self.read_at);
        self.not_reloaded = None;
    }

    fn was_not_reloaded(&mut self) {
        self.not_reloaded = Some(NotReloaded {
            read_at: self.read_at,
        });
    }

    fn is_reached(&self) -> bool {
        let link = self.watching().map(|watching| &watching.link);
        link.is_some_and(|link| link.connection().is_some() && !matches!(link, Link::Lost(..)))
    }

    fn status(&self) -> HostStatus {
        match &self.stage {
            Stage::Watched(_) if self.herdr_trouble().is_some() && self.others.any_works() => {
                HostStatus::Connected
            }
            Stage::Watched(watching) => watching.link.status(),
            Stage::Leaving => HostStatus::Removing,
            Stage::NotRemoved => HostStatus::NotRemoved,
        }
    }

    fn herdr_trouble(&self) -> Option<HostTrouble> {
        match self.watching()?.link {
            Link::Refused(_, trouble) if Blocked::from(trouble) == Blocked::Herdr => Some(trouble),
            _ => None,
        }
    }

    fn presence(&self) -> Presence {
        let Some(watching) = self.watching() else {
            return Presence::GivenUp;
        };
        let status = self.status();
        if status == HostStatus::Connected {
            Presence::Here
        } else if matches!(watching.link, Link::Refused(..)) || backup::still_answers(status) {
            Presence::Answers
        } else if self.backup.needs_fixing(status, &self.connections) {
            Presence::GivenUp
        } else {
            Presence::Away
        }
    }

    fn is_paused(&self) -> bool {
        let watching = self.watching();
        watching.is_some_and(|watching| watching.is_paused)
    }

    fn watching(&self) -> Option<&Watching> {
        match &self.stage {
            Stage::Watched(watching) => Some(watching),
            Stage::Leaving | Stage::NotRemoved => None,
        }
    }

    fn chat(&self, key: &ChatKey) -> Option<&relay::Chat> {
        if key.source().is_some() {
            return self.others.chat(key).map(|other| &other.chat);
        }
        let beside = self.agents.iter().filter(|_| key.is_beside());
        let mut chats = self.chats.iter().flatten().chain(beside);
        chats.find(|chat| key.names(chat))
    }

    fn ask(&self, asked: ToRead) {
        if let Some(watching) = self.watching() {
            watching.asks.send(asked).ok();
        }
    }
}

impl Link {
    fn status(&self) -> HostStatus {
        match self {
            Self::Waiting(waiting) | Self::Listing(_, waiting) => match *waiting {
                Waiting::First => HostStatus::Connecting,
                Waiting::Again => HostStatus::Reconnecting,
                Waiting::After(trouble) => HostStatus::Troubled(trouble),
            },
            Self::Lost(_, trouble) => {
                trouble.map_or(HostStatus::Reconnecting, HostStatus::Troubled)
            }
            Self::SignedOut(SignedOut::Missing) => HostStatus::CredentialsMissing,
            Self::SignedOut(SignedOut::Unreadable) => HostStatus::CredentialsUnreadable,
            Self::Ready(_) => HostStatus::Connected,
            Self::Refused(_, trouble) => HostStatus::Troubled(*trouble),
        }
    }

    fn waiting(&self) -> Waiting {
        match self {
            Self::Waiting(waiting) | Self::Listing(_, waiting) => *waiting,
            Self::Lost(_, Some(trouble)) | Self::Refused(_, trouble) => Waiting::After(*trouble),
            Self::Lost(_, None) | Self::Ready(_) | Self::SignedOut(_) => Waiting::Again,
        }
    }

    fn connection(&self) -> Option<&Weak<Connection>> {
        match self {
            Self::Listing(connection, _)
            | Self::Ready(connection)
            | Self::Lost(connection, _)
            | Self::Refused(connection, _) => Some(connection),
            Self::Waiting(_) | Self::SignedOut(_) => None,
        }
    }

    fn ready(&self) -> Result<&Weak<Connection>, Blocked> {
        match self {
            Self::Ready(connection) => Ok(connection),
            _ => Err(self.blocked()),
        }
    }

    fn blocked(&self) -> Blocked {
        match self.status() {
            HostStatus::Troubled(trouble) => trouble.into(),
            _ => Blocked::Offline,
        }
    }

    fn stands(&mut self, standing: Standing) {
        if let Some(connection) = self.connection().cloned() {
            *self = match standing {
                Standing::Ready => Self::Ready(connection),
                Standing::Listing => Self::Listing(connection, self.waiting()),
                Standing::Lost(trouble) => Self::Lost(connection, trouble),
                Standing::Refused(trouble) => Self::Refused(connection, trouble),
            };
        }
    }
}

impl From<HostTrouble> for Blocked {
    fn from(trouble: HostTrouble) -> Self {
        match trouble {
            HostTrouble::TooOld => Self::HostTooOld,
            HostTrouble::HerdrMissing | HostTrouble::HerdrStopped | HostTrouble::HerdrFailed => {
                Self::Herdr
            }
            HostTrouble::Offline
            | HostTrouble::Unreachable
            | HostTrouble::NotTrusted
            | HostTrouble::RelayUnreachable
            | HostTrouble::RelayBusy
            | HostTrouble::TooManyDevices
            | HostTrouble::Busy
            | HostTrouble::NotInstalled
            | HostTrouble::NotRunning
            | HostTrouble::Ssh(_)
            | HostTrouble::Removed
            | HostTrouble::DifferentHost
            | HostTrouble::IdentityChanged
            | HostTrouble::Unknown => Self::Offline,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConnectionKind;
    use crate::runner::Held;
    use crate::watch::Greeting;

    fn with_a_host() -> (Hosts, HostId, Held) {
        let mut hosts = Hosts::default();
        let id = HostId::new();
        let work = hosts.add(studio(&id));
        (hosts, id, watched(Some(work)))
    }

    fn studio(id: &HostId) -> Host {
        let relay = ConnectionMethod::first_of(id, ConnectionKind::Relay, None);
        let connections = Connections::only(relay);
        Host::new(id.clone(), "Studio Mac".into(), connections)
    }

    fn watched(work: Option<Work>) -> Held {
        match work {
            Some(Work::Watch(_, held)) => held,
            _ => panic!("要監看主機"),
        }
    }

    #[test]
    fn a_host_is_watched_by_one_at_a_time() {
        let (mut hosts, id, first) = with_a_host();
        let key = hosts.kept[0].key();
        assert!(!first.is_let_go());
        let second = watched(hosts.sign_in_again(&key).ok().flatten());
        assert!(first.is_let_go());
        assert!(!second.is_let_go());
        assert!(hosts.try_again(&id).is_none());
        assert!(!second.is_let_go());
    }

    #[test]
    fn a_host_is_removed_once_and_nothing_is_done_for_it_meanwhile() {
        let (mut hosts, id, watching) = with_a_host();
        let key = hosts.kept[0].key();
        let errands = hosts.kept[0].errands.held();
        assert!(
            matches!(hosts.remove(&id).as_deref(), Some([Work::Remove(key, _)]) if key.host == id)
        );
        assert!(watching.is_let_go());
        assert!(errands.is_let_go());
        assert!(hosts.remove(&id).is_none());
        assert!(hosts.sign_in_again(&key).is_err());
        assert!(hosts.try_again(&id).is_none());
    }

    #[test]
    fn which_host_service_answered_is_learned_and_never_forgotten() {
        let (mut hosts, id, _watching) = with_a_host();
        let mut reaches = |service: Option<&str>| {
            let news = News::Reached {
                connection: Weak::new(),
                greeting: Greeting {
                    read_only: false,
                    abilities: Abilities::default(),
                },
                service: service.map(|service| HostServiceId::new(service.into())),
                pairing: None,
            };
            assert!(hosts.heard(&id, 1, (Instant::now(), None), news).is_some());
            hosts.shown()[0].service.clone()
        };
        assert_eq!(reaches(None), None);
        let first = Some(HostServiceId::new("first".into()));
        assert_eq!(reaches(Some("first")), first);
        assert_eq!(reaches(None), first);
        assert_eq!(reaches(Some("another")), first);
    }
}
