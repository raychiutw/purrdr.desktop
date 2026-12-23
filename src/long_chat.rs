use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::ElementExt;
use gpui_kit::component::button::{Button, Toggle, ToggleGroup};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::profiler::{self, FrameTimingCollector};
use gpui_kit::{
    App, Bounds, ClipboardItem, Context, Entity, ListOffset, Pixels, PlatformInput, ScrollDelta,
    ScrollEvent, SharedString, Task, TestSupportExt, Window, div, point, px,
};

use crate::build_info;
use crate::frame_times::{FrameReport, FrameTimes, Summary};
use crate::long_chat_messages::{self, INITIAL_COUNT};

const ESTIMATED_MESSAGE_HEIGHT: Pixels = px(370.);
const LARGEST_IMMEDIATE_MARKDOWN: usize = 4 * 1024;
const RATES: [u32; 3] = [1, 5, 20];
const COLLECT_EVERY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoScroll {
    Slow,
    Fast,
}

impl AutoScroll {
    fn pixels_per_frame(self) -> Pixels {
        match self {
            Self::Slow => px(24.),
            Self::Fast => px(240.),
        }
    }
}

struct Row {
    author: &'static str,
    markdown: SharedString,
    parsed_ahead: Option<Entity<TextViewState>>,
}

impl Row {
    fn new(index: usize, cx: &mut App) -> Self {
        let message = long_chat_messages::message(index);
        let parsed_ahead = (message.markdown.len() > LARGEST_IMMEDIATE_MARKDOWN)
            .then(|| cx.new(|cx| TextViewState::markdown(&message.markdown, cx)));
        Self {
            author: message.author,
            markdown: message.markdown.into(),
            parsed_ahead,
        }
    }

    fn text(&self, index: usize) -> TextView {
        match &self.parsed_ahead {
            Some(parsed) => TextView::new(parsed),
            None => TextView::markdown(("long-chat-text", index), self.markdown.clone()),
        }
    }
}

#[derive(Clone, Copy)]
struct Viewport {
    bounds: Bounds<Pixels>,
    top: ListOffset,
}

pub struct LongChat {
    rows: Rc<RefCell<Vec<Row>>>,
    scroller: Entity<MessageScrollerState>,
    viewport: Rc<Cell<Option<Viewport>>>,
    per_second: u32,
    appending: Option<Task<()>>,
    appended: bool,
    auto_scroll: Option<AutoScroll>,
    scrolls_down: bool,
    step_scheduled: bool,
    times: FrameTimes,
    collector: FrameTimingCollector,
    _collecting: Task<()>,
}

struct Phase {
    name: &'static str,
    auto_scroll: Option<AutoScroll>,
    per_second: u32,
    seconds: u64,
}

const PHASES: [Phase; 4] = [
    Phase {
        name: "停在最底,每秒加入 5 則",
        auto_scroll: None,
        per_second: 5,
        seconds: 10,
    },
    Phase {
        name: "停在最底,每秒加入 20 則",
        auto_scroll: None,
        per_second: 20,
        seconds: 10,
    },
    Phase {
        name: "慢速往上捲,每秒加入 5 則",
        auto_scroll: Some(AutoScroll::Slow),
        per_second: 5,
        seconds: 20,
    },
    Phase {
        name: "快速往上捲,每秒加入 5 則",
        auto_scroll: Some(AutoScroll::Fast),
        per_second: 5,
        seconds: 20,
    },
];

