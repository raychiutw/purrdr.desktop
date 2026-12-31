use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FontWeight, Role, SharedString, Window,
    WindowVisibility, div,
};
use purrdr_desktop_core::{
    ChatKey, ChatStatus, ChatWindow, Desktop, State, Text, Viewer, WindowEnd,
};

use crate::add_host::{page, waiting_for};
use crate::commands::window_name;
use crate::controls::ButtonLook as _;
use crate::conversation_view::ConversationView;
use crate::main_window::switch;
use crate::page_view::{self, PageView};
use crate::parts::{
    Words, chat_place, heading, labelled, note, over_the_top, takes_long, title_bar,
};
use crate::secret_check_view::SecretCheckView;
use crate::system::habits;
use crate::tab_change_view::TabChangeView;
use crate::terminal_view::TerminalView;
use crate::{app, layout, system_panels};

pub struct ChatWindowView {
    desktop: Entity<Desktop>,
    chat: ChatKey,
    viewer: Viewer,
    title: String,
    conversation: Entity<ConversationView>,
    terminal: Entity<TerminalView>,
    page: Entity<PageView>,
    is_on_page: bool,
    in_terminal: bool,
    _tab_change: Entity<TabChangeView>,
    _secret_check: Entity<SecretCheckView>,
}

impl ChatWindowView {
    pub fn new(
        desktop: Entity<Desktop>,
        chat: ChatKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let viewer = Viewer::Window(chat.clone());
        let conversation =
            cx.new(|cx| ConversationView::new(desktop.clone(), viewer.clone(), window, cx));
        let terminal = cx.new(|cx| TerminalView::new(desktop.clone(), viewer.clone(), window, cx));
        let page = cx.new(|cx| PageView::new(desktop.clone(), viewer.clone(), window, cx));
        let tab_change =
            cx.new(|cx| TabChangeView::new(desktop.clone(), viewer.clone(), window, cx));
        let secret_check =
            cx.new(|cx| SecretCheckView::new(desktop.clone(), viewer.clone(), window, cx));
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.changed(window, cx);
        })
        .detach();
        cx.observe_window_bounds(window, |this, window, cx| {
            app::chat_moved(&this.chat, window, cx);
        })
        .detach();
        cx.observe_window_appearance(window, |_, _, cx| app::system_appearance_changed(cx))
            .detach();
        cx.observe_window_visibility(window, |this, visibility, _, cx| {
            let visible = visibility == WindowVisibility::Visible;
            this.terminal
                .update(cx, |terminal, cx| terminal.set_visible(visible, cx));
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            app::looked_at_chat(&this.chat, window, cx);
            app::system_appearance_changed(cx);
            app::show_menus(cx);
            cx.notify();
        })
        .detach();
        system_panels::leave_out_of_window_menu(window);
        conversation.update(cx, |shown, cx| shown.focus(window, cx));
        let mut this = Self {
            desktop,
            chat,
            viewer,
            title: String::new(),
            conversation,
            terminal,
            page,
            is_on_page: false,
            in_terminal: false,
            _tab_change: tab_change,
            _secret_check: secret_check,
        };
        this.changed(window, cx);
        cx.defer_in(window, |this, window, cx| {
            app::looked_at_chat(&this.chat, window, cx);
        });
        this
    }

    pub fn conversation(&self) -> Entity<ConversationView> {
        self.conversation.clone()
    }

    pub fn conversation_in_view(&self, cx: &App) -> Option<Entity<ConversationView>> {
        let state = self.desktop.read(cx).state();
        let shows = shown(state, &self.chat) == Shown::Conversation;
        shows.then(|| self.conversation.clone())
    }

    pub fn terminal(&self) -> Entity<TerminalView> {
        self.terminal.clone()
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let Some(known) = state.window(&self.chat) else {
            return;
        };
        let title = window_name(state, known);
        let in_terminal = shown(state, &self.chat) == Shown::Terminal;
        let is_on_page = shown(state, &self.chat) == Shown::Page;
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        if std::mem::replace(&mut self.in_terminal, in_terminal) != in_terminal {
            self.terminal.update(cx, |terminal, cx| {
                terminal.start_over();
                if in_terminal {
                    terminal.focus(window, cx);
                }
            });
            if !in_terminal {
                self.conversation
                    .update(cx, |shown, cx| shown.focus(window, cx));
            }
        }
        if std::mem::replace(&mut self.is_on_page, is_on_page) != is_on_page {
            if is_on_page {
                self.page.update(cx, |page, cx| page.focus(window, cx));
            } else if self.page.read(cx).has_keyboard(window, cx) && !in_terminal {
                self.conversation
                    .update(cx, |shown, cx| shown.focus(window, cx));
            }
        }
        cx.notify();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    Conversation,
    Page,
    Terminal,
    Waiting,
    Ended(WindowEnd),
}

fn shown(state: &State, chat: &ChatKey) -> Shown {
    let viewer = Viewer::Window(chat.clone());
    if let Some(ended) = state.window(chat).and_then(|window| window.ended) {
        return Shown::Ended(ended);
    }
    if state.chat_in(&viewer).is_none() {
        return Shown::Waiting;
    }
    match state.view(&viewer) {
        Some(view) if view.terminal.is_some() => Shown::Terminal,
        Some(view) if view.page().is_some() => Shown::Page,
        _ => Shown::Conversation,
    }
}

