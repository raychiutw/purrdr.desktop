use std::mem::replace;

use jiff::ToSpan as _;
use jiff::civil::Date;
use purrdr_relay_client::{Traffic, TrafficMeter};
use serde::{Deserialize, Serialize};

use crate::{Host, HostIcon, HostId, Language};

const DAYS_KEPT: i64 = 30;
const METERS_KEPT: usize = 2;
const KILO: u64 = 1_000;
const MEGA: u64 = 1_000 * KILO;
const GIGA: u64 = 1_000 * MEGA;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrafficPeriod {
    #[default]
    Week,
    Month,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayTraffic {
    pub date: Date,
    pub received: u64,
    pub sent: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostTraffic {
    pub host: HostId,
    pub name: String,
    pub icon: HostIcon,
    pub received: u64,
    pub sent: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetworkTraffic {
    pub since: Option<Date>,
    pub hosts: Vec<HostTraffic>,
    pub only: Option<HostId>,
    pub period: TrafficPeriod,
    pub days: Vec<DayTraffic>,
    pub chosen: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrafficAct {
    ShowHost(Option<HostId>),
    ShowPeriod(TrafficPeriod),
    ChooseDay(Date),
    Reset,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct TrafficLog {
    since: Option<Date>,
    hosts: Vec<HostLog>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct HostLog {
    host: HostId,
    received: u64,
    sent: u64,
    days: Vec<DayLog>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct DayLog {
    date: Date,
    received: u64,
    sent: u64,
}

struct Metered {
    host: HostId,
    meter: TrafficMeter,
    counted: Traffic,
}

pub(crate) struct Traffics {
    log: TrafficLog,
    meters: Vec<Metered>,
    only: Option<HostId>,
    period: TrafficPeriod,
    chosen: Option<Date>,
    is_waiting: bool,
}

impl TrafficPeriod {
    pub fn days(self) -> i64 {
        match self {
            Self::Week => 7,
            Self::Month => 30,
        }
    }
}

impl NetworkTraffic {
    pub fn is_empty(&self) -> bool {
        self.hosts
            .iter()
            .all(|host| host.received == 0 && host.sent == 0)
    }

    pub fn chosen_day(&self) -> Option<&DayTraffic> {
        self.days.get(self.chosen)
    }

    pub fn step(&self) -> u64 {
        let days = self.days.iter();
        let most = days.map(|day| day.received + day.sent).max().unwrap_or(0);
        let mut unit = KILO;
        loop {
            for step in [1, 2, 5].map(|times| times * unit) {
                if step.saturating_mul(2) >= most {
                    return step;
                }
            }
            let Some(next) = unit.checked_mul(10).filter(|next| *next < u64::MAX / 10) else {
                return most;
            };
            unit = next;
        }
    }
}

pub fn told_bytes(bytes: u64) -> String {
    let rounded = |unit: u64, tenfold: u64| {
        let whole = bytes / unit * tenfold;
        whole + (bytes % unit * tenfold + unit / 2) / unit
    };
    if rounded(MEGA, 1) >= KILO {
        let hundredths = rounded(GIGA, 100);
        return format!("{}.{:02} GB", hundredths / 100, hundredths % 100);
    }
    if rounded(KILO, 1) >= KILO {
        let tenths = rounded(MEGA, 10);
        return match (tenths / 10, tenths % 10) {
            (..10, tenth @ 1..) => format!("{}.{tenth} MB", tenths / 10),
            _ => format!("{} MB", rounded(MEGA, 1)),
        };
    }
    match bytes {
        ..KILO => format!("{bytes} B"),
        _ => format!("{} KB", rounded(KILO, 1)),
    }
}

pub fn told_date(date: Date, today: Date, language: Language) -> String {
    if date.year() != today.year() {
        return told_whole_date(date, language);
    }
    let format = match language {
        Language::English => "%b %-d",
        Language::TraditionalChinese => "%-m 月 %-d 日",
    };
    date.strftime(format).to_string()
}

pub fn told_whole_date(date: Date, language: Language) -> String {
    let format = match language {
        Language::English => "%b %-d, %Y",
        Language::TraditionalChinese => "%Y 年 %-m 月 %-d 日",
    };
    date.strftime(format).to_string()
}

impl TrafficLog {
    fn add(&mut self, host: &HostId, today: Date, received: u64, sent: u64) {
        self.since.get_or_insert(today);
        let place = self.hosts.iter().position(|log| log.host == *host);
        let place = place.unwrap_or_else(|| {
            self.hosts.push(HostLog {
                host: host.clone(),
                received: 0,
                sent: 0,
                days: Vec::new(),
            });
            self.hosts.len() - 1
        });
        let log = &mut self.hosts[place];
        log.received = log.received.saturating_add(received);
        log.sent = log.sent.saturating_add(sent);
        if let Some(day) = log.days.iter_mut().find(|day| day.date == today) {
            day.received = day.received.saturating_add(received);
            day.sent = day.sent.saturating_add(sent);
        } else {
            log.days.push(DayLog {
                date: today,
                received,
                sent,
            });
        }
    }

    fn forget_old_days(&mut self, today: Date) {
        let oldest = today.saturating_sub((DAYS_KEPT - 1).days());
        for log in &mut self.hosts {
            log.days.retain(|day| day.date >= oldest);
        }
    }

    fn of(&self, host: &HostId) -> Option<&HostLog> {
        self.hosts.iter().find(|log| log.host == *host)
    }

    fn on(&self, date: Date, only: Option<&HostId>) -> DayTraffic {
        let hosts = self.hosts.iter();
        let hosts = hosts.filter(|log| only.is_none_or(|only| log.host == *only));
        let days = hosts.flat_map(|log| &log.days);
        let mut all = DayTraffic {
            date,
            received: 0,
            sent: 0,
        };
        for day in days.filter(|day| day.date == date) {
            all.received = all.received.saturating_add(day.received);
            all.sent = all.sent.saturating_add(day.sent);
        }
        all
    }
}

impl Traffics {
    pub fn new(log: TrafficLog) -> Self {
        Self {
            log,
            meters: Vec::new(),
            only: None,
            period: TrafficPeriod::default(),
            chosen: None,
            is_waiting: false,
        }
    }

    pub fn log(&self) -> &TrafficLog {
        &self.log
    }

    pub fn follow(&mut self, host: HostId, meter: TrafficMeter, today: Date) {
        self.gather(today);
        let of_host = self.meters.iter().filter(|metered| metered.host == host);
        if of_host.count() >= METERS_KEPT {
            let mut meters = self.meters.iter();
            let oldest = meters.position(|metered| metered.host == host);
            if let Some(oldest) = oldest {
                self.meters.remove(oldest);
            }
        }
        self.meters.push(Metered {
            host,
            meter,
            counted: Traffic::default(),
        });
    }

    fn gather(&mut self, today: Date) -> bool {
        let mut has_grown = false;
        for metered in &mut self.meters {
            let read = metered.meter.read();
            let counted = replace(&mut metered.counted, read);
            let received = read.received.saturating_sub(counted.received);
            let sent = read.sent.saturating_sub(counted.sent);
            if received + sent > 0 {
                self.log.add(&metered.host, today, received, sent);
                has_grown = true;
            }
        }
        has_grown
    }

    pub fn act(&mut self, act: TrafficAct, today: Date) {
        match act {
            TrafficAct::ShowHost(only) => self.only = only,
            TrafficAct::ShowPeriod(period) => self.period = period,
            TrafficAct::ChooseDay(date) => {
                self.chosen = Some(date).filter(|date| *date != today);
            }
            TrafficAct::Reset => {
                self.gather(today);
                self.log = TrafficLog {
                    since: Some(today),
                    hosts: Vec::new(),
                };
                self.chosen = None;
            }
        }
    }

    pub fn keep(&mut self, hosts: &[Host], today: Date) -> bool {
        let is_here = |id: &HostId| hosts.iter().any(|host| host.id == *id);
        self.meters.retain(|metered| is_here(&metered.host));
        self.log.hosts.retain(|log| is_here(&log.host));
        self.only = self.only.take().filter(is_here);
        let has_grown = self.gather(today);
        self.log.forget_old_days(today);
        has_grown && !replace(&mut self.is_waiting, true)
    }

    pub fn is_due(&mut self) {
        self.is_waiting = false;
    }

    pub fn shown(&self, hosts: &[Host], today: Date) -> NetworkTraffic {
        let only = self.only.as_ref();
        let days = (0..self.period.days()).rev();
        let days = days.map(|ago| self.log.on(today.saturating_sub(ago.days()), only));
        let days: Vec<_> = days.collect();
        let mut dates = days.iter();
        let chosen = dates.position(|day| Some(day.date) == self.chosen);
        let hosts = hosts.iter().map(|host| {
            let log = self.log.of(&host.id);
            HostTraffic {
                host: host.id.clone(),
                name: host.name.clone(),
                icon: host.icon,
                received: log.map_or(0, |log| log.received),
                sent: log.map_or(0, |log| log.sent),
            }
        });
        NetworkTraffic {
            since: self.log.since,
            hosts: hosts.collect(),
            only: self.only.clone(),
            period: self.period,
            chosen: chosen.unwrap_or(days.len() - 1),
            days,
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn bytes_are_told_in_the_unit_that_fits() {
        let told = [
            (0, "0 B"),
            (999, "999 B"),
            (1_000, "1 KB"),
            (999_499, "999 KB"),
            (999_500, "1 MB"),
            (3_000_000, "3 MB"),
            (3_250_000, "3.3 MB"),
            (86_400_000, "86 MB"),
            (999_600_000, "1.00 GB"),
            (1_240_000_000, "1.24 GB"),
        ];
        for (bytes, expected) in told {
            assert_eq!(told_bytes(bytes), expected);
        }
    }

    #[test]
    fn a_date_in_another_year_has_its_year() {
        let today = date(2026, 1, 3);
        let told = |date, language| told_date(date, today, language);
        let (this, last) = (date(2026, 1, 2), date(2025, 12, 24));
        assert_eq!(told(this, Language::English), "Jan 2");
        assert_eq!(told(last, Language::English), "Dec 24, 2025");
        let chinese = Language::TraditionalChinese;
        assert_eq!(told(this, chinese), "1 月 2 日");
        assert_eq!(told(last, chinese), "2025 年 12 月 24 日");
    }

    #[test]
    fn each_day_is_kept_for_thirty_days() {
        let (host, first) = (HostId::new(), date(2026, 1, 1));
        let mut log = TrafficLog::default();
        log.add(&host, first, 100, 10);
        log.forget_old_days(date(2026, 1, 30));
        assert_eq!(log.on(first, None).received, 100);
        log.forget_old_days(date(2026, 1, 31));
        assert_eq!(log.on(first, None).received, 0);
        assert_eq!(log.of(&host).map(|log| log.received), Some(100));
    }

    #[test]
    fn the_scale_covers_the_busiest_day() {
        let with = |received| NetworkTraffic {
            days: vec![DayTraffic {
                date: date(2026, 1, 1),
                received,
                sent: 0,
            }],
            ..NetworkTraffic::default()
        };
        assert_eq!(with(0).step(), 1_000);
        assert_eq!(with(232_000_000).step(), 200_000_000);
        assert_eq!(with(100_000_000).step(), 50_000_000);
    }
}
