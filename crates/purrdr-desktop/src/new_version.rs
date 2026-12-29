use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, FontWeight, Window};
use purrdr_desktop_core::{Action, CheckFailure, State, Text, Token};

use crate::controls::ButtonLook as _;
use crate::parts::{Words, card, note, text_button};
use crate::system_panels::Question;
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
                .plain(cx)
                .h(layout::CONTROL_SIZE)
                .label(words.get(Text::NotNow))
                .on_click(|_, _, cx| app::apply_later(Action::PutOffNewVersion, cx)),
        )
        .child(
            Button::new("download-new-version")
                .main(cx)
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
    Question::new(words.get(Text::UpToDate), told, words.get(Text::Ok)).ask(window, cx, |_, _| {});
}

pub fn tell_failure(failure: CheckFailure, words: Words, window: &mut Window, cx: &mut App) {
    let title = words.get(Text::CannotCheckForUpdates);
    let told = words.get(match failure {
        CheckFailure::Unreachable => Text::GitHubUnreachable,
        CheckFailure::Busy => Text::GitHubBusy,
        CheckFailure::Unreadable => Text::GitHubUnreadable,
    });
    Question::new(title, told, words.get(Text::TryAgain))
        .or(words.get(Text::Cancel))
        .ask(window, cx, |_, cx| {
            app::apply_later(Action::CheckForNewVersion, cx);
        });
}
