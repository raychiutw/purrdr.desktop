use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime};
use std::{fmt, mem};

use jiff::ZonedDateTime;
use serde::{Deserialize, Serialize};

use purrdr_relay_client::{self as relay, UpdateFailure};

use crate::absences::{Absences, Lasting, Presence, ToCount};
use crate::host_book::Hosts;
use crate::message_start::safe_start;
use crate::new_devices::NewDevices;
use crate::relay_token::told_in_notification;
use crate::relays::TokenNews;
use crate::reminders::{Reminders, ToRemind, Waiting};
use crate::requests::{ChatPlace, Need, Requests, Waits};
use crate::runner::Work;
use crate::service_news::ServiceNews;
use crate::usage_news::UsageNews;
use crate::{Chat, ChatKey, ChatStatus, HostId, Language, State, Text};

const NEW_DEVICE: &str = "new-device:";
const NEW_SERVICE: &str = "new-service-version:";
const SERVICE_NOT_UPDATED: &str = "service-not-updated:";
const PLAN_USAGE: &str = "plan-usage:";
const EXPIRING_TOKEN: &str = "cloudflare-token:";
const TEST: &str = "test-notification";
const BETWEEN_SOUNDS: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationKind {
    NeedsYou,
    Done,
    HostOffline,
    StillWaiting,
    HostServiceUpdate,
}

impl NotificationKind {
    pub const ALL: [Self; 5] = [
        Self::NeedsYou,
        Self::Done,
        Self::HostOffline,
        Self::StillWaiting,
        Self::HostServiceUpdate,
    ];

