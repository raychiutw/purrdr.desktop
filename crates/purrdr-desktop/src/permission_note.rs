use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div};
use purrdr_desktop_core::{NotificationPermission, State, Text, Token};

use crate::parts::{Words, card, heading, note};
use crate::system::{System, running};
use crate::{app, layout, theme};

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
            .outline()
            .label(words.get(open))
            .on_click(|_, _, cx| app::open_notification_settings(cx))
    });
    let shown = card(cx).child(
        h_flex()
            .items_start()
            .gap(layout::WIDE_GAP)
            .child(
                Icon::new(icon)
                    .flex_none()
                    .mt(layout::TIGHT_GAP)
                    .text_color(color),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .items_start()
                    .gap(layout::GAP)
                    .child(heading(words.get(title), layout::BODY_TEXT))
                    .child(note(words.get(told), cx))
                    .children(open),
            ),
    );
    Some(shown)
}
