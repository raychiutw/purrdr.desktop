use std::collections::HashMap;
use std::env;
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use purrdr_desktop_core::{Notification, NotificationPermission, NotificationTag};
use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::Value;

use super::{Clicks, Errand, Permissions, Sounds, went_wrong};

const SERVICE: &str = "org.freedesktop.Notifications";
const PLACE: &str = "/org/freedesktop/Notifications";
const BUS: &str = "org.freedesktop.DBus";
const BUS_PLACE: &str = "/org/freedesktop/DBus";
const NAME: &str = "Purrdr";
const PROGRAM: &str = "purrdr-desktop";
const CLICKED: &str = "default";
const WITH_SOUND: &str = "sound";
const NEW_MESSAGE: &str = "message-new-instant";
const UNTIL_THE_SERVICE_DECIDES: i32 = -1;
const EXPIRED: u32 = 1;
const LONGEST_ANSWER: Duration = Duration::from_secs(10);
const SETTINGS: [(&str, &str, &[&str]); 4] = [
    ("GNOME", "gnome-control-center", &["notifications"]),
    ("KDE", "systemsettings", &["kcm_notifications"]),
    ("KDE", "systemsettings5", &["kcm_notifications"]),
    ("XFCE", "xfce4-notifyd-config", &[]),
];

#[derive(Clone, Default)]
struct Shown(Arc<Mutex<Numbered>>);

#[derive(Default)]
struct Numbered {
    by: Option<String>,
    tags: HashMap<u32, NotificationTag>,
}

impl Shown {
    fn numbered(&self) -> MutexGuard<'_, Numbered> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tags(&self) -> Vec<NotificationTag> {
        self.numbered().tags.values().cloned().collect()
    }

    fn still_numbered(&self, session: &Connection) -> zbus::Result<MutexGuard<'_, Numbered>> {
        let bus = Proxy::new(session, BUS, BUS_PLACE, BUS)?;
        let service = match bus.call("GetNameOwner", &(SERVICE,)) {
            Err(zbus::Error::MethodError(..)) => None,
            service => Some(service?),
        };
        let mut numbered = self.numbered();
        if numbered.by != service {
            numbered.tags.clear();
            numbered.by = service;
        }
        Ok(numbered)
    }
}

impl Numbered {
    fn number(&self, tag: &NotificationTag) -> Option<u32> {
        let mut tags = self.tags.iter();
        let (number, _) = tags.find(|(_, shown)| *shown == tag)?;
        Some(*number)
    }
}

pub fn listen(
    clicks: Clicks,
    permissions: Permissions,
    sounds: Sounds,
) -> Option<impl FnMut(Errand) + Send + 'static> {
    permissions.tell(NotificationPermission::Unknown);
    let shown = Shown::default();
    let mut session = None;
    Some(move |errand| {
        let done = match errand {
            Errand::AskPermission | Errand::LookUpPermission => return,
            Errand::LookUpSound => connected(&mut session, &shown, &clicks)
                .and_then(abilities)
                .map(|abilities| sounds.tell(can(&abilities, WITH_SOUND)))
                .inspect_err(|_| sounds.tell(false)),
            Errand::Show(notification) => connected(&mut session, &shown, &clicks)
                .and_then(|session| show(session, &shown, &notification)),
            Errand::Withdraw(tag) => connected(&mut session, &shown, &clicks)
                .and_then(|session| withdraw(session, &shown, &tag)),
            Errand::WithdrawAll(_withdrawn) => {
                let tags = shown.tags();
                if tags.is_empty() {
                    return;
                }
                connected(&mut session, &shown, &clicks).and_then(|session| {
                    let mut tags = tags.iter();
                    tags.try_for_each(|tag| withdraw(session, &shown, tag))
                })
            }
        };
        if let Err(error) = done {
            if !matches!(error, zbus::Error::MethodError(..))
                && let Some(lost) = session.take()
            {
                lost.close().ok();
            }
            went_wrong(&error);
        }
    })
}

pub fn has_settings() -> bool {
    settings().is_some()
}

pub fn open_settings() {
    let Some((program, page)) = settings() else {
        return;
    };
    let opened = thread::Builder::new().name("notification-settings".into());
    let opened = opened.spawn(move || {
        if let Err(error) = Command::new(program).args(page).status() {
            went_wrong(&error);
        }
    });
    if let Err(error) = opened {
        went_wrong(&error);
    }
}

