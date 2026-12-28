use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;

use async_channel::{Receiver, Sender, unbounded};
use purrdr_desktop_core::{Notification, NotificationTag};

#[cfg(target_os = "linux")]
#[path = "notifier/linux.rs"]
mod center;
#[cfg(target_os = "macos")]
#[path = "notifier/macos.rs"]
mod center;
#[cfg(target_os = "windows")]
#[path = "notifier/windows.rs"]
mod center;

pub trait Notifier {
    fn listen(&self, clicks: Clicks);
    fn ask_permission(&self);
    fn show(&self, notification: &Notification);
    fn withdraw(&self, tag: &NotificationTag);
}

#[derive(Clone)]
pub struct Clicks(Sender<NotificationTag>);

impl Clicks {
    pub(crate) fn new() -> (Self, Receiver<NotificationTag>) {
        let (clicks, clicked) = unbounded();
        (Self(clicks), clicked)
    }

    pub fn click(&self, tag: &str) {
        self.0.try_send(NotificationTag::new(tag)).ok();
    }
}

enum Errand {
    AskPermission,
    Show(Notification),
    Withdraw(NotificationTag),
}

#[derive(Default)]
struct SystemNotifier {
    errands: OnceCell<mpsc::Sender<Errand>>,
}

pub fn system_notifier() -> Rc<dyn Notifier> {
    Rc::new(SystemNotifier::default())
}

impl SystemNotifier {
    fn send(&self, errand: Errand) {
        if let Some(errands) = self.errands.get() {
            errands.send(errand).ok();
        }
    }
}

impl Notifier for SystemNotifier {
    fn listen(&self, clicks: Clicks) {
        let Some(mut run) = center::listen(clicks) else {
            return;
        };
        let (errands, waiting) = mpsc::channel();
        let worker = thread::Builder::new().name("notifications".into());
        let worker = worker.spawn(move || {
            for errand in waiting {
                run(errand);
            }
        });
        match worker {
            Ok(_) => drop(self.errands.set(errands)),
            Err(error) => went_wrong(&error),
        }
    }

    fn ask_permission(&self) {
        self.send(Errand::AskPermission);
    }

    fn show(&self, notification: &Notification) {
        self.send(Errand::Show(notification.clone()));
    }

    fn withdraw(&self, tag: &NotificationTag) {
        self.send(Errand::Withdraw(tag.clone()));
    }
}

fn went_wrong(error: &dyn std::fmt::Display) {
    eprintln!("Purrdr 送不出或收不回系統通知:{error}");
}
