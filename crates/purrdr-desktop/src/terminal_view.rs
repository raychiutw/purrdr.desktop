use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::MutexGuard;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Copy, Paste};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, Context, Div, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, KeyDownEvent, Keystroke, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, ScrollEvent, SharedString, Subscription,
    UTF16Selection, Window, canvas, div, point, px, rgb,
};
use purrdr_desktop_core::{
    ChatTerminal, Content, Desktop, HostStatus, KeyModifiers, Pasted, Preedit, PreeditLayout,
    ScreenPoint, SelectionUnit, ShellAct, ShellKey, ShellWindow, State, TerminalEnd, TerminalFit,
    TerminalKey, TerminalScreen, TerminalSize, TerminalStatus, Text, Token, ViewAct, Viewer,
};

use crate::controls::ButtonLook as _;
use crate::conversation_view::source_is;
use crate::host_status::{Told, told, told_about};
use crate::keys::{CopyText, PasteText};
use crate::menu::{Choice, Menu, has_context_menu};
use crate::parts::{Words, labelled, note, paragraph, try_again};
use crate::shell_window::act;
use crate::system::habits;
use crate::terminal_paint::{self, Frame, Grid, GridFont, palette_mode};
use crate::terminal_text::TerminalText;
use crate::{app, layout, platform_ime, theme};

pub const CONTEXT: &str = "Terminal";
const SMALLEST: (usize, usize) = (2, 1);

pub struct TerminalView {
    desktop: Entity<Desktop>,
    viewer: Viewer,
    focus: FocusHandle,
    visible: bool,
    seen: Option<TerminalSize>,
    grid: Option<Grid>,
    selecting: bool,
    scrolled: Pixels,
    preedit: Option<Preedit>,
    ended_by_system: Option<String>,
    ime_anchor: Option<Bounds<Pixels>>,
    pasted_too_much: bool,
    _blur: Subscription,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BarLook {
    Plain,
    Waits,
    Over,
}

struct Bar {
    look: BarLook,
    lines: Vec<String>,
    button: Option<Button>,
}

impl TerminalView {
    pub fn new(
        desktop: Entity<Desktop>,
        viewer: Viewer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let blur = cx.on_blur(&focus, window, |this, window, cx| {
            this.selecting = false;
            this.ime_anchor = None;
            if window.is_window_active() {
                platform_ime::cancel_composition(window, cx);
                this.preedit = None;
                this.ended_by_system = None;
                cx.notify();
            }
        });
        Self {
            desktop,
            viewer,
            focus,
            visible: true,
            seen: None,
            grid: None,
            selecting: false,
            scrolled: px(0.),
            preedit: None,
            ended_by_system: None,
            ime_anchor: None,
            pasted_too_much: false,
            _blur: blur,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn has_keyboard(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    pub fn composing(&self) -> Option<&str> {
        self.preedit.as_ref().map(Preedit::text)
    }

    pub fn row_text(&self, row: usize, cx: &App) -> String {
        self.screen(cx)
            .map(|screen| screen.row_text(row))
            .unwrap_or_default()
    }

    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.visible = visible;
        if !visible {
            self.lose_sight(cx);
        }
        cx.notify();
    }

    pub fn lose_sight(&mut self, cx: &mut Context<Self>) {
        if self.seen.take().is_some() {
            app::act_later(&self.viewer, ViewAct::SeeTerminal(false), cx);
        }
    }

    pub fn start_over(&mut self) {
        self.preedit = None;
        self.ended_by_system = None;
        self.pasted_too_much = false;
        self.selecting = false;
        self.scrolled = px(0.);
    }

    fn is_open(&self, cx: &App) -> bool {
        self.status(cx) == Some(TerminalStatus::Open)
    }

    fn status(&self, cx: &App) -> Option<TerminalStatus> {
        self.desktop.read(cx).state().view(&self.viewer)?.terminal
    }

    fn screen<'a>(&self, cx: &'a App) -> Option<MutexGuard<'a, TerminalScreen>> {
        self.desktop.read(cx).terminal(&self.viewer)?.screen()
    }

