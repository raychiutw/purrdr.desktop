use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use purrdr_desktop_core::Notification;
use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::Value;

use super::{Clicks, Errand, not_sent};

const SERVICE: &str = "org.freedesktop.Notifications";
const PLACE: &str = "/org/freedesktop/Notifications";
const NAME: &str = "Purrdr";
const PROGRAM: &str = "purrdr-desktop";
const CLICKED: &str = "default";
const UNTIL_THE_SERVICE_DECIDES: i32 = -1;
const LONGEST_ANSWER: Duration = Duration::from_secs(10);

#[derive(Clone, Default)]
struct Shown(Arc<Mutex<HashMap<u32, String>>>);

impl Shown {
    fn tags(&self) -> MutexGuard<'_, HashMap<u32, String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn listen(clicks: Clicks) -> Option<impl FnMut(Errand) + Send + 'static> {
    let shown = Shown::default();
    let mut session = None;
    Some(move |errand| {
        let Errand::Show(notification) = errand else {
            return;
        };
        let sent = connected(&mut session, &shown, &clicks)
            .and_then(|session| show(session, &shown, &notification));
        if let Err(error) = sent {
            if !matches!(error, zbus::Error::MethodError(..))
                && let Some(lost) = session.take()
            {
                lost.close().ok();
            }
            not_sent(&error);
        }
    })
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
            match member {
                Some("ActionInvoked") => {
                    if let Ok((id, action)) = signal.body().deserialize::<(u32, String)>()
                        && action == CLICKED
                        && let Some(tag) = shown.tags().get(&id)
                    {
                        clicks.click(tag);
                    }
                }
                Some("NotificationClosed") => {
                    if let Ok((id, _)) = signal.body().deserialize::<(u32, u32)>() {
                        shown.tags().remove(&id);
                    }
                }
                _ => {}
            }
        }
    })?;
    Ok(())
}

fn show(session: &Connection, shown: &Shown, notification: &Notification) -> zbus::Result<()> {
    let service = Proxy::new(session, SERVICE, PLACE, SERVICE)?;
    let abilities: Vec<String> = service.call("GetCapabilities", &())?;
    let reads_markup = abilities.iter().any(|ability| ability == "body-markup");
    let body = if reads_markup {
        without_markup(&notification.body)
    } else {
        notification.body.clone()
    };
    let hints = HashMap::from([("desktop-entry", Value::from(PROGRAM))]);
    let mut tags = shown.tags();
    let id = service.call(
        "Notify",
        &(
            NAME,
            0u32,
            PROGRAM,
            notification.title.as_str(),
            body,
            [CLICKED, ""].as_slice(),
            hints,
            UNTIL_THE_SERVICE_DECIDES,
        ),
    )?;
    tags.insert(id, notification.tag.as_str().to_owned());
    Ok(())
}

fn without_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
