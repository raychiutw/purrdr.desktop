use purrdr_relay_client::RequestId;
use std::collections::{HashMap, HashSet};

use crate::HostId;
use crate::absences::{MINUTE, TOO_LONG, awake_for};
use crate::requests::ChatPlace;
use crate::runner::{Hold, Work};
use crate::services::{Clock, Event, Reporter};

pub(crate) struct ToRemind(u64);

pub(crate) type Waiting = HashMap<ChatPlace, HashSet<RequestId>>;

#[derive(Default)]
pub(crate) struct Reminders {
    last: u64,
    waits: HashMap<ChatPlace, Wait>,
    unsure: HashSet<HostId>,
}

struct Wait {
    requests: HashSet<RequestId>,
    stage: Stage,
}

enum Stage {
    Counting {
        number: u64,
        _stops_when_dropped: Hold,
    },
    Long,
    Told,
}

impl Wait {
    fn is_still(&mut self, requests: &HashSet<RequestId>) -> bool {
        let is_another = !requests.is_empty()
            && !self.requests.is_empty()
            && self.requests.is_disjoint(requests);
        if !requests.is_empty() {
            self.requests.clone_from(requests);
        }
        !is_another
    }
}

impl Reminders {
    pub fn knew(&mut self, waiting: Waiting) {
        for (place, requests) in waiting {
            let stage = Stage::Told;
            self.waits.insert(place, Wait { requests, stage });
        }
    }

    pub fn line_broke(&mut self, host: &HostId) {
        self.unsure.insert(host.clone());
    }

    pub fn is_up_to_date(&mut self, host: &HostId) {
        self.unsure.remove(host);
    }

    pub fn counted(&mut self, counted: &ToRemind) {
        for wait in self.waits.values_mut() {
            if matches!(wait.stage, Stage::Counting { number, .. } if number == counted.0) {
                wait.stage = Stage::Long;
            }
        }
    }

    pub fn follow(
        &mut self,
        waiting: Waiting,
        settling: &HashSet<ChatPlace>,
        is_connected: impl Fn(&HostId) -> bool,
    ) -> (Vec<Work>, Vec<ChatPlace>) {
        let unsure = &self.unsure;
        let is_sure = |host: &HostId| is_connected(host) && !unsure.contains(host);
        self.waits.retain(|place, wait| {
            let requests = waiting.get(place);
            !is_sure(&place.host)
                || settling.contains(place)
                || requests.is_some_and(|requests| wait.is_still(requests))
        });
        let mut works = Vec::new();
        for (place, requests) in waiting {
            if !is_sure(&place.host) || self.waits.contains_key(&place) {
                continue;
            }
            self.last += 1;
            let (number, hold) = (self.last, Hold::new());
            works.push(Work::CountWait(ToRemind(number), hold.held()));
            let stage = Stage::Counting {
                number,
                _stops_when_dropped: hold,
            };
            self.waits.insert(place, Wait { requests, stage });
        }
        let mut long = Vec::new();
        for (place, wait) in &mut self.waits {
            let is_settled = is_sure(&place.host) && !settling.contains(place);
            if matches!(wait.stage, Stage::Long) && is_settled {
                wait.stage = Stage::Told;
                long.push(place.clone());
            }
        }
        (works, long)
    }
}

impl ToRemind {
    pub async fn run(self, clock: Clock, reporter: Reporter) {
        awake_for(TOO_LONG, MINUTE, &clock).await;
        reporter.report(Event::WaitCounted(self));
    }
}