    fn change<R>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut ChatTerminal) -> R,
    ) -> Option<R> {
        let result = self.desktop.update(cx, |desktop, _| {
            desktop.terminal_mut(&self.viewer).map(change)
        });
        cx.notify();
        result
    }

    fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.send_ended_composition(cx);
        self.pasted_too_much = false;
        self.change(cx, |terminal| terminal.type_text(text));
    }

    fn send_ended_composition(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.ended_by_system.take() {
            self.change(cx, |terminal| terminal.type_text(&text));
        }
    }

    fn fit(&mut self, bounds: Bounds<Pixels>, grid: Grid, cx: &mut Context<Self>) {
        self.grid = Some(grid);
        let cells = |length: Pixels, cell: Pixels, smallest: usize| {
            u16::try_from(((length / cell) as usize).max(smallest)).unwrap_or(u16::MAX)
        };
        let size = TerminalSize {
            columns: cells(bounds.size.width, grid.cell.width, SMALLEST.0),
            rows: cells(bounds.size.height, grid.cell.height, SMALLEST.1),
        };
        if self.visible && self.seen != Some(size) {
            self.seen = Some(size);
            app::act_later(&self.viewer, ViewAct::FitTerminal(size), cx);
            app::act_later(&self.viewer, ViewAct::SeeTerminal(true), cx);
        }
    }

    fn preedit_layout(&self, cx: &App) -> Option<PreeditLayout> {
        let preedit = self.preedit.as_ref()?;
        let screen = self.screen(cx)?;
        let size = screen.size();
        Some(preedit.layout(
            screen.insertion_point(),
            size.columns.into(),
            size.rows.into(),
        ))
    }

    fn first_hidden_row(&self, cx: &App) -> Option<usize> {
        let terminal = self.desktop.read(cx).terminal(&self.viewer)?;
        let hidden = usize::from(terminal.hidden_rows());
        let rows = usize::from(terminal.screen()?.size().rows);
        (hidden > 0).then(|| rows.saturating_sub(hidden))
    }

    fn frame(&self, window: &Window, cx: &App) -> Frame {
        let layout = self.preedit_layout(cx);
        let caret = self.preedit.as_ref().zip(layout.as_ref());
        let caret = caret.map(|(preedit, layout)| layout.position(preedit.selection().end));
        let connected = matches!(
            self.status(cx),
            Some(TerminalStatus::Open | TerminalStatus::ReadOnly)
        );
        let screen = self.screen(cx);
        let state = self.desktop.read(cx).state();
        let colors = state.terminal_colors;
        let (mut runs, cursor) = screen
            .map(|screen| (screen.runs_in(colors), screen.cursor()))
            .unwrap_or_default();
        if let Some(first_hidden) = self.first_hidden_row(cx) {
            runs.retain(|run| run.row < first_hidden);
        }
        Frame {
            runs,
            cursor: cursor.filter(|_| connected && layout.is_none()),
            preedit: layout.map(|layout| layout.cells).unwrap_or_default(),
            caret,
            focused: self.focus.is_focused(window) && window.is_window_active(),
            colors,
        }
    }

    fn spliced(&self, range: Option<Range<usize>>, text: &str) -> (String, usize) {
        let (Some(preedit), Some(range)) = (&self.preedit, range) else {
            return (text.to_owned(), 0);
        };
        let mut units: Vec<u16> = preedit.text().encode_utf16().collect();
        let end = range.end.min(units.len());
        let start = range.start.min(end);
        units.splice(start..end, text.encode_utf16());
        (String::from_utf16_lossy(&units), start)
    }

    fn screen_point(&self, position: Point<Pixels>, cx: &App) -> Option<ScreenPoint> {
        let grid = self.grid?;
        let size = self.screen(cx)?.size();
        let offset = position - grid.origin;
        let column = (offset.x / grid.cell.width).max(0.);
        let row = (offset.y / grid.cell.height).max(0.);
        let last = usize::from(size.columns) - 1;
        Some(ScreenPoint {
            row: (row as usize).min(usize::from(size.rows) - 1),
            column: (column as usize).min(last),
            right_half: column.fract() >= 0.5 || column as usize > last,
        })
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.prefer_character_input {
            return;
        }
        let Some((key, modifiers)) = pressed(&event.keystroke, habits(cx).option_types_symbols)
        else {
            return;
        };
        cx.stop_propagation();
        if self.preedit.is_some() {
            return;
        }
        self.send_ended_composition(cx);
        self.pasted_too_much = false;
        self.change(cx, |terminal| terminal.press(key, modifiers));
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        self.send_ended_composition(cx);
        let Some(point) = self.screen_point(event.position, cx) else {
            return;
        };
        let unit = match event.click_count {
            0 | 1 => SelectionUnit::Letter,
            2 => SelectionUnit::Word,
            _ => SelectionUnit::Line,
        };
        self.selecting = true;
        self.change(cx, |terminal| terminal.select(unit, point));
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.selecting
            && let Some(point) = self.screen_point(event.position, cx)
        {
            self.change(cx, |terminal| terminal.extend_selection(point));
        }
    }

    fn on_scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some((grid, point)) = self.grid.zip(self.screen_point(event.position, cx)) else {
            return;
        };
        cx.stop_propagation();
        self.scrolled += event.delta.pixel_delta(grid.cell.height).y;
        let lines = (self.scrolled / grid.cell.height) as i32;
        if lines != 0 {
            self.scrolled -= grid.cell.height * lines as f32;
            self.change(cx, |terminal| terminal.wheel(lines, point));
        }
    }

    fn selected_text(&self, cx: &App) -> Option<String> {
        self.screen(cx)?.selected_text()
    }

    pub fn has_selection(&self, cx: &App) -> bool {
        self.selected_text(cx).is_some()
    }

    fn copy<A>(&mut self, _: &A, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn paste<A>(&mut self, _: &A, _: &mut Window, cx: &mut Context<Self>) {
        if self.preedit.is_some() {
            return;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        self.send_ended_composition(cx);
        let pasted = self.change(cx, |terminal| terminal.paste(&text));
        self.pasted_too_much = pasted == Some(Pasted::TooLong);
    }

    fn text(&self, grid: Grid, window: &Window, cx: &App) -> Option<TerminalText> {
        let hidden = self.first_hidden_row(cx);
        let screen = self.screen(cx)?;
        let rows = hidden.unwrap_or(screen.size().rows.into());
        Some(TerminalText::of(&screen, rows, grid, window.scale_factor()))
    }

    fn drawing(
        &self,
        moved_by: Pixels,
        read: Rc<RefCell<Option<TerminalText>>>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity();
        let painted = view.clone();
        canvas(
            move |bounds, window, cx| {
                let text_size = view.read(cx).desktop.read(cx).state().terminal_text;
                let family = cx.theme().mono_font_family.clone();
                let font = GridFont::new(family, text_size, window);
                let frame = view.read(cx).frame(window, cx);
                let last = frame.runs.iter().map(|run| run.row + 1).max().unwrap_or(0);
                let free = bounds.size.height - font.cell.height * last as f32;
                let grid = Grid {
                    origin: bounds.origin + point(px(0.), moved_by.min(free).max(px(0.))),
                    cell: font.cell,
                };
                if window.is_a11y_active() {
                    *read.borrow_mut() = view.read(cx).text(grid, window, cx);
                }
                view.update(cx, |this, cx| this.fit(bounds, grid, cx));
                (font, frame, grid)
            },
            move |bounds, (font, frame, grid), window, cx| {
                let view = painted;
                let focus = view.read(cx).focus.clone();
                window.handle_input(&focus, ElementInputHandler::new(bounds, view.clone()), cx);
                if focus.is_focused(window) {
                    let moved = view.update(cx, |this, cx| {
                        let anchor = this.bounds_for_range(0..0, bounds, window, cx);
                        std::mem::replace(&mut this.ime_anchor, anchor) != anchor
                    });
                    if moved {
                        window.invalidate_character_coordinates();
                    }
                }
                terminal_paint::paint(&frame, &font, grid, window, cx);
                window.on_mouse_event({
                    let view = view.clone();
                    move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase.bubble() {
                            view.update(cx, |this, cx| this.on_mouse_move(event, cx));
                        }
                    }
                });
                window.on_mouse_event({
                    let view = view.clone();
                    move |event: &MouseDownEvent, phase, _, cx| {
                        if phase.capture() && !bounds.contains(&event.position) {
                            view.update(cx, |this, _| this.ended_by_system = None);
                        }
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() {
                        view.update(cx, |this, _| this.selecting = false);
                    }
                });
            },
        )
        .size_full()
    }

    fn bar(&self, state: &State, words: &Words, cx: &mut Context<Self>) -> Option<Bar> {
        let says = |text| Bar {
            look: BarLook::Plain,
            lines: vec![words.get(text).to_owned()],
            button: None,
        };
        if self.pasted_too_much {
            return Some(says(Text::PastedTooMuch));
        }
        let view = state.view(&self.viewer)?;
        if let Viewer::Shell(key) = &self.viewer {
            return self.shell_bar(key, view.terminal?, words, cx);
        }
        let (id, name) = match (state.chat_in(&self.viewer), state.content()) {
            (Some(chat), _) => (chat.key.host(), chat.host.as_str()),
            (None, Content::Terminal(terminal)) => (&terminal.host, terminal.host_name.as_str()),
            _ => return None,
        };
        let mut hosts = state.hosts.iter();
        let host = hosts.find(|host| host.id == *id);
        let explained = |told: Told| {
            let hint = told.hint.map(|hint| words.about(hint, name));
            Bar {
                look: BarLook::Plain,
                lines: hint
                    .into_iter()
                    .chain([words.get(told.help).to_owned()])
                    .collect(),
                button: None,
            }
        };
        match view.terminal? {
            TerminalStatus::Ended(end) => {
                let said = match end {
                    TerminalEnd::TakenOver | TerminalEnd::InUse => says(Text::TerminalInUse),
                    TerminalEnd::Detached => says(Text::TerminalLetGo),
                    TerminalEnd::NotFound => says(Text::TerminalNotFound),
                    TerminalEnd::Exited
                    | TerminalEnd::Ended
                    | TerminalEnd::Idle
                    | TerminalEnd::HostStopped
                    | TerminalEnd::DeviceRevoked
                    | TerminalEnd::TooManyShells => says(Text::TerminalExited),
                    TerminalEnd::Interrupted => says(Text::TerminalInterrupted),
                    TerminalEnd::Unknown => says(Text::TerminalEnded),
                    TerminalEnd::NotOpened(trouble) => {
                        explained(told_about(HostStatus::Troubled(trouble)))
                    }
                };
                let chat = state.chat_in(&self.viewer);
                if chat.is_some_and(|chat| !chat.abilities.opens_terminal) {
                    return Some(said);
                }
                let (id, label, act) = if end.is_someone_else() {
                    ("take-over", Text::UseItHere, ViewAct::TakeOverTerminal)
                } else {
                    ("open-again", Text::ConnectAgain, ViewAct::OpenTerminalAgain)
                };
                let button =
                    Button::new(id)
                        .main(cx)
                        .label(words.get(label))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.focus.focus(window, cx);
                            app::act_later(&this.viewer, act.clone(), cx);
                        }));
                Some(Bar {
                    button: Some(button),
                    ..said
                })
            }
            TerminalStatus::Reconnecting => {
                let chat = state.chat_in(&self.viewer);
                let away = chat.and_then(|chat| Some((chat, chat.source_trouble()?)));
                Some(match away {
                    Some((chat, trouble)) => Bar {
                        look: BarLook::Plain,
                        lines: vec![words.about(source_is(trouble), chat.source_name())],
                        button: None,
                    },
                    None => says(Text::TerminalReconnecting),
                })
            }
            TerminalStatus::ReadOnly => Some(says(Text::TerminalReadOnly)),
            TerminalStatus::Connecting => match host {
                Some(host) if told(host).troubled => Some(Bar {
                    button: told(host)
                        .can_retry
                        .then(|| try_again("try-terminal-host", host, words, cx)),
                    ..explained(told(host))
                }),
                _ if view.terminal_is_read_only => Some(says(Text::TerminalReadOnly)),
                _ => None,
            },
            TerminalStatus::Open => None,
        }
    }

    fn shell_bar(
        &self,
        key: &ShellKey,
        status: TerminalStatus,
        words: &Words,
        cx: &mut Context<Self>,
    ) -> Option<Bar> {
        let button = |id, label, action: fn(&Self, &mut App)| {
            Button::new(id)
                .plain(cx)
                .small()
                .label(words.get(label))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    action(this, cx);
                }))
        };
        let end = match status {
            TerminalStatus::Reconnecting => {
                return Some(Bar {
                    look: BarLook::Waits,
                    lines: vec![words.get(Text::ShellReconnecting).to_owned()],
                    button: None,
                });
            }
            TerminalStatus::Ended(TerminalEnd::TooManyShells) => return None,
            TerminalStatus::Ended(end) => end,
            _ => return None,
        };
        let is_over = self
            .desktop
            .read(cx)
            .state()
            .shell_window(key)
            .is_some_and(ShellWindow::is_over);
        let told = match end {
            TerminalEnd::Idle => Text::ShellEndedIdle,
            TerminalEnd::HostStopped => Text::ShellEndedByHost,
            TerminalEnd::DeviceRevoked => Text::ShellEndedRevoked,
            TerminalEnd::TakenOver | TerminalEnd::InUse => Text::TerminalInUse,
            TerminalEnd::Detached => Text::TerminalLetGo,
            TerminalEnd::NotOpened(trouble) => told_about(HostStatus::Troubled(trouble)).help,
            TerminalEnd::Interrupted => Text::TerminalInterrupted,
            _ => Text::ShellHasEnded,
        };
        let button = if is_over {
            button("open-new-shell", Text::OpenNewShell, |this, cx| {
                if let Viewer::Shell(key) = &this.viewer {
                    act(key.host(), ShellAct::OpenAnotherIn(key.clone()), cx);
                }
            })
        } else if end.is_someone_else() {
            button("take-over", Text::UseItHere, |this, cx| {
                app::act_later(&this.viewer, ViewAct::TakeOverTerminal, cx);
            })
        } else {
            button("open-again", Text::ConnectAgain, |this, cx| {
                app::act_later(&this.viewer, ViewAct::OpenTerminalAgain, cx);
            })
        };
        Some(Bar {
            look: BarLook::Over,
            lines: vec![words.get(told).to_owned()],
            button: Some(button),
        })
    }

    fn about_size(
        &self,
        state: &State,
        words: &Words,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let view = state.view(&self.viewer)?;
        let chat = state.chat_in(&self.viewer)?;
        if chat.abilities.has_tab || !chat.abilities.opens_terminal || view.terminal_is_read_only {
            return None;
        }
        let (text, can_change) = match view.terminal_fit {
            None | Some(TerminalFit::Window) => (Text::TerminalFitsWindow, false),
            Some(TerminalFit::Host { can_change }) => (Text::TerminalHasHostSize, can_change),
        };
        let text = SharedString::from(words.about(text, chat.source_name()));
        let button = can_change.then(|| {
            Button::new("fit-terminal")
                .plain(cx)
                .label(words.get(Text::FitThisWindow))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.focus.focus(window, cx);
                    app::act_later(&this.viewer, ViewAct::FitTerminalHere, cx);
                }))
        });
        let shown = h_flex()
            .w_full()
            .flex_none()
            .min_h(layout::TERMINAL_BAR_HEIGHT)
            .justify_between()
            .gap(layout::WIDE_GAP)
            .px(layout::TITLE_INSET)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                labelled("terminal-size", Role::Status, text.clone())
                    .flex_1()
                    .min_w_0()
                    .text_size(layout::BODY_TEXT)
                    .text_color(cx.theme().muted_foreground)
                    .child(text),
            )
            .children(button.map(|button| button.flex_none()));
        Some(shown)
    }

    fn overlays(&self, words: &Words, connecting: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mode = palette_mode(self.desktop.read(cx).state().terminal_colors);
        let screen = self.screen(cx);
        let is_empty = || {
            screen
                .as_ref()
                .is_none_or(|screen| screen.runs().is_empty())
        };
        let waits = connecting && is_empty();
        let looks_back = screen.as_ref().is_some_and(|screen| !screen.is_at_latest());
        drop(screen);
        let waiting = waits.then(|| {
            h_flex()
                .absolute()
                .inset_0()
                .justify_center()
                .text_color(theme::color_in(mode, Token::InkSecondary))
                .child(paragraph(words.get(Text::ConnectingToTerminal)))
                .into_any_element()
        });
        let latest = looks_back.then(|| {
            h_flex()
                .absolute()
                .left_0()
                .right_0()
                .bottom(layout::WIDE_GAP)
                .justify_center()
                .child(
                    Button::new("latest")
                        .small()
                        .icon(IconName::ArrowDown)
                        .label(words.get(Text::BackToLatest))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.focus.focus(window, cx);
                            this.change(cx, ChatTerminal::scroll_to_latest);
                        })),
                )
                .into_any_element()
        });
        waiting.into_iter().chain(latest).collect()
    }
}

