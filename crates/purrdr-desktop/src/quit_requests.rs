use std::cell::Cell;
use std::rc::Rc;

use async_channel::{Sender, bounded};
use gpui_kit::{App, Global};

use crate::app;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuitAskedBy {
    Person,
    System,
}

#[derive(Clone)]
pub struct QuitRequests {
    asks_first: Rc<Cell<bool>>,
    asked: Sender<()>,
}

impl Global for QuitRequests {}

impl QuitRequests {
    pub fn new(cx: &mut App) -> Self {
        let (asked, was_asked) = bounded(1);
        let requests = Self {
            asks_first: Rc::new(Cell::new(app::would_lose_by_quitting(cx))),
            asked,
        };
        cx.set_global(requests.clone());
        cx.spawn(async move |cx| {
            while was_asked.recv().await.is_ok() {
                cx.update(app::quit);
            }
        })
        .detach();
        requests
    }

    pub fn may_quit(&self, by: QuitAskedBy) -> bool {
        if by == QuitAskedBy::System || !self.asks_first.get() {
            return true;
        }
        self.asked.try_send(()).ok();
        false
    }
}

pub fn ask_first(asks: bool, cx: &App) {
    if let Some(requests) = cx.try_global::<QuitRequests>() {
        requests.asks_first.set(asks);
    }
}