impl Render for ChatWindowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let terminal = self.terminal.read(cx);
        let has_keyboard = terminal.has_keyboard(window);
        let selected = has_keyboard.then(|| terminal.has_selection(cx));
        app::show_what_can_be_copied(selected, window, cx);
        app::chat_looks_like(&self.chat, window.is_fullscreen(), cx);
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let shown = shown(&state, &self.chat);
        if shown != Shown::Terminal {
            self.terminal
                .update(cx, |terminal, cx| terminal.lose_sight(cx));
        }
        let content = match (shown, state.window(&self.chat)) {
            (Shown::Conversation, _) => self.conversation.clone().into_any_element(),
            (Shown::Page, _) => self.page.clone().into_any_element(),
            (Shown::Terminal, _) => self.terminal.clone().into_any_element(),
            (Shown::Ended(end), Some(window)) => centered(ended(end, window, &words, cx)),
            (Shown::Waiting, _) => {
                let host = state.hosts.iter().find(|host| host.id == *self.chat.host());
                centered(page().children(host.map(|host| waiting_for(host, &words, cx))))
            }
            (Shown::Ended(_), None) => centered(page()),
        };
        let has_chat = matches!(shown, Shown::Conversation | Shown::Page | Shown::Terminal);
        let title = has_chat.then(|| self.title(&state, &words, cx)).flatten();
        div()
            .relative()
            .size_full()
            .bg(cx.theme().background)
            .text_size(layout::BODY_TEXT)
            .child(content)
            .child(over_the_top(
                title_bar(h_flex().w_full().min_w_0().children(title), cx)
                    .on_close_window(|_, window, _| window.remove_window()),
            ))
    }
}

impl ChatWindowView {
    fn title(&self, state: &State, words: &Words, cx: &App) -> Option<Div> {
        let chat = state.chat_in(&self.viewer)?;
        let view = state.view(&self.viewer)?;
        let page = view.page().filter(|_| self.is_on_page);
        let agent = match chat.has_ended {
            true => Some(words.get(Text::Ended)),
            false => chat.agent.as_deref(),
        };
        let bots = chat.group_members.map(|count| words.bots(count));
        let place = [chat.place(), bots.as_deref(), agent];
        let place = place.into_iter().flatten().filter(|part| !part.is_empty());
        let place = place.collect::<Vec<_>>().join(" · ");
        let (name, place) = match page {
            Some(page) => page_view::title(page, words),
            None => (self.title.clone(), place),
        };
        let (name, place) = (SharedString::from(name), SharedString::from(place));
        let needs_you = chat.status == ChatStatus::NeedsYou;
        let title = h_flex()
            .flex_1()
            .min_w_0()
            .gap(layout::GAP)
            .pl(layout::GAP)
            .pr(layout::WIDE_GAP)
            .children(page.map(|_| page_view::back(&self.viewer, words, cx)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        labelled("chat-title", Role::Heading, name.clone())
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(chat_place(
                        place,
                        takes_long(state, &self.viewer),
                        words,
                        cx,
                    )),
            )
            .children(match page {
                Some(page) => page_view::action(view, page, chat, words, cx),
                None => (self.in_terminal || chat.abilities.opens_terminal).then(|| {
                    let viewer = self.viewer.clone();
                    switch(viewer, self.in_terminal, needs_you, words, cx).into_any_element()
                }),
            });
        Some(title)
    }
}

fn centered(shown: Div) -> AnyElement {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .px(layout::PAGE_INSET)
        .child(shown)
        .into_any_element()
}

fn ended(end: WindowEnd, window: &ChatWindow, words: &Words, cx: &App) -> Div {
    let (icon, title, told) = match end {
        WindowEnd::TabClosed => (
            MoreIcons::SquareTerminal,
            words.get(Text::ChatTabWasClosed).to_owned(),
            words.about(Text::ChatHistoryStays, &window.host_name),
        ),
        WindowEnd::HostRemoved => (
            MoreIcons::Monitor,
            words.about(Text::HostWasRemoved, &window.host_name),
            words.get(Text::AddHostToOpenChats).to_owned(),
        ),
    };
    let add_host = (end == WindowEnd::HostRemoved).then(|| {
        Button::new("add-host")
            .plain(cx)
            .label(words.asking(Text::AddHostEllipsis, cx))
            .on_click(|_, _, cx| cx.defer(app::add_host))
    });
    let close = Button::new("close-window")
        .main(cx)
        .label(words.get(Text::CloseWindow))
        .on_click(|_, window, _| window.remove_window());
    page()
        .max_w(layout::EMPTY_PAGE_WIDTH)
        .pt(habits(cx).title_bar_height)
        .text_center()
        .child(
            Icon::new(icon)
                .large()
                .text_color(cx.theme().muted_foreground),
        )
        .child(heading(&title, layout::BODY_TEXT))
        .child(note(&told, cx))
        .child(h_flex().gap(layout::GAP).children(add_host).child(close))
}
