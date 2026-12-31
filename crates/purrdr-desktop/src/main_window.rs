use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnyElement, App, Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, Pixels,
    Role, SharedString, Window, WindowVisibility, div, px,
};
use purrdr_desktop_core::{
    Action, ChatKey, ChatStatus, Columns, Content, Desktop, HostId, NewItem, NewItemStage,
    PANEL_WIDTHS, PaneId, PanelPlace, Panes, SIDEBAR_WIDTHS, State, Text, Token, VersionCheck,
    Viewer,
};

use crate::add_host::AddHost;
use crate::agents_view::told_without_the_panel;
use crate::app;
use crate::arrangement::Arrangement;
use crate::chat_list::ChatList;
use crate::chat_panel_view::{self, ChatPanelView};
use crate::commands::{
    AgentsToStop, Chats, InFront, NewChat as NewChatAction, Now, OpenHosts, OpenWindow, Opens,
    ToggleSidebar, View, WindowMenuItem, Work, not_in_git, window_menu, workspace_seen_by,
};
use crate::controls::{in_tool_group, tool_button, tool_group, tool_group_of};
use crate::conversation_view::ConversationView;
use crate::diagnostic_view::offer;
use crate::diff_view::{self, DiffView};
use crate::layout_view::LayoutView;
use crate::menu::{fits_window, opens_menu};
use crate::new_chat_view::{NewChatView, ask_before_leaving};
use crate::new_device_view::NewDeviceView;
use crate::new_item_view::{NewItemView, ask_before_leaving_item};
use crate::new_items_menu::plus_menu;
use crate::new_version::{tell_failure, tell_up_to_date};
use crate::page_view::{self, PageView};
use crate::parts::{
    Words, chat_place, labelled, over_the_top, reloading, takes_long, title_bar, title_bar_button,
};
use crate::review_view::ReviewView;
use crate::secret_check_view::SecretCheckView;
use crate::system::{habits, running};
use crate::tab_change_view::TabChangeView;
use crate::terminal_view::TerminalView;
use crate::theme;
use crate::worktree_view::WorktreeView;
use crate::{folder_view, layout, system_panels};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Front {
    Chat,
    Diff,
    Page,
}

impl Front {
    fn of(state: &State) -> Self {
        let view = state.view(&Viewer::Main);
        let has_page = view.is_some_and(|view| view.page().is_some());
        if state.open_diff().is_some() {
            Self::Diff
        } else if has_page && matches!(state.content(), Content::Chat(_)) {
            Self::Page
        } else {
            Self::Chat
        }
    }
}

pub struct MainWindow {
    desktop: Entity<Desktop>,
    columns: Entity<ResizableState>,
    panel_columns: Entity<ResizableState>,
    panel_width: f32,
    panel: Entity<ChatPanelView>,
    panel_place: Option<PanelPlace>,
    panel_waits: bool,
    diff: Entity<DiffView>,
    page: Entity<PageView>,
    front: Front,
    chats: Entity<ChatList>,
    content: Entity<AddHost>,
    conversation: Entity<ConversationView>,
    new_chat: Entity<NewChatView>,
    new_item: Entity<NewItemView>,
    is_new_chat: bool,
    layout: Entity<LayoutView>,
    layout_of: Option<ChatKey>,
    asks_before_leaving: bool,
    guides: bool,
    asks: bool,
    _secret_check: Entity<SecretCheckView>,
    _tab_change: Entity<TabChangeView>,
    _review: Entity<ReviewView>,
    _new_device: Entity<NewDeviceView>,
    _worktree: Entity<WorktreeView>,
    terminal: Entity<TerminalView>,
    in_terminal: bool,
    terminal_of: Option<(HostId, PaneId)>,
    chat: Option<ChatKey>,
    pressed_on_list: bool,
    version_check: VersionCheck,
}

impl MainWindow {
    fn pressed(&mut self, press: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let was_on_list = std::mem::take(&mut self.pressed_on_list);
        if press.button != MouseButton::Left || press.click_count != 2 {
            return;
        }
        let state = self.desktop.read(cx).state();
        let columns = Columns::for_width(window.viewport_size().width.as_f32());
        if let Content::Chat(chat) = state.content()
            && was_on_list
            && state.panes(columns).content
        {
            let chat = chat.key.clone();
            cx.stop_propagation();
            app::open_chat_window(chat, cx);
        }
    }

