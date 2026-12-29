use std::collections::HashMap;
use std::env;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::process::Command;

use purrdr_desktop_core::{Notification, NotificationPermission, NotificationTag};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{
    NotificationSetting, ToastNotification, ToastNotificationManager, ToastNotifier,
};
use windows::core::{HSTRING, IInspectable, Result, h};
use windows_registry::CURRENT_USER;

use super::{Clicks, Errand, Permissions, Sounds, went_wrong};

const PROGRAM: &str = "com.raychiu.purrdr.desktop";
const GROUP: &str = "chats";
const ICON: &str = "purrdr.png";
const SETTINGS: &str = "ms-settings:notifications";

pub fn listen(
    clicks: Clicks,
    permissions: Permissions,
    _: Sounds,
) -> Option<impl FnMut(Errand) + Send + 'static> {
    let mut notifier = None;
    let mut shown = HashMap::new();
    Some(move |errand| {
        let done = match errand {
            Errand::AskPermission | Errand::LookUpSound => return,
            Errand::LookUpPermission => registered(&mut notifier)
                .and_then(|notifier| permission(&notifier))
                .map(|permission| permissions.tell(permission))
                .inspect_err(|_| permissions.tell(NotificationPermission::Unknown)),
            Errand::Show(notification) => registered(&mut notifier)
                .and_then(|notifier| show(&notifier, &notification, clicks.clone()))
                .map(|toast| drop(shown.insert(notification.tag, toast))),
            Errand::Withdraw(tag) => {
                let Some(toast) = shown.remove(&tag) else {
                    return;
                };
                registered(&mut notifier).and_then(|notifier| withdraw(&notifier, &tag, &toast))
            }
            Errand::WithdrawAll(_withdrawn) => {
                registered(&mut notifier).and_then(|notifier| withdraw_all(&notifier, &mut shown))
            }
        };
        if let Err(error) = done {
            went_wrong(&error);
        }
    })
}

pub fn has_settings() -> bool {
    true
}

pub fn open_settings() {
    if let Err(error) = Command::new("explorer").arg(SETTINGS).spawn() {
        went_wrong(&error);
    }
}

fn permission(notifier: &ToastNotifier) -> Result<NotificationPermission> {
    Ok(match notifier.Setting()? {
        NotificationSetting::Enabled => NotificationPermission::NotBlocked,
        _ => NotificationPermission::Blocked,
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

fn withdraw_all(
    notifier: &ToastNotifier,
    shown: &mut HashMap<NotificationTag, ToastNotification>,
) -> Result<()> {
    for (_, toast) in shown.drain() {
        notifier.Hide(&toast).ok();
    }
    ToastNotificationManager::History()?.ClearWithId(&HSTRING::from(PROGRAM))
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
    if notification.has_sound {
        audio.SetAttribute(h!("src"), h!("ms-winsoundevent:Notification.Default"))?;
    } else {
        audio.SetAttribute(h!("silent"), h!("true"))?;
    }
    toast.AppendChild(&audio)?;
    Ok(document)
}
