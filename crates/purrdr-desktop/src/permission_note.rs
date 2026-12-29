use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, IconName};
use gpui_kit::{App, Div};
use purrdr_desktop_core::{NotificationPermission, State, Text, Token};

use crate::controls::ButtonLook as _;
use crate::parts::{Words, explained};
use crate::system::{System, running};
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
    let open = app::has_notification_settings(cx).then(|| {
        Button::new("open-system-settings")
            .plain(cx)
            .label(words.asking(open, cx))
            .on_click(|_, _, cx| app::open_notification_settings(cx))
    });
    Some(explained(icon, color, title, told, open, words, cx))
}
