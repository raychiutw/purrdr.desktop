use std::cmp::Reverse;
use std::fmt;
use std::ops::Range;

use icu_collator::options::{CollatorOptions, Strength};
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};
use icu_locale_core::locale;
use jiff::civil::Weekday;
use jiff::{Timestamp, ZonedDateTime};
use purrdr_relay_client as relay;
use serde::{Deserialize, Serialize};

use crate::elsewhere::{
    ChatAbilities, DoingNow, HERDR_NAME, OtherChat, RunningElsewhere, SourceTrouble,
};
use crate::host_book::Hosts;
use crate::offline::Offline;
use crate::offline_files::LastSaid;
use crate::requests::Requests;
use crate::traffic::told_date;
use crate::{Host, HostId, HostStatus, Language, Text, Token};

const AVATARS: [Token; 5] = [
    Token::Avatar1,
    Token::Avatar2,
    Token::Avatar4,
    Token::Avatar5,
    Token::Avatar6,
];
const HASH_START: u32 = 0x811c_9dc5;
const HASH_STEP: u32 = 0x0100_0193;
const ELSEWHERE: char = '@';

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChatKey {
    pub(crate) host: HostId,
    tab: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pane: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<String>,
}

impl ChatKey {
    pub fn host(&self) -> &HostId {
        &self.host
    }

    pub fn parse(shown: &str) -> Option<Self> {
        let (host, tab) = shown.split_once('/')?;
        let elsewhere = tab.strip_prefix(ELSEWHERE);
        let (source, tab) = match elsewhere.and_then(|chat| chat.split_once('/')) {
            Some((source, chat)) => (Some(source.to_owned()), chat),
            None => (None, tab),
        };
        Some(Self {
            host: HostId::known(host),
            tab: tab.to_owned(),
            pane: None,
            source,
        })
    }

    pub(crate) fn of(host: &HostId, chat: &relay::Chat) -> Self {
        Self {
            host: host.clone(),
            tab: chat.tab.as_str().to_owned(),
            pane: None,
            source: None,
        }
    }

    pub(crate) fn of_other(host: &HostId, chat: &relay::OtherChat) -> Self {
        Self {
            host: host.clone(),
            tab: chat.id.pane().as_str().to_owned(),
            pane: None,
            source: Some(chat.source.as_str().to_owned()),
        }
    }

    pub(crate) fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    pub(crate) fn names_other(&self, chat: &relay::OtherChat) -> bool {
        self.source() == Some(chat.source.as_str()) && chat.id.pane().as_str() == self.tab
    }

    pub(crate) fn in_tab(host: &HostId, tab: String) -> Self {
        Self {
            host: host.clone(),
            tab,
            pane: None,
            source: None,
        }
    }

    pub(crate) fn beside(host: &HostId, chat: &relay::Chat) -> Self {
        Self {
            pane: Some(chat.id.pane().as_str().to_owned()),
            ..Self::of(host, chat)
        }
    }

    pub(crate) fn of_tab(host: &HostId, tab: &relay::TabId) -> Self {
        Self {
            host: host.clone(),
            tab: tab.as_str().to_owned(),
            pane: None,
            source: None,
        }
    }

    pub(crate) fn whole_tab(&self) -> Self {
        Self {
            pane: None,
            ..self.clone()
        }
    }

    pub(crate) fn is_beside(&self) -> bool {
        self.pane.is_some()
    }

    pub(crate) fn is_same_tab(&self, other: &Self) -> bool {
        self.host == other.host && self.tab == other.tab && self.source == other.source
    }

    pub(crate) fn names(&self, chat: &relay::Chat) -> bool {
        let is_pane = |pane: &String| chat.id.pane().as_str() == pane;
        self.is_tab(&chat.tab) && self.pane.as_ref().is_none_or(is_pane)
    }

    pub(crate) fn is_tab(&self, tab: &relay::TabId) -> bool {
        self.source.is_none() && tab.as_str() == self.tab
    }
}

