use std::time::Duration;

use jiff::Timestamp;

const INTERVAL: Duration = Duration::from_mins(15);

#[derive(Default)]
pub(crate) struct UsagePace {
    last: Option<Timestamp>,
    has_none: bool,
}

impl UsagePace {
    pub fn next(&mut self, now: Timestamp) -> Option<Timestamp> {
        if self.has_none {
            return None;
        }
        self.last = self.last.map(|last| last.min(now));
        let next = |last: Timestamp| last.checked_add(INTERVAL).unwrap_or(Timestamp::MAX);
        Some(self.last.map_or(now, next))
    }

    pub fn starts(&mut self, now: Timestamp) {
        self.last = Some(now);
    }

    pub fn heard(&mut self, has_none: bool) {
        self.has_none = has_none;
    }

    pub fn arrives(&mut self) {
        self.has_none = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_set_back_does_not_stop_the_readings() {
        let now: Timestamp = "2025-12-05T04:00:00Z".parse().expect("時間");
        let earlier: Timestamp = "2025-12-01T04:00:00Z".parse().expect("時間");
        let mut pace = UsagePace::default();
        pace.starts(now);
        let expected = "2025-12-01T04:15:00Z".parse().ok();
        assert_eq!(pace.next(earlier), expected);
    }
}
