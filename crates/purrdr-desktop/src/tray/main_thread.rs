use std::cell::{Cell, OnceCell, RefCell};
use std::thread;
use std::time::Duration;

use tray_icon::{TrayIcon, TrayIconBuilder};

use super::drawn::{self, Failure};
use super::{Tray, TrayEvents, TrayLook, TrayPresence};

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod place;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod place;

const UNTIL_THE_MENU_CLOSES: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct SystemTray {
    events: OnceCell<TrayEvents>,
    placed: RefCell<Option<TrayIcon>>,
    has_failed: Cell<bool>,
}

impl Tray for SystemTray {
    fn listen(&self, events: TrayEvents) {
        drawn::listen(events.clone());
        place::follow(events.clone());
        self.events.set(events).ok();
    }

    fn show(&self, look: Option<&TrayLook>) {
        let mut placed = self.placed.borrow_mut();
        let Some(look) = look else {
            *placed = None;
            return;
        };
        if place::menu_is_open() {
            return self.ask_again_later();
        }
        if placed
            .as_ref()
            .is_some_and(|placed| change(placed, look).is_ok())
        {
            return;
        }
        *placed = None;
        if self.has_failed.get() {
            return;
        }
        match build(look) {
            Ok(built) => *placed = Some(built),
            Err(error) => {
                self.has_failed.set(true);
                drawn::not_shown(&error);
            }
        }
    }

    fn presence(&self) -> TrayPresence {
        match *self.placed.borrow() {
            Some(_) => TrayPresence::There,
            None => TrayPresence::Missing,
        }
    }
}

impl SystemTray {
    fn ask_again_later(&self) {
        let Some(events) = self.events.get().cloned() else {
            return;
        };
        let waiting = thread::Builder::new().name("tray-menu".into());
        waiting
            .spawn(move || {
                thread::sleep(UNTIL_THE_MENU_CLOSES);
                events.ask_again();
            })
            .ok();
    }
}

fn build(look: &TrayLook) -> Result<TrayIcon, Failure> {
    let builder = TrayIconBuilder::new()
        .with_id("purrdr")
        .with_autosave_name("purrdr")
        .with_tooltip(&look.told)
        .with_menu(Box::new(place::menu(look)?));
    Ok(place::with_icon(builder, place::icon(look)?).build()?)
}

fn change(placed: &TrayIcon, look: &TrayLook) -> Result<(), Failure> {
    placed.set_menu(Some(Box::new(place::menu(look)?)));
    place::set_icon(placed, place::icon(look)?)?;
    placed.set_tooltip(Some(&look.told))?;
    Ok(())
}