impl fmt::Display for ChatKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/", self.host.as_str())?;
        if let Some(source) = &self.source {
            write!(formatter, "{ELSEWHERE}{source}/")?;
        }
        formatter.write_str(&self.tab)?;
        match &self.pane {
            Some(pane) => write!(formatter, "/{pane}"),
            None => Ok(()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatStatus {
    NeedsYou,
    Working,
    Done,
    Idle,
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatSort {
    #[default]
    NeedsYouFirst,
    RecentActivity,
    Host,
    Name,
}

impl ChatSort {
    pub const ALL: [Self; 4] = [
        Self::NeedsYouFirst,
        Self::RecentActivity,
        Self::Host,
        Self::Name,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Chat {
    pub key: ChatKey,
    pub name: String,
    pub host: String,
    pub workspace: String,
    pub agent: Option<String>,
    pub group: Option<String>,
    pub group_members: Option<u64>,
    pub background: Option<RunningElsewhere>,
    pub doing_now: Option<DoingNow>,
    pub abilities: ChatAbilities,
    pub status: ChatStatus,
    pub last_active: Option<Timestamp>,
    pub(crate) last_reply: Option<Timestamp>,
    pub(crate) last_message: Option<String>,
    pub(crate) last_said: Option<LastSaid>,
    pub(crate) source_name: Option<String>,
    pub(crate) source_trouble: Option<SourceTrouble>,
    pub has_ended: bool,
}

impl Chat {
    pub fn source_name(&self) -> &str {
        self.source_name.as_deref().unwrap_or(HERDR_NAME)
    }

    pub fn source_trouble(&self) -> Option<SourceTrouble> {
        self.source_trouble
    }

    pub fn posts_to(&self) -> Option<&str> {
        let only_posts = self.abilities.posts_to_group && !self.abilities.sends;
        only_posts.then(|| self.group.as_deref().unwrap_or(&self.name))
    }

    pub fn stopping_may_end_more(&self) -> bool {
        self.key.source.is_some() && RunningElsewhere::may_run(self.background)
    }

    pub fn place(&self) -> Option<&str> {
        Some(&*self.workspace).filter(|place| !place.is_empty())
    }

    pub fn last_message(&self) -> Option<&str> {
        self.last_message.as_deref()
    }

    pub fn initial(&self) -> String {
        let letter = self.name.chars().find(|letter| letter.is_alphanumeric());
        letter
            .or(self.name.chars().next())
            .map(|letter| letter.to_uppercase().collect())
            .unwrap_or_default()
    }

    pub fn avatar(&self) -> Token {
        let named = self.key.host.as_str().bytes().chain(self.key.tab.bytes());
        let hash = named.fold(HASH_START, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(HASH_STEP)
        });
        AVATARS[hash as usize % AVATARS.len()]
    }

    pub(crate) fn matches(&self, search: &str) -> bool {
        let looked_at = [
            Some(self.name.as_str()),
            Some(&self.workspace),
            Some(&self.host),
            self.last_message(),
        ];
        let looked_at = looked_at.map(|text| text.unwrap_or_default().to_lowercase());
        search
            .to_lowercase()
            .split_whitespace()
            .all(|word| looked_at.iter().any(|text| text.contains(word)))
    }
}

pub(crate) fn merged(
    hosts: &Hosts,
    requests: &Requests,
    offline: &Offline,
    sort: ChatSort,
    language: Language,
) -> Vec<Chat> {
    let mut chats: Vec<_> = hosts
        .chats()
        .flat_map(|(host, chats, others)| {
            let listed = chats.iter();
            let listed = listed.map(|chat| shown(&host, chat, requests.status(&host.id, chat)));
            let others = others.iter();
            let others = others.map(|other| {
                let status = requests.status(&host.id, &other.chat);
                shown_elsewhere(&host, other, status)
            });
            listed.chain(others).collect::<Vec<_>>()
        })
        .collect();
    for (host, ..) in hosts.chats() {
        let kept = offline.chats_of(&host.id, &host.name);
        let kept = kept.filter(|chat| {
            let is_missing = !hosts.knows_chats_like(&chat.key) && hosts.chat(&chat.key).is_none();
            is_missing && !chat.key.is_beside()
        });
        chats.extend(kept);
    }
    in_order(&mut chats, sort, language);
    chats
}

pub(crate) fn beside(
    hosts: &Hosts,
    requests: &Requests,
    offline: &Offline,
    key: &ChatKey,
) -> Option<Chat> {
    let host = hosts.shown_as(key.host())?;
    if !host.chats_known {
        let mut kept = offline.chats_of(&host.id, &host.name);
        return kept.find(|chat| chat.key == *key);
    }
    let chat = hosts.chat(key)?;
    let status = requests.status(key.host(), chat);
    Some(Chat {
        key: key.clone(),
        ..shown(&host, chat, status)
    })
}

fn shown(host: &Host, chat: &relay::Chat, status: relay::ChatStatus) -> Chat {
    let last = chat.last_message.as_ref();
    let last_active = last
        .and_then(|last| last.sent_at.as_ref())
        .and_then(|at| at.parse().ok());
    Chat {
        key: ChatKey::of(&host.id, chat),
        name: chat.name.clone(),
        host: host.name.clone(),
        workspace: chat.workspace.clone(),
        agent: chat.agent.clone(),
        group: None,
        group_members: None,
        background: None,
        doing_now: None,
        abilities: ChatAbilities::IN_HERDR,
        status: shown_status(host.herdr_status(), status),
        last_active,
        last_reply: last_active.filter(|_| last.is_some_and(|last| !last.from_user)),
        last_message: last.map(|last| last.text.clone()),
        last_said: last.and_then(LastSaid::of),
        source_name: None,
        source_trouble: None,
        has_ended: false,
    }
}

fn shown_elsewhere(host: &Host, other: &OtherChat, status: relay::ChatStatus) -> Chat {
    Chat {
        key: ChatKey::of_other(&host.id, &other.known),
        group: other.known.group.clone(),
        group_members: other.known.group_members,
        background: other.known.background.map(RunningElsewhere::from),
        doing_now: other.known.activity.as_ref().map(DoingNow::of),
        abilities: other.abilities,
        status: match other.trouble {
            Some(_) => ChatStatus::Unknown,
            None => shown_status(host.status, status),
        },
        source_name: Some(other.known.source_name.clone()),
        source_trouble: other.trouble,
        has_ended: other.has_ended,
        ..shown(host, &other.chat, status)
    }
}

pub(crate) fn shown_status(host: HostStatus, status: relay::ChatStatus) -> ChatStatus {
    match status {
        _ if !is_followed(host) => ChatStatus::Unknown,
        relay::ChatStatus::NeedsYou => ChatStatus::NeedsYou,
        relay::ChatStatus::Working => ChatStatus::Working,
        relay::ChatStatus::Done => ChatStatus::Done,
        relay::ChatStatus::Idle => ChatStatus::Idle,
        relay::ChatStatus::Unknown => ChatStatus::Unknown,
    }
}

pub(crate) fn is_followed(status: HostStatus) -> bool {
    matches!(
        status,
        HostStatus::Connecting | HostStatus::Connected | HostStatus::Reconnecting
    )
}

pub(crate) fn keep_last_messages(chats: &mut [relay::Chat], before: &[relay::Chat]) {
    for chat in chats.iter_mut().filter(|chat| chat.last_message.is_none()) {
        let same = before
            .iter()
            .find(|old| old.tab == chat.tab && old.conversation == chat.conversation);
        chat.last_message = same.and_then(|old| old.last_message.clone());
    }
}

impl fmt::Debug for Chat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Chat")
            .field("key", &self.key)
            .field("agent", &self.agent)
            .field("status", &self.status)
            .field("last_active", &self.last_active)
            .finish_non_exhaustive()
    }
}

pub(crate) fn found(search: &str, name: &str) -> Vec<Range<usize>> {
    let letters: Vec<_> = name
        .char_indices()
        .flat_map(|(start, letter)| {
            let place = start..start + letter.len_utf8();
            letter.to_lowercase().map(move |low| (low, place.clone()))
        })
        .collect();
    let mut places: Vec<Range<usize>> = Vec::new();
    for word in search.to_lowercase().split_whitespace() {
        let word: Vec<_> = word.chars().collect();
        for run in letters.windows(word.len()) {
            if run.iter().map(|(letter, _)| letter).eq(&word) {
                places.push(run[0].1.start..run[run.len() - 1].1.end);
            }
        }
    }
    places.sort_by_key(|place| place.start);
    let mut joined: Vec<Range<usize>> = Vec::new();
    for place in places {
        match joined.last_mut() {
            Some(last) if place.start <= last.end => last.end = last.end.max(place.end),
            _ => joined.push(place),
        }
    }
    joined
}

fn in_order(chats: &mut [Chat], sort: ChatSort, language: Language) {
    match sort {
        ChatSort::NeedsYouFirst => {
            chats.sort_by_key(|chat| (urgency(chat.status), Reverse(latest(chat))));
        }
        ChatSort::RecentActivity => chats.sort_by_key(|chat| Reverse(latest(chat))),
        ChatSort::Host => {
            let words = in_words(language);
            chats.sort_by(|one, other| words.compare(&one.host, &other.host));
        }
        ChatSort::Name => {
            let words = in_words(language);
            chats.sort_by(|one, other| words.compare(&one.name, &other.name));
        }
    }
}

fn urgency(status: ChatStatus) -> u8 {
    match status {
        ChatStatus::NeedsYou => 0,
        ChatStatus::Working => 1,
        ChatStatus::Done | ChatStatus::Idle | ChatStatus::Unknown => 2,
    }
}

fn latest(chat: &Chat) -> Option<Timestamp> {
    match chat.status {
        ChatStatus::Working => Some(Timestamp::MAX),
        _ => chat.last_active,
    }
}

pub(crate) fn in_words(language: Language) -> CollatorBorrowed<'static> {
    let locale = match language {
        Language::TraditionalChinese => locale!("zh-Hant-TW"),
        Language::English => locale!("en-US"),
    };
    let mut order = CollatorPreferences::from(locale);
    order.numeric_ordering = Some(CollationNumericOrdering::True);
    let mut options = CollatorOptions::default();
    options.strength = Some(Strength::Primary);
    Collator::try_new(order, options).expect("內建的排序資料")
}

pub fn told_moment(at: Timestamp, now: &ZonedDateTime, language: Language) -> String {
    moment(at, now, language, [Text::Today, Text::Yesterday])
}

pub fn told_moment_in_a_sentence(at: Timestamp, now: &ZonedDateTime, language: Language) -> String {
    let days = [Text::TodayInASentence, Text::YesterdayInASentence];
    moment(at, now, language, days)
}

fn moment(
    at: Timestamp,
    now: &ZonedDateTime,
    language: Language,
    [today, yesterday]: [Text; 2],
) -> String {
    let zoned = at.to_zoned_datetime(now.time_zone().clone());
    let day = match zoned.date() {
        day if day >= now.date() => today.in_language(language).to_owned(),
        day if day.tomorrow().ok() == Some(now.date()) => {
            yesterday.in_language(language).to_owned()
        }
        _ => told_time(at, now, language),
    };
    format!("{day} {:02}:{:02}", zoned.hour(), zoned.minute())
}

pub fn told_time(at: Timestamp, now: &ZonedDateTime, language: Language) -> String {
    let at = at.to_zoned_datetime(now.time_zone().clone());
    let (day, today) = (at.date(), now.date());
    let days_ago = today
        .since(day)
        .map_or(i32::MAX, |passed| passed.get_days());
    match days_ago {
        ..=0 => format!("{:02}:{:02}", at.hour(), at.minute()),
        1 => Text::Yesterday.in_language(language).to_owned(),
        2..=6 => weekday(day.weekday()).in_language(language).to_owned(),
        _ if day.year() == today.year() => format!("{}/{}", day.month(), day.day()),
        _ => format!("{}/{}/{}", day.year(), day.month(), day.day()),
    }
}

pub fn told_file_time(at: Timestamp, now: &ZonedDateTime, language: Language) -> String {
    let at = at.to_zoned_datetime(now.time_zone().clone());
    let (day, today) = (at.date(), now.date());
    let days_ago = today
        .since(day)
        .map_or(i32::MAX, |passed| passed.get_days());
    let shown = match days_ago {
        0 => Text::Today.in_language(language).to_owned(),
        1 => Text::Yesterday.in_language(language).to_owned(),
        _ => told_date(day, today, language),
    };
    let comma = match language {
        Language::English => ",",
        Language::TraditionalChinese => "",
    };
    format!("{shown}{comma} {:02}:{:02}", at.hour(), at.minute())
}

pub(crate) fn weekday(day: Weekday) -> Text {
    match day {
        Weekday::Monday => Text::Monday,
        Weekday::Tuesday => Text::Tuesday,
        Weekday::Wednesday => Text::Wednesday,
        Weekday::Thursday => Text::Thursday,
        Weekday::Friday => Text::Friday,
        Weekday::Saturday => Text::Saturday,
        Weekday::Sunday => Text::Sunday,
    }
}