    pub fn is_pressed_on_list(&mut self) {
        self.pressed_on_list = true;
    }

    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let columns = cx.new(|_| ResizableState::default());
        let panel_columns = cx.new(|_| ResizableState::default());
        let panel = cx.new(|cx| ChatPanelView::new(desktop.clone(), window, cx));
        let diff = cx.new(|cx| DiffView::new(desktop.clone(), window, cx));
        let editor = diff.read(cx).editor();
        let review = cx.new(|cx| ReviewView::new(desktop.clone(), editor, window, cx));
        let page = cx.new(|cx| PageView::new(desktop.clone(), Viewer::Main, window, cx));
        let chats = cx.new(|cx| ChatList::new(desktop.clone(), window, cx));
        chats.update(cx, |chats, cx| chats.focus(window, cx));
        let content = cx.new(|cx| AddHost::new(desktop.clone(), window, cx));
        let conversation =
            cx.new(|cx| ConversationView::new(desktop.clone(), Viewer::Main, window, cx));
        let new_chat = cx.new(|cx| NewChatView::new(desktop.clone(), window, cx));
        let new_item = cx.new(|cx| NewItemView::new(desktop.clone(), window, cx));
        let layout = cx.new(|cx| LayoutView::new(desktop.clone(), cx));
        let secret_check =
            cx.new(|cx| SecretCheckView::new(desktop.clone(), Viewer::Main, window, cx));
        let tab_change = cx.new(|cx| TabChangeView::new(desktop.clone(), Viewer::Main, window, cx));
        let new_device = cx.new(|cx| NewDeviceView::new(desktop.clone(), window, cx));
        let worktree = cx.new(|cx| WorktreeView::new(desktop.clone(), window, cx));
        let terminal = cx.new(|cx| TerminalView::new(desktop.clone(), Viewer::Main, window, cx));
        let in_terminal = desktop.read(cx).state().terminal().is_some();
        if in_terminal {
            terminal.update(cx, |terminal, cx| terminal.focus(window, cx));
        }
        let guides = matches!(desktop.read(cx).state().content(), Content::Guide(_));
        let is_new_chat = is_making_something(&desktop, cx);
        let layout_of = layout_of(&desktop, cx);
        if layout_of.is_some() {
            layout.update(cx, |layout, cx| layout.focus(window, cx));
        }
        let asks = asks(&desktop, cx);
        if asks {
            let question = content.read(cx).question().clone();
            window.focus(&question, cx);
        }
        let chat = desktop.read(cx).state().selected_chat();
        let chat = chat.map(|chat| chat.key.clone());
        cx.observe_in(&desktop, window, Self::changed).detach();
        cx.observe(&columns, |_, _, cx| cx.notify()).detach();
        cx.observe(&panel_columns, |_, _, cx| cx.notify()).detach();
        cx.observe_window_bounds(window, |_, window, cx| {
            app::moved(window, cx);
            app::looked_at(window, cx);
        })
        .detach();
        cx.observe_window_bounds(window, Self::panel_moved).detach();
        cx.observe_window_appearance(window, |_, _, cx| app::system_appearance_changed(cx))
            .detach();
        cx.observe_window_visibility(window, |this, visibility, _, cx| {
            let visible = visibility == WindowVisibility::Visible;
            this.terminal
                .update(cx, |terminal, cx| terminal.set_visible(visible, cx));
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() && this.desktop.read(cx).state().adding_host.is_some() {
                app::apply_later(Action::LookForThisComputer, cx);
            }
            if window.is_window_active() {
                app::look_up_shown_system_choices(cx);
            }
            app::looked_at(window, cx);
            app::system_appearance_changed(cx);
            app::show_menus(cx);
        })
        .detach();
        window.on_window_should_close(cx, app::may_close_main);
        system_panels::leave_out_of_window_menu(window);
        app::looked_at(window, cx);
        cx.defer_in(window, Self::version_checked);
        cx.defer_in(window, Self::leaving_new_chat);
        let panel_width = desktop.read(cx).state().panel_width;
        Self {
            desktop,
            columns,
            panel_columns,
            panel_width,
            panel,
            panel_place: None,
            panel_waits: false,
            diff,
            page,
            front: Front::Chat,
            chats,
            content,
            conversation,
            new_chat,
            new_item,
            is_new_chat,
            layout,
            layout_of,
            asks_before_leaving: false,
            pressed_on_list: false,
            guides,
            asks,
            _secret_check: secret_check,
            _tab_change: tab_change,
            _review: review,
            _new_device: new_device,
            _worktree: worktree,
            terminal,
            in_terminal,
            terminal_of: None,
            chat,
            version_check: VersionCheck::default(),
        }
    }

    pub fn conversation_in_view(
        &self,
        window: &Window,
        cx: &App,
    ) -> Option<Entity<ConversationView>> {
        let state = self.desktop.read(cx).state();
        let columns = Columns::for_width(window.viewport_size().width.as_f32());
        let in_view = matches!(state.content(), Content::Chat(_))
            && state.terminal().is_none()
            && Front::of(state) == Front::Chat
            && state.panes(columns).content;
        in_view.then(|| self.conversation.clone())
    }

    pub fn diff(&self) -> Entity<DiffView> {
        self.diff.clone()
    }

    pub fn conversation(&self) -> Entity<ConversationView> {
        self.conversation.clone()
    }

    pub fn terminal(&self) -> Entity<TerminalView> {
        self.terminal.clone()
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        self.chats
            .update(cx, |chats, cx| chats.focus_search(window, cx));
    }

    fn changed(&mut self, desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) {
        let guides = matches!(desktop.read(cx).state().content(), Content::Guide(_));
        if std::mem::replace(&mut self.guides, guides) && !guides {
            self.chats.update(cx, |chats, cx| chats.focus(window, cx));
        }
        self.version_checked(window, cx);
        self.leaving_new_chat(window, cx);
        self.question_changed(&desktop, window, cx);
        let state = desktop.read(cx).state();
        let in_terminal = state.terminal().is_some();
        let chat = state.selected_chat().map(|chat| chat.key.clone());
        let same_chat = chat == std::mem::replace(&mut self.chat, chat.clone());
        if std::mem::replace(&mut self.in_terminal, in_terminal) != in_terminal {
            let had_keyboard = self.terminal.read(cx).has_keyboard(window);
            self.terminal.update(cx, |terminal, cx| {
                terminal.start_over();
                if in_terminal {
                    terminal.focus(window, cx);
                }
            });
            if !in_terminal && !guides && (had_keyboard || same_chat) {
                self.focus_chat(window, cx);
            }
        }
        let terminal_of = match desktop.read(cx).state().content() {
            Content::Terminal(shown) => Some((shown.host.clone(), shown.pane.clone())),
            _ => None,
        };
        let was_of = std::mem::replace(&mut self.terminal_of, terminal_of.clone());
        if terminal_of.is_some() && was_of.is_some() && terminal_of != was_of {
            self.terminal.update(cx, |terminal, cx| {
                terminal.start_over();
                terminal.focus(window, cx);
            });
        }
        let is_new_chat = is_making_something(&desktop, cx);
        let was_new_chat = std::mem::replace(&mut self.is_new_chat, is_new_chat);
        let layout_of = layout_of(&desktop, cx);
        let was_of = std::mem::replace(&mut self.layout_of, layout_of.clone());
        let (is_layout, was_layout) = (layout_of.is_some(), was_of.is_some());
        if is_layout && (layout_of != was_of || was_new_chat) {
            self.layout
                .update(cx, |layout, cx| layout.focus(window, cx));
        } else if (was_new_chat || was_layout)
            && !is_layout
            && !is_new_chat
            && !guides
            && !in_terminal
        {
            self.focus_chat(window, cx);
        }
        self.page_moved(window, cx);
        self.panel_resized(cx);
        self.panel_moved(window, cx);
        cx.notify();
    }

    fn page_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let front = Front::of(state);
        let is_with_chat = matches!(state.content(), Content::Chat(_));
        let was = std::mem::replace(&mut self.front, front);
        if was == front {
            return;
        }
        let in_panel = self.panel.read(cx).has_keyboard(window, cx);
        let on_page = match was {
            Front::Chat => false,
            Front::Diff => self.diff.read(cx).has_keyboard(window, cx),
            Front::Page => self.page.read(cx).has_keyboard(window, cx),
        };
        if front != Front::Chat && !in_panel || is_with_chat && on_page {
            self.focus_shown(window, cx);
        }
    }

    fn leaving_new_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let asks = state.new_chat().is_some_and(|it| it.asks_before_leaving);
        let asks_about_item = state
            .new_in_source()
            .is_some_and(|it| it.asks_before_leaving);
        let is_making = state
            .new_in_source()
            .is_some_and(|it| it.stage == NewItemStage::Creating);
        let was_asking = std::mem::replace(&mut self.asks_before_leaving, asks || asks_about_item);
        if asks && !was_asking {
            ask_before_leaving(words, window, cx);
        } else if asks_about_item && !was_asking {
            ask_before_leaving_item(is_making, words, window, cx);
        }
    }

    fn version_checked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let (check, words) = (state.version_check, Words(state.language));
        if std::mem::replace(&mut self.version_check, check) == check {
            return;
        }
        match check {
            VersionCheck::NotAsked | VersionCheck::Checking => return,
            VersionCheck::Found => {}
            VersionCheck::UpToDate => {
                let version = state.version.clone();
                tell_up_to_date(&version, words, window, cx);
            }
            VersionCheck::Failed(failure) => tell_failure(failure, words, window, cx),
        }
        app::apply_later(Action::DismissVersionCheck, cx);
    }

    fn question_changed(
        &mut self,
        desktop: &Entity<Desktop>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let asks = asks(desktop, cx);
        let question = self.content.read(cx).question().clone();
        match (std::mem::replace(&mut self.asks, asks), asks) {
            (false, true) => window.focus(&question, cx),
            (true, false) if question.contains_focused(window, cx) => self.focus_chat(window, cx),
            _ => {}
        }
    }

    fn panel_resized(&mut self, cx: &mut Context<Self>) {
        let width = self.desktop.read(cx).state().panel_width;
        if std::mem::replace(&mut self.panel_width, width) != width {
            self.panel_columns.update(cx, |columns, cx| {
                columns.clear();
                cx.notify();
            });
        }
    }

    fn panel_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let width = window.viewport_size().width.as_f32();
        let state = self.desktop.read(cx).state();
        let (place, in_terminal) = (state.panel(width), state.terminal().is_some());
        let is_back = state.panel_is_put_away() && place.is_some();
        if is_back {
            app::apply_later(Action::BringChatPanelBack, cx);
        }
        let was = std::mem::replace(&mut self.panel_place, place);
        if was == place {
            return;
        }
        if let Some(place) = place {
            self.panel.update(cx, |panel, cx| panel.is_put(place, cx));
        }
        let opens = was.is_none() && place.is_some() && !is_back;
        let covers =
            place == Some(PanelPlace::Over) && !self.panel.read(cx).has_keyboard(window, cx);
        self.panel_waits = covers && window.has_active_dialog(cx);
        if self.panel_waits {
            return;
        }
        if covers || opens && in_terminal {
            self.panel.update(cx, |panel, cx| panel.focus(window, cx));
        } else if place.is_none() && self.panel.read(cx).has_keyboard(window, cx) {
            self.focus_shown(window, cx);
        }
    }

    fn focus_the_waiting_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.panel_waits && !window.has_active_dialog(cx) {
            self.panel_waits = false;
            cx.defer_in(window, |this, window, cx| {
                this.panel.update(cx, |panel, cx| panel.focus(window, cx));
            });
        }
    }

    fn focus_shown(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.front {
            Front::Diff => self.diff.update(cx, |diff, cx| diff.focus(window, cx)),
            Front::Page => self.page.update(cx, |page, cx| page.focus(window, cx)),
            Front::Chat if self.in_terminal => self
                .terminal
                .update(cx, |terminal, cx| terminal.focus(window, cx)),
            Front::Chat => self.focus_chat(window, cx),
        }
    }

    fn beside_the_panel(&self, state: &State, content: AnyElement) -> AnyElement {
        h_resizable("panel-columns")
            .with_state(&self.panel_columns)
            .child(resizable_panel().child(content))
            .child(
                resizable_panel()
                    .size(px(state.panel_width))
                    .size_range(px(*PANEL_WIDTHS.start())..px(*PANEL_WIDTHS.end()))
                    .fixed()
                    .child(self.panel.clone()),
            )
            .on_resize(|sizes, _, cx| {
                if let Some(width) = sizes.read(cx).sizes().get(1) {
                    app::apply(Action::ResizeChatPanel(width.as_f32()), cx);
                }
            })
            .into_any_element()
    }

    fn over_the_chat(&self, state: &State, window: &Window, cx: &App) -> Div {
        let width = window.viewport_size().width;
        let panes = state.panes(Columns::for_width(width.as_f32()));
        let sidebar = px(state.sidebar_width);
        let around = div()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .map(|around| match panes.sidebar {
                true => around.left(sidebar),
                false => around.left_0().bg(cx.theme().overlay),
            })
            .occlude()
            .on_any_mouse_down(|press, _, cx| {
                if press.position.y > habits(cx).title_bar_height {
                    app::apply_later(Action::HideChatPanel, cx);
                }
            });
        let panel = div()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(chat_panel_view::fitting(state.panel_width, width))
            .occlude()
            .shadow_xl()
            .child(self.panel.clone());
        let beside = panes.sidebar.then(|| {
            div()
                .absolute()
                .top(habits(cx).title_bar_height)
                .bottom_0()
                .left_0()
                .w(sidebar)
                .on_any_mouse_down(|_, _, cx| app::apply_later(Action::HideChatPanel, cx))
        });
        div()
            .absolute()
            .inset_0()
            .children(beside)
            .child(around)
            .child(panel)
    }

    fn with_the_stop(
        &self,
        content: AnyElement,
        state: &State,
        words: &Words,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let Some(told) = told_without_the_panel(state, &Viewer::Main, words, window, cx) else {
            return content;
        };
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .child(div().flex_1().min_h_0().w_full().child(content))
            .child(div().flex_none().w_full().p(layout::WIDE_GAP).child(told))
            .into_any_element()
    }

    fn shown_panel_width(&self, state: &State, window: &Window, cx: &App) -> Pixels {
        let columns = self.panel_columns.read(cx);
        let dragged = columns
            .is_resizing()
            .then(|| columns.sizes().get(1).copied());
        let width = window.viewport_size().width;
        dragged
            .flatten()
            .unwrap_or_else(|| chat_panel_view::fitting(state.panel_width, width))
    }

    fn focus_chat(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.conversation_in_view(window, cx) {
            Some(shown) => shown.update(cx, |shown, cx| shown.focus(window, cx)),
            None => self.chats.update(cx, |chats, cx| chats.focus(window, cx)),
        }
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
        view: View,
        words: &Words,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let panes = state.panes(columns);
        let returns = columns == Columns::One && panes.content;
        let (icon, label) = if returns {
            (IconName::ArrowLeft, Text::Back)
        } else {
            (IconName::PanelLeft, view.sidebar())
        };
        let toggle = title_bar_button("toggle-sidebar", icon, words.get(label), cx)
            .tooltip_with_action(words.get(label), &ToggleSidebar, None)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx));
        let start = h_flex()
            .flex_none()
            .when(habits(cx).menu_in_window, |start| {
                start.child(menu_button(state, view, words, cx))
            });
        let toggle = tool_group([toggle], cx);
        if !panes.sidebar {
            return start.child(toggle);
        }
        let new_items = state.new_items().clone();
        let label = words.get(match new_items.opens_at_once() {
            true if new_items.first == NewItem::Chat => Text::NewChat,
            _ => Text::NewMenu,
        });
        let new_chat = title_bar_button("new-chat-from-sidebar", IconName::Plus, label, cx)
            .disabled(state.hosts.is_empty())
            .tooltip_with_action(label, &NewChatAction, None);
        let new_chat = in_tool_group(new_chat, cx);
        let new_chat = if new_items.opens_at_once() {
            let open = |window: &mut Window, cx: &mut App| {
                window.dispatch_action(Box::new(NewChatAction), cx);
            };
            new_chat
                .on_click(move |_, window, cx| open(window, cx))
                .into_any_element()
        } else {
            let language = words.0;
            let menu =
                move |_: &mut Window, cx: &mut App| plus_menu(&new_items, running(cx), language);
            opens_menu(new_chat, Anchor::TopLeft, menu, cx)
        };
        let hosts = habits(cx).has_hosts_button.then(|| {
            let hosts = title_bar_button("hosts", MoreIcons::Monitor, words.get(Text::Hosts), cx)
                .tooltip(words.get(Text::Hosts))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenHosts), cx));
            in_tool_group(hosts, cx).into_any_element()
        });
        let tools = h_flex()
            .flex_none()
            .when(habits(cx).mac_look, |tools| tools.gap(layout::GAP))
            .when(state.is_reloading(), |tools| {
                tools.gap(layout::GAP).child(reloading(words, cx))
            })
            .child(tool_group_of(hosts.into_iter().chain([new_chat]), cx))
            .child(toggle);
        let bar = h_flex().justify_between().child(start).child(tools);
        if panes.content {
            let width =
                self.sidebar_width(state, cx) - habits(cx).title_bar_start - layout::TITLE_BAR_END;
            bar.flex_none().w(width)
        } else {
            bar.flex_1().pr(layout::TITLE_BAR_END)
        }
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.focus_the_waiting_panel(window, cx);
        let terminal = self.terminal.read(cx);
        let in_terminal = terminal.has_keyboard(window);
        let selected = in_terminal.then(|| terminal.has_selection(cx));
        app::show_what_can_be_copied(selected, window, cx);
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let columns = Columns::for_width(window.viewport_size().width.as_f32());

        let view = View {
            has_sidebar: state.panes(columns).sidebar,
            is_full_screen: window.is_fullscreen(),
        };
        app::main_looks_like(view, cx);

        let front = Front::of(&state);
        let in_terminal = state.terminal().is_some() && front == Front::Chat;
        if !in_terminal || !state.panes(columns).content {
            self.terminal
                .update(cx, |terminal, cx| terminal.lose_sight(cx));
        }
        let content = match state.content() {
            Content::Terminal(_) => self.terminal.clone().into_any_element(),
            Content::Chat(_) if front == Front::Diff => self.diff.clone().into_any_element(),
            Content::Chat(_) if front == Front::Page => self.page.clone().into_any_element(),
            Content::Chat(_) if in_terminal => self.terminal.clone().into_any_element(),
            Content::Chat(_) => self.conversation.clone().into_any_element(),
            Content::NewChat(_) => self.new_chat.clone().into_any_element(),
            Content::NewInSource(_) => self.new_item.clone().into_any_element(),
            Content::Layout(_) => self.layout.clone().into_any_element(),
            _ => self.content.clone().into_any_element(),
        };
        let content = match front {
            Front::Diff => self.with_the_stop(content, &state, &words, window, cx),
            Front::Chat if in_terminal => self.with_the_stop(content, &state, &words, window, cx),
            _ => content,
        };
        let width = window.viewport_size().width;
        let panel = state.panel(width.as_f32());
        let with_panel = |content: AnyElement| match panel {
            Some(PanelPlace::Beside) => self.beside_the_panel(&state, content),
            _ => content,
        };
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
                        .child(self.chats.clone()),
                )
                .child(resizable_panel().child(with_panel(content)))
                .on_resize(|sizes, _, cx| {
                    let width = sizes.read(cx).sizes()[0].as_f32();
                    app::apply(Action::ResizeSidebar(width), cx);
                })
                .into_any_element(),
            Panes { sidebar: true, .. } => self.chats.clone().into_any_element(),
            Panes { .. } => with_panel(below_the_offer(content, &state, &words, cx)),
        };
        let bar = h_flex()
            .min_w_0()
            .child(self.title_bar_buttons(&state, columns, view, &words, cx))
            .children(title(&state, columns, panel.is_some(), &words, cx));
        let bar = match panel {
            None => h_flex().w_full().min_w_0().child(bar.w_full()),
            Some(_) => {
                let uncovered = width - self.shown_panel_width(&state, window, cx);
                let toggle = chat_panel_view::toggle(true, &words, cx);
                let toggle = h_flex().flex_1().justify_end().child(toggle);
                h_flex()
                    .w_full()
                    .min_w_0()
                    .child(
                        bar.flex_none()
                            .overflow_hidden()
                            .w(uncovered - habits(cx).title_bar_start),
                    )
                    .child(toggle.pr(layout::WIDE_GAP))
            }
        };

        div()
            .relative()
            .size_full()
            .capture_any_mouse_down(cx.listener(Self::pressed))
            .text_size(layout::BODY_TEXT)
            .child(body)
            .when(panel == Some(PanelPlace::Over), |main| {
                main.child(self.over_the_chat(&state, window, cx))
            })
            .child(over_the_top(
                title_bar(bar, cx).on_close_window(|_, window, cx| app::close_main(window, cx)),
            ))
    }
}

