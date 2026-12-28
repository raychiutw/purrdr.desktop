use std::collections::HashSet;
use std::fmt;

use crate::host_book::Hosts;
use crate::requests::{ChatPlace, Need, Requests, Waits};
use crate::{Chat, ChatKey, HostId, Language, State, Text};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NotificationTag(String);

impl NotificationTag {
    pub fn new(tag: &str) -> Self {
        Self(tag.to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn chat(&self) -> Option<ChatKey> {
        ChatKey::parse(&self.0)
    }

    fn of(chat: &ChatKey) -> Self {
        Self(chat.to_string())
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Notification {
    pub tag: NotificationTag,
    pub number: u64,
    pub title: String,
    pub body: String,
}

impl fmt::Debug for Notification {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Notification")
            .field("tag", &self.tag)
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
pub(crate) struct Notifications {
    last: u64,
    with_requests: HashSet<HostId>,
    with_chats: HashSet<HostId>,
    known: HashSet<(ChatPlace, Need)>,
    told: Vec<Notification>,
}

impl Notifications {
    pub fn told(&self) -> &[Notification] {
        &self.told
    }

    pub fn starts_with_requests(&mut self, host: &HostId, requests: &Requests) {
        if self.with_requests.insert(host.clone()) {
            self.knows(host, requests, |need| *need != Need::Unexplained);
        }
    }

    pub fn starts_with_chats(&mut self, host: &HostId, requests: &Requests) {
        if self.with_chats.insert(host.clone()) {
            self.knows(host, requests, |need| *need == Need::Unexplained);
        }
    }

    fn knows(&mut self, host: &HostId, requests: &Requests, which: impl Fn(&Need) -> bool) {
        let waiting = requests.waits();
        let waiting = waiting.filter(|waits| waits.place.host == *host && which(&waits.need));
        self.known
            .extend(waiting.map(|waits| (waits.place, waits.need)));
    }

    pub fn opened(&mut self, chat: &ChatKey) {
        let tag = NotificationTag::of(chat);
        self.told.retain(|told| told.tag != tag);
    }

    pub fn keep(&mut self, hosts: &Hosts, requests: &Requests, state: &State) {
        let waiting: Vec<_> = requests.waits().collect();
        let still_waits = |chat: &ChatKey| {
            let waits_there = |waits: &Waits| waits.is_settled && hosts.is_at(chat, &waits.place);
            waiting.iter().any(waits_there)
        };
        self.told.retain(|told| {
            let is_current = |chat: ChatKey| {
                let is_kept = hosts.connections(chat.host()).is_some();
                is_kept && still_waits(&chat) && !state.is_looked_at(&chat)
            };
            state.notifies && told.tag.chat().is_some_and(is_current)
        });
        let known = std::mem::take(&mut self.known);
        for waits in waiting {
            let place = &waits.place;
            let chat = state.chats().iter();
            let chat = chat
                .filter(|_| waits.is_settled && hosts.is_connected(&place.host))
                .find(|chat| hosts.is_at(&chat.key, place));
            let same_wait = (waits.place.clone(), Need::Unexplained);
            let waits = (waits.place, waits.need);
            let was_known = known.contains(&waits) || known.contains(&same_wait);
            if was_known || chat.is_some() {
                self.known.insert(waits);
            }
            if let Some(chat) = chat
                && !was_known
                && state.notifies
                && !state.is_looked_at(&chat.key)
            {
                self.tell(chat, state.language);
            }
        }
    }

    fn tell(&mut self, chat: &Chat, language: Language) {
        self.last += 1;
        let tag = NotificationTag::of(&chat.key);
        self.told.retain(|told| told.tag != tag);
        self.told.push(Notification {
            tag,
            number: self.last,
            title: chat.name.clone(),
            body: format!(
                "{} · {}\n{}",
                chat.host,
                chat.workspace,
                needs_you(chat.agent.as_deref(), language)
            ),
        });
    }
}

fn needs_you(agent: Option<&str>, language: Language) -> String {
    match agent {
        Some(agent) => Text::NamedAgentNeedsYou
            .in_language(language)
            .replace("{name}", agent),
        None => Text::SomeAgentNeedsYou.in_language(language).to_owned(),
    }
}
