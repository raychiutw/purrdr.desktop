use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::dialog::DialogButtonProps;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::{Icon, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, FontWeight, Window};
use purrdr_desktop_core::{Action, CheckFailure, State, Text, Token};

use crate::parts::{Words, card, note, paragraph, text_button};
use crate::{app, layout, theme};

pub fn new_version(state: &State, words: &Words, cx: &App) -> Option<Div> {
    let offered = state.new_version.as_ref()?;
    let accent = theme::color(Token::AccentText, cx);
    let opens_page = || {
        let page = offered.page.clone();
        move |cx: &mut App| cx.open_url(&page)
    };
    let (show_news, download) = (opens_page(), opens_page());
    let title = words.about(Text::NewVersionAvailable, &offered.version);
    let title = h_flex()
        .gap(layout::GAP)
        .child(
            Icon::new(MoreIcons::Download)
                .flex_none()
                .text_color(accent),
        )
        .child(
            LiveRegion::new("new-version", title)
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::SEMIBOLD),
        );
    let current = words.about(Text::YouHaveVersion, &state.version);
    let news = h_flex().flex_wrap().child(note(&current, cx)).child(
        text_button("whats-new", accent, cx)
            .label(words.get(Text::WhatsNew))
            .on_click(move |_, _, cx| show_news(cx)),
    );
    let choices = h_flex()
        .justify_end()
        .gap(layout::GAP)
        .child(
            Button::new("put-off-new-version")
                .secondary()
                .h(layout::CONTROL_SIZE)
                .label(words.get(Text::NotNow))
                .on_click(|_, _, cx| app::apply_later(Action::PutOffNewVersion, cx)),
        )
        .child(
            Button::new("download-new-version")
                .primary()
                .h(layout::CONTROL_SIZE)
                .label(words.get(Text::Download))
                .on_click(move |_, _, cx| download(cx)),
        );
    let shown = v_flex()
        .gap(layout::TIGHT_GAP)
        .child(title)
        .child(news)
        .child(choices);
    Some(card(cx).p(layout::WIDE_GAP).child(shown))
}

pub fn tell_up_to_date(version: &str, words: Words, window: &mut Window, cx: &mut App) {
    let told = words.about(Text::LatestVersion, version);
    window.open_alert_dialog(cx, move |dialog, _, _| {
        dialog
            .title(words.get(Text::UpToDate))
            .description(paragraph(&told))
            .width(layout::DIALOG_WIDTH)
            .centered()
            .ok_text(words.get(Text::Ok))
    });
}

pub fn tell_failure(failure: CheckFailure, words: Words, window: &mut Window, cx: &mut App) {
    let told = words.get(match failure {
        CheckFailure::Unreachable => Text::GitHubUnreachable,
        CheckFailure::Busy => Text::GitHubBusy,
        CheckFailure::Unreadable => Text::GitHubUnreadable,
    });
    window.open_alert_dialog(cx, move |dialog, _, _| {
        dialog
            .title(words.get(Text::CannotCheckForUpdates))
            .description(paragraph(told))
            .width(layout::DIALOG_WIDTH)
            .centered()
            .confirm()
            .button_props(
                DialogButtonProps::default()
                    .cancel_text(words.get(Text::Cancel))
                    .cancel_variant(ButtonVariant::Secondary)
                    .ok_text(words.get(Text::TryAgain)),
            )
            .on_ok(|_, _, cx| {
                app::apply_later(Action::CheckForNewVersion, cx);
                true
            })
    });
}