fn bar_view(bar: Bar, cx: &App) -> Div {
    let mut lines = bar.lines.into_iter();
    if bar.look != BarLook::Plain {
        let said = lines.collect::<Vec<_>>().join(" ");
        let is_over = bar.look == BarLook::Over;
        let color = if is_over {
            theme::color(Token::StatusNeedsYou, cx)
        } else {
            cx.theme().muted_foreground
        };
        let mark = if is_over {
            Icon::new(IconName::Info)
                .small()
                .text_color(color)
                .into_any_element()
        } else {
            Spinner::new().small().color(color).into_any_element()
        };
        return h_flex()
            .w_full()
            .flex_none()
            .min_h(layout::TERMINAL_BAR_HEIGHT)
            .justify_center()
            .gap(layout::GAP)
            .px(layout::TITLE_INSET)
            .py(layout::COMMAND_INSET)
            .bg(cx.theme().sidebar)
            .when(is_over, |bar| bar.bg(theme::color(Token::NeedsYouWash, cx)))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(mark)
            .child(
                labelled("terminal-bar", Role::Status, said.clone().into())
                    .min_w_0()
                    .when(is_over, |said| said.text_color(color))
                    .child(said),
            )
            .children(bar.button.map(|button| button.flex_none()));
    }
    h_flex()
        .w_full()
        .flex_none()
        .min_h(layout::TERMINAL_BAR_HEIGHT)
        .justify_between()
        .gap(layout::WIDE_GAP)
        .px(layout::TITLE_INSET)
        .py(layout::COMMAND_INSET)
        .bg(cx.theme().sidebar)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .children(lines.next().map(|line| paragraph(&line)))
                .children(lines.map(|line| note(&line, cx))),
        )
        .children(bar.button.map(|button| button.flex_none()))
}