impl LongChat {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        profiler::set_trace_enabled(true);
        let collecting = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(COLLECT_EVERY).await;
                if this.update(cx, |this, cx| this.collect(cx)).is_err() {
                    break;
                }
            }
        });
        Self {
            rows: Rc::new(RefCell::new(
                (0..INITIAL_COUNT)
                    .map(|index| Row::new(index, cx))
                    .collect(),
            )),
            scroller: cx.new(|cx| {
                MessageScrollerState::new(INITIAL_COUNT, cx)
                    .with_uniform_item_height(ESTIMATED_MESSAGE_HEIGHT)
            }),
            viewport: Rc::default(),
            per_second: 5,
            appending: None,
            appended: false,
            auto_scroll: None,
            scrolls_down: false,
            step_scheduled: false,
            times: FrameTimes::default(),
            collector: FrameTimingCollector::new(),
            _collecting: collecting,
        }
    }

    pub fn scroller(&self) -> &Entity<MessageScrollerState> {
        &self.scroller
    }

    pub fn message_count(&self) -> usize {
        self.rows.borrow().len()
    }

    pub fn append_message(&mut self, cx: &mut Context<Self>) {
        let index = self.message_count();
        let row = Row::new(index, cx);
        self.rows.borrow_mut().push(row);
        self.scroller
            .update(cx, |scroller, cx| scroller.append(1, cx));
        self.appended = true;
        cx.notify();
    }

    pub fn set_appending(&mut self, appending: bool, cx: &mut Context<Self>) {
        let interval = Duration::from_secs(1) / self.per_second;
        self.appending = appending.then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(interval).await;
                    if this.update(cx, |this, cx| this.append_message(cx)).is_err() {
                        break;
                    }
                }
            })
        });
        cx.notify();
    }

    pub fn set_rate(&mut self, per_second: u32, cx: &mut Context<Self>) {
        self.per_second = per_second;
        self.set_appending(self.appending.is_some(), cx);
    }

    pub fn set_auto_scroll(&mut self, auto_scroll: Option<AutoScroll>, cx: &mut Context<Self>) {
        self.auto_scroll = auto_scroll;
        cx.notify();
    }

    pub fn write_report(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<std::io::Result<()>> {
        let environment = build_info::environment(cx.compositor_name(), window.scale_factor());
        cx.spawn(async move |this, cx| {
            let mut report = format!("{}\n{environment}\n", build_info::versions());
            for phase in &PHASES {
                let run = this.update(cx, |this, cx| {
                    this.set_auto_scroll(None, cx);
                    this.scrolls_down = false;
                    this.scroller
                        .update(cx, |scroller, cx| scroller.scroll_to_end(cx));
                    this.per_second = phase.per_second;
                    this.set_appending(true, cx);
                });
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let started = this.update(cx, |this, cx| {
                    this.set_auto_scroll(phase.auto_scroll, cx);
                    this.reset_times(cx);
                });
                cx.background_executor()
                    .timer(Duration::from_secs(phase.seconds))
                    .await;
                let finished = this.update(cx, |this, cx| {
                    this.collect(cx);
                    this.results()
                });
                let (Ok(()), Ok(()), Ok(results)) = (run, started, finished) else {
                    break;
                };
                report.push_str(&format!("\n{}\n{}\n", phase.name, results));
            }
            std::fs::write(path, report)
        })
    }

    fn results(&self) -> String {
        let size = self
            .viewport
            .get()
            .map(|viewport| viewport.bounds.size)
            .unwrap_or_default();
        format!(
            "{}\n共 {} 則 · 清單 {:.0} × {:.0} 點",
            describe(&self.times.report()),
            self.message_count(),
            size.width.as_f32(),
            size.height.as_f32(),
        )
    }

    fn collect(&mut self, cx: &mut Context<Self>) {
        let before = self.times.report();
        for event in self.collector.collect_unseen() {
            self.times.record(event);
        }
        if self.times.report() != before {
            cx.notify();
        }
    }

    fn reset_times(&mut self, cx: &mut Context<Self>) {
        self.collector.collect_unseen();
        self.times = FrameTimes::default();
        cx.notify();
    }

    fn mark_activity(&mut self, cx: &App) {
        let scrolled = self
            .viewport
            .get()
            .is_some_and(|viewport| viewport.top != self.scroller.read(cx).logical_scroll_top());
        if std::mem::take(&mut self.appended) || scrolled {
            self.times
                .mark_active(Instant::now(), self.auto_scroll.is_some());
        }
    }

    fn schedule_auto_scroll(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.auto_scroll.is_none() || std::mem::replace(&mut self.step_scheduled, true) {
            return;
        }
        let this = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            let Ok(Some(event)) = this.update(cx, |this, cx| this.next_scroll(cx)) else {
                return;
            };
            window.dispatch_event(PlatformInput::Scroll(event), cx);
            this.update(cx, |_, cx| cx.notify()).ok();
        });
    }

    fn next_scroll(&mut self, cx: &App) -> Option<ScrollEvent> {
        self.step_scheduled = false;
        let distance = self.auto_scroll?.pixels_per_frame();
        let viewport = self.viewport.get()?;
        if self.scroller.read(cx).is_following_tail() {
            self.scrolls_down = false;
        } else if viewport.top == ListOffset::default() {
            self.scrolls_down = true;
        }
        let distance = if self.scrolls_down {
            -distance
        } else {
            distance
        };
        Some(ScrollEvent {
            position: viewport.bounds.center(),
            delta: ScrollDelta::Pixels(point(px(0.), distance)),
            ..Default::default()
        })
    }

    fn controls(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let auto_scrolls = [
            ("long-chat-scroll-slow", "慢", AutoScroll::Slow),
            ("long-chat-scroll-fast", "快", AutoScroll::Fast),
        ];
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(
                Switch::new("long-chat-appending")
                    .label("自動加入新訊息")
                    .checked(self.appending.is_some())
                    .on_change(
                        cx.listener(|this, checked: &bool, _, cx| this.set_appending(*checked, cx)),
                    ),
            )
            .child("每秒幾則")
            .child(
                ToggleGroup::new("long-chat-rate")
                    .segmented()
                    .single()
                    .small()
                    .accessibility_label("每秒加入幾則")
                    .children(RATES.map(|rate| {
                        Toggle::new(SharedString::from(format!("long-chat-rate-{rate}")))
                            .label(rate.to_string())
                            .checked(rate == self.per_second)
                    }))
                    .on_click(cx.listener(|this, checked: &Vec<bool>, _, cx| {
                        if let Some(rate) = checked.iter().position(|checked| *checked) {
                            this.set_rate(RATES[rate], cx);
                        } else {
                            cx.notify();
                        }
                    })),
            )
            .child("自動捲動")
            .child(
                ToggleGroup::new("long-chat-scroll")
                    .segmented()
                    .single()
                    .small()
                    .accessibility_label("自動捲動")
                    .children(auto_scrolls.map(|(id, label, scroll)| {
                        Toggle::new(id)
                            .label(label)
                            .checked(self.auto_scroll == Some(scroll))
                    }))
                    .on_click(cx.listener(move |this, checked: &Vec<bool>, _, cx| {
                        let chosen = checked.iter().position(|checked| *checked);
                        this.set_auto_scroll(chosen.map(|index| auto_scrolls[index].2), cx);
                    })),
            )
            .child(
                Button::new("long-chat-reset")
                    .small()
                    .label("時間歸零")
                    .on_click(cx.listener(|this, _, _, cx| this.reset_times(cx))),
            )
            .child(
                Button::new("long-chat-copy")
                    .small()
                    .label("拷貝結果")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let environment =
                            build_info::environment(cx.compositor_name(), window.scale_factor());
                        let text = format!(
                            "{}\n{environment}\n{}",
                            build_info::versions(),
                            this.results()
                        );
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    })),
            )
    }
}

