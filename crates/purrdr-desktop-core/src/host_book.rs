use std::sync::{Arc, Weak};

use purrdr_relay_client as relay;
use relay::{Connection, ConversationId, RequestChange};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::cause::Cause;
use crate::chats::keep_last_messages;
use crate::conversation::Change;
use crate::requests::Abilities;
use crate::runner::{Errand, Hold, HostErrand, Work};
use crate::secrets::SecretStoreFailed;
use crate::services::StillOnHost;
use crate::watch::{News, SignedOut, Standing, ToRead, ToWatch};
use crate::{Blocked, ChatKey, Host, HostId, HostStatus, HostTrouble};

#[derive(Default)]
pub(crate) struct Hosts {
    kept: Vec<Kept>,
    generation: u64,
}

struct Kept {
    id: HostId,
    name: String,
    chats: Option<Vec<relay::Chat>>,
    abilities: Option<Abilities>,
    reading: Option<ConversationId>,
    errands: Hold,
    batch: u64,
    stage: Stage,
}

enum Stage {
    Watched(Watching),
    Leaving,
    NotRemoved,
}

struct Watching {
    generation: u64,
    _stops_when_dropped: Hold,
    asks: UnboundedSender<ToRead>,
    read_only: bool,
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
}

pub(crate) enum Heard {
    Status,
    Chats,
    Conversation(ConversationId, Result<Change, Cause>),
    Request(RequestChange),
}

impl Hosts {
    pub fn shown(&self) -> Vec<Host> {
        self.kept.iter().map(Kept::shown).collect()
    }

    pub fn has(&self, host: &HostId) -> bool {
        self.host(host).is_some()
    }

    pub fn add(&mut self, id: HostId, name: String) -> Work {
        let (watching, work) = self.watch(&id, None, Waiting::First);
        self.kept.push(Kept {
            id,
            name,
            chats: None,
            abilities: None,
            reading: None,
            errands: Hold::new(),
            batch: 0,
            stage: Stage::Watched(watching),
        });
        work
    }

    pub fn rename(&mut self, host: &HostId, name: String) {
        if let Some(host) = self.host_mut(host) {
            host.name = name;
        }
    }

    pub fn sign_in_again(&mut self, host: &HostId) -> Option<Work> {
        self.watch_again(host, Waiting::First, |host| {
            !matches!(host.stage, Stage::Leaving)
        })
    }

    pub fn try_again(&mut self, host: &HostId) -> Option<Work> {
        self.watch_again(host, Waiting::Again, |host| {
            matches!(
                host.status(),
                HostStatus::Troubled(_)
                    | HostStatus::CredentialsUnreadable
                    | HostStatus::CredentialsMissing
            )
        })
    }

    pub fn remove(&mut self, id: &HostId) -> Option<Work> {
        self.generation += 1;
        let batch = self.generation;
        let host = self.host_mut(id)?;
        if matches!(host.stage, Stage::Leaving) {
            return None;
        }
        host.stage = Stage::Leaving;
        host.batch = batch;
        host.errands = Hold::new();
        Some(Work::Remove(id.clone()))
    }

    pub fn removed(
        &mut self,
        id: &HostId,
        result: &Result<StillOnHost, SecretStoreFailed>,
    ) -> Option<Host> {
        let index = self.kept.iter().position(|kept| kept.id == *id)?;
        if result.is_err() {
            self.kept[index].stage = Stage::NotRemoved;
            return None;
        }
        Some(self.kept.remove(index).shown())
    }

    pub fn heard(&mut self, id: &HostId, generation: u64, news: News) -> Option<Heard> {
        let host = self.host_mut(id)?;
        let Stage::Watched(watching) = &mut host.stage else {
            return None;
        };
        if watching.generation != generation {
            return None;
        }
        match news {
            News::SignedOut(why) => watching.link = Link::SignedOut(why),
            News::Reached {
                connection,
                read_only,
                abilities,
            } => {
                host.abilities = Some(abilities);
                watching.read_only = read_only;
                watching.link = Link::Listing(connection, watching.link.waiting());
            }
            News::Standing(standing) => watching.link.stands(standing),
            News::Ended(trouble) => watching.link = Link::Waiting(Waiting::After(trouble)),
            News::Chats(mut chats) => {
                keep_last_messages(&mut chats, host.chats.as_deref().unwrap_or_default());
                host.chats = Some(chats);
                return Some(Heard::Chats);
            }
            News::Conversation(id, change) => {
                let is_wanted = host.reading.as_ref() == Some(&id);
                return is_wanted.then_some(Heard::Conversation(id, change));
            }
            News::Request(change) => return Some(Heard::Request(change)),
        }
        Some(Heard::Status)
    }

    pub fn chats(&self) -> impl Iterator<Item = (Host, &[relay::Chat])> {
        let kept = self.kept.iter();
        kept.map(|host| (host.shown(), host.chats.as_deref().unwrap_or_default()))
    }