fn below_the_offer(content: AnyElement, state: &State, words: &Words, cx: &App) -> AnyElement {
    let Some(offer) = offer(state, words, cx) else {
        return content;
    };
    let content = div()
        .flex_1()
        .min_h_0()
        .mt(-habits(cx).title_bar_height)
        .child(content);
    let offer = h_flex()
        .flex_none()
        .justify_center()
        .px(layout::WIDE_GAP)
        .pt(habits(cx).title_bar_height)
        .pb(layout::GAP)
        .child(offer.max_w(layout::DIALOG_WIDTH).occlude());
    div()
        .flex()
        .flex_col_reverse()
        .size_full()
        .child(content)
        .child(offer)
        .into_any_element()
}

fn layout_of(desktop: &Entity<Desktop>, cx: &App) -> Option<ChatKey> {
    match desktop.read(cx).state().content() {
        Content::Layout(layout) => Some(layout.tab.clone()),
        _ => None,
    }
}

fn asks(desktop: &Entity<Desktop>, cx: &App) -> bool {
    let state = desktop.read(cx).state();
    matches!(state.content(), Content::AskAboutNotifications)
}

fn title(
    state: &State,
    columns: Columns,
    is_panel_shown: bool,
    words: &Words,
    cx: &App,
) -> Option<Div> {
    let panes = state.panes(columns);
    let front = Front::of(state);
    let diff = state.open_diff().map(|opened| &opened.file);
    let view = state.view(&Viewer::Main);
    let page = view.and_then(|view| Some((view, view.page()?)));
    let page = page.filter(|_| front == Front::Page);
    let in_terminal = state.terminal().is_some();
    let terminal = words.get(Text::Terminal);
    let counted = state.layout().and_then(|shown| match shown.panes().len() {
        0 => None,
        1 => Some(words.get(Text::OnePane).to_owned()),
        count => Some(
            words
                .get(Text::ManyPanes)
                .replace("{count}", &count.to_string()),
        ),
    });
    let bots = match state.content() {
        Content::Chat(chat) if !in_terminal => chat.group_members.map(|count| words.bots(count)),
        _ => None,
    };
    let (name, place, switch) = match state.content() {
        Content::Chat(chat) => {
            let needs_you = chat.status == ChatStatus::NeedsYou;
            let shown = if in_terminal {
                Some(terminal)
            } else if chat.has_ended {
                Some(words.get(Text::Ended))
            } else {
                chat.agent.as_deref()
            };
            (
                chat.name.clone(),
                [
                    Some(chat.host.as_str()),
                    chat.place(),
                    bots.as_deref(),
                    shown,
                ],
                (in_terminal || chat.abilities.opens_terminal)
                    .then(|| switch(Viewer::Main, in_terminal, needs_you, words, cx)),
            )
        }
        Content::Terminal(shown) => (
            terminal.to_owned(),
            [
                Some(shown.host_name.as_str()),
                Some(folder_view::name(&shown.workspace, words)),
                None,
                None,
            ],
            None,
        ),
        Content::Layout(shown) => (
            shown.name.clone(),
            [
                Some(shown.host_name.as_str()),
                Some(&shown.workspace),
                counted.as_deref(),
                None,
            ],
            None,
        ),
        _ => return None,
    };
    let place: Vec<_> = place.into_iter().flatten().collect();
    let (name, place) = match (diff, page) {
        (Some(file), _) => diff_view::title(file, words),
        (None, Some((_, page))) => page_view::title(page, words),
        (None, None) => (name, place.join(" · ")),
    };
    let (name, place) = (SharedString::from(name), SharedString::from(place));
    let switch = match (diff, page) {
        (Some(_), _) => diff_view::steps(state, words, cx).map(IntoElement::into_any_element),
        (None, Some((view, page))) => state
            .selected_chat()
            .and_then(|chat| page_view::action(view, page, chat, words, cx)),
        (None, None) => switch.map(IntoElement::into_any_element),
    };
    let back = match front {
        Front::Chat => None,
        Front::Diff => Some(diff_view::back(words, cx)),
        Front::Page => Some(page_view::back(&Viewer::Main, words, cx)),
    };
    panes.content.then(|| {
        let name = v_flex()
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
                takes_long(state, &Viewer::Main),
                words,
                cx,
            ));
        h_flex()
            .flex_1()
            .min_w_0()
            .gap(layout::GAP)
            .pr(layout::WIDE_GAP)
            .pl(if panes.sidebar {
                layout::TITLE_BAR_END + layout::TITLE_INSET
            } else {
                layout::GAP
            })
            .children(back)
            .child(name)
            .children(switch)
            .when(state.has_panel() && !is_panel_shown, |title| {
                title.child(chat_panel_view::toggle(false, words, cx))
            })
    })
}

