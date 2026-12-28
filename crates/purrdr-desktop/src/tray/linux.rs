use std::cell::OnceCell;
use std::env;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use tray_icon::{MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};
use zbus::blocking::connection::Builder;
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::{OwnedValue, Value};

use super::drawn::{self, Colors, Failure};
use super::{Tray, TrayChoice, TrayEvents, TrayLook, TrayPresence};

const AREA: &str = "org.kde.StatusNotifierWatcher";
const AREA_PLACE: &str = "/StatusNotifierWatcher";
const CHOICES: &str = "org.freedesktop.portal.Desktop";
const CHOICES_PLACE: &str = "/org/freedesktop/portal/desktop";
const CHOICES_INTERFACE: &str = "org.freedesktop.portal.Settings";
const APPEARANCE: (&str, &str) = ("org.freedesktop.appearance", "color-scheme");
const PREFERS_DARK: u32 = 1;
const LONGEST_ANSWER: Duration = Duration::from_secs(10);
const PIXELS: u32 = 48;

enum News {
    Look(Option<TrayLook>),
    Dark(bool),
}

#[derive(Clone, Default)]
struct Known(Arc<Mutex<Option<bool>>>);

impl Known {
    fn get(&self) -> Option<bool> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, known: Option<bool>) -> bool {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *last, known) != known
    }
}

#[derive(Default)]
pub struct SystemTray {
    news: OnceCell<Sender<News>>,
    has_area: Known,
    is_placed: Known,
}

impl Tray for SystemTray {
    fn listen(&self, events: TrayEvents) {
        drawn::listen(events.clone());
        let clicked = events.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                ..
            } = event
            {
                clicked.pick(TrayChoice::OpenPurrdr);
            }
        }));
        let (news, waiting) = mpsc::channel();
        let area = Area {
            is_there: self.has_area.clone(),
            events: events.clone(),
            news: news.clone(),
        };
        let is_placed = self.is_placed.clone();
        let drawing = thread::Builder::new().name("tray".into());
        let following = thread::Builder::new().name("tray-area".into());
        let started = drawing
            .spawn(move || draw(waiting, &is_placed, &events))
            .and_then(|_| following.spawn(move || area.follow()));
        match started {
            Ok(_) => drop(self.news.set(news)),
            Err(error) => {
                self.has_area.change(Some(false));
                drawn::not_shown(&error);
            }
        }
    }

    fn show(&self, look: Option<&TrayLook>) {
        if let Some(news) = self.news.get() {
            news.send(News::Look(look.cloned())).ok();
        }
    }

    fn presence(&self) -> TrayPresence {
        match (self.has_area.get(), self.is_placed.get()) {
            (Some(false), _) | (_, Some(false)) => TrayPresence::Missing,
            (Some(true), Some(true)) => TrayPresence::There,
            _ => TrayPresence::Unknown,
        }
    }
}

fn draw(waiting: Receiver<News>, is_placed: &Known, events: &TrayEvents) {
    let mut placed = None;
    let mut look = None;
    let mut dark = has_dark_bar();
    let mut has_failed = false;
    for news in waiting {
        match news {
            News::Look(new) => look = new,
            News::Dark(new) => dark = new,
        }
        let done = match &look {
            Some(look) => place(&mut placed, look, dark),
            None => {
                placed = None;
                Ok(())
            }
        };
        if let Err(error) = done {
            placed = None;
            if !std::mem::replace(&mut has_failed, true) {
                drawn::not_shown(&error);
            }
        }
        if is_placed.change(look.is_some().then_some(placed.is_some())) {
            events.ask_again();
        }
    }
}

fn place(placed: &mut Option<TrayIcon>, look: &TrayLook, dark: bool) -> Result<(), Failure> {
    let icon = drawn::icon(look.needs_you, &Colors::on(dark), PIXELS, 1.)?;
    let menu = Box::new(drawn::menu(look)?);
    match placed {
        Some(placed) => {
            placed.set_menu(Some(menu));
            placed.set_icon(Some(icon))?;
            placed.set_tooltip(Some(&look.told))?;
        }
        None => {
            let built = TrayIconBuilder::new()
                .with_id("purrdr")
                .with_title("Purrdr")
                .with_tooltip(&look.told)
                .with_icon(icon)
                .with_menu(menu)
                .build()?;
            *placed = Some(built);
        }
    }
    Ok(())
}

struct Area {
    is_there: Known,
    events: TrayEvents,
    news: Sender<News>,
}

impl Area {
    fn follow(self) {
        let followed = self.follow_session();
        self.found(false);
        if let Err(error) = followed {
            drawn::not_shown(&error);
        }
    }

    fn follow_session(&self) -> zbus::Result<()> {
        let session = Builder::session()?.method_timeout(LONGEST_ANSWER).build()?;
        let bus = DBusProxy::new(&session)?;
        let signals = MessageIterator::from(&session);
        for rule in [
            format!("type='signal',member='NameOwnerChanged',arg0='{AREA}'"),
            format!("type='signal',interface='{AREA}',member='StatusNotifierHostRegistered'"),
            format!("type='signal',interface='{AREA}',member='StatusNotifierHostUnregistered'"),
            format!("type='signal',interface='{CHOICES_INTERFACE}',member='SettingChanged'"),
        ] {
            bus.add_match_rule(rule.as_str().try_into()?)?;
        }
        self.found(has_area(&session, &bus));
        let has_dark_bar = has_dark_bar();
        self.tell_dark(has_dark_bar || prefers_dark(&session).unwrap_or(false));
        for signal in signals {
            let signal = signal?;
            let header = signal.header();
            match header.member().map(|member| member.as_str()) {
                Some(
                    "NameOwnerChanged"
                    | "StatusNotifierHostRegistered"
                    | "StatusNotifierHostUnregistered",
                ) => self.found(has_area(&session, &bus)),
                Some("SettingChanged") => {
                    if let Ok((group, name, value)) =
                        signal.body().deserialize::<(String, String, OwnedValue)>()
                        && (group.as_str(), name.as_str()) == APPEARANCE
                    {
                        self.tell_dark(has_dark_bar || is_dark(&value));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn found(&self, is_there: bool) {
        if self.is_there.change(Some(is_there)) {
            self.events.ask_again();
        }
    }

    fn tell_dark(&self, dark: bool) {
        self.news.send(News::Dark(dark)).ok();
    }
}

fn has_area(session: &Connection, bus: &DBusProxy<'_>) -> bool {
    let is_owned = AREA
        .try_into()
        .is_ok_and(|name| bus.name_has_owner(name).unwrap_or(false));
    let shows_icons = || {
        let area = Proxy::new(session, AREA, AREA_PLACE, AREA)?;
        area.get_property::<bool>("IsStatusNotifierHostRegistered")
    };
    is_owned && shows_icons().unwrap_or(false)
}

fn has_dark_bar() -> bool {
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    desktop.split(':').any(|name| name == "GNOME")
}

fn prefers_dark(session: &Connection) -> zbus::Result<bool> {
    let choices = Proxy::new(session, CHOICES, CHOICES_PLACE, CHOICES_INTERFACE)?;
    let value: OwnedValue = choices.call("Read", &APPEARANCE)?;
    Ok(is_dark(&value))
}

fn is_dark(value: &Value<'_>) -> bool {
    match value {
        Value::Value(inner) => is_dark(inner),
        Value::U32(scheme) => *scheme == PREFERS_DARK,
        _ => false,
    }
}