    pub fn chats_of(&self, host: &HostId) -> &[relay::Chat] {
        let host = self.host(host);
        host.and_then(|host| host.chats.as_deref())
            .unwrap_or_default()
    }

    pub fn chat(&self, key: &ChatKey) -> Option<&relay::Chat> {
        self.host(key.host())?.chat(key)
    }

    pub fn may_act(&self, key: &ChatKey) -> Result<Access<'_>, Blocked> {
        self.access(key, false)
    }

    pub fn may_look(&self, key: &ChatKey) -> Result<Access<'_>, Blocked> {
        self.access(key, true)
    }

    fn access(&self, key: &ChatKey, only_looks: bool) -> Result<Access<'_>, Blocked> {
        let host = self.host(key.host()).ok_or(Blocked::Offline)?;
        let watching = host.watching().ok_or(Blocked::Offline)?;
        let chat = host.chat(key).ok_or(Blocked::ChatClosed);
        if matches!(watching.link, Link::Ready(_)) {
            chat?;
        }
        if watching.read_only && !only_looks {
            return Err(Blocked::ReadOnly);
        }
        let connection = watching.link.ready()?;
        Ok(Access {
            connection: connection.upgrade().ok_or(Blocked::Offline)?,
            chat: chat?,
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

    pub fn read(&mut self, host: &HostId, conversation: Option<ConversationId>) {
        if let Some(host) = self.host_mut(host) {
            host.reading.clone_from(&conversation);
            host.ask(ToRead::Read(conversation));
        }
    }

    pub fn read_again(&self, host: &HostId) {
        if let Some(host) = self.host(host) {
            host.ask(ToRead::ReadAgain);
        }
    }

    pub fn read_older(&self, host: &HostId) {
        if let Some(host) = self.host(host) {
            host.ask(ToRead::Older);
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
        let index = self.kept.iter().position(|kept| kept.id == *id)?;
        if !may(&self.kept[index]) {
            return None;
        }
        let reading = self.kept[index].reading.clone();
        let (watching, work) = self.watch(id, reading, waiting);
        self.kept[index].stage = Stage::Watched(watching);
        Some(work)
    }

    fn watch(
        &mut self,
        id: &HostId,
        reading: Option<ConversationId>,
        waiting: Waiting,
    ) -> (Watching, Work) {
        self.generation += 1;
        let (asks, asked) = unbounded_channel();
        let to_watch = ToWatch {
            host: id.clone(),
            generation: self.generation,
            reading,
            asked,
        };
        let hold = Hold::new();
        let work = Work::Watch(to_watch, hold.held());
        let watching = Watching {
            generation: self.generation,
            _stops_when_dropped: hold,
            asks,
            read_only: false,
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

impl Kept {
    fn shown(&self) -> Host {
        Host {
            id: self.id.clone(),
            name: self.name.clone(),
            status: self.status(),
            chats_known: self.chats.is_some(),
        }
    }

    fn status(&self) -> HostStatus {
        match &self.stage {
            Stage::Watched(watching) => watching.link.status(),
            Stage::Leaving => HostStatus::Removing,
            Stage::NotRemoved => HostStatus::NotRemoved,
        }
    }

    fn watching(&self) -> Option<&Watching> {
        match &self.stage {
            Stage::Watched(watching) => Some(watching),
            Stage::Leaving | Stage::NotRemoved => None,
        }
    }

    fn chat(&self, key: &ChatKey) -> Option<&relay::Chat> {
        self.chats.iter().flatten().find(|chat| key.names(chat))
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
            | HostTrouble::RelayUnreachable
            | HostTrouble::RelayBusy
            | HostTrouble::TooManyDevices
            | HostTrouble::Busy
            | HostTrouble::Removed
            | HostTrouble::DifferentHost
            | HostTrouble::Unknown => Self::Offline,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::Held;

    fn with_a_host() -> (Hosts, HostId, Held) {
        let mut hosts = Hosts::default();
        let id = HostId::new();
        let work = hosts.add(id.clone(), "Studio Mac".into());
        (hosts, id, watched(Some(work)))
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
        assert!(!first.is_let_go());
        let second = watched(hosts.sign_in_again(&id));
        assert!(first.is_let_go());
        assert!(!second.is_let_go());
        assert!(hosts.try_again(&id).is_none());
        assert!(!second.is_let_go());
    }

    #[test]
    fn a_host_is_removed_once_and_nothing_is_done_for_it_meanwhile() {
        let (mut hosts, id, watching) = with_a_host();
        let errands = hosts.kept[0].errands.held();
        assert!(matches!(hosts.remove(&id), Some(Work::Remove(host)) if host == id));
        assert!(watching.is_let_go());
        assert!(errands.is_let_go());
        assert!(hosts.remove(&id).is_none());
        assert!(hosts.sign_in_again(&id).is_none());
        assert!(hosts.try_again(&id).is_none());
    }
}