    pub fn needs_newer_service(self) -> bool {
        matches!(self, Self::StillWaiting | Self::HostServiceUpdate)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostNotifications {
    #[serde(rename = "on")]
    is_on: bool,
    needs_you: bool,
    done: bool,
    offline: bool,
    still_waiting: bool,
    host_service_update: bool,
}

impl Default for HostNotifications {
    fn default() -> Self {
        Self {
            is_on: true,
            needs_you: true,
            done: false,
            offline: false,
            still_waiting: false,
            host_service_update: false,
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
            NotificationKind::HostOffline => self.offline,
            NotificationKind::StillWaiting => self.still_waiting,
            NotificationKind::HostServiceUpdate => self.host_service_update,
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
            NotificationKind::HostOffline => &mut self.offline,
            NotificationKind::StillWaiting => &mut self.still_waiting,
            NotificationKind::HostServiceUpdate => &mut self.host_service_update,
        } = is_chosen;
    }
}

pub(crate) enum Subject {
    Chat(ChatKey),
    Host(HostId),
    Service(HostId),
    Usage,
    Token(String),
    NewDevice,
    Test,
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

    pub(crate) fn subject(&self) -> Subject {
        if self.0 == TEST {
            Subject::Test
        } else if self.0.starts_with(NEW_DEVICE) {
            Subject::NewDevice
        } else if self.0.starts_with(PLAN_USAGE) {
            Subject::Usage
        } else if let Some(account) = self.after(EXPIRING_TOKEN) {
            Subject::Token(account.to_owned())
        } else if let Some(host) = self.after(NEW_SERVICE).or(self.after(SERVICE_NOT_UPDATED)) {
            Subject::Service(HostId::known(host))
        } else if let Some(chat) = ChatKey::parse(&self.0) {
            Subject::Chat(chat)
        } else {
            Subject::Host(HostId::known(&self.0))
        }
    }

    fn after(&self, start: &str) -> Option<&str> {
        self.0.strip_prefix(start)
    }

    fn about_usage(news: &UsageNews) -> Self {
        Self(format!("{PLAN_USAGE}{}:{}", news.limit(), news.threshold))
    }

    fn about_token(account: &str) -> Self {
        Self(format!("{EXPIRING_TOKEN}{account}"))
    }

    fn about_service(host: &HostId, news: &ServiceNews) -> Self {
        let start = match news {
            ServiceNews::NewVersion { .. } => NEW_SERVICE,
            ServiceNews::NotUpdated { .. } => SERVICE_NOT_UPDATED,
        };
        Self(format!("{start}{}", host.as_str()))
    }

    pub(crate) fn about_new_device(host: &HostId, asked_at: &str, number: u64) -> Self {
        Self(format!("{NEW_DEVICE}{}:{asked_at}:{number}", host.as_str()))
    }

    pub(crate) fn of(chat: &ChatKey) -> Self {
        Self(chat.to_string())
    }

    fn about(host: &HostId) -> Self {
        Self::new(host.as_str())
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
    pub has_sound: bool,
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

struct Coming {
    number: u64,
    chat: ChatKey,
    kind: NotificationKind,
    message_before: Option<relay::LastMessage>,
    waits_for_message: bool,
}

#[derive(Default)]
pub(crate) struct Notifications {
    last: u64,
    with_requests: HashSet<HostId>,
    with_chats: HashSet<HostId>,
    with_sources: HashSet<(HostId, String)>,
    known_before_source_left: HashMap<(HostId, String), HashSet<ChatPlace>>,
    known: HashSet<(ChatPlace, Need)>,
    known_before_break: HashSet<ChatPlace>,
    at_work: HashSet<ChatPlace>,
    known_devices: HashSet<NotificationTag>,
    absences: Absences,
    reminders: Reminders,
    coming: Vec<Coming>,
    told: Vec<Notification>,
    last_sound: Option<SystemTime>,
}

impl Notifications {
    pub fn told(&self) -> &[Notification] {
        &self.told
    }

    pub fn starts_with_requests(&mut self, host: &HostId, requests: &Requests) {
        if self.with_requests.insert(host.clone()) {
            self.knew(requests, |waits| waits.place.host == *host);
            self.knows(requests, |waits| {
                waits.place.host == *host && waits.need != Need::Unexplained
            });
        }
    }

    pub fn wait_counted(&mut self, counted: &ToRemind) {
        self.reminders.counted(counted);
    }

    pub fn test(&mut self, language: Language) {
        self.tell(
            NotificationTag::new(TEST),
            NotificationKind::Done,
            Text::TestNotification.in_language(language).to_owned(),
            Text::NotificationsWork.in_language(language).to_owned(),
        );
    }

    pub fn is_up_to_date(&mut self, host: &HostId) {
        self.reminders.is_up_to_date(host);
    }

    pub fn line_broke(&mut self, host: &HostId) {
        self.reminders.line_broke(host);
    }

    pub fn chats_lost(&mut self, host: &HostId) {
        let known = self.known.iter();
        let unexplained = known
            .filter(|(place, need)| place.host == *host && *need == Need::Unexplained)
            .map(|(place, _)| place.clone());
        self.known_before_break.extend(unexplained);
    }

    pub fn starts_with_chats(&mut self, host: &HostId, requests: &Requests) {
        if self.with_chats.insert(host.clone()) {
            self.knew(requests, |waits| waits.place.host == *host);
            self.knows(requests, |waits| {
                waits.place.host == *host && waits.need == Need::Unexplained
            });
        }
    }

    pub fn source_left(
        &mut self,
        host: &HostId,
        source: &str,
        chats: &HashSet<ChatPlace>,
        requests: &Requests,
    ) {
        let source = (host.clone(), source.to_owned());
        if !self.with_sources.contains(&source) {
            return;
        }
        self.known_before_source_left
            .entry(source)
            .or_insert_with(|| {
                let waiting = requests
                    .waits()
                    .filter(|waits| chats.contains(&waits.place));
                waiting.map(|waits| waits.place).collect()
            });
    }

    pub fn source_works(
        &mut self,
        host: &HostId,
        source: &str,
        chats: &HashSet<ChatPlace>,
        requests: &Requests,
    ) {
        let source = (host.clone(), source.to_owned());
        let known = self.known_before_source_left.remove(&source);
        let is_first = self.with_sources.insert(source);
        let known = match is_first {
            true => chats.clone(),
            false => known.unwrap_or_default(),
        };
        let was_known =
            |waits: &Waits| waits.need == Need::Unexplained && known.contains(&waits.place);
        if is_first {
            self.knew(requests, was_known);
        }
        self.knows(requests, was_known);
    }

    pub fn unmuted(&mut self, chat: &ChatKey, hosts: &Hosts, requests: &Requests) {
        self.knows(requests, |waits| {
            !waits.follows_answer && hosts.is_at(chat, &waits.place)
        });
    }

    fn knew(&mut self, requests: &Requests, which: impl Fn(&Waits) -> bool) {
        let mut waiting = Waiting::new();
        for waits in requests.waits().filter(which) {
            add(&mut waiting, &waits);
        }
        self.reminders.knew(waiting);
    }

    fn knows(&mut self, requests: &Requests, which: impl Fn(&Waits) -> bool) {
        let waiting = requests.waits().filter(which);
        self.known
            .extend(waiting.map(|waits| (waits.place, waits.need)));
    }

    pub fn take_back(&mut self, tag: &NotificationTag) {
        self.told.retain(|told| told.tag != *tag);
        self.coming
            .retain(|coming| NotificationTag::of(&coming.chat) != *tag);
    }

    pub fn follow(&mut self, hosts: &Hosts, state: &State) -> Vec<Work> {
        let mut works = Vec::new();
        for host in &state.hosts {
            match hosts.presence(&host.id) {
                Presence::Here => works.extend(self.absences.came_back(&host.id)),
                Presence::Away => {
                    if let Some(counting) = self.absences.went_away(&host.id) {
                        self.take_back(&NotificationTag::about(&host.id));
                        works.push(counting);
                    }
                }
                Presence::Answers => {
                    self.absences.answered(&host.id);
                    self.take_back(&NotificationTag::about(&host.id));
                }
                Presence::GivenUp => {
                    self.absences.gave_up(&host.id);
                    self.take_back(&NotificationTag::about(&host.id));
                }
            }
        }
        works
    }

    pub fn counted(&mut self, counted: &ToCount, hosts: &Hosts, state: &State) {
        let host = &counted.host;
        let lasting = self.absences.counted(counted);
        let Some(lasting) = lasting.filter(|_| may_tell_about(host, hosts, state)) else {
            return;
        };
        let told = match lasting {
            Lasting::Away => {
                self.absences.was_told(host);
                (Text::NamedHostIsOffline, Text::OutOfReachForLong)
            }
            Lasting::Back => (Text::NamedHostIsBack, Text::ChatsAreBack),
        };
        self.tell_of_host(host, told, state);
    }

    pub fn message_is_late(&mut self, number: u64) {
        let mut coming = self.coming.iter_mut();
        if let Some(coming) = coming.find(|coming| coming.number == number) {
            coming.waits_for_message = false;
        }
    }

    pub fn keep(
        &mut self,
        hosts: &Hosts,
        requests: &Requests,
        new_devices: &NewDevices,
        state: &State,
        now: SystemTime,
    ) -> Vec<Work> {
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
        let is_current = |chat: &ChatKey, kind| {
            let is_current = match kind {
                NotificationKind::NeedsYou | NotificationKind::StillWaiting => still_waits(chat),
                NotificationKind::Done => may_still_be_done(hosts, chat),
                NotificationKind::HostOffline | NotificationKind::HostServiceUpdate => false,
            };
            is_current && may_tell(chat, kind)
        };
        let waits = |tag: &NotificationTag| new_devices.waiting().any(|(waits, _)| waits == tag);
        self.told.retain(|told| match told.tag.subject() {
            Subject::Chat(chat) => is_current(&chat, told.kind),
            Subject::Host(host) => may_tell_about(&host, hosts, state),
            Subject::NewDevice => state.notifies && waits(&told.tag),
            Subject::Usage => state.notifies && state.notifies_about_usage,
            Subject::Token(_) => state.notifies && state.notifies_about_tokens,
            Subject::Service(_) | Subject::Test => state.notifies,
        });
        let before = self.last;
        let mut still_waiting = Waiting::new();
        for waits in waiting.iter().filter(|waits| waits.is_current) {
            add(&mut still_waiting, waits);
        }
        let behind = waiting.iter().filter(|waits| !waits.is_up_to_date);
        let behind: HashSet<_> = behind.map(|waits| waits.place.host.clone()).collect();
        let is_sure = |host: &HostId| hosts.is_connected(host) && !behind.contains(host);
        let settling = waiting.iter().filter(|waits| {
            waits.need == Need::Unexplained && !waits.is_current && !waits.follows_answer
        });
        let settling = settling.map(|waits| waits.place.clone());
        let away = self.known_before_source_left.values().flatten().cloned();
        let settling = settling.chain(away).collect();
        let (mut works, long) = self.reminders.follow(still_waiting, &settling, is_sure);
        self.coming
            .retain(|coming| is_current(&coming.chat, coming.kind));
        let known = mem::take(&mut self.known);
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
            let waits_for_message = state.notifies_with_message && waits.need != Need::Unexplained;
            let waits = (waits.place, waits.need);
            let mut away = self.known_before_source_left.values();
            let was_known = known.contains(&waits)
                || is_same_wait
                || away.any(|known| known.contains(&waits.0));
            if was_known || chat.is_some() {
                self.known.insert(waits);
            }
            if let Some(chat) = chat
                && !was_known
                && may_tell(&chat.key, NotificationKind::NeedsYou)
            {
                works.extend(self.prepare(
                    &chat.key,
                    NotificationKind::NeedsYou,
                    waits_for_message,
                    hosts,
                ));
            }
        }
        let known = &self.known;
        self.known_before_break
            .retain(|place| known.contains(&(place.clone(), Need::Unexplained)));
        for chat in self.take_finished(hosts, state) {
            if may_tell(&chat.key, NotificationKind::Done) {
                let waits_for_message = state.notifies_with_message;
                works.extend(self.prepare(
                    &chat.key,
                    NotificationKind::Done,
                    waits_for_message,
                    hosts,
                ));
            }
        }
        for place in long {
            let chats = state.chats().iter();
            let mut chats = chats.filter(|chat| hosts.is_at(&chat.key, &place));
            if let Some(chat) = chats.next()
                && may_tell(&chat.key, NotificationKind::StillWaiting)
            {
                self.tell_of_chat(chat, NotificationKind::StillWaiting, None, state.language);
            }
        }
        self.tell_what_is_ready(hosts, state);
        self.tell_of_new_devices(new_devices, state);
        if !state.notifies_silently {
            self.add_sound(before, now);
        }
        works
    }

    fn prepare(
        &mut self,
        chat: &ChatKey,
        kind: NotificationKind,
        waits_for_message: bool,
        hosts: &Hosts,
    ) -> Option<Work> {
        let mut coming = self.coming.iter_mut();
        if let Some(coming) = coming.find(|coming| coming.chat == *chat) {
            coming.kind = kind;
            coming.waits_for_message &= waits_for_message;
            return None;
        }
        self.last += 1;
        self.coming.push(Coming {
            number: self.last,
            chat: chat.clone(),
            kind,
            message_before: last_message(hosts, chat).cloned(),
            waits_for_message,
        });
        waits_for_message.then_some(Work::WaitForMessage(self.last))
    }

    fn tell_what_is_ready(&mut self, hosts: &Hosts, state: &State) {
        let (ready, coming) = mem::take(&mut self.coming).into_iter().partition(|coming| {
            let message = last_message(hosts, &coming.chat);
            let has_new_message = message != coming.message_before.as_ref()
                && message.is_some_and(|message| !message.from_user);
            !state.notifies_with_message || !coming.waits_for_message || has_new_message
        });
        self.coming = coming;
        let ready: Vec<Coming> = ready;
        for Coming { chat, kind, .. } in ready {
            let message = last_message(hosts, &chat)
                .filter(|message| state.notifies_with_message && !message.from_user);
            let message =
                message.and_then(|message| safe_start(&message.text, message.may_contain_secret));
            if let Some(chat) = state.chats().iter().find(|shown| shown.key == chat) {
                self.tell_of_chat(chat, kind, message.as_deref(), state.language);
            }
        }
    }

    fn add_sound(&mut self, before: u64, now: SystemTime) {
        let passed = self
            .last_sound
            .and_then(|last| now.duration_since(last).ok());
        let is_too_soon = passed.is_some_and(|passed| passed < BETWEEN_SOUNDS);
        let mut told = self.told.iter_mut();
        let first = told
            .find(|told| told.number > before && told.kind == NotificationKind::NeedsYou)
            .filter(|_| !is_too_soon);
        if let Some(first) = first {
            first.has_sound = true;
            self.last_sound = Some(now);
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

    fn tell_of_chat(
        &mut self,
        chat: &Chat,
        kind: NotificationKind,
        message: Option<&str>,
        language: Language,
    ) {
        let what_happened = what_happened(kind, chat.agent.is_some(), message.is_some());
        let what_happened = what_happened
            .in_language(language)
            .replace("{name}", chat.agent.as_deref().unwrap_or_default())
            .replace("{message}", message.unwrap_or_default());
        let place = chat.place().unwrap_or(chat.source_name());
        let body = format!("{} · {place}\n{what_happened}", chat.host);
        self.tell(
            NotificationTag::of(&chat.key),
            kind,
            chat.name.clone(),
            body,
        );
    }

    fn tell_of_host(&mut self, host: &HostId, (title, body): (Text, Text), state: &State) {
        let Some(host) = state.hosts.iter().find(|kept| kept.id == *host) else {
            return;
        };
        let title = title.in_language(state.language);
        self.tell(
            NotificationTag::about(&host.id),
            NotificationKind::HostOffline,
            title.replace("{name}", &host.name),
            body.in_language(state.language).to_owned(),
        );
    }

    pub fn tell_of_usage(&mut self, news: &UsageNews, now: &ZonedDateTime, language: Language) {
        self.tell(
            NotificationTag::about_usage(news),
            NotificationKind::Done,
            news.title(language),
            news.body(now, language),
        );
    }

    pub fn tell_of_token(&mut self, news: &TokenNews, language: Language) {
        let next = Text::RenewTokenInPurrdr.in_language(language);
        let between = match language {
            Language::English => " ",
            Language::TraditionalChinese => "",
        };
        let when = told_in_notification(news.days_left, language);
        self.tell(
            NotificationTag::about_token(&news.account),
            NotificationKind::Done,
            Text::TokenIsExpiring.in_language(language).to_owned(),
            format!("{when}{between}{next}"),
        );
    }

    pub fn keep_of_tokens(&mut self, accounts: &[&str]) {
        self.told.retain(|told| match told.tag.subject() {
            Subject::Token(account) => accounts.contains(&account.as_str()),
            _ => true,
        });
    }

    pub fn keep_of_service(&mut self, host: &HostId, news: &[ServiceNews]) {
        let current = news.iter();
        let current = current.map(|news| NotificationTag::about_service(host, news));
        let current: Vec<_> = current.collect();
        self.told.retain(|told| match told.tag.subject() {
            Subject::Service(about) if about == *host => current.contains(&told.tag),
            _ => true,
        });
    }

    pub fn tell_of_service(&mut self, host: &HostId, news: &ServiceNews, state: &State) {
        let Some(host) = state.hosts.iter().find(|kept| kept.id == *host) else {
            return;
        };
        let title = match news {
            ServiceNews::NewVersion { .. } => Text::UpdateAvailableForHost,
            ServiceNews::NotUpdated { .. } => Text::ServiceOnHostNotUpdated,
        };
        let title = title.in_language(state.language);
        let body = match news {
            ServiceNews::NewVersion { running, latest } => Text::ServiceCanBeUpdated
                .in_language(state.language)
                .replace("{from}", running)
                .replace("{to}", latest),
            ServiceNews::NotUpdated { running, step, .. } => {
                let still = Text::ServiceKeepsWorking.in_language(state.language);
                let still = still.replace("{version}", running);
                match step.and_then(failed_step) {
                    Some(step) => {
                        let between = match state.language {
                            Language::English => " ",
                            Language::TraditionalChinese => "",
                        };
                        format!("{}{between}{still}", step.in_language(state.language))
                    }
                    None => still,
                }
            }
        };
        self.tell(
            NotificationTag::about_service(&host.id, news),
            NotificationKind::HostServiceUpdate,
            title.replace("{name}", &host.name),
            body,
        );
    }

    fn tell_of_new_devices(&mut self, new_devices: &NewDevices, state: &State) {
        let known = mem::take(&mut self.known_devices);
        for (tag, device) in new_devices.waiting() {
            let host = state.hosts.iter().find(|host| host.id == device.host);
            if let Some(host) = host.filter(|_| state.notifies && !known.contains(tag)) {
                let title = Text::NewDevice.in_language(state.language).to_owned();
                let told = Text::NewDeviceAsks.in_language(state.language);
                let body = format!("{}\n{told}", host.name);
                self.tell(tag.clone(), NotificationKind::NeedsYou, title, body);
            }
            self.known_devices.insert(tag.clone());
        }
    }

    fn tell(&mut self, tag: NotificationTag, kind: NotificationKind, title: String, body: String) {
        self.last += 1;
        self.take_back(&tag);
        self.told.push(Notification {
            tag,
            kind,
            number: self.last,
            title,
            body,
            has_sound: false,
        });
    }
}

fn add(waiting: &mut Waiting, waits: &Waits) {
    let requests = waiting.entry(waits.place.clone()).or_default();
    if let Need::Request(request) = &waits.need {
        requests.insert(request.clone());
    }
}

fn may_tell_about(host: &HostId, hosts: &Hosts, state: &State) -> bool {
    state.notifies && hosts.is_kept_and_wants(host, NotificationKind::HostOffline)
}

fn what_happened(kind: NotificationKind, is_named: bool, has_message: bool) -> Text {
    let (named, unnamed) = match (kind, has_message) {
        (NotificationKind::Done, false) => (Text::NamedAgentIsDone, Text::SomeAgentIsDone),
        (NotificationKind::Done, true) => {
            (Text::NamedAgentIsDoneSaying, Text::SomeAgentIsDoneSaying)
        }
        (NotificationKind::StillWaiting, _) => {
            (Text::NamedAgentStillWaits, Text::SomeAgentStillWaits)
        }
        (_, false) => (Text::NamedAgentNeedsYou, Text::SomeAgentNeedsYou),
        (_, true) => (
            Text::NamedAgentNeedsYouSaying,
            Text::SomeAgentNeedsYouSaying,
        ),
    };
    if is_named { named } else { unnamed }
}

fn last_message<'a>(hosts: &'a Hosts, chat: &ChatKey) -> Option<&'a relay::LastMessage> {
    hosts.chat(chat)?.last_message.as_ref()
}

fn may_still_be_done(hosts: &Hosts, chat: &ChatKey) -> bool {
    let status = hosts.chat(chat).map(|chat| chat.status);
    matches!(
        status,
        Some(relay::ChatStatus::Done | relay::ChatStatus::Unknown)
    )
}

fn failed_step(step: UpdateFailure) -> Option<Text> {
    Some(match step {
        UpdateFailure::Check => Text::UpdateCheckFailed,
        UpdateFailure::RateLimited => Text::UpdateCheckLimited,
        UpdateFailure::Download => Text::UpdateDownloadFailed,
        UpdateFailure::Verify => Text::UpdateDownloadWrong,
        UpdateFailure::Install => Text::UpdateInstallFailed,
        UpdateFailure::Start => Text::NewVersionDidNotStart,
        _ => return None,
    })
}
