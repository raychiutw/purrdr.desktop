use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AccessibleAction, AnyElement, App, Context, Div, Entity, FocusHandle, FontWeight, Orientation,
    Pixels, Role, ScrollHandle, Window, div, px,
};
use purrdr_desktop_core::{
    Action, Content, Desktop, PANEL_WIDTH_STEP, PANEL_WIDTHS, PanelPlace, PanelSection, State,
    Text, Todo, TodoStatus, Token,
};

use crate::agents_view::AgentsView;
use crate::changes_view::ChangesView;
use crate::commands::ToggleChatPanel;
use crate::controls::tool_group;
use crate::keys::{HidePanel, NarrowPanel, NarrowestPanel, WidenPanel, WidestPanel};
use crate::parts::{Words, heading, note, small_note, title_bar_button};
use crate::system::habits;
use crate::{app, chat_usage_view, layout, review_view, theme};

pub const OVER: &str = "ChatPanelOver";
pub const EDGE: &str = "ChatPanelEdge";
const BESIDE: &str = "ChatPanel";

pub struct ChatPanelView {
    desktop: Entity<Desktop>,
    focus: FocusHandle,
    edge: FocusHandle,
    scroll: ScrollHandle,
    place: PanelPlace,
    agents: Entity<AgentsView>,
    changes: Entity<ChangesView>,
}

impl ChatPanelView {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        let scroll = ScrollHandle::new();
        Self {
            focus: cx.focus_handle().tab_stop(true),
            edge: cx.focus_handle().tab_stop(true),
            place: PanelPlace::Beside,
            agents: cx.new(|cx| AgentsView::new(desktop.clone(), cx)),
            changes: cx.new(|cx| ChangesView::new(desktop.clone(), scroll.clone(), window, cx)),
            scroll,
            desktop,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    pub fn is_put(&mut self, place: PanelPlace, cx: &mut App) {
        self.place = place;
        self.agents.update(cx, |agents, _| agents.is_put(place));
        self.changes.update(cx, |changes, _| changes.is_put(place));
    }

    fn edge(&self, width: f32, words: &Words, window: &Window, cx: &App) -> impl IntoElement {
        let is_focused = self.edge.is_focused(window) && window.last_input_was_keyboard();
        let resize = |width: f32, cx: &mut App| {
            app::apply_later(Action::ResizeChatPanel(width), cx);
        };
        let wider = move |cx: &mut App| resize(width + PANEL_WIDTH_STEP, cx);
        let narrower = move |cx: &mut App| resize(width - PANEL_WIDTH_STEP, cx);
        let (narrowest, widest) = (*PANEL_WIDTHS.start(), *PANEL_WIDTHS.end());
        let widest_here = fitting(widest, window.viewport_size().width).as_f32();
        div()
            .id("chat-panel-edge")
            .role(Role::Splitter)
            .aria_label(words.get(Text::ChatPanelWidth))
            .aria_orientation(Orientation::Vertical)
            .aria_numeric_value(width.into())
            .aria_numeric_value_step(PANEL_WIDTH_STEP.into())
            .aria_min_numeric_value(narrowest.into())
            .aria_max_numeric_value(widest_here.into())
            .test_support()
            .key_context(EDGE)
            .track_focus(&self.edge)
            .on_action(move |_: &WidenPanel, _, cx| wider(cx))
            .on_action(move |_: &NarrowPanel, _, cx| narrower(cx))
            .on_action(move |_: &NarrowestPanel, _, cx| resize(narrowest, cx))
            .on_action(move |_: &WidestPanel, _, cx| resize(widest, cx))
            .on_a11y_action(AccessibleAction::Increment, move |_, _, cx| wider(cx))
            .on_a11y_action(AccessibleAction::Decrement, move |_, _, cx| narrower(cx))
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(layout::PANEL_EDGE)
            .when(is_focused, |edge| {
                edge.bg(theme::color(Token::AccentText, cx))
            })
    }

    fn sections(&self, state: &State, words: &Words, cx: &App) -> Vec<AnyElement> {
        if matches!(state.content(), Content::Terminal(_)) {
            let empty = div()
                .p(layout::PANEL_INSET)
                .child(note(words.get(Text::NoPanelWithoutAgent), cx));
            return vec![empty.into_any_element()];
        }
        let sections = state.panel_sections().iter();
        let sections = sections.filter_map(|section| match section {
            PanelSection::Changes => Some(self.changes.clone().into_any_element()),
            PanelSection::Agents => {
                let agents = self.agents.clone().into_any_element();
                (!state.background().is_empty()).then_some(agents)
            }
            PanelSection::Todos => todos(state.todos(), words, cx),
            PanelSection::Usage => chat_usage_view::shown(state, words, cx),
        });
        let sections: Vec<_> = sections.collect();
        if sections.is_empty() {
            let empty = div()
                .p(layout::PANEL_INSET)
                .child(note(words.get(Text::NothingBesideThisChat), cx));
            return vec![empty.into_any_element()];
        }
        let sections = sections.into_iter().enumerate().map(|(place, section)| {
            div()
                .when(place > 0, |shown| {
                    shown.border_t_1().border_color(cx.theme().border)
                })
                .child(section)
                .into_any_element()
        });
        sections.collect()
    }
}

impl Render for ChatPanelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let sections = self.sections(state, &words, cx);
        let foot = matches!(state.content(), Content::Chat(_))
            .then(|| review_view::review_foot(state, &words, cx))
            .flatten();
        let is_focused = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let is_over = self.place == PanelPlace::Over;
        let width = fitting(state.panel_width, window.viewport_size().width).as_f32();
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
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::color(Token::SurfaceChat, cx))
            .border_l_1()
            .border_color(edge)
            .pt(habits(cx).title_bar_height)
            .child(self.edge(width, &words, window, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        v_flex()
                            .id("chat-panel-sections")
                            .test_support()
                            .size_full()
                            .track_scroll(&self.scroll)
                            .overflow_y_scroll()
                            .children(sections),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .children(foot)
    }
}

