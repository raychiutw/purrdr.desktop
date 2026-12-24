use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Div, FontWeight, Hsla, Pixels, Role, SharedString, Svg, TitlebarOptions,
    WindowDecorations, WindowOptions, div, svg, transparent_black,
};
use purrdr_desktop_core::{Language, Text, Token};

use crate::{assets, layout, theme};

pub struct Words(pub Language);

impl Words {
    pub fn get(&self, text: Text) -> &'static str {
        text.in_language(self.0)
    }
}

pub fn heading(text: &str, size: Pixels) -> impl IntoElement + use<> {
    words(text, Role::Heading, size, None)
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

pub fn paw(size: Pixels, cx: &App) -> Svg {
    svg()
        .path(assets::PAW)
        .size(size)
        .flex_none()
        .text_color(theme::color(Token::Accent, cx))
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

pub fn title_bar(content: impl IntoElement) -> TitleBar {
    TitleBar::new()
        .h(layout::TITLE_BAR_HEIGHT)
        .pl(layout::TITLE_BAR_START)
        .bg(transparent_black())
        .border_b_0()
        .child(content)
}

pub fn over_the_top(title_bar: TitleBar) -> Div {
    div().absolute().top_0().left_0().right_0().child(title_bar)
}

pub fn title_bar_button(
    id: &'static str,
    icon: impl Into<Icon>,
    label: &'static str,
    cx: &App,
) -> Button {
    Button::new(id)
        .ghost()
        .size(layout::CONTROL_SIZE)
        .p_0()
        .icon(icon)
        .text_color(cx.theme().muted_foreground)
        .accessibility_label(label)
}

pub fn sidebar(cx: &App) -> Div {
    v_flex()
        .h_full()
        .bg(cx.theme().sidebar)
        .pt(layout::TITLE_BAR_HEIGHT)
}

pub fn sidebar_row(
    id: &'static str,
    icon: impl Into<Icon>,
    label: &'static str,
    selected: bool,
    window_active: bool,
    cx: &App,
) -> Button {
    let (fill, text, icon_color) = match (selected, window_active) {
        (true, true) => {
            let text = theme::color(Token::OnFill, cx);
            (Some(theme::color(Token::SelectedFill, cx)), text, text)
        }
        (true, false) => (
            Some(cx.theme().sidebar_accent),
            cx.theme().foreground,
            theme::color(Token::AccentText, cx),
        ),
        (false, _) => (
            None,
            cx.theme().foreground,
            theme::color(Token::AccentText, cx),
        ),
    };
    Button::new(id)
        .ghost()
        .w_full()
        .h(layout::SIDEBAR_ROW_HEIGHT)
        .rounded(layout::CONTROL_RADIUS)
        .accessibility_label(label)
        .child(
            h_flex()
                .w_full()
                .gap(layout::GAP)
                .when(selected, |row| row.font_weight(FontWeight::SEMIBOLD))
                .child(icon.into().text_color(icon_color))
                .child(label),
        )
        .selected(selected)
        .text_color(text)
        .when_some(fill, |row, fill| row.bg(fill))
}

pub fn card(cx: &App) -> Div {
    div()
        .w_full()
        .p(layout::CARD_INSET)
        .rounded(layout::CARD_RADIUS)
        .bg(cx.theme().group_box)
}

pub fn row(name: &'static str, control: AnyElement) -> Div {
    h_flex()
        .w_full()
        .justify_between()
        .gap(layout::WIDE_GAP)
        .child(name)
        .child(control)
}
