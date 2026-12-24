use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, Context, Entity, Window, div, px};
use purrdr_desktop_core::{Action, Columns, Desktop, SIDEBAR_WIDTHS, Text, Token};

use crate::app;
use crate::layout;
use crate::menus::{OpenAbout, OpenSettings, Quit, ToggleSidebar};
use crate::parts::{Words, heading, note, section, sidebar, title_bar};
use crate::theme;

pub struct MainWindow {
    desktop: Entity<Desktop>,
}

impl MainWindow {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        cx.observe_window_bounds(window, |_, window, cx| app::moved(window, cx))
            .detach();
        cx.observe_window_appearance(window, |_, _, cx| app::system_appearance_changed(cx))
            .detach();
        cx.observe_window_activation(window, |_, _, cx| app::system_appearance_changed(cx))
            .detach();
        Self { desktop }
    }

    fn sidebar(&self, words: &Words, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        sidebar(cx)
            .w_full()
            .child(
                v_flex()
                    .flex_1()
                    .px(layout::SIDEBAR_TEXT_INSET)
                    .pt(layout::GAP)
                    .gap(layout::GAP)
                    .child(section(words.get(Text::Chats), cx))
                    .child(note(words.get(Text::NoChats), cx)),
            )
            .child(
                h_flex()
                    .p(layout::SIDEBAR_INSET)
                    .justify_between()
                    .child(
                        Button::new("add-host-from-sidebar")
                            .ghost()
                            .small()
                            .icon(IconName::Plus)
                            .label(words.get(Text::AddHost))
                            .text_color(cx.theme().muted_foreground)
                            .disabled(true),
                    )
                    .when(!cfg!(target_os = "macos"), |footer| {
                        footer.child(menu_button(words))
                    }),
            )
    }

    fn content(&self, words: &Words, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .items_center()
            .justify_center()
            .p(layout::PAGE_INSET)
            .child(
                v_flex()
                    .max_w(layout::EMPTY_PAGE_WIDTH)
                    .items_center()
                    .text_center()
                    .gap(layout::GAP)
                    .child(
                        Icon::new(IconName::SquareTerminal)
                            .size(layout::EMPTY_PAGE_ICON)
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(heading(words.get(Text::NoHosts)))
                    .child(note(words.get(Text::WhatIsAHost), cx))
                    .child(
                        div().py(layout::GAP).child(
                            Button::new("add-host")
                                .primary()
                                .label(words.get(Text::AddHost))
                                .bg(theme::color(Token::DisabledFill, cx))
                                .border_color(cx.theme().border)
                                .text_color(cx.theme().muted_foreground)
                                .disabled(true),
                        ),
                    )
                    .child(note(words.get(Text::AddHostUnavailable), cx)),
            )
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let columns = Columns::for_width(window.viewport_size().width.as_f32());
        let panes = state.panes(columns);

        let returns = columns == Columns::One && panes.content;
        let (icon, label) = if returns {
            (IconName::ArrowLeft, Text::Back)
        } else {
            (IconName::PanelLeft, Text::ToggleSidebar)
        };
        let toggle = Button::new("toggle-sidebar")
            .ghost()
            .small()
            .icon(icon)
            .tooltip_with_action(words.get(label), &ToggleSidebar, None)
            .accessibility_label(words.get(label))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx));

        let body = match (panes.sidebar, panes.content) {
            (true, true) => h_resizable("columns")
                .child(
                    resizable_panel()
                        .size(px(state.sidebar_width))
                        .size_range(px(*SIDEBAR_WIDTHS.start())..px(*SIDEBAR_WIDTHS.end()))
                        .fixed()
                        .child(self.sidebar(&words, cx)),
                )
                .child(resizable_panel().child(self.content(&words, cx)))
                .on_resize(|sizes, _, cx| {
                    let width = sizes.read(cx).sizes()[0].as_f32();
                    app::apply(Action::ResizeSidebar(width), cx);
                })
                .into_any_element(),
            (true, false) => self.sidebar(&words, cx).into_any_element(),
            (false, _) => self.content(&words, cx).into_any_element(),
        };

        div()
            .relative()
            .size_full()
            .child(body)
            .child(title_bar(Some(toggle.into_any_element())))
    }
}

fn menu_button(words: &Words) -> impl IntoElement + use<> {
    let items: [(_, Box<dyn gpui_kit::Action>); 3] = [
        (words.get(Text::OpenSettings), Box::new(OpenSettings)),
        (words.get(Text::AboutPurrdr), Box::new(OpenAbout)),
        (words.get(Text::Quit), Box::new(Quit)),
    ];
    Button::new("menu")
        .ghost()
        .small()
        .icon(IconName::Menu)
        .tooltip(words.get(Text::Menu))
        .accessibility_label(words.get(Text::Menu))
        .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, _| {
            items.iter().fold(menu, |menu, (name, action)| {
                menu.menu(*name, action.boxed_clone())
            })
        })
}
