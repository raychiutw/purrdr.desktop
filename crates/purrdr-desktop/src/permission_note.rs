use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, IconName};
use gpui_kit::{App, Div};
use purrdr_desktop_core::{NotificationPermission, State, Text, Token};

use crate::controls::ButtonLook as _;
use crate::parts::{Words, explained};
use crate::system::{System, habits, running};
use crate::{app, theme};

pub fn permission_note(state: &State, words: &Words, cx: &App) -> Option<Div> {
    let (blocked, open) = match running(cx) {
        System::Mac => (Text::BlockedByMac, Text::OpenMacSettings),
        System::Windows => (Text::BlockedByWindows, Text::OpenWindowsSettings),
        System::Linux => (Text::MayBeBlocked, Text::OpenLinuxSettings),
    };
    let (icon, color, title, told) = match state.notification_permission {
        NotificationPermission::NotBlocked => return None,
        NotificationPermission::Blocked => (
            IconName::TriangleAlert,
            cx.theme().danger,
            Text::NotificationsBlocked,
            blocked,
        ),
        NotificationPermission::Unknown => (
            IconName::Info,
            theme::color(Token::AccentText, cx),
            Text::NotGettingNotifications,
            Text::MayBeBlocked,
        ),
    };
    let open = open_settings("open-system-settings", open, words, cx);
    let (title, told) = (words.get(title), words.get(told));
    Some(explained(icon, color, title, told, open, words, cx))
}

pub fn dock_number_note(state: &State, words: &Words, cx: &App) -> Option<Div> {
    let is_wanted = habits(cx).has_dock_number && !state.dock_number_hidden;
    (is_wanted && state.dock_number_is_blocked).then(|| {
        let color = cx.theme().danger;
        let title = words.get(Text::DockNumberBlocked);
        let told = words.get(Text::HowToAllowBadges);
        let open = open_settings("open-badge-settings", Text::OpenMacSettings, words, cx);
        explained(IconName::TriangleAlert, color, title, told, open, words, cx)
    })
}

fn open_settings(id: &'static str, name: Text, words: &Words, cx: &App) -> Option<Button> {
    app::has_notification_settings(cx).then(|| {
        Button::new(id)
            .plain(cx)
            .label(words.asking(name, cx))
            .on_click(|_, _, cx| app::open_notification_settings(cx))
    })
}