type Settings = (&'static str, &'static [&'static str]);

fn settings() -> Option<Settings> {
    static FOUND: OnceLock<Option<Settings>> = OnceLock::new();
    *FOUND.get_or_init(find_settings)
}

fn find_settings() -> Option<Settings> {
    let running = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let folders = env::var_os("PATH")?;
    let is_here =
        |program: &str| env::split_paths(&folders).any(|folder| folder.join(program).is_file());
    let mut known = SETTINGS.into_iter();
    let (_, program, page) = known.find(|(desktop, program, _)| {
        running.split(':').any(|name| name == *desktop) && is_here(program)
    })?;
    Some((program, page))
}

fn connected<'a>(
    session: &'a mut Option<Connection>,
    shown: &Shown,
    clicks: &Clicks,
) -> zbus::Result<&'a Connection> {
    if session.is_none() {
        let opened = Builder::session()?.method_timeout(LONGEST_ANSWER).build()?;
        follow(&opened, shown.clone(), clicks.clone())?;
        *session = Some(opened);
    }
    session.as_ref().ok_or(zbus::Error::InvalidReply)
}

fn follow(session: &Connection, shown: Shown, clicks: Clicks) -> zbus::Result<()> {
    let rule = format!("type='signal',interface='{SERVICE}',path='{PLACE}'");
    let signals = MessageIterator::for_match_rule(rule.as_str(), session, None)?;
    let listener = thread::Builder::new().name("notification-clicks".into());
    listener.spawn(move || {
        for signal in signals.flatten() {
            let header = signal.header();
            let member = header.member().map(|member| member.as_str());
            let mut numbered = shown.numbered();
            let sender = header.sender().map(|sender| sender.as_str());
            if sender != numbered.by.as_deref() {
                continue;
            }
            match member {
                Some("ActionInvoked") => {
                    if let Ok((id, action)) = signal.body().deserialize::<(u32, String)>()
                        && action == CLICKED
                        && let Some(tag) = numbered.tags.get(&id)
                    {
                        clicks.click(tag.as_str());
                    }
                }
                Some("NotificationClosed") => {
                    if let Ok((id, why)) = signal.body().deserialize::<(u32, u32)>()
                        && why != EXPIRED
                    {
                        numbered.tags.remove(&id);
                    }
                }
                _ => {}
            }
        }
    })?;
    Ok(())
}

fn abilities(session: &Connection) -> zbus::Result<Vec<String>> {
    Proxy::new(session, SERVICE, PLACE, SERVICE)?.call("GetCapabilities", &())
}

fn can(abilities: &[String], wanted: &str) -> bool {
    abilities.iter().any(|ability| ability == wanted)
}

fn show(session: &Connection, shown: &Shown, notification: &Notification) -> zbus::Result<()> {
    let service = Proxy::new(session, SERVICE, PLACE, SERVICE)?;
    let abilities = abilities(session)?;
    let body = if can(&abilities, "body-markup") {
        without_markup(&notification.body)
    } else {
        notification.body.clone()
    };
    let mut hints = HashMap::from([("desktop-entry", Value::from(PROGRAM))]);
    if !notification.has_sound {
        hints.insert("suppress-sound", Value::from(true));
    } else if can(&abilities, WITH_SOUND) {
        hints.insert("sound-name", Value::from(NEW_MESSAGE));
    }
    let mut numbered = shown.still_numbered(session)?;
    let replaced = numbered.number(&notification.tag);
    let id = service.call(
        "Notify",
        &(
            NAME,
            replaced.unwrap_or_default(),
            PROGRAM,
            notification.title.as_str(),
            body,
            [CLICKED, ""].as_slice(),
            hints,
            UNTIL_THE_SERVICE_DECIDES,
        ),
    )?;
    let tag = notification.tag.clone();
    numbered.tags.retain(|_, shown| *shown != tag);
    numbered.tags.insert(id, tag);
    Ok(())
}

fn withdraw(session: &Connection, shown: &Shown, tag: &NotificationTag) -> zbus::Result<()> {
    let mut numbered = shown.still_numbered(session)?;
    let Some(id) = numbered.number(tag) else {
        return Ok(());
    };
    let service = Proxy::new(session, SERVICE, PLACE, SERVICE)?;
    match service.call("CloseNotification", &(id,)) {
        Ok(()) | Err(zbus::Error::MethodError(..)) => numbered.tags.remove(&id),
        Err(error) => return Err(error),
    };
    Ok(())
}

fn without_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
