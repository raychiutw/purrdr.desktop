use std::collections::HashMap;

use jiff::{Timestamp, ZonedDateTime};
use purrdr_relay_client::{
    AgentKind, Error, ModelGroup, PlanAccount, PlanUsage as Read, UsagePeriod,
};

use crate::chats::weekday;
use crate::runner::{Hold, Work};
use crate::usage_news::{THRESHOLDS, UsageNews};
use crate::usage_pace::UsagePace;
use crate::{ChatKey, ChatPlan, Host, HostId, Language, QuotaLevel, RelayQuota};

const HIGH: u8 = 70;
const VERY_HIGH: u8 = 85;
const HIDDEN: &str = "•••";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UsageAgent {
    Claude,
    Codex,
    Antigravity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UsageLevel {
    Fine,
    High,
    VeryHigh,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanLimit {
    pub period: UsagePeriod,
    pub models: Option<ModelGroup>,
    pub used: u8,
    pub resets_at: Option<Timestamp>,
    pub is_over: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OldUsage {
    NotUpdated,
    TurnedOff,
    Offline(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub agent: UsageAgent,
    pub account: Option<PlanAccount>,
    pub hosts: Vec<(HostId, String)>,
    pub read_at: Option<Timestamp>,
    pub limits: Vec<PlanLimit>,
    pub old: Option<OldUsage>,
    pub is_reading: bool,
    pub may_refresh: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoUsage {
    NotSignedIn,
    NotEnabled,
    NoNumbers,
    NotRead,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageCard {
    Plan(Plan),
    Reading(UsageAgent),
    Nothing {
        agent: UsageAgent,
        host: HostId,
        name: String,
        why: NoUsage,
        is_reading: bool,
    },
    HostTooOld {
        host: HostId,
        name: String,
    },
}

#[derive(Default)]
pub(crate) struct PlanUsages {
    is_seen: bool,
    tells: bool,
    beside_chat: Option<(HostId, UsageAgent)>,
    kept: HashMap<(HostId, UsageAgent), Kept>,
    beside_other: Option<ChatKey>,
    others: HashMap<ChatKey, Kept>,
    reached: Vec<HostId>,
    next_due: Option<Timestamp>,
    until_due: Option<(Timestamp, Hold)>,
}

#[derive(Default)]
struct Kept {
    known: Option<Known>,
    why: Option<Why>,
    asked: Option<Asked>,
    is_under_way: bool,
    pace: UsagePace,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Why {
    HostTooOld,
    NotHere,
    No(NoUsage),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Asked {
    Latest,
    Anew,
}

struct Known {
    account: Option<PlanAccount>,
    read_at: Option<Timestamp>,
    is_last_known: bool,
    limits: Vec<PlanLimit>,
    crossed: Vec<Vec<u8>>,
}

pub(crate) struct ToReadUsage {
    pub host: HostId,
    pub agent: UsageAgent,
    pub anew: bool,
}

struct Shared<'a> {
    hosts: Vec<&'a Host>,
    newest: &'a Host,
}

impl UsageAgent {
    pub const ALL: [Self; 3] = [Self::Claude, Self::Codex, Self::Antigravity];

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
        }
    }

    pub fn program(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex | Self::Antigravity => self.name(),
        }
    }

    pub(crate) fn called(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|agent| agent.program() == name)
    }

    pub(crate) fn kind(self) -> AgentKind {
        let kind = match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Antigravity => "agy",
        };
        AgentKind::from(kind.to_owned())
    }
}

impl PlanLimit {
    pub fn shown(&self, shows_left: bool) -> u8 {
        match shows_left {
            true => 100 - self.used,
            false => self.used,
        }
    }

    pub fn level(&self) -> UsageLevel {
        level_of(self.used)
    }
}

pub(crate) fn level_of(used: u8) -> UsageLevel {
    match used {
        VERY_HIGH.. => UsageLevel::VeryHigh,
        HIGH.. => UsageLevel::High,
        _ => UsageLevel::Fine,
    }
}

impl Plan {
    pub fn email(&self, is_whole: bool) -> Option<String> {
        let email = &self.account.as_ref()?.email;
        Some(match is_whole {
            true => email.clone(),
            false => hidden(email),
        })
    }

    pub fn workspace(&self, shows_email: bool) -> Option<&str> {
        let workspace = self.account.as_ref()?.workspace.as_deref()?;
        let may_show = shows_email || !workspace.contains('@');
        Some(workspace).filter(|name| may_show && !name.trim().is_empty())
    }
}

fn hidden(email: &str) -> String {
    let first = email.chars().next();
    match (first, email.rfind('@')) {
        (Some(first), Some(at)) if at > 0 => format!("{first}{HIDDEN}{}", &email[at..]),
        _ => HIDDEN.to_owned(),
    }
}

pub fn told_reset(at: Timestamp, now: &ZonedDateTime, language: Language) -> String {
    let at = at.to_zoned_datetime(now.time_zone().clone());
    let (day, today) = (at.date(), now.date());
    let clock = format!("{:02}:{:02}", at.hour(), at.minute());
    let days = day.since(today).map_or(i32::MAX, |left| left.get_days());
    match days {
        ..=0 => clock,
        1..=6 => format!("{} {clock}", weekday(day.weekday()).in_language(language)),
        _ => format!("{}/{}", day.month(), day.day()),
    }
}

fn is_same_plan(one: &Option<PlanAccount>, other: &Option<PlanAccount>) -> bool {
    let (Some(one), Some(other)) = (one, other) else {
        return false;
    };
    let is_same_email = one.email.to_lowercase() == other.email.to_lowercase();
    is_same_email && one.workspace == other.workspace
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "先夾在 0 到 100"
)]
fn percent(used: f64) -> u8 {
    used.clamp(0., 100.).round() as u8
}

impl From<Read> for Known {
    fn from(read: Read) -> Self {
        let crossed = read.limits.iter().map(|limit| {
            let thresholds = THRESHOLDS.into_iter();
            let crossed = thresholds.filter(|it| limit.used_percentage >= f64::from(*it));
            crossed.collect()
        });
        let crossed = crossed.collect();
        let limits = read.limits.into_iter().map(|limit| PlanLimit {
            period: limit.period,
            models: limit.models,
            used: percent(limit.used_percentage),
            resets_at: limit.resets_at.and_then(|at| at.parse().ok()),
            is_over: false,
        });
        Self {
            account: read.account,
            read_at: read.read_at.and_then(|at| at.parse().ok()),
            is_last_known: read.is_last_known,
            limits: limits.collect(),
            crossed,
        }
    }
}

impl Known {
    fn limits_at(&self, now: Timestamp) -> Vec<PlanLimit> {
        let limits = self.limits.iter().map(|limit| PlanLimit {
            is_over: limit.resets_at.is_some_and(|at| at <= now),
            ..limit.clone()
        });
        limits.collect()
    }
}

impl From<Error> for Why {
    fn from(error: Error) -> Self {
        match error {
            Error::HostTooOld => Self::HostTooOld,
            Error::AgentNotInstalled | Error::UsageUnsupported | Error::UsageAccountUnknown => {
                Self::NotHere
            }
            Error::AgentNotSignedIn => Self::No(NoUsage::NotSignedIn),
            Error::UsageNotEnabled => Self::No(NoUsage::NotEnabled),
            _ => Self::No(NoUsage::NotRead),
        }
    }
}

fn is_of_the_line(error: Error) -> bool {
    matches!(
        error,
        Error::ConnectionFailed | Error::HostOffline | Error::RelayUnreachable
    )
}

fn used_up_until(host: &Host, quotas: &[RelayQuota]) -> Option<Timestamp> {
    let mut quotas = quotas.iter().filter(|quota| {
        quota.level() == QuotaLevel::UsedUp && host.connects_through(&quota.address)
    });
    quotas.next().map(|quota| quota.resets_at)
}

impl Kept {
    fn ask(&mut self, asked: Asked) {
        self.asked = self.asked.max(Some(asked));
    }

    fn ask_unless_under_way(&mut self, asked: Asked) {
        if !self.is_under_way || asked == Asked::Anew {
            self.ask(asked);
        }
    }

    fn is_cut_off(&mut self) {
        if std::mem::take(&mut self.is_under_way) {
            self.pace.cut_off();
        }
    }

    fn is_reading(&self) -> bool {
        self.is_under_way || self.asked.is_some()
    }

    fn heard(&mut self, read: Result<Read, Error>) {
        self.is_under_way = false;
        match read.map(Known::from) {
            Ok(known) if known.limits.is_empty() => {
                self.known = None;
                self.why = Some(Why::No(NoUsage::NoNumbers));
            }
            Ok(known) => {
                self.known = Some(known);
                self.why = None;
            }
            Err(error) => {
                if is_of_the_line(error) {
                    self.pace.cut_off();
                }
                let why = Why::from(error);
                if why != Why::No(NoUsage::NotRead) {
                    self.known = None;
                }
                self.why = Some(why);
            }
        }
        let has_none = matches!(self.why, Some(Why::HostTooOld | Why::NotHere));
        self.pace.heard(has_none);
    }
}

impl PlanUsages {
    pub fn see(&mut self, is_seen: bool) {
        self.is_seen = is_seen;
        if is_seen {
            for host in &self.reached {
                for agent in UsageAgent::ALL {
                    let kept = self.kept.entry((host.clone(), agent)).or_default();
                    kept.ask_unless_under_way(Asked::Latest);
                }
            }
        }
    }

    pub fn tell(&mut self, tells: bool) {
        self.tells = tells;
    }

    pub fn is_due(&mut self) {
        self.until_due = None;
    }

    pub fn wait_until_due(&mut self) -> Option<Work> {
        if self.until_due.as_ref().map(|(at, _)| *at) == self.next_due {
            return None;
        }
        self.until_due = self.next_due.map(|at| (at, Hold::new()));
        let (at, hold) = self.until_due.as_ref()?;
        Some(Work::WaitForUsage(*at, hold.held()))
    }

    pub fn show_beside_chat(&mut self, shown: Option<(HostId, UsageAgent)>, asked: Option<Asked>) {
        if let Some((shown, asked)) = shown.clone().zip(asked) {
            let kept = self.kept.entry(shown).or_default();
            kept.ask_unless_under_way(asked);
        }
        self.beside_chat = shown;
    }

    pub fn show_beside_other(&mut self, shown: Option<ChatKey>, asked: Option<Asked>) {
        if let Some((shown, asked)) = shown.clone().zip(asked) {
            self.others.entry(shown).or_default().ask(asked);
        }
        self.beside_other = shown;
    }

    pub fn due_elsewhere(&mut self) -> Option<(ChatKey, bool)> {
        let chat = self.beside_other.clone()?;
        let kept = self.others.get_mut(&chat)?;
        if kept.is_under_way || !self.reached.contains(chat.host()) {
            return None;
        }
        let asked = kept.asked.take()?;
        kept.is_under_way = true;
        Some((chat, asked == Asked::Anew))
    }

    pub fn heard_elsewhere(&mut self, chat: &ChatKey, read: Result<Read, Error>) {
        if let Some(kept) = self.others.get_mut(chat) {
            let has_none = matches!(read, Err(Error::UsageUnavailable));
            kept.heard(read);
            if has_none && kept.known.is_none() {
                kept.why = Some(Why::NotHere);
            }
        }
    }

    pub fn is_reading_elsewhere(&self, chat: &ChatKey) -> bool {
        let kept = self.others.get(chat);
        kept.is_some_and(|kept| kept.is_under_way)
    }

    pub fn of_other_chat(
        &self,
        host: &Host,
        chat: &ChatKey,
        agent: Option<UsageAgent>,
        now: Timestamp,
    ) -> ChatPlan {
        let Some((agent, kept)) = agent.zip(self.others.get(chat)) else {
            return ChatPlan::NotGiven;
        };
        let Some(known) = &kept.known else {
            return match kept.why {
                None => ChatPlan::Reading,
                Some(Why::No(why)) => ChatPlan::Nothing(why),
                Some(Why::HostTooOld | Why::NotHere) => ChatPlan::NotGiven,
            };
        };
        let is_old = known.is_last_known || kept.why.is_some();
        ChatPlan::Known(Plan {
            agent,
            account: known.account.clone(),
            hosts: vec![(host.id.clone(), host.name.clone())],
            read_at: known.read_at,
            limits: known.limits_at(now),
            old: match host.is_reached {
                true => is_old.then_some(OldUsage::NotUpdated),
                false => Some(OldUsage::Offline(host.name.clone())),
            },
            is_reading: kept.is_under_way,
            may_refresh: host.is_reached && !kept.is_under_way,
        })
    }

    pub fn is_reading(&self, host: &HostId, agent: UsageAgent) -> bool {
        let kept = self.kept.get(&(host.clone(), agent));
        kept.is_some_and(|kept| kept.is_under_way)
    }

    pub fn of_chat(
        &self,
        host: &Host,
        agent: Option<UsageAgent>,
        hosts: &[Host],
        now: Timestamp,
    ) -> ChatPlan {
        let Some(agent) = agent else {
            return ChatPlan::NoneForAgent;
        };
        let mut shared = self.shared(agent, hosts).into_iter();
        let shared = shared.find(|shared| shared.hosts.iter().any(|it| it.id == host.id));
        if let Some(plan) = shared.and_then(|shared| self.plan(agent, shared, now)) {
            return ChatPlan::Known(plan);
        }
        match self.kept(host, agent).and_then(|kept| kept.why) {
            Some(Why::HostTooOld) => ChatPlan::HostTooOld,
            Some(Why::NotHere) => ChatPlan::NoneForAgent,
            Some(Why::No(why)) => ChatPlan::Nothing(why),
            None => ChatPlan::Reading,
        }
    }

    pub fn read_again(&mut self, agent: UsageAgent, host: &HostId, hosts: &[Host]) {
        let shared = self.shared(agent, hosts).into_iter();
        let mut shared = shared.filter(|shared| shared.hosts.iter().any(|it| it.id == *host));
        let asked = shared.next().and_then(|shared| shared.to_ask());
        let asked = asked.unwrap_or_else(|| host.clone());
        if let Some(kept) = self.kept.get_mut(&(asked, agent)) {
            kept.ask(Asked::Anew);
        }
    }

    pub fn read_all_again(&mut self, hosts: &[Host]) {
        for agent in UsageAgent::ALL {
            let shared = self.shared(agent, hosts);
            let asked: Vec<_> = shared.iter().filter_map(Shared::to_ask).collect();
            for ((host, kind), kept) in &mut self.kept {
                if *kind == agent && (kept.known.is_none() || asked.contains(host)) {
                    kept.ask(Asked::Anew);
                }
            }
        }
    }

    pub fn heard(&mut self, host: &HostId, agent: UsageAgent, read: Result<Read, Error>) {
        if let Some(kept) = self.kept.get_mut(&(host.clone(), agent)) {
            kept.heard(read);
        }
    }

    pub fn due(
        &mut self,
        hosts: &[Host],
        quotas: &[RelayQuota],
        now: Timestamp,
    ) -> Vec<ToReadUsage> {
        let reached = hosts.iter().filter(|host| host.is_reached);
        let reached: Vec<_> = reached.map(|host| host.id.clone()).collect();
        let before = std::mem::replace(&mut self.reached, reached);
        self.kept
            .retain(|(host, _), _| hosts.iter().any(|kept| kept.id == *host));
        let is_new = |host: &&HostId| !before.contains(host);
        let arrived: Vec<_> = self.reached.iter().filter(is_new).cloned().collect();
        for host in &arrived {
            for agent in UsageAgent::ALL {
                let kept = self.kept.entry((host.clone(), agent)).or_default();
                kept.is_cut_off();
                kept.pace.arrives();
                kept.ask(Asked::Latest);
            }
        }
        self.others
            .retain(|chat, _| hosts.iter().any(|kept| kept.id == *chat.host()));
        for (chat, kept) in &mut self.others {
            if !self.reached.contains(chat.host()) || arrived.contains(chat.host()) {
                kept.is_under_way = false;
            }
        }
        let mut due = Vec::new();
        self.next_due = None;
        for ((host, agent), kept) in &mut self.kept {
            let reached = hosts.iter().find(|it| it.id == *host && it.is_reached);
            let Some(reached) = reached else {
                kept.is_cut_off();
                continue;
            };
            if kept.is_under_way {
                continue;
            }
            let is_beside_chat = self
                .beside_chat
                .as_ref()
                .is_some_and(|(beside, kind)| beside == host && kind == agent);
            let is_shown = self.is_seen || is_beside_chat;
            let asked = kept.asked.filter(|_| is_shown);
            let next = match self.tells && reached.reads_usage {
                true => kept.pace.next(now),
                false => None,
            };
            let next = next.max(next.and(used_up_until(reached, quotas)));
            if asked.is_none() && next.is_none_or(|at| at > now) {
                self.next_due = [self.next_due, next].into_iter().flatten().min();
                continue;
            }
            kept.asked = None;
            kept.is_under_way = true;
            kept.pace.starts(now);
            due.push(ToReadUsage {
                host: host.clone(),
                agent: *agent,
                anew: asked == Some(Asked::Anew),
            });
        }
        due
    }

    fn kept(&self, host: &Host, agent: UsageAgent) -> Option<&Kept> {
        self.kept.get(&(host.id.clone(), agent))
    }

    fn known(&self, host: &Host, agent: UsageAgent) -> Option<&Known> {
        self.kept(host, agent)?.known.as_ref()
    }

    fn shared<'a>(&self, agent: UsageAgent, hosts: &'a [Host]) -> Vec<Shared<'a>> {
        let mut shared: Vec<Shared> = Vec::new();
        for host in hosts {
            let Some(known) = self.known(host, agent) else {
                continue;
            };
            let same = shared.iter_mut().find(|shared| {
                let first = self.known(shared.newest, agent);
                first.is_some_and(|first| is_same_plan(&first.account, &known.account))
            });
            let Some(same) = same else {
                shared.push(Shared {
                    hosts: vec![host],
                    newest: host,
                });
                continue;
            };
            same.hosts.push(host);
            let newest = self.known(same.newest, agent);
            if newest.is_none_or(|newest| known.read_at > newest.read_at) {
                same.newest = host;
            }
        }
        shared
    }

    fn plan(&self, agent: UsageAgent, shared: Shared, now: Timestamp) -> Option<Plan> {
        let kept = self.kept(shared.newest, agent)?;
        let known = kept.known.as_ref()?;
        let old = if !shared.newest.is_reached {
            Some(OldUsage::Offline(shared.newest.name.clone()))
        } else if known.is_last_known && agent == UsageAgent::Antigravity {
            Some(OldUsage::TurnedOff)
        } else {
            let is_old = known.is_last_known || kept.why.is_some();
            is_old.then_some(OldUsage::NotUpdated)
        };
        let mut reading = shared.hosts.iter();
        let is_reading = reading.any(|host| {
            let kept = self.kept(host, agent);
            host.is_reached && kept.is_some_and(|kept| kept.is_under_way)
        });
        Some(Plan {
            agent,
            account: known.account.clone(),
            read_at: known.read_at,
            limits: known.limits_at(now),
            old,
            is_reading,
            may_refresh: shared.to_ask().is_some() && !is_reading,
            hosts: shared
                .hosts
                .iter()
                .map(|host| (host.id.clone(), host.name.clone()))
                .collect(),
        })
    }

    pub fn news(
        &self,
        host: &HostId,
        agent: UsageAgent,
        hosts: &[Host],
        now: Timestamp,
    ) -> Vec<UsageNews> {
        let mut shared = self.shared(agent, hosts).into_iter();
        let shared = shared.find(|shared| shared.hosts.iter().any(|it| it.id == *host));
        let Some(shared) = shared else {
            return Vec::new();
        };
        let known = self.known(shared.newest, agent);
        let crossed = known.map(|known| known.crossed.clone()).unwrap_or_default();
        let plan = self.plan(agent, shared, now);
        let Some(plan) = plan.filter(|plan| plan.old.is_none()) else {
            return Vec::new();
        };
        let mut news = Vec::new();
        for (limit, crossed) in plan.limits.iter().zip(crossed) {
            let Some(resets_at) = limit.resets_at.filter(|_| !limit.is_over) else {
                continue;
            };
            news.extend(crossed.into_iter().map(|threshold| UsageNews {
                agent,
                period: limit.period,
                models: limit.models,
                threshold,
                resets_at,
            }));
        }
        news
    }

    pub fn cards(&self, hosts: &[Host], now: Timestamp) -> Vec<UsageCard> {
        let mut cards = Vec::new();
        let mut too_old: Vec<UsageCard> = Vec::new();
        for agent in UsageAgent::ALL {
            let before = cards.len();
            let shared = self.shared(agent, hosts).into_iter();
            let plans = shared.filter_map(|shared| self.plan(agent, shared, now));
            cards.extend(plans.map(UsageCard::Plan));
            let mut is_reading = false;
            for host in hosts.iter().filter(|host| host.is_reached) {
                let Some(kept) = self.kept(host, agent) else {
                    continue;
                };
                if kept.known.is_some() {
                    continue;
                }
                is_reading |= kept.is_reading();
                let (id, name) = (host.id.clone(), host.name.clone());
                match kept.why {
                    Some(Why::HostTooOld) => {
                        let card = UsageCard::HostTooOld { host: id, name };
                        if !too_old.contains(&card) {
                            too_old.push(card);
                        }
                    }
                    Some(Why::No(why)) => cards.push(UsageCard::Nothing {
                        agent,
                        host: id,
                        name,
                        why,
                        is_reading: self.is_seen && kept.is_reading(),
                    }),
                    Some(Why::NotHere) | None => {}
                }
            }
            let may_be_here = agent != UsageAgent::Antigravity;
            if is_reading && may_be_here && self.is_seen && cards.len() == before {
                cards.push(UsageCard::Reading(agent));
            }
        }
        cards.extend(too_old);
        cards
    }
}

impl Shared<'_> {
    fn to_ask(&self) -> Option<HostId> {
        let newest = Some(self.newest).filter(|host| host.is_reached);
        let host = newest.or_else(|| self.hosts.iter().copied().find(|host| host.is_reached));
        host.map(|host| host.id.clone())
    }
}
