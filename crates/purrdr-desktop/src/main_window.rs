use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, Context, Entity, Pixels, Window, div, px};
use purrdr_desktop_core::{Action, Columns, Desktop, Panes, SIDEBAR_WIDTHS, State, Text, Token};

use crate::app;
use crate::layout;
use crate::menus::{FullScreen, OpenAbout, OpenSettings, Quit, ToggleSidebar};
use crate::parts::{Words, heading, note, over_the_top, paw, sidebar, title_bar, title_bar_button};
use crate::theme;

pub struct MainWindow {
    desktop: Entity<Desktop>,
    columns: Entity<ResizableState>,
}

impl MainWindow {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let columns = cx.new(|_| ResizableState::default());
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        cx.observe(&columns, |_, _, cx| cx.notify()).detach();
        cx.observe_window_bounds(window, |_, window, cx| app::moved(window, cx))
            .detach();
        cx.observe_window_appearance(window, |_, _, cx| app::system_appearance_changed(cx))
            .detach();
        cx.observe_window_activation(window, |_, _, cx| {
            app::system_appearance_changed(cx);
            app::show_menus(cx);
        })
        .detach();
        Self { desktop, columns }
    }

    fn sidebar(words: &Words, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        sidebar(cx).w_full().child(
            div()
                .pt(layout::SIDEBAR_NOTE_TOP)
                .px(layout::PAGE_INSET)
                .text_center()
                .child(note(words.get(Text::NoChats), cx)),
        )
    }

    fn content(words: &Words, cx: &mut Context<Self>) -> impl IntoElement + use<> {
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
                    .gap(layout::WIDE_GAP)
                    .child(paw(layout::WELCOME_PAW, cx))
                    .child(heading(words.get(Text::NoHosts), layout::WELCOME_TEXT))
                    .child(note(words.get(Text::WhyAddAHost), cx))
                    .child(
                        Button::new("add-host")
                            .primary()
                            .label(words.get(Text::AddHost))
                            .bg(theme::color(Token::DisabledFill, cx))
                            .border_color(cx.theme().border)
                            .text_color(cx.theme().muted_foreground)
                            .disabled(true),
                    )
                    .child(note(words.get(Text::AddHostUnavailable), cx)),
            )
    }

    fn sidebar_width(&self, state: &State, cx: &Context<Self>) -> Pixels {
        let columns = self.columns.read(cx);
        columns
            .is_resizing()
            .then(|| columns.sizes().first().copied())
            .flatten()
            .unwrap_or(px(state.sidebar_width))
    }

    fn title_bar_buttons(
        &self,
        state: &State,
        columns: Columns,
        words: &Words,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let panes = state.panes(columns);
        let returns = columns == Columns::One && panes.content;
        let (icon, label) = if returns {
            (IconName::ArrowLeft, Text::Back)
        } else {
            (IconName::PanelLeft, Text::ToggleSidebar)
        };
        let toggle = title_bar_button("toggle-sidebar", icon, words.get(label), cx)
            .tooltip_with_action(words.get(label), &ToggleSidebar, None)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx));
        let start = h_flex()
            .flex_none()
            .when(!cfg!(target_os = "macos"), |start| {
                start.child(menu_button(words, cx))
            });
        if !panes.sidebar {
            return start.child(toggle);
        }
        let add_host = title_bar_button(
            "add-host-from-sidebar",
            IconName::Plus,
            words.get(Text::AddHost),
            cx,
        )
        .tooltip(words.get(Text::AddHostUnavailable))
        .disabled(true);
        let bar = h_flex()
            .justify_between()
            .child(start)
            .child(h_flex().flex_none().child(add_host).child(toggle));
        if panes.content {
            let width =
                self.sidebar_width(state, cx) - layout::TITLE_BAR_START - layout::TITLE_BAR_END;
            bar.flex_none().w(width)
        } else {
            bar.flex_1().pr(layout::TITLE_BAR_END)
        }
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let columns = Columns::for_width(window.viewport_size().width.as_f32());

        let body = match state.panes(columns) {
            Panes {
                sidebar: true,
                content: true,
            } => h_resizable("columns")
                .with_state(&self.columns)
                .child(
                    resizable_panel()
                        .size(px(state.sidebar_width))
                        .size_range(px(*SIDEBAR_WIDTHS.start())..px(*SIDEBAR_WIDTHS.end()))
                        .fixed()
                        .child(Self::sidebar(&words, cx)),
                )
                .child(resizable_panel().child(Self::content(&words, cx)))
                .on_resize(|sizes, _, cx| {
                    let width = sizes.read(cx).sizes()[0].as_f32();
                    app::apply(Action::ResizeSidebar(width), cx);
                })
                .into_any_element(),
            Panes { sidebar: true, .. } => Self::sidebar(&words, cx).into_any_element(),
            Panes { .. } => Self::content(&words, cx).into_any_element(),
        };

        div()
            .relative()
            .size_full()
            .text_size(layout::BODY_TEXT)
            .child(body)
            .child(over_the_top(title_bar(
                self.title_bar_buttons(&state, columns, &words, cx),
            )))
    }
}

fn menu_button(words: &Words, cx: &Context<MainWindow>) -> impl IntoElement + use<> {
    let items: [(_, Box<dyn gpui_kit::Action>); 4] = [
        (words.get(Text::OpenSettings), Box::new(OpenSettings)),
        (words.get(Text::FullScreen), Box::new(FullScreen)),
        (words.get(Text::AboutPurrdr), Box::new(OpenAbout)),
        (words.get(Text::Quit), Box::new(Quit)),
    ];
    title_bar_button("menu", IconName::Menu, words.get(Text::Menu), cx)
        .small()
        .tooltip(words.get(Text::Menu))
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
            items.iter().fold(menu, |menu, (name, action)| {
                menu.menu(*name, action.boxed_clone())
            })
        })
}
