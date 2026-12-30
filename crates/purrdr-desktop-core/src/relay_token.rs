use jiff::civil::time;
use jiff::{Timestamp, ToSpan as _, ZonedDateTime};
use serde::{Deserialize, Serialize};

use crate::{Language, Text};

const THRESHOLDS: [i64; 3] = [30, 7, 1];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenNotice {
    DaysLeft(i64),
    Expired,
    NoLongerWorks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayToken {
    pub expires_at: Option<Timestamp>,
    pub notice: Option<TokenNotice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct KeptToken {
    expires_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    told: Option<i64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    no_longer_works: bool,
    pub checked_at: Timestamp,
}

impl KeptToken {
    pub fn new(expires_at: Option<Timestamp>, now: &ZonedDateTime) -> Self {
        let mut token = Self {
            expires_at,
            told: None,
            no_longer_works: false,
            checked_at: now.timestamp(),
        };
        token.told = token.passed(now);
        token
    }

    pub fn works(&mut self, expires_at: Option<Timestamp>, now: &ZonedDateTime) {
        if self.expires_at != expires_at {
            *self = Self::new(expires_at, now);
        }
        self.no_longer_works = false;
        self.checked_at = now.timestamp();
    }

    pub fn stopped_working(&mut self, now: &ZonedDateTime) {
        self.no_longer_works = true;
        self.checked_at = now.timestamp();
    }

    pub fn shown(&self, now: &ZonedDateTime) -> RelayToken {
        RelayToken {
            expires_at: self.expires_at,
            notice: self.notice(now),
        }
    }

    pub fn take_news(&mut self, now: &ZonedDateTime) -> Option<i64> {
        let days_left = self.days_left(now).filter(|_| !self.no_longer_works)?;
        let passed = self.passed(now)?;
        if self.told.is_some_and(|told| told <= passed) {
            return None;
        }
        self.told = Some(passed);
        Some(days_left)
    }

    pub fn next_news(&self, now: &ZonedDateTime) -> Option<Timestamp> {
        let expires_at = self.expires_at.filter(|_| !self.no_longer_works)?;
        let coming = THRESHOLDS.into_iter();
        let mut coming = coming.filter_map(|days| told_at(expires_at, days, now));
        coming
            .find(|at| *at > now.timestamp())
            .or(Some(expires_at).filter(|at| *at > now.timestamp()))
    }

    fn notice(&self, now: &ZonedDateTime) -> Option<TokenNotice> {
        if self.no_longer_works {
            return Some(TokenNotice::NoLongerWorks);
        }
        self.expires_at?;
        match self.days_left(now) {
            Some(days) => (days <= THRESHOLDS[0]).then_some(TokenNotice::DaysLeft(days)),
            None => Some(TokenNotice::Expired),
        }
    }

    fn days_left(&self, now: &ZonedDateTime) -> Option<i64> {
        let expires_at = self.expires_at.filter(|at| *at > now.timestamp())?;
        let expires_on = expires_at.to_zoned_datetime(now.time_zone().clone()).date();
        let left = expires_on.duration_since(now.date());
        Some(left.as_hours() / 24)
    }

    fn passed(&self, now: &ZonedDateTime) -> Option<i64> {
        let expires_at = self.expires_at?;
        let mut latest_first = THRESHOLDS.into_iter().rev();
        latest_first
            .find(|days| told_at(expires_at, *days, now).is_some_and(|at| at <= now.timestamp()))
    }
}

fn told_at(expires_at: Timestamp, days: i64, now: &ZonedDateTime) -> Option<Timestamp> {
    let zone = now.time_zone().clone();
    let expires_on = expires_at.to_zoned_datetime(zone.clone()).date();
    let day = expires_on.checked_sub(days.days()).ok()?;
    let at = day
        .to_datetime(time(10, 0, 0, 0))
        .to_zoned_datetime(zone)
        .ok()?;
    Some(at.timestamp())
}

pub(crate) fn told_in_notification(days_left: i64, language: Language) -> String {
    let when = match days_left {
        ..=0 => Text::ItExpiresToday,
        1 => Text::ItExpiresTomorrow,
        _ => Text::ItExpiresIn,
    };
    when.in_language(language)
        .replace("{count}", &days_left.to_string())
}
