use std::cell::Cell;
use std::rc::Rc;

use async_channel::{Sender, TrySendError, bounded};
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
        matches!(self.asked.try_send(()), Err(TrySendError::Closed(())))
    }
}

pub fn ask_first(asks: bool, cx: &App) {
    if let Some(requests) = cx.try_global::<QuitRequests>() {
        requests.asks_first.set(asks);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asking_first(asked: Sender<()>) -> QuitRequests {
        QuitRequests {
            asks_first: Rc::new(Cell::new(true)),
            asked,
        }
    }

    #[test]
    fn asking_again_while_it_is_being_asked_does_not_quit() {
        let (asked, _was_asked) = bounded(1);
        let requests = asking_first(asked);
        assert!(!requests.may_quit(QuitAskedBy::Person));
        assert!(!requests.may_quit(QuitAskedBy::Person));
    }

    #[test]
    fn it_quits_when_nobody_is_left_to_ask() {
        let (asked, was_asked) = bounded(1);
        drop(was_asked);
        assert!(asking_first(asked).may_quit(QuitAskedBy::Person));
    }
}
