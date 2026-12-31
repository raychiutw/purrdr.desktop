use std::cell::OnceCell;
use std::fmt::Display;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;

use async_channel::{Receiver, Sender, unbounded};
use purrdr_desktop_core::LoginItemStatus;

#[cfg(target_os = "macos")]
#[path = "login_item/macos.rs"]
mod startup;
#[cfg(not(target_os = "macos"))]
#[path = "login_item/with_argument.rs"]
mod startup;

pub trait LoginItem {
    fn listen(&self, news: LoginItemNews);
    fn look_up(&self);
    fn turn(&self, on: bool);
}

#[derive(Clone)]
pub struct LoginItemNews(Sender<LoginItemAnswer>);

pub(crate) enum LoginItemAnswer {
    Found(LoginItemStatus),
    Turned(LoginItemStatus),
}

impl LoginItemNews {
    pub(crate) fn new() -> (Self, Receiver<LoginItemAnswer>) {
        let (news, learned) = unbounded();
        (Self(news), learned)
    }

    pub fn found(&self, status: LoginItemStatus) {
        self.0.try_send(LoginItemAnswer::Found(status)).ok();
    }

    pub fn turned(&self, status: LoginItemStatus) {
        self.0.try_send(LoginItemAnswer::Turned(status)).ok();
    }
}

enum Errand {
    LookUp,
    Turn(bool),
}

#[derive(Default)]
struct SystemLoginItem {
    news: OnceCell<LoginItemNews>,
    errands: OnceCell<mpsc::Sender<Errand>>,
}

pub fn system_login_item() -> Rc<dyn LoginItem> {
    Rc::new(SystemLoginItem::default())
}

pub(crate) fn opened_at_login() -> bool {
    startup::opened_at_login()
}

impl SystemLoginItem {
    fn send(&self, errand: Errand) -> bool {
        let errands = self.errands.get();
        errands.is_some_and(|errands| errands.send(errand).is_ok())
    }
}

impl LoginItem for SystemLoginItem {
    fn listen(&self, news: LoginItemNews) {
        self.news.set(news.clone()).ok();
        let item = startup::Item::new();
        let (errands, waiting) = mpsc::channel();
        let worker = thread::Builder::new().name("login-item".into());
        let worker = worker.spawn(move || {
            for errand in waiting {
                match errand {
                    Errand::LookUp => news.found(item.status()),
                    Errand::Turn(on) => news.turned(turn(&item, on)),
                }
            }
        });
        match worker {
            Ok(_) => drop(self.errands.set(errands)),
            Err(error) => went_wrong(&error),
        }
    }

    fn look_up(&self) {
        self.send(Errand::LookUp);
    }

    fn turn(&self, on: bool) {
        if !self.send(Errand::Turn(on))
            && let Some(news) = self.news.get()
        {
            news.turned(if on {
                LoginItemStatus::NotAdded
            } else {
                LoginItemStatus::NotRemoved
            });
        }
    }
}

fn turn(item: &startup::Item, on: bool) -> LoginItemStatus {
    item.turn(on);
    match (on, item.status()) {
        (true, LoginItemStatus::Off) => LoginItemStatus::NotAdded,
        (false, LoginItemStatus::On) => LoginItemStatus::NotRemoved,
        (_, status) => status,
    }
}

fn went_wrong(error: &dyn Display) {
    eprintln!("Purrdr had trouble with the login item / Purrdr 處理登入項目時出錯:{error}");
}