pub fn fitting(width: f32, window: Pixels) -> Pixels {
    px(width).min(window - layout::PANEL_LEAST_UNCOVERED)
}

fn todos(todos: &[Todo], words: &Words, cx: &App) -> Option<AnyElement> {
    if todos.is_empty() {
        return None;
    }
    let is_done = |todo: &&Todo| todo.status == TodoStatus::Completed;
    let done = todos.iter().filter(is_done).count();
    let done = words.counted(Text::TodosDone, done);
    let done = done.replace("{total}", &todos.len().to_string());
    let title = words.get(Text::Todos);
    let list = v_flex()
        .id("todos")
        .role(Role::List)
        .aria_label(title)
        .test_support()
        .gap(layout::PANEL_LIST_GAP)
        .children(todos.iter().enumerate().map(|row| todo(row, words, cx)));
    let beside = small_note(&done, cx).into_any_element();
    Some(section(title, Some(beside), list, cx).into_any_element())
}

fn todo((place, todo): (usize, &Todo), words: &Words, cx: &App) -> impl IntoElement + use<> {
    let quiet = cx.theme().muted_foreground;
    let mark = |icon: Icon, color| icon.size(layout::TROUBLE_MARK).text_color(color);
    let (told, mark) = match todo.status {
        TodoStatus::Completed => {
            let color = theme::color(Token::AccentText, cx);
            (Text::TodoCompleted, mark(IconName::Check.into(), color))
        }
        TodoStatus::InProgress => {
            let color = theme::color(Token::StatusWorking, cx);
            (
                Text::TodoInProgress,
                mark(IconName::LoaderCircle.into(), color),
            )
        }
        _ => (Text::TodoNotDone, mark(MoreIcons::Circle.into(), quiet)),
    };
    h_flex()
        .id(("todo", place))
        .role(Role::ListItem)
        .aria_label(format!("{}, {}", todo.text, words.get(told)))
        .test_support()
        .items_start()
        .gap(layout::GAP)
        .text_size(layout::PANEL_TEXT)
        .child(div().flex_none().pt(layout::BARELY).child(mark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .map(|shown| match todo.status {
                    TodoStatus::Completed => shown.text_color(quiet).line_through(),
                    TodoStatus::InProgress => shown.font_weight(FontWeight::SEMIBOLD),
                    _ => shown,
                })
                .child(todo.text.clone()),
        )
}

pub fn section(title: &str, beside: Option<AnyElement>, body: impl IntoElement, cx: &App) -> Div {
    v_flex()
        .w_full()
        .px(layout::PANEL_INSET)
        .pt(layout::PANEL_SECTION_TOP)
        .pb(layout::PANEL_SECTION_BOTTOM)
        .gap(layout::GAP)
        .text_color(cx.theme().foreground)
        .child(
            h_flex()
                .min_h(layout::PANEL_HEADING_HEIGHT)
                .justify_between()
                .gap(layout::GAP)
                .child(heading(title, layout::PANEL_TEXT))
                .children(beside),
        )
        .child(body)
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
