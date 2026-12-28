use std::time::{Duration, Instant};

use gpui_kit::WindowId;
use gpui_kit::profiler::{FrameEvent, FrameTiming, PresentTiming};
use purrdr_desktop_validation::frame_times::FrameTimes;

const REFRESH: Duration = Duration::from_micros(16_667);

struct Recording {
    start: Instant,
    times: FrameTimes,
}

#[derive(Clone, Copy)]
struct Frame {
    signal: Option<u64>,
    draw: u64,
    submit: u64,
    shown: u64,
    interval: Option<u64>,
}

impl Recording {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            times: FrameTimes::default(),
        }
    }

    fn at(&self, ms: u64) -> Instant {
        self.start + Duration::from_millis(ms)
    }

    fn scrolled(&mut self, ms: u64, paced: bool) {
        let at = self.at(ms);
        self.times.mark_active(at, paced);
    }

    fn frame(&mut self, frame: Frame) {
        let window_id = WindowId::from(1);
        self.times.record(FrameEvent::Draw(FrameTiming {
            window_id,
            dirty_at: None,
            invalidations: 1,
            draw_start: self.at(frame.draw),
            draw_end: self.at(frame.submit),
            refresh_interval: Some(REFRESH),
            signal_at: frame.signal.map(|ms| self.at(ms)),
            phases: Default::default(),
        }));
        self.times.record(FrameEvent::Present(PresentTiming {
            window_id,
            present_start: self.at(frame.submit),
            present_end: self.at(frame.shown),
            animation_interval: frame.interval.map(Duration::from_millis),
        }));
    }
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

#[test]
fn summarizes_a_hundred_scrolled_frames() {
    let mut recording = Recording::new();
    for work in (1..=100).rev() {
        let signal = work * 1_000;
        recording.scrolled(signal + 1, false);
        recording.frame(Frame {
            signal: Some(signal),
            draw: signal,
            submit: signal + work,
            shown: signal + work + 2,
            interval: None,
        });
    }

    let report = recording.times.report();
    let work = report.work.expect("有捲動的格");
    assert_eq!(work.count, 100);
    assert_eq!(work.median, ms(50));
    assert_eq!(work.p95, ms(95));
    assert_eq!(work.p99, ms(99));
    assert_eq!(work.max, ms(100));
    assert_eq!(report.submit.expect("有送出時間").median, ms(2));
    assert_eq!(report.over_budget, 84);
    assert_eq!(report.refresh_interval, Some(REFRESH));
}

#[test]
fn idle_redraws_are_left_out() {
    let mut recording = Recording::new();
    recording.scrolled(5, false);
    let idle = Frame {
        signal: Some(10),
        draw: 10,
        submit: 90,
        shown: 91,
        interval: None,
    };
    recording.frame(idle);
    assert_eq!(recording.times.report().work, None);
}

#[test]
fn the_time_between_frames_counts_only_while_scrolling_continuously() {
    let mut recording = Recording::new();
    let frame = |start, interval| Frame {
        signal: Some(start),
        draw: start,
        submit: start + 4,
        shown: start + 5,
        interval: Some(interval),
    };
    recording.scrolled(101, false);
    recording.frame(frame(100, 900));
    recording.scrolled(201, true);
    recording.frame(frame(200, 800));
    recording.scrolled(217, true);
    recording.frame(frame(216, 16));
    recording.frame(frame(300, 84));
    recording.scrolled(401, true);
    recording.frame(frame(400, 100));

    let report = recording.times.report();
    assert_eq!(report.work.expect("有捲動的格").count, 4);
    let interval = report.interval.expect("有連續捲動的格");
    assert_eq!((interval.count, interval.max), (1, ms(16)));
}

#[test]
fn a_frame_without_a_display_signal_is_measured_from_its_draw() {
    let mut recording = Recording::new();
    recording.scrolled(21, false);
    recording.frame(Frame {
        signal: None,
        draw: 20,
        submit: 27,
        shown: 28,
        interval: None,
    });

    let report = recording.times.report();
    assert_eq!(report.work.expect("有捲動的格").median, ms(7));
    assert_eq!(report.without_signal, 1);
    assert_eq!(report.over_budget, 0);
}