fn pressed(
    keystroke: &Keystroke,
    option_types_symbols: bool,
) -> Option<(TerminalKey, KeyModifiers)> {
    let held = keystroke.modifiers;
    if held.platform {
        return None;
    }
    let modifiers = KeyModifiers {
        shift: held.shift,
        alt: held.alt,
        control: held.control,
    };
    let key = match keystroke.key.as_str() {
        "enter" => TerminalKey::Enter,
        "backspace" => TerminalKey::Backspace,
        "tab" => TerminalKey::Tab,
        "escape" => TerminalKey::Escape,
        "up" => TerminalKey::Up,
        "down" => TerminalKey::Down,
        "right" => TerminalKey::Right,
        "left" => TerminalKey::Left,
        "home" => TerminalKey::Home,
        "end" => TerminalKey::End,
        "pageup" => TerminalKey::PageUp,
        "pagedown" => TerminalKey::PageDown,
        "insert" => TerminalKey::Insert,
        "delete" => TerminalKey::Delete,
        "space" if held.control || held.alt => TerminalKey::Letter(' '),
        key => match key.strip_prefix('f').map(str::parse) {
            Some(Ok(number)) => TerminalKey::Function(number),
            _ => TerminalKey::Letter(letter(keystroke, option_types_symbols)?),
        },
    };
    Some((key, modifiers))
}

