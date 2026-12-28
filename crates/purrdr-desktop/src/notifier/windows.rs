use std::collections::HashMap;
use std::env;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use purrdr_desktop_core::{Notification, NotificationTag};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager, ToastNotifier};
use windows::core::{HSTRING, IInspectable, Result, h};
use windows_registry::CURRENT_USER;

use super::{Clicks, Errand, went_wrong};

const PROGRAM: &str = "com.raychiu.purrdr.desktop";
const GROUP: &str = "chats";
const ICON: &str = "purrdr.png";

pub fn listen(clicks: Clicks) -> Option<impl FnMut(Errand) + Send + 'static> {
    let mut notifier = None;
    let mut shown = HashMap::new();
    Some(move |errand| {
        if let Errand::AskPermission = errand {
            return;
        }
        let done = registered(&mut notifier).and_then(|notifier| match errand {
            Errand::AskPermission => Ok(()),
            Errand::Show(notification) => {
                let toast = show(&notifier, &notification, clicks.clone())?;
                shown.insert(notification.tag, toast);
                Ok(())
            }
            Errand::Withdraw(tag) => match shown.remove(&tag) {
                Some(toast) => withdraw(&notifier, &tag, &toast),
                None => Ok(()),
            },
        });
        if let Err(error) = done {
            went_wrong(&error);
        }
    })
}

fn registered(notifier: &mut Option<ToastNotifier>) -> Result<ToastNotifier> {
    if let Some(notifier) = notifier {
        return Ok(notifier.clone());
    }
    let about = CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{PROGRAM}"))?;
    about.set_string("DisplayName", "Purrdr")?;
    let program = env::current_exe().ok();
    let icon = program.map(|program| program.with_file_name(ICON));
    if let Some(icon) = icon.filter(|icon| icon.exists()) {
        about.set_string("IconUri", icon.to_string_lossy())?;
    }
    let made = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(PROGRAM))?;
    *notifier = Some(made.clone());
    Ok(made)
}

fn show(
    notifier: &ToastNotifier,
    notification: &Notification,
    clicks: Clicks,
) -> Result<ToastNotification> {
    let toast = ToastNotification::CreateToastNotification(&drawn(notification)?)?;
    let tag = notification.tag.clone();
    toast.SetTag(&HSTRING::from(short(&tag)))?;
    toast.SetGroup(&HSTRING::from(GROUP))?;
    toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
        move |_, _| {
            clicks.click(tag.as_str());
            Ok(())
        },
    ))?;
    notifier.Show(&toast)?;
    Ok(toast)
}

fn withdraw(
    notifier: &ToastNotifier,
    tag: &NotificationTag,
    toast: &ToastNotification,
) -> Result<()> {
    notifier.Hide(toast).ok();
    ToastNotificationManager::History()?.RemoveGroupedTagWithId(
        &HSTRING::from(short(tag)),
        &HSTRING::from(GROUP),
        &HSTRING::from(PROGRAM),
    )
}

fn short(tag: &NotificationTag) -> String {
    let mut hasher = DefaultHasher::new();
    tag.as_str().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn drawn(notification: &Notification) -> Result<XmlDocument> {
    let document = XmlDocument::new()?;
    let toast = document.CreateElement(h!("toast"))?;
    document.AppendChild(&toast)?;
    let visual = document.CreateElement(h!("visual"))?;
    toast.AppendChild(&visual)?;
    let binding = document.CreateElement(h!("binding"))?;
    binding.SetAttribute(h!("template"), h!("ToastGeneric"))?;
    visual.AppendChild(&binding)?;
    for line in [notification.title.as_str()]
        .into_iter()
        .chain(notification.body.lines())
    {
        let text = document.CreateElement(h!("text"))?;
        text.SetInnerText(&HSTRING::from(line))?;
        binding.AppendChild(&text)?;
    }
    let audio = document.CreateElement(h!("audio"))?;
    audio.SetAttribute(h!("silent"), h!("true"))?;
    toast.AppendChild(&audio)?;
    Ok(document)
}