impl Render for LongChat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.mark_activity(cx);
        self.schedule_auto_scroll(window, cx);

        let rows = self.rows.clone();
        let scroller = self.scroller.clone();
        let viewport = self.viewport.clone();
        let controls = self.controls(cx);
        let theme = cx.theme();
        let (muted, border, radius) = (theme.muted_foreground, theme.border, theme.radius);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(controls)
            .child(
                div().text_sm().text_color(muted).children(
                    self.results()
                        .lines()
                        .map(|line| div().child(line.to_string())),
                ),
            )
            .child(
                div()
                    .id("long-chat-list")
                    .test_support()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .border_1()
                    .border_color(border)
                    .rounded(radius)
                    .child(
                        MessageScroller::new(
                            "long-chat-messages",
                            scroller.clone(),
                            move |index, _, _| {
                                let row = &rows.borrow()[index];
                                div()
                                    .id(("long-chat-message", index))
                                    .test_support()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(div().text_sm().text_color(muted).child(row.author))
                                    .child(row.text(index))
                            },
                        )
                        .with_jump_button_label("跳到最新"),
                    )
                    .on_prepaint(move |bounds, _, cx| {
                        viewport.set(Some(Viewport {
                            bounds,
                            top: scroller.read(cx).logical_scroll_top(),
                        }));
                    }),
            )
    }
}

fn describe(report: &FrameReport) -> String {
    let refresh = report
        .refresh_interval
        .map_or("螢幕更新率不明".to_string(), |interval| {
            format!("螢幕 {:.1} Hz", 1. / interval.as_secs_f64())
        });
    let mut lines = vec![
        describe_summary("每格主執行緒時間", report.work),
        describe_summary("送出畫面", report.submit),
        describe_summary("自動捲動時的格間隔", report.interval),
        format!("超過一格預算 {} 格 · {refresh}", report.over_budget),
    ];
    if report.without_signal > 0 {
        lines.push(format!(
            "{} 格沒有螢幕訊號,從開始繪製起算",
            report.without_signal
        ));
    }
    lines.join("\n")
}

fn describe_summary(name: &str, summary: Option<Summary>) -> String {
    let Some(summary) = summary else {
        return format!("{name}:尚無資料");
    };
    let ms = |time: Duration| time.as_secs_f64() * 1_000.;
    format!(
        "{name}(ms):中位數 {:.2} · p95 {:.2} · p99 {:.2} · 最長 {:.2} · {} 格",
        ms(summary.median),
        ms(summary.p95),
        ms(summary.p99),
        ms(summary.max),
        summary.count,
    )
}
