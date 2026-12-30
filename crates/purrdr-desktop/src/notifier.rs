use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;

use async_channel::{Receiver, Sender, unbounded};
use purrdr_desktop_core::{Notification, NotificationPermission, NotificationTag};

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
    fn listen(&self, clicks: Clicks, permissions: Permissions, sounds: Sounds);
    fn ask_permission(&self);
    fn look_up_permission(&self);
    fn look_up_sound(&self);
    fn has_settings(&self) -> bool;
    fn open_settings(&self);
    fn show(&self, notification: &Notification);
    fn withdraw(&self, tag: &NotificationTag);
    fn withdraw_all(&self, withdrawn: Withdrawn);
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

#[derive(Clone)]
pub struct Permissions(Sender<Permission>);

pub(crate) enum Permission {
    ToNotify(NotificationPermission),
    DockNumberIsBlocked(bool),
}

impl Permissions {
    pub(crate) fn new() -> (Self, Receiver<Permission>) {
        let (permissions, learned) = unbounded();
        (Self(permissions), learned)
    }

    pub fn tell(&self, permission: NotificationPermission) {
        self.0.try_send(Permission::ToNotify(permission)).ok();
    }

    pub fn tell_dock_number_is_blocked(&self, is_blocked: bool) {
        let permission = Permission::DockNumberIsBlocked(is_blocked);
        self.0.try_send(permission).ok();
    }
}

#[derive(Clone)]
pub struct Sounds(Sender<bool>);

impl Sounds {
    pub(crate) fn new() -> (Self, Receiver<bool>) {
        let (sounds, learned) = unbounded();
        (Self(sounds), learned)
    }

    pub fn tell(&self, has_sound: bool) {
        self.0.try_send(has_sound).ok();
    }
}

pub struct Withdrawn {
    _tells_when_dropped: Sender<()>,
}

impl Withdrawn {
    pub(crate) fn new() -> (Self, impl Future<Output = ()> + use<>) {
        let (withdrawn, told) = unbounded();
        let withdrawn = Self {
            _tells_when_dropped: withdrawn,
        };
        (withdrawn, async move {
            told.recv().await.ok();
        })
    }
}

enum Errand {
    AskPermission,
    LookUpPermission,
    LookUpSound,
    Show(Notification),
    Withdraw(NotificationTag),
    WithdrawAll(Withdrawn),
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
    fn listen(&self, clicks: Clicks, permissions: Permissions, sounds: Sounds) {
        let Some(mut run) = center::listen(clicks, permissions, sounds) else {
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

    fn look_up_permission(&self) {
        self.send(Errand::LookUpPermission);
    }

    fn look_up_sound(&self) {
        self.send(Errand::LookUpSound);
    }

    fn has_settings(&self) -> bool {
        center::has_settings()
    }

    fn open_settings(&self) {
        center::open_settings();
    }

    fn show(&self, notification: &Notification) {
        self.send(Errand::Show(notification.clone()));
    }

    fn withdraw(&self, tag: &NotificationTag) {
        self.send(Errand::Withdraw(tag.clone()));
    }

    fn withdraw_all(&self, withdrawn: Withdrawn) {
        self.send(Errand::WithdrawAll(withdrawn));
    }
}

fn went_wrong(error: &dyn std::fmt::Display) {
    eprintln!("Purrdr had trouble with system notifications / Purrdr 處理系統通知時出錯:{error}");
}
