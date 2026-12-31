use std::time::Duration;

use jiff::Timestamp;

const INTERVAL: Duration = Duration::from_mins(15);
const TRIES: u8 = 2;

#[derive(Default)]
pub(crate) struct UsagePace {
    last: Option<Timestamp>,
    tries: u8,
    was_cut_off: bool,
    has_none: bool,
}

impl UsagePace {
    pub fn next(&mut self, now: Timestamp) -> Option<Timestamp> {
        if self.has_none {
            return None;
        }
        self.last = self.last.map(|last| last.min(now));
        Some(self.last.map_or(now, |last| {
            last.checked_add(INTERVAL).unwrap_or(Timestamp::MAX)
        }))
    }

    pub fn starts(&mut self, now: Timestamp) {
        self.tries = match self.last {
            Some(_) => 1,
            None => self.tries.saturating_add(1),
        };
        self.last = Some(now);
        self.was_cut_off = false;
    }

    pub fn cut_off(&mut self) {
        self.was_cut_off = true;
    }

    pub fn heard(&mut self, has_none: bool) {
        self.has_none = has_none;
    }

    pub fn arrives(&mut self) {
        self.has_none = false;
        if std::mem::take(&mut self.was_cut_off) && self.tries < TRIES {
            self.last = None;
        }
    }
}
