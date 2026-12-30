use std::cmp::Reverse;
use std::collections::HashMap;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use purrdr_relay_client::{Error, HostRelay, HostRelayState, RELAY_DAILY_MESSAGES};

use crate::{Host, HostId, RelayService};

const NEARLY_USED: u64 = 80;
const SECONDS_A_DAY: i64 = 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaLevel {
    Fine,
    NearlyUsed,
    UsedUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRelayUsage {
    Offline,
    HostTooOld,
    NotRead,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRelayUsage {
    pub host: HostId,
    pub name: String,
    pub messages: Option<u64>,
    pub why: Option<NoRelayUsage>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelayQuota {
    pub address: String,
    pub account: Option<String>,
    pub hosts: Vec<HostRelayUsage>,
    pub read_at: Option<Timestamp>,
    pub resets_at: Timestamp,
    pub is_refused: bool,
    pub is_reading: bool,
    pub may_refresh: bool,
}

#[derive(Default)]
pub(crate) struct RelayQuotas {
    is_seen: bool,
    kept: HashMap<HostId, Kept>,
}

#[derive(Default)]
struct Kept {
    known: Option<Known>,
    why: Option<NoRelayUsage>,
    is_asked: bool,
    is_under_way: bool,
    was_reached: bool,
}

struct Known {
    messages: u64,
    is_refused: bool,
    read_at: Timestamp,
}

impl HostRelayUsage {
    pub fn is_old(&self) -> bool {
        self.messages.is_some() && self.why == Some(NoRelayUsage::NotRead)
    }
}

impl RelayQuota {
    pub const DAILY: u64 = RELAY_DAILY_MESSAGES;

    pub fn used(&self) -> u64 {
        let counted = self.hosts.iter().filter_map(|host| host.messages);
        counted.fold(0, u64::saturating_add)
    }

    pub fn has_numbers(&self) -> bool {
        self.hosts.iter().any(|host| host.messages.is_some())
    }

    pub fn is_old(&self) -> bool {
        self.hosts.iter().any(HostRelayUsage::is_old)
    }

    pub fn not_counted(&self) -> impl Iterator<Item = &HostRelayUsage> {
        self.hosts.iter().filter(|host| host.messages.is_none())
    }

    pub fn share(&self) -> u64 {
        let used = self.used();
        let rounded = used.saturating_mul(100).saturating_add(Self::DAILY / 2) / Self::DAILY;
        match used < Self::DAILY {
            true => rounded.min(99),
            false => used.saturating_mul(100) / Self::DAILY,
        }
    }

    pub fn told_share(&self) -> String {
        match self.share() {
            0 if self.used() > 0 => "<1%".to_owned(),
            share => format!("{share}%"),
        }
    }

    pub fn level(&self) -> QuotaLevel {
        let used = self.used();
        if self.is_refused || used >= Self::DAILY {
            QuotaLevel::UsedUp
        } else if used >= Self::DAILY / 100 * NEARLY_USED {
            QuotaLevel::NearlyUsed
        } else {
            QuotaLevel::Fine
        }
    }
}

fn day(at: Timestamp) -> i64 {
    at.as_second().div_euclid(SECONDS_A_DAY)
}

fn next_reset(now: Timestamp) -> Timestamp {
    Timestamp::from_second((day(now) + 1) * SECONDS_A_DAY).unwrap_or(Timestamp::MAX)
}

fn relay_of(host: &Host) -> Option<&str> {
    let in_use = host.method_in_use().relay.as_deref();
    in_use.or_else(|| host.relays().next())
}

impl Known {
    fn new(relay: &HostRelay, now: Timestamp) -> Option<Self> {
        let is_off = matches!(
            relay.state,
            HostRelayState::NotConfigured | HostRelayState::Disabled
        );
        let today = now.to_zoned_datetime(TimeZone::UTC).date().to_string();
        let messages = match &relay.usage {
            Some(usage) if usage.date >= today => usage.messages(),
            Some(_) => 0,
            None if is_off => 0,
            None => return None,
        };
        Some(Self {
            messages,
            is_refused: relay.is_out_of_quota,
            read_at: now,
        })
    }
}

impl Kept {
    fn today(&self, now: Timestamp) -> Option<&Known> {
        let known = self.known.as_ref();
        known.filter(|known| day(known.read_at) == day(now))
    }
}

impl RelayQuotas {
    pub fn see(&mut self, is_seen: bool) {
        self.is_seen = is_seen;
        if is_seen {
            self.read_all_again();
        }
    }

    pub fn read_all_again(&mut self) {
        for kept in self.kept.values_mut() {
            kept.is_asked = true;
        }
    }

    pub fn read_again(&mut self, address: &str, hosts: &[Host]) {
        for host in hosts.iter().filter(|host| relay_of(host) == Some(address)) {
            if let Some(kept) = self.kept.get_mut(&host.id) {
                kept.is_asked = true;
            }
        }
    }

    pub fn heard(&mut self, host: &HostId, read: Result<HostRelay, Error>, now: Timestamp) {
        let Some(kept) = self.kept.get_mut(host) else {
            return;
        };
        kept.is_under_way = false;
        kept.why = match read {
            Ok(relay) => match Known::new(&relay, now) {
                Some(known) => {
                    kept.known = Some(known);
                    None
                }
                None => Some(NoRelayUsage::NotRead),
            },
            Err(Error::HostTooOld) => {
                kept.known = None;
                Some(NoRelayUsage::HostTooOld)
            }
            Err(_) => Some(NoRelayUsage::NotRead),
        };
    }

    pub fn due(&mut self, hosts: &[Host], now: Timestamp) -> Vec<HostId> {
        let uses_relay = |host: &&Host| relay_of(host).is_some();
        let hosts: Vec<_> = hosts.iter().filter(uses_relay).collect();
        self.kept
            .retain(|id, _| hosts.iter().any(|host| host.id == *id));
        let mut due = Vec::new();
        for host in hosts {
            let kept = self.kept.entry(host.id.clone()).or_default();
            let has_arrived = host.is_reached && !kept.was_reached;
            kept.was_reached = host.is_reached;
            if has_arrived || !host.is_reached {
                kept.is_under_way = false;
            }
            let is_yesterdays = kept.known.is_some() && kept.today(now).is_none();
            if is_yesterdays {
                kept.known = None;
            }
            kept.is_asked |= has_arrived || is_yesterdays;
            if self.is_seen && host.is_reached && !kept.is_under_way && kept.is_asked {
                kept.is_asked = false;
                kept.is_under_way = true;
                due.push(host.id.clone());
            }
        }
        due
    }

    pub fn shown(
        &self,
        services: &[RelayService],
        hosts: &[Host],
        now: Timestamp,
    ) -> Vec<RelayQuota> {
        let mut relays: Vec<_> = services
            .iter()
            .map(|service| (service.address.as_str(), service.account.as_ref()))
            .collect();
        for address in hosts.iter().filter_map(relay_of) {
            if relays.iter().all(|(relay, _)| *relay != address) {
                relays.push((address, None));
            }
        }
        let quotas = relays.into_iter().map(|(address, account)| {
            let using = hosts.iter();
            let using = using.filter(|host| relay_of(host) == Some(address));
            let using: Vec<_> = using
                .filter_map(|host| Some((host, self.kept.get(&host.id)?)))
                .collect();
            let known = using.iter().filter_map(|(_, kept)| kept.today(now));
            let mut shown: Vec<_> = using
                .iter()
                .map(|(host, kept)| HostRelayUsage {
                    host: host.id.clone(),
                    name: host.name.clone(),
                    messages: kept.today(now).map(|known| known.messages),
                    why: match host.is_reached {
                        true => kept.why,
                        false => Some(NoRelayUsage::Offline),
                    },
                })
                .collect();
            shown.sort_by_key(|host| Reverse(host.messages));
            let mut reached = using.iter().filter(|(host, _)| host.is_reached);
            let is_reading = using.iter().any(|(_, kept)| kept.is_under_way);
            RelayQuota {
                address: address.to_owned(),
                account: account
                    .map(|account| account.name.clone())
                    .filter(|name| !name.is_empty()),
                hosts: shown,
                read_at: known.clone().map(|known| known.read_at).min(),
                resets_at: next_reset(now),
                is_refused: known.clone().any(|known| known.is_refused),
                is_reading,
                may_refresh: !is_reading && reached.next().is_some(),
            }
        });
        quotas.collect()
    }
}
