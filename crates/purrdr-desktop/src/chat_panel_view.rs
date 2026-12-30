use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Role, ScrollHandle, Window, div,
};
use purrdr_desktop_core::{Action, Content, Desktop, PanelPlace, State, Text, Token};

use crate::commands::ToggleChatPanel;
use crate::controls::tool_group;
use crate::keys::HidePanel;
use crate::parts::{Words, note, title_bar_button};
use crate::system::habits;
use crate::{app, layout, theme};

pub const OVER: &str = "ChatPanelOver";
const BESIDE: &str = "ChatPanel";

pub struct ChatPanelView {
    desktop: Entity<Desktop>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    place: PanelPlace,
}

impl ChatPanelView {
    pub fn new(desktop: Entity<Desktop>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        Self {
            desktop,
            focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            place: PanelPlace::Beside,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    pub fn is_put(&mut self, place: PanelPlace) {
        self.place = place;
    }

    fn sections(&self, state: &State, words: &Words, cx: &App) -> Vec<AnyElement> {
        let empty = match state.content() {
            Content::Terminal(_) => Text::NoPanelWithoutAgent,
            _ => Text::NothingInPanel,
        };
        let empty = div()
            .p(layout::PANEL_INSET)
            .child(note(words.get(empty), cx));
        vec![empty.into_any_element()]
    }
}

impl Render for ChatPanelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let sections = self.sections(state, &words, cx);
        let is_focused = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let is_over = self.place == PanelPlace::Over;
        let edge = if is_focused {
            theme::color(Token::AccentText, cx)
        } else {
            cx.theme().border
        };
        div()
            .id("chat-panel")
            .role(Role::Complementary)
            .aria_label(words.get(Text::ChatPanel))
            .test_support()
            .key_context(if is_over { OVER } else { BESIDE })
            .track_focus(&self.focus)
            .on_action(|_: &HidePanel, _, cx| app::apply_later(Action::HideChatPanel, cx))
            .size_full()
            .relative()
            .bg(theme::color(Token::SurfaceChat, cx))
            .border_l_1()
            .border_color(edge)
            .pt(habits(cx).title_bar_height)
            .child(
                v_flex()
                    .id("chat-panel-sections")
                    .size_full()
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .children(sections),
            )
            .vertical_scrollbar(&self.scroll)
    }
}

pub fn toggle(is_open: bool, words: &Words, cx: &App) -> Div {
    let label = words.get(if is_open {
        Text::HideChatPanel
    } else {
        Text::ShowChatPanel
    });
    let button = title_bar_button("toggle-chat-panel", MoreIcons::PanelRight, label, cx)
        .tooltip_with_action(label, &ToggleChatPanel, None)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleChatPanel), cx));
    let icon = Icon::new(MoreIcons::PanelRight);
    let icon = icon.when(is_open, |icon| {
        icon.text_color(theme::color(Token::AccentText, cx))
    });
    tool_group([button.icon(icon)], cx)
}
