use std::collections::{HashMap, HashSet};
use std::time::Duration;

use tokio::time::sleep;

use crate::HostId;
use crate::runner::{Hold, Work};
use crate::services::{Clock, Event, Reporter};

const MINUTE: Duration = Duration::from_secs(60);
const TOO_LONG: u32 = 15;
const SETTLING: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Presence {
    Here,
    Away,
    Answers,
    GivenUp,
}

pub(crate) struct ToCount {
    pub host: HostId,
    number: u64,
    lasting: Lasting,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lasting {
    Away,
    Back,
}

#[derive(Default)]
pub(crate) struct Absences {
    last: u64,
    met: HashSet<HostId>,
    told: HashSet<HostId>,
    away: HashMap<HostId, Absence>,
}

enum Absence {
    Counting(Count),
    Long,
    Returning(Count),
}

struct Count {
    number: u64,
    _stops_when_dropped: Hold,
}

impl Absences {
    pub fn came_back(&mut self, host: &HostId) -> Option<Work> {
        self.met.insert(host.clone());
        if !self.told.contains(host) {
            self.away.remove(host);
            return None;
        }
        if matches!(self.away.get(host), Some(Absence::Returning(_))) {
            return None;
        }
        let (count, work) = self.count(host, Lasting::Back);
        self.away.insert(host.clone(), Absence::Returning(count));
        Some(work)
    }

    pub fn went_away(&mut self, host: &HostId) -> Option<Work> {
        match self.away.get_mut(host) {
            Some(absence @ Absence::Returning(_)) => *absence = Absence::Long,
            None if self.met.contains(host) => {
                let (count, work) = self.count(host, Lasting::Away);
                self.away.insert(host.clone(), Absence::Counting(count));
                return Some(work);
            }
            _ => {}
        }
        None
    }

    pub fn answered(&mut self, host: &HostId) {
        self.away.remove(host);
    }

    pub fn gave_up(&mut self, host: &HostId) {
        self.met.remove(host);
        self.away.remove(host);
        self.told.remove(host);
    }

    pub fn was_told(&mut self, host: &HostId) {
        self.told.insert(host.clone());
    }

    pub fn counted(&mut self, counted: &ToCount) -> Option<Lasting> {
        let host = &counted.host;
        match self.away.get(host)? {
            Absence::Counting(count) if count.number == counted.number => {
                self.away.insert(host.clone(), Absence::Long);
            }
            Absence::Returning(count) if count.number == counted.number => {
                self.away.remove(host);
                self.told.remove(host);
            }
            _ => return None,
        }
        Some(counted.lasting)
    }

    fn count(&mut self, host: &HostId, lasting: Lasting) -> (Count, Work) {
        self.last += 1;
        let (number, hold) = (self.last, Hold::new());
        let to_count = ToCount {
            host: host.clone(),
            number,
            lasting,
        };
        let work = Work::Count(to_count, hold.held());
        let count = Count {
            number,
            _stops_when_dropped: hold,
        };
        (count, work)
    }
}

impl ToCount {
    pub async fn run(self, clock: Clock, reporter: Reporter) {
        match self.lasting {
            Lasting::Away => too_long(&clock).await,
            Lasting::Back => sleep(SETTLING).await,
        }
        reporter.report(Event::Counted(self));
    }
}

async fn too_long(clock: &Clock) {
    let mut minutes = 0;
    while minutes < TOO_LONG {
        let start = clock();
        sleep(MINUTE).await;
        let passed = clock().duration_since(start).unwrap_or_default();
        let has_slept = passed >= MINUTE * 2;
        minutes = if has_slept { 0 } else { minutes + 1 };
    }
}
