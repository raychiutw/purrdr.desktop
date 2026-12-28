use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use purrdr_relay_client as relay;

use crate::host_book::Hosts;
use crate::requests::{ChatPlace, Need, Requests, Waits};
use crate::{Chat, ChatKey, ChatStatus, HostId, Language, State, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationKind {
    NeedsYou,
    Done,
}

impl NotificationKind {
    pub const ALL: [Self; 2] = [Self::NeedsYou, Self::Done];
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostNotifications {
    #[serde(rename = "on")]
    is_on: bool,
    needs_you: bool,
    done: bool,
}

impl Default for HostNotifications {
    fn default() -> Self {
        Self {
            is_on: true,
            needs_you: true,
            done: false,
        }
    }
}

impl HostNotifications {
    pub fn is_on(&self) -> bool {
        self.is_on
    }

    pub fn chooses(&self, kind: NotificationKind) -> bool {
        match kind {
            NotificationKind::NeedsYou => self.needs_you,
            NotificationKind::Done => self.done,
        }
    }

    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) fn wants(&self, kind: NotificationKind) -> bool {
        self.is_on && self.chooses(kind)
    }

    pub(crate) fn turn(&mut self, is_on: bool) {
        self.is_on = is_on;
    }

    pub(crate) fn choose(&mut self, kind: NotificationKind, is_chosen: bool) {
        *match kind {
            NotificationKind::NeedsYou => &mut self.needs_you,
            NotificationKind::Done => &mut self.done,
        } = is_chosen;
    }
}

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotificationPermission {
    #[default]
    NotBlocked,
    Blocked,
    Unknown,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Notification {
    pub tag: NotificationTag,
    pub kind: NotificationKind,
    pub number: u64,
    pub title: String,
    pub body: String,
}

impl fmt::Debug for Notification {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Notification")
            .field("tag", &self.tag)
            .field("kind", &self.kind)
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
    known_before_break: HashSet<ChatPlace>,
    at_work: HashSet<ChatPlace>,
    told: Vec<Notification>,
}

impl Notifications {
    pub fn told(&self) -> &[Notification] {
        &self.told
    }

    pub fn starts_with_requests(&mut self, host: &HostId, requests: &Requests) {
        if self.with_requests.insert(host.clone()) {
            self.knows(requests, |waits| {
                waits.place.host == *host && waits.need != Need::Unexplained
            });
        }
    }

    pub fn line_broke(&mut self, host: &HostId) {
        let known = self.known.iter();
        let unexplained = known
            .filter(|(place, need)| place.host == *host && *need == Need::Unexplained)
            .map(|(place, _)| place.clone());
        self.known_before_break.extend(unexplained);
    }

    pub fn starts_with_chats(&mut self, host: &HostId, requests: &Requests) {
        if self.with_chats.insert(host.clone()) {
            self.knows(requests, |waits| {
                waits.place.host == *host && waits.need == Need::Unexplained
            });
        }
    }

    pub fn unmuted(&mut self, chat: &ChatKey, hosts: &Hosts, requests: &Requests) {
        self.knows(requests, |waits| {
            !waits.follows_answer && hosts.is_at(chat, &waits.place)
        });
    }

    fn knows(&mut self, requests: &Requests, which: impl Fn(&Waits) -> bool) {
        let waiting = requests.waits().filter(which);
        self.known
            .extend(waiting.map(|waits| (waits.place, waits.need)));
    }

    pub fn take_back(&mut self, chat: &ChatKey) {
        let tag = NotificationTag::of(chat);
        self.told.retain(|told| told.tag != tag);
    }

    pub fn keep(&mut self, hosts: &Hosts, requests: &Requests, state: &State) {
        let waiting: Vec<_> = requests.waits().collect();
        let still_waits = |chat: &ChatKey| {
            let waits_there = |waits: &Waits| waits.is_current && hosts.is_at(chat, &waits.place);
            waiting.iter().any(waits_there)
        };
        let may_tell = |chat: &ChatKey, kind| {
            state.notifies
                && hosts.is_kept_and_wants(chat.host(), kind)
                && !state.is_muted(chat)
                && !state.is_looked_at(chat)
        };
        self.told.retain(|told| {
            told.tag.chat().is_some_and(|chat| {
                let is_current = match told.kind {
                    NotificationKind::NeedsYou => still_waits(&chat),
                    NotificationKind::Done => may_still_be_done(hosts, &chat),
                };
                is_current && may_tell(&chat, told.kind)
            })
        });
        let known = std::mem::take(&mut self.known);
        for waits in waiting {
            let place = &waits.place;
            let is_sure = waits.is_current && waits.is_up_to_date;
            let is_heard = is_sure && hosts.is_connected(&place.host);
            let chat = state.chats().iter();
            let chat = chat
                .filter(|_| is_heard)
                .find(|chat| hosts.is_at(&chat.key, place));
            let same_wait = (waits.place.clone(), Need::Unexplained);
            let is_same_wait =
                known.contains(&same_wait) && !self.known_before_break.contains(place);
            let waits = (waits.place, waits.need);
            let was_known = known.contains(&waits) || is_same_wait;
            if was_known || chat.is_some() {
                self.known.insert(waits);
            }
            if let Some(chat) = chat
                && !was_known
                && may_tell(&chat.key, NotificationKind::NeedsYou)
            {
                self.tell(chat, NotificationKind::NeedsYou, state.language);
            }
        }
        let known = &self.known;
        self.known_before_break
            .retain(|place| known.contains(&(place.clone(), Need::Unexplained)));
        for chat in self.take_finished(hosts, state) {
            if may_tell(&chat.key, NotificationKind::Done) {
                self.tell(chat, NotificationKind::Done, state.language);
            }
        }
    }

    fn take_finished<'a>(&mut self, hosts: &Hosts, state: &'a State) -> Vec<&'a Chat> {
        let mut at_work = HashSet::new();
        let mut finished = Vec::new();
        for chat in state.chats() {
            let Some(on_host) = hosts.chat(&chat.key) else {
                continue;
            };
            let place = ChatPlace {
                host: chat.key.host().clone(),
                chat: on_host.id.clone(),
            };
            let was_at_work = self.at_work.contains(&place);
            let is_at_work = match on_host.status {
                relay::ChatStatus::Working | relay::ChatStatus::NeedsYou => true,
                relay::ChatStatus::Idle => false,
                relay::ChatStatus::Done if chat.status == ChatStatus::Done => {
                    finished.extend(was_at_work.then_some(chat));
                    false
                }
                relay::ChatStatus::Done | relay::ChatStatus::Unknown => was_at_work,
            };
            if is_at_work {
                at_work.insert(place);
            }
        }
        self.at_work = at_work;
        finished
    }

    fn tell(&mut self, chat: &Chat, kind: NotificationKind, language: Language) {
        self.last += 1;
        self.take_back(&chat.key);
        self.told.push(Notification {
            tag: NotificationTag::of(&chat.key),
            kind,
            number: self.last,
            title: chat.name.clone(),
            body: format!(
                "{} · {}\n{}",
                chat.host,
                chat.workspace,
                what_happened(kind, chat.agent.as_deref(), language)
            ),
        });
    }
}

fn may_still_be_done(hosts: &Hosts, chat: &ChatKey) -> bool {
    let status = hosts.chat(chat).map(|chat| chat.status);
    matches!(
        status,
        Some(relay::ChatStatus::Done | relay::ChatStatus::Unknown)
    )
}

fn what_happened(kind: NotificationKind, agent: Option<&str>, language: Language) -> String {
    let (named, unnamed) = match kind {
        NotificationKind::NeedsYou => (Text::NamedAgentNeedsYou, Text::SomeAgentNeedsYou),
        NotificationKind::Done => (Text::NamedAgentIsDone, Text::SomeAgentIsDone),
    };
    match agent {
        Some(agent) => named.in_language(language).replace("{name}", agent),
        None => unnamed.in_language(language).to_owned(),
    }
}
