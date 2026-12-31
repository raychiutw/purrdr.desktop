use std::cmp::max;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::{Chat, ChatKey, HostId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FirstSeen {
    host: HostId,
    at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ChatTime {
    chat: ChatKey,
    at: Timestamp,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Unread {
    #[serde(rename = "hosts_first_seen")]
    pub first_seen: Vec<FirstSeen>,
    #[serde(rename = "chats_read_until")]
    pub read_until: Vec<ChatTime>,
    #[serde(rename = "chats_last_open")]
    pub last_open: Vec<ChatTime>,
    #[serde(rename = "chats_marked_unread")]
    pub marked: Vec<ChatKey>,
}

impl Unread {
    pub fn see_host(&mut self, host: &HostId, at: Timestamp) {
        self.see(host, None, at);
    }

    pub fn see_source(&mut self, host: &HostId, source: &str, at: Timestamp) {
        self.see(host, Some(source), at);
    }

    fn see(&mut self, host: &HostId, source: Option<&str>, at: Timestamp) {
        if self.first_seen(host, source).is_none() {
            self.first_seen.push(FirstSeen {
                host: host.clone(),
                at,
                source: source.map(str::to_owned),
            });
        }
    }

    fn first_seen(&self, host: &HostId, source: Option<&str>) -> Option<Timestamp> {
        let mut seen = self.first_seen.iter();
        let seen = seen.find(|seen| seen.host == *host && seen.source.as_deref() == source)?;
        Some(seen.at)
    }

    pub fn read(&mut self, chat: &ChatKey, until: Timestamp) {
        let mut chats = self.read_until.iter_mut();
        match chats.find(|read| read.chat == *chat) {
            Some(read) => read.at = max(read.at, until),
            None => self.read_until.push(ChatTime {
                chat: chat.clone(),
                at: until,
            }),
        }
    }

    pub fn was_open(&mut self, chat: &ChatKey, now: Timestamp) {
        let at = self.read_until(chat).map_or(now, |read| max(read, now));
        self.last_open.retain(|open| open.chat != *chat);
        let chat = chat.clone();
        self.last_open.push(ChatTime { chat, at });
    }

    pub fn away_from(&self, chat: &ChatKey) -> Option<Timestamp> {
        let open = self.last_open.iter().find(|open| open.chat == *chat)?;
        Some(open.at)
    }

    pub fn mark(&mut self, chat: ChatKey) {
        if !self.marked.contains(&chat) {
            self.marked.push(chat);
        }
    }

    pub fn unmark(&mut self, chat: &ChatKey) {
        self.marked.retain(|marked| marked != chat);
    }

    pub fn is_unread(&self, chat: &Chat) -> bool {
        self.marked.contains(&chat.key) || self.has_new_reply(chat)
    }

    pub fn has_new_reply(&self, chat: &Chat) -> bool {
        let is_new = |at| self.read_until(&chat.key).is_some_and(|read| at > read);
        chat.last_reply.is_some_and(is_new)
    }

    pub fn forget(&mut self, host: &HostId) {
        self.first_seen.retain(|seen| seen.host != *host);
        self.read_until.retain(|read| read.chat.host() != host);
        self.last_open.retain(|open| open.chat.host() != host);
        self.marked.retain(|chat| chat.host() != host);
    }

    fn read_until(&self, chat: &ChatKey) -> Option<Timestamp> {
        let read = self.read_until.iter().find(|read| read.chat == *chat);
        read.map(|read| read.at)
            .or_else(|| self.first_seen(chat.host(), chat.source()))
    }
}
