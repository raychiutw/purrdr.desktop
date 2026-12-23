use std::time::Duration;

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{App, Entity, Pixels, ScrollDelta, TestAppContext, Window, WindowHandle, point, px};
use purrdr_desktop_validation::long_chat::{AutoScroll, LongChat};
use purrdr_desktop_validation::long_chat_messages::INITIAL_COUNT;

struct Tester<'a> {
    cx: &'a mut TestAppContext,
    window: WindowHandle<Root>,
    chat: Entity<LongChat>,
}

impl<'a> Tester<'a> {
    fn open(cx: &'a mut TestAppContext) -> Self {
        cx.update(gpui_kit::init);
        let mut chat = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| LongChat::new(window, cx));
            chat = Some(view.clone());
            Root::new(view, window, cx)
        });
        let mut tester = Self {
            cx,
            window,
            chat: chat.expect("視窗已建立"),
        };
        tester.settle();
        tester
    }

    fn step<R>(&mut self, action: impl FnOnce(&Entity<LongChat>, &mut Window, &mut App) -> R) -> R {
        let chat = self.chat.clone();
        let result = self
            .cx
            .update_window(self.window.into(), |_, window, cx| {
                action(&chat, window, cx)
            })
            .expect("視窗仍開著");
        self.cx.run_until_parked();
        result
    }

    fn settle(&mut self) {
        for _ in 0..3 {
            self.step(|_, window, cx| window.render_frame(cx));
        }
    }

    fn scroll(&mut self, distance: f32) {
        self.step(|_, window, cx| {
            let delta = ScrollDelta::Pixels(point(px(0.), px(distance)));
            window.scroll("long-chat-list", delta, cx);
        });
        self.settle();
    }

    fn append(&mut self, count: usize) {
        for _ in 0..count {
            self.step(|chat, _, cx| chat.update(cx, |chat, cx| chat.append_message(cx)));
            self.settle();
        }
    }

    fn click(&mut self, id: &'static str) {
        self.step(|_, window, cx| window.click(id, cx));
        self.settle();
    }

    fn pass(&mut self, time: Duration) {
        for _ in 0..time.as_millis() / 50 {
            self.cx.executor().advance_clock(Duration::from_millis(50));
            self.cx.run_until_parked();
        }
        self.settle();
    }

    fn count(&mut self) -> usize {
        self.step(|chat, _, cx| chat.read(cx).message_count())
    }

    fn following(&mut self) -> bool {
        self.step(|chat, _, cx| chat.read(cx).scroller().read(cx).is_following_tail())
    }

    fn visible_messages(&mut self) -> Vec<(usize, Pixels, Pixels)> {
        let count = self.count();
        self.step(|_, window, _| {
            let list = window.find("long-chat-list").bounds();
            (0..count)
                .rev()
                .skip_while(|index| window.try_find(("long-chat-message", *index)).is_none())
                .map_while(|index| {
                    let message = window.try_find(("long-chat-message", index))?.bounds();
                    Some((index, message.top(), message.bottom()))
                })
                .filter(|(_, top, bottom)| *bottom > list.top() && *top < list.bottom())
                .collect()
        })
    }

    fn list_bottom(&mut self) -> Pixels {
        self.step(|_, window, _| window.find("long-chat-list").bounds().bottom())
    }

    fn assert_moved(
        &mut self,
        before: &[(usize, Pixels, Pixels)],
        distance: Pixels,
        when: impl std::fmt::Display,
    ) {
        let after = self.visible_messages();
        let mut compared = 0;
        for (index, top, _) in before {
            let Some((_, now, _)) = after.iter().find(|(other, ..)| other == index) else {
                continue;
            };
            let error = (*now - *top - distance).abs();
            assert!(
                error < px(0.5),
                "{when}:第 {index} 則應移動 {distance:?},實際移動 {:?}",
                *now - *top
            );
            compared += 1;
        }
        assert!(compared > 0, "{when}:沒有可比較的訊息");
    }
}

#[gpui_kit::test]
fn it_opens_at_the_latest_of_ten_thousand_messages(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    assert_eq!(tester.count(), INITIAL_COUNT);
    let visible = tester.visible_messages();
    assert_eq!(visible.first().expect("有訊息").0, INITIAL_COUNT - 1);
    assert!(visible.len() < 40, "只畫看得到的訊息:{}", visible.len());
}

#[gpui_kit::test]
fn at_the_bottom_it_follows_new_messages(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    for added in 1..=16 {
        tester.append(1);
        let (index, _, bottom) = tester.visible_messages()[0];
        assert_eq!(index, INITIAL_COUNT + added - 1);
        let gap = tester.list_bottom() - bottom;
        assert!(gap >= px(0.) && gap < px(24.), "離最底 {gap:?}");
    }
    assert!(tester.following());
}

#[gpui_kit::test]
fn reading_back_stays_put_while_messages_arrive(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    for distance in [30., 700., 4_000.] {
        tester.scroll(distance);
        let before = tester.visible_messages();
        tester.append(16);
        assert_eq!(tester.visible_messages(), before);
        assert!(!tester.following());
    }
}

#[gpui_kit::test]
fn scrolling_back_moves_by_exactly_the_scrolled_distance(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.scroll(300.);
    for step in 0..200 {
        let before = tester.visible_messages();
        tester.scroll(150.);
        if step % 3 == 0 {
            tester.append(1);
        }
        tester.assert_moved(&before, px(150.), format_args!("第 {step} 次捲動"));
    }
}

#[gpui_kit::test]
fn returning_to_the_bottom_follows_again(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.scroll(900.);
    tester.append(2);
    assert!(!tester.following());
    for _ in 0..20 {
        tester.scroll(-300.);
    }
    assert!(tester.following());
    tester.append(1);
    assert_eq!(tester.visible_messages()[0].0, INITIAL_COUNT + 2);
}

#[gpui_kit::test]
fn new_messages_arrive_only_while_switched_on_and_at_the_chosen_speed(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.pass(Duration::from_secs(2));
    assert_eq!(tester.count(), INITIAL_COUNT);

    tester.click("long-chat-appending");
    tester.pass(Duration::from_secs(2));
    assert_eq!(tester.count(), INITIAL_COUNT + 10);

    tester.click("long-chat-rate-20");
    tester.pass(Duration::from_secs(1));
    assert_eq!(tester.count(), INITIAL_COUNT + 30);

    tester.click("long-chat-appending");
    tester.pass(Duration::from_secs(2));
    assert_eq!(tester.count(), INITIAL_COUNT + 30);
}

#[gpui_kit::test]
fn auto_scroll_reads_back_until_switched_off(cx: &mut TestAppContext) {
    let mut tester = Tester::open(cx);
    tester.step(|chat, _, cx| {
        chat.update(cx, |chat, cx| {
            chat.set_auto_scroll(Some(AutoScroll::Slow), cx)
        })
    });
    let frame = |tester: &mut Tester| {
        tester.step(|_, window, cx| {
            window.simulate_next_frame(cx);
            window.render_frame(cx);
        })
    };
    frame(&mut tester);
    let before = tester.visible_messages();
    for _ in 0..4 {
        frame(&mut tester);
    }
    tester.assert_moved(&before, px(96.), "自動捲動 4 格");

    tester.step(|chat, _, cx| chat.update(cx, |chat, cx| chat.set_auto_scroll(None, cx)));
    frame(&mut tester);
    let before = tester.visible_messages();
    for _ in 0..4 {
        frame(&mut tester);
    }
    assert_eq!(tester.visible_messages(), before);
}
