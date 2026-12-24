use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Selectable as _, TitleBar, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Div, FontWeight, Hsla, Pixels, Role, SharedString, TitlebarOptions,
    WindowDecorations, WindowOptions, div, transparent_black,
};
use purrdr_desktop_core::{Language, Text};

use crate::layout;

pub struct Words(pub Language);

impl Words {
    pub fn get(&self, text: Text) -> &'static str {
        text.in_language(self.0)
    }
}

pub fn heading(text: &str) -> impl IntoElement + use<> {
    words(text, Role::Heading, layout::TITLE_TEXT, None)
}

pub fn section(text: &str, cx: &App) -> impl IntoElement + use<> {
    let color = cx.theme().muted_foreground;
    words(text, Role::Heading, layout::CAPTION_TEXT, Some(color))
}

pub fn note(text: &str, cx: &App) -> impl IntoElement + use<> {
    let color = cx.theme().muted_foreground;
    words(text, Role::Label, layout::BODY_TEXT, Some(color))
}

pub fn warning(text: &str, cx: &App) -> impl IntoElement + use<> {
    words(
        text,
        Role::Label,
        layout::BODY_TEXT,
        Some(cx.theme().danger),
    )
}

fn words(text: &str, role: Role, size: Pixels, color: Option<Hsla>) -> impl IntoElement + use<> {
    let text = SharedString::from(text.to_owned());
    div()
        .id(text.clone())
        .role(role)
        .aria_label(text.clone())
        .test_support()
        .text_size(size)
        .when(role == Role::Heading, |this| {
            this.font_weight(FontWeight::SEMIBOLD)
        })
        .when_some(color, |this, color| this.text_color(color))
        .child(text)
}

pub fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            traffic_light_position: Some(layout::TRAFFIC_LIGHTS),
            ..TitleBar::title_bar_options()
        }),
        window_decorations: Some(WindowDecorations::Client),
        ..TitleBar::window_options()
    }
}

pub fn title_bar(content: Option<AnyElement>) -> Div {
    div().absolute().top_0().left_0().right_0().child(
        TitleBar::new()
            .h(layout::TITLE_BAR_HEIGHT)
            .bg(transparent_black())
            .border_b_0()
            .child(h_flex().children(content)),
    )
}

pub fn sidebar(cx: &App) -> Div {
    v_flex()
        .h_full()
        .bg(cx.theme().sidebar)
        .pt(layout::TITLE_BAR_HEIGHT)
}

pub fn sidebar_row(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    selected: bool,
    cx: &App,
) -> Button {
    Button::new(id)
        .ghost()
        .w_full()
        .rounded(layout::CONTROL_RADIUS)
        .accessibility_label(label)
        .child(
            h_flex()
                .w_full()
                .gap(layout::GAP)
                .child(Icon::new(icon))
                .child(label),
        )
        .selected(selected)
        .when(selected, |button| button.bg(cx.theme().sidebar_accent))
}

pub fn card(cx: &App) -> Div {
    v_flex()
        .w_full()
        .p(layout::CARD_INSET)
        .gap(layout::WIDE_GAP)
        .rounded(layout::CARD_RADIUS)
        .bg(cx.theme().group_box)
}