pub fn switch(
    viewer: Viewer,
    in_terminal: bool,
    needs_you: bool,
    words: &Words,
    cx: &App,
) -> Button {
    let button = if in_terminal {
        let name = words.get(Text::Conversation);
        Button::new("show-conversation")
            .label(name)
            .when(needs_you, |button| {
                let color = theme::color(Token::StatusNeedsYou, cx);
                button
                    .icon(Icon::new(IconName::TriangleAlert).text_color(color))
                    .accessibility_label(format!("{name}, {}", words.get(Text::NeedsYou)))
            })
    } else {
        Button::new("show-terminal")
            .icon(MoreIcons::SquareTerminal)
            .label(words.get(Text::Terminal))
    };
    tool_button(button, cx)
        .flex_none()
        .on_click(move |_, _, cx| {
            let viewer = viewer.clone();
            cx.defer(move |cx| app::toggle_terminal(&viewer, cx));
        })
}

fn menu_button(
    state: &State,
    view: View,
    words: &Words,
    cx: &Context<MainWindow>,
) -> impl IntoElement + use<> {
    let now = Now {
        system: running(cx),
        chats: Chats::of(state),
        not_in_git: not_in_git(&Viewer::Main, state),
        workspace: workspace_seen_by(&Viewer::Main, state),
        arrangement: Arrangement::of(state),
        view,
        is_checking_version: state.version_check == VersionCheck::Checking,
        in_front: InFront::Main,
        windows: OpenWindow::all(state, Some(&Viewer::Main)),
        can_reload: state.can_reload(&Viewer::Main),
        can_copy: false,
        work: Work::of(state, Some(&Viewer::Main), None),
        agents: AgentsToStop::seen_by(&Viewer::Main, state),
        new_items: state.new_items().clone(),
    };
    let items = window_menu(state.language, &now);
    title_bar_button("menu", IconName::Menu, words.get(Text::Menu), cx)
        .small()
        .tooltip(words.get(Text::Menu))
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, window, cx| {
            filled(menu, &items, window, cx)
        })
}

fn is_making_something(desktop: &Entity<Desktop>, cx: &App) -> bool {
    let state = desktop.read(cx).state();
    state.new_chat().is_some() || state.new_in_source().is_some()
}

fn filled(
    menu: PopupMenu,
    items: &[WindowMenuItem],
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let menu = fits_window(menu, window);
    items.iter().fold(menu, |menu, item| {
        let menu = menu.when(item.starts_group, |menu| menu.separator());
        let name = item.name.clone();
        match &item.opens {
            Opens::Action(action) => {
                menu.menu_with_disabled(name, action.boxed_clone(), !item.usable)
            }
            Opens::Choice { action, is_chosen } => {
                menu.menu_with_check(name, *is_chosen, action.boxed_clone())
            }
            Opens::Nothing => menu.item(PopupMenuItem::new(name).disabled(true)),
            Opens::Menu(_) if !item.usable => menu.item(PopupMenuItem::new(name).disabled(true)),
            Opens::Menu(items) => {
                let items = items.clone();
                menu.submenu(name, window, cx, move |menu, window, cx| {
                    filled(menu, &items, window, cx)
                })
            }
        }
    })
}
