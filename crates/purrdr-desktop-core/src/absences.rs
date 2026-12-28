use std::collections::{HashMap, HashSet};
use std::time::Duration;

use tokio::time::sleep;

use crate::HostId;
use crate::runner::{Hold, Work};
use crate::services::Clock;

const MINUTE: Duration = Duration::from_secs(60);
const TOO_LONG: u32 = 15;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Presence {
    Here,
    Away,
    Answers,
    GivenUp,
}

pub(crate) struct ToCount {
    pub host: HostId,
    pub number: u64,
}

#[derive(Default)]
pub(crate) struct Absences {
    last: u64,
    met: HashSet<HostId>,
    told: HashSet<HostId>,
    away: HashMap<HostId, Absence>,
}

enum Absence {
    Counting {
        number: u64,
        _stops_when_dropped: Hold,
    },
    Long,
}

impl Absences {
    pub fn came_back(&mut self, host: &HostId) -> bool {
        self.met.insert(host.clone());
        self.away.remove(host);
        self.told.remove(host)
    }

    pub fn answered(&mut self, host: &HostId) {
        self.away.remove(host);
    }

    pub fn gave_up(&mut self, host: &HostId) {
        self.met.remove(host);
        self.away.remove(host);
        self.told.remove(host);
    }

    pub fn went_away(&mut self, host: &HostId) -> Option<Work> {
        if !self.met.contains(host) || self.away.contains_key(host) {
            return None;
        }
        self.last += 1;
        let (number, hold) = (self.last, Hold::new());
        let to_count = ToCount {
            host: host.clone(),
            number,
        };
        let work = Work::CountAbsence(to_count, hold.held());
        let counting = Absence::Counting {
            number,
            _stops_when_dropped: hold,
        };
        self.away.insert(host.clone(), counting);
        Some(work)
    }

    pub fn lasted_long(&mut self, counted: &ToCount) -> bool {
        match self.away.get_mut(&counted.host) {
            Some(absence) if absence.is_counted_by(counted.number) => {
                *absence = Absence::Long;
                true
            }
            _ => false,
        }
    }

    pub fn was_told(&mut self, host: &HostId) {
        self.told.insert(host.clone());
    }
}

impl Absence {
    fn is_counted_by(&self, wanted: u64) -> bool {
        matches!(self, Self::Counting { number, .. } if *number == wanted)
    }
}

pub(crate) async fn too_long(clock: &Clock) {
    let mut minutes = 0;
    while minutes < TOO_LONG {
        let start = clock();
        sleep(MINUTE).await;
        let passed = clock().duration_since(start).unwrap_or_default();
        let has_slept = passed >= MINUTE * 2;
        minutes = if has_slept { 0 } else { minutes + 1 };
    }
}
