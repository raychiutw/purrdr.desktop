use std::time::{Duration, Instant};

use gpui_kit::profiler::{FrameEvent, FrameTiming, PresentTiming};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub count: usize,
    pub median: Duration,
    pub p95: Duration,
    pub p99: Duration,
    pub max: Duration,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameReport {
    pub work: Option<Summary>,
    pub submit: Option<Summary>,
    pub interval: Option<Summary>,
    pub over_budget: usize,
    pub without_signal: usize,
    pub refresh_interval: Option<Duration>,
}

#[derive(Clone, Copy)]
struct ActiveMark {
    at: Instant,
    paced: bool,
}

#[derive(Default)]
pub struct FrameTimes {
    marks: Vec<ActiveMark>,
    drawn: Option<(FrameTiming, bool)>,
    previous_was_paced: bool,
    work: Vec<Duration>,
    submit: Vec<Duration>,
    interval: Vec<Duration>,
    over_budget: usize,
    without_signal: usize,
    refresh_interval: Option<Duration>,
}

impl FrameTimes {
    pub fn mark_active(&mut self, at: Instant, paced: bool) {
        self.marks.push(ActiveMark { at, paced });
    }

    pub fn record(&mut self, event: FrameEvent) {
        match event {
            FrameEvent::Draw(frame) => self.record_draw(frame),
            FrameEvent::Present(present) => self.record_present(present),
        }
    }

    fn record_draw(&mut self, frame: FrameTiming) {
        let mark = self
            .marks
            .iter()
            .rfind(|mark| mark.at >= frame.draw_start && mark.at <= frame.draw_end)
            .copied();
        self.marks.retain(|mark| mark.at > frame.draw_end);
        self.previous_was_paced &= mark.is_some_and(|mark| mark.paced);
        self.drawn = mark.map(|mark| (frame, mark.paced));
    }

    fn record_present(&mut self, present: PresentTiming) {
        let Some((frame, paced)) = self.drawn.take() else {
            return;
        };
        let submitted_at = present.present_start;
        let work = frame.work(submitted_at).unwrap_or_else(|| {
            self.without_signal += 1;
            submitted_at.saturating_duration_since(frame.draw_start)
        });
        self.over_budget += usize::from(work > frame.budget());
        self.work.push(work);
        self.submit.push(present.present_duration());
        if self.previous_was_paced {
            self.interval.extend(present.animation_interval);
        }
        self.previous_was_paced = paced;
        self.refresh_interval = frame.refresh_interval;
    }

    pub fn report(&self) -> FrameReport {
        FrameReport {
            work: summarize(&self.work),
            submit: summarize(&self.submit),
            interval: summarize(&self.interval),
            over_budget: self.over_budget,
            without_signal: self.without_signal,
            refresh_interval: self.refresh_interval,
        }
    }
}

fn summarize(samples: &[Duration]) -> Option<Summary> {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let max = *sorted.last()?;
    let percentile = |percent: usize| sorted[(sorted.len() * percent).div_ceil(100) - 1];
    Some(Summary {
        count: sorted.len(),
        median: percentile(50),
        p95: percentile(95),
        p99: percentile(99),
        max,
    })
}