fn letter(keystroke: &Keystroke, option_types_symbols: bool) -> Option<char> {
    let held = keystroke.modifiers;
    if !held.control && !held.alt {
        return None;
    }
    let only = |text: &str| {
        let mut letters = text.chars();
        letters.next().filter(|_| letters.next().is_none())
    };
    let types = keystroke.key_char.as_deref().and_then(only);
    let types = types.filter(char::is_ascii_graphic);
    if held.alt && !held.control && types.is_some() {
        if option_types_symbols {
            return None;
        }
        return types;
    }
    let key = only(&keystroke.key)?;
    Some(if held.shift {
        key.to_ascii_uppercase()
    } else {
        key
    })
}

impl EntityInputHandler for TerminalView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let units: Vec<u16> = self.preedit.as_ref()?.text().encode_utf16().collect();
        let end = range.end.min(units.len());
        let start = range.start.min(end);
        *adjusted = Some(start..end);
        Some(String::from_utf16_lossy(&units[start..end]))
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.preedit.as_ref().map_or(0..0, Preedit::selection),
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.preedit.as_ref().map(|preedit| 0..preedit.length())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(preedit) = self.preedit.take() else {
            return;
        };
        self.send_ended_composition(cx);
        self.ended_by_system = Some(preedit.text().to_owned());
        cx.spawn(async move |this, cx| this.update(cx, Self::send_ended_composition))
            .detach_and_log_err(cx);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (text, _) = self.spliced(range, text);
        self.preedit = None;
        self.type_text(&text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.send_ended_composition(cx);
        if !self.is_open(cx) {
            self.preedit = None;
            return cx.notify();
        }
        let (text, start) = self.spliced(range, text);
        let selection = selection.map(|range| range.start + start..range.end + start);
        self.preedit = (!text.is_empty()).then(|| Preedit::new(&text, selection));
        self.change(cx, ChatTerminal::scroll_to_latest);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let grid = self.grid?;
        let Some(layout) = self.preedit_layout(cx) else {
            let (row, column) = self.screen(cx)?.insertion_point();
            return Some(grid.bounds(row, column, 1));
        };
        let (row, column) = layout.position(range.start);
        let (end_row, end_column) = layout.position(range.end);
        let width = if end_row == row {
            end_column.saturating_sub(column).max(1)
        } else {
            1
        };
        Some(grid.bounds(row, column, width))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Render for TerminalView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let bar = self.bar(&state, &words, cx);
        let view = state.view(&self.viewer);
        let (above, over) = if view.is_some_and(|view| view.terminal_is_read_only) {
            (bar, None)
        } else {
            (None, bar)
        };
        let connecting = self.status(cx) == Some(TerminalStatus::Connecting) && over.is_none();
        let moved_by = if over.is_some() {
            layout::TERMINAL_BAR_HEIGHT
        } else {
            px(0.)
        };
        let about_size = self.about_size(&state, &words, cx);
        let overlays = self.overlays(&words, connecting, cx);
        let (focus, view) = (self.focus.clone(), cx.entity());
        let (copy, paste) = (words.copying(Text::Copy, cx), words.get(Text::Paste));
        let menu = move |_: &mut Window, cx: &mut App| {
            let view = view.read(cx);
            let (selected, open) = (view.selected_text(cx).is_some(), view.is_open(cx));
            Menu::new()
                .acts_on(focus.clone())
                .choice(
                    Choice::new(copy.clone())
                        .action(CopyText)
                        .disabled(!selected),
                )
                .choice(Choice::new(paste).action(PasteText).disabled(!open))
        };
        let text = Rc::new(RefCell::new(None));
        let read = text.clone();
        let screen = div()
            .id("terminal")
            .test_support()
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .role(Role::Terminal)
            .aria_label(words.get(Text::TerminalScreen))
            .a11y_synthetic_children(move |tree| {
                if let Some(text) = read.take() {
                    TerminalText::push(&text, tree);
                }
            })
            .size_full()
            .overflow_hidden()
            .px(layout::TERMINAL_INSET)
            .py(layout::WIDE_GAP)
            .bg(rgb(state.terminal_colors.background()))
            .cursor_text()
            .on_action(cx.listener(Self::copy::<CopyText>))
            .on_action(cx.listener(Self::copy::<Copy>))
            .on_action(cx.listener(Self::paste::<PasteText>))
            .when(self.is_open(cx), |screen| {
                screen.on_action(cx.listener(Self::paste::<Paste>))
            })
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_scroll(cx.listener(Self::on_scroll))
            .child(self.drawing(moved_by, text, cx));
        let screen = has_context_menu(screen, menu, cx);
        v_flex()
            .size_full()
            .child(
                div()
                    .w_full()
                    .flex_none()
                    .h(habits(cx).title_bar_height)
                    .border_b_1()
                    .border_color(cx.theme().border),
            )
            .children(above.map(|bar| bar_view(bar, cx)))
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .child(screen)
                    .children(overlays)
                    .children(over.map(|bar| {
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .child(bar_view(bar, cx))
                    })),
            )
            .children(about_size)
    }
}
