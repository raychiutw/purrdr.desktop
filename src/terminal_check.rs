use std::ops::Range;
use std::time::Duration;

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, ClipboardItem, Context, ElementInputHandler, EntityInputHandler, FocusHandle,
    Focusable, KeyBinding, KeyDownEvent, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, NoAction, Pixels, Point, Role, ScrollEvent, Size, Subscription, Task,
    TestSupportExt, UTF16Selection, Window, actions, canvas, div, px, rgb,
};

use crate::platform_ime;
use crate::terminal_host::{Recording, ReplayHost};
use crate::terminal_paint::{self, Frame, GridFont, cell_bounds};
use crate::terminal_preedit::{Preedit, PreeditLayout};
use crate::terminal_screen::{BACKGROUND, ScreenPoint, SelectionUnit, TerminalScreen};

const CONTEXT: &str = "PurrdrTerminal";
const INITIAL_SIZE: (usize, usize) = (80, 24);
const REPLAY_INTERVAL: Duration = Duration::from_millis(16);
const REPLAY_CHUNK: usize = 256;
const SENT_TAIL: usize = 24;

#[cfg(target_os = "macos")]
const COPY_KEY: &str = "cmd-c";
#[cfg(not(target_os = "macos"))]
const COPY_KEY: &str = "ctrl-shift-c";

actions!(terminal, [CopySelection]);

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NoAction, Some(CONTEXT)),
        KeyBinding::new("shift-tab", NoAction, Some(CONTEXT)),
        KeyBinding::new("ctrl-c", NoAction, Some(CONTEXT)),
        KeyBinding::new(COPY_KEY, CopySelection, Some(CONTEXT)),
    ]);
}

#[derive(Clone, Copy, PartialEq)]
struct Grid {
    bounds: Bounds<Pixels>,
    cell: Size<Pixels>,
}

pub struct TerminalCheck {
    focus: FocusHandle,
    recording: Recording,
    host: ReplayHost,
    screen: TerminalScreen,
    replay: Option<Task<()>>,
    preedit: Option<Preedit>,
    ended_by_system: Option<String>,
    sent: String,
    blocked_enters: usize,
    grid: Option<Grid>,
    selecting: bool,
    scrolled: Pixels,
    ime_anchor: Option<Bounds<Pixels>>,
    _blur: Subscription,
}

impl TerminalCheck {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let blur = cx.on_blur(&focus, window, |this, window, cx| {
            this.selecting = false;
            this.ime_anchor = None;
            if window.is_window_active() {
                platform_ime::cancel_composition(window, cx);
                this.cancel_composition(cx);
            }
        });
        let (columns, rows) = INITIAL_SIZE;
        let mut check = Self {
            focus,
            recording: Recording::Colors,
            host: ReplayHost::new(Recording::Colors, columns, rows),
            screen: TerminalScreen::new(columns, rows),
            replay: None,
            preedit: None,
            ended_by_system: None,
            sent: String::new(),
            blocked_enters: 0,
            grid: None,
            selecting: false,
            scrolled: px(0.),
            ime_anchor: None,
            _blur: blur,
        };
        check.play(cx);
        check
    }

    pub fn screen(&self) -> &TerminalScreen {
        &self.screen
    }

    pub fn composing(&self) -> Option<&str> {
        self.preedit.as_ref().map(Preedit::text)
    }

    pub fn sent(&self) -> &str {
        &self.sent
    }

    pub fn blocked_enters(&self) -> usize {
        self.blocked_enters
    }

    pub fn is_replaying(&self) -> bool {
        self.replay.is_some()
    }

    pub fn scroll(&mut self, lines: i32) {
        self.screen.scroll(lines);
    }

    pub fn replay(&mut self, recording: Recording, cx: &mut Context<Self>) {
        self.recording = recording;
        let (columns, rows) = self.wanted_size();
        self.screen = TerminalScreen::new(columns, rows);
        self.host = ReplayHost::new(recording, self.screen.columns(), self.screen.rows());
        self.play(cx);
        cx.notify();
    }

    fn play(&mut self, cx: &mut Context<Self>) {
        self.replay = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REPLAY_INTERVAL).await;
                let more = this.update(cx, |this, cx| {
                    let output = this.host.take_output(REPLAY_CHUNK);
                    this.screen.feed(&output);
                    let more = this.host.has_output();
                    if !more {
                        this.replay = None;
                    }
                    cx.notify();
                    more
                });
                if !matches!(more, Ok(true)) {
                    return;
                }
            }
        }));
    }

    fn show_new_output(&mut self) {
        if self.replay.is_none() {
            let output = self.host.take_output(usize::MAX);
            self.screen.feed(&output);
        }
    }

    fn send(&mut self, input: &str, cx: &mut Context<Self>) {
        self.send_ended_composition(cx);
        self.sent.push_str(input);
        self.screen.clear_selection();
        self.screen.scroll_to_bottom();
        self.host.receive(input);
        self.show_new_output();
        cx.notify();
    }

    fn send_ended_composition(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.ended_by_system.take() {
            self.send(&text, cx);
        }
    }

    pub fn cancel_composition(&mut self, cx: &mut Context<Self>) {
        self.preedit = None;
        self.ended_by_system = None;
        cx.notify();
    }

    fn wanted_size(&self) -> (usize, usize) {
        if let Some(size) = self.recording.fixed_size() {
            return size;
        }
        self.grid.map_or(INITIAL_SIZE, |grid| {
            (
                (grid.bounds.size.width / grid.cell.width) as usize,
                (grid.bounds.size.height / grid.cell.height) as usize,
            )
        })
    }

    fn fit_to_grid(&mut self, grid: Grid) -> bool {
        self.grid = Some(grid);
        let before = (self.screen.columns(), self.screen.rows());
        let (columns, rows) = self.wanted_size();
        self.screen.resize(columns, rows);
        let after = (self.screen.columns(), self.screen.rows());
        if before == after {
            return false;
        }
        self.host.resized(after.0, after.1);
        self.show_new_output();
        true
    }

    fn insertion_point(&self) -> (usize, usize) {
        self.screen
            .insertion_point()
            .unwrap_or((self.screen.rows() - 1, 0))
    }

    fn preedit_layout(&self) -> Option<PreeditLayout> {
        Some(self.preedit.as_ref()?.layout(
            self.insertion_point(),
            self.screen.columns(),
            self.screen.rows(),
        ))
    }

    fn frame(&self, window: &Window) -> Frame {
        let layout = self.preedit_layout();
        let caret = self
            .preedit
            .as_ref()
            .zip(layout.as_ref())
            .map(|(preedit, layout)| layout.position(preedit.selection().end));
        let shows_cursor = self.screen.shows_cursor() && layout.is_none();
        Frame {
            cells: self.screen.cells(),
            preedit: layout.map(|layout| layout.cells).unwrap_or_default(),
            caret,
            block_cursor: self.screen.cursor().filter(|_| shows_cursor),
            focused: self.focus.is_focused(window),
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

    fn screen_point(&self, position: Point<Pixels>) -> Option<ScreenPoint> {
        let grid = self.grid?;
        let offset = position - grid.bounds.origin;
        let column = (offset.x / grid.cell.width).max(0.);
        let row = (offset.y / grid.cell.height).max(0.);
        let last = self.screen.columns() - 1;
        Some(ScreenPoint {
            row: (row as usize).min(self.screen.rows() - 1),
            column: (column as usize).min(last),
            right_half: column.fract() >= 0.5 || column as usize > last,
        })
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.prefer_character_input {
            return;
        }
        let Some(input) = encode_key(&event.keystroke, self.screen.uses_application_cursor_keys())
        else {
            return;
        };
        cx.stop_propagation();
        if self.preedit.is_some() {
            if event.keystroke.key == "enter" {
                self.blocked_enters += 1;
                cx.notify();
            }
            return;
        }
        self.send(&input, cx);
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        self.send_ended_composition(cx);
        let Some(point) = self.screen_point(event.position) else {
            return;
        };
        let unit = match event.click_count {
            0 | 1 => SelectionUnit::Character,
            2 => SelectionUnit::Word,
            _ => SelectionUnit::Line,
        };
        self.screen.start_selection(unit, point);
        self.selecting = true;
        cx.notify();
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.selecting {
            return;
        }
        if let Some(point) = self.screen_point(event.position) {
            self.screen.extend_selection(point);
            cx.notify();
        }
    }

    fn on_scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(grid) = self.grid else {
            return;
        };
        self.scrolled += event.delta.pixel_delta(grid.cell.height).y;
        let lines = (self.scrolled / grid.cell.height) as i32;
        if lines != 0 {
            self.scrolled -= grid.cell.height * lines as f32;
            self.screen.scroll(lines);
            cx.notify();
        }
        cx.stop_propagation();
    }

    fn copy(&mut self, _: &CopySelection, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.screen.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn status(&self) -> String {
        let composing = self.composing().unwrap_or("否");
        let skipped = self.sent.chars().count().saturating_sub(SENT_TAIL);
        let tail: String = self.sent.chars().skip(skipped).collect();
        format!(
            "組字中:{composing} · 擋下的 Enter:{} 次 · {}×{} · 已送出:{}{}",
            self.blocked_enters,
            self.screen.columns(),
            self.screen.rows(),
            if skipped > 0 { "…" } else { "" },
            tail.escape_debug()
        )
    }

    fn drawing(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity();
        let paint_view = view.clone();
        canvas(
            move |bounds, window, cx| {
                let font = GridFont::new(cx.theme().mono_font_family.clone(), window);
                let grid = Grid {
                    bounds,
                    cell: font.cell,
                };
                let resized = view.update(cx, |this, _| this.fit_to_grid(grid));
                if resized {
                    let view = view.clone();
                    cx.defer(move |cx| view.update(cx, |_, cx| cx.notify()));
                }
                (font, view.read(cx).frame(window))
            },
            move |bounds, (font, frame), window, cx| {
                let view = paint_view;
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
                terminal_paint::paint(&frame, &font, bounds, window, cx);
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
}

fn encode_key(keystroke: &Keystroke, application_cursor: bool) -> Option<String> {
    let modifiers = keystroke.modifiers;
    if modifiers.platform {
        return None;
    }
    let cursor = |key: char| {
        let introducer = if application_cursor { 'O' } else { '[' };
        format!("\x1b{introducer}{key}")
    };
    let key = keystroke.key.as_str();
    if modifiers.control && !modifiers.alt {
        return match key.as_bytes() {
            [letter @ (b'a'..=b'z' | b'['..=b'_')] => Some(((letter & 0x1f) as char).into()),
            _ => None,
        };
    }
    let input = match key {
        "enter" => "\r".into(),
        "backspace" => "\x7f".into(),
        "tab" if modifiers.shift => "\x1b[Z".into(),
        "tab" => "\t".into(),
        "escape" => "\x1b".into(),
        "up" => cursor('A'),
        "down" => cursor('B'),
        "right" => cursor('C'),
        "left" => cursor('D'),
        "home" => cursor('H'),
        "end" => cursor('F'),
        "pageup" => "\x1b[5~".into(),
        "pagedown" => "\x1b[6~".into(),
        "delete" => "\x1b[3~".into(),
        _ => return None,
    };
    Some(input)
}

impl EntityInputHandler for TerminalCheck {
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
        self.preedit
            .as_ref()
            .map(|preedit| 0..preedit.length_utf16())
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
        if !text.is_empty() {
            self.send(&text, cx);
        }
        cx.notify();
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
        let (text, start) = self.spliced(range, text);
        let selection = selection.map(|range| range.start + start..range.end + start);
        self.preedit = (!text.is_empty()).then(|| Preedit::new(&text, selection));
        self.screen.scroll_to_bottom();
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let cell = self.grid?.cell;
        let Some(layout) = self.preedit_layout() else {
            let (row, column) = self.insertion_point();
            let row = row.min(self.screen.rows() - 1);
            return Some(cell_bounds(bounds, cell, row, column, 1));
        };
        let (row, column) = layout.position(range.start);
        let (end_row, end_column) = layout.position(range.end);
        let width = if end_row == row {
            end_column.saturating_sub(column).max(1)
        } else {
            self.screen.columns() - column
        };
        Some(cell_bounds(bounds, cell, row, column, width))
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

impl Focusable for TerminalCheck {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TerminalCheck {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let buttons = Recording::ALL.map(|recording| {
            Button::new(recording.label())
                .small()
                .label(recording.label())
                .selected(recording == self.recording)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.replay(recording, cx);
                    this.focus.focus(window, cx);
                }))
        });
        let theme = cx.theme();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().flex_wrap().gap_2().children(buttons))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p_1()
                    .bg(rgb(BACKGROUND))
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .id("terminal-screen")
                            .test_support()
                            .track_focus(&self.focus)
                            .key_context(CONTEXT)
                            .role(Role::Terminal)
                            .aria_label("終端機畫面")
                            .size_full()
                            .overflow_hidden()
                            .cursor_text()
                            .on_action(cx.listener(Self::copy))
                            .on_key_down(cx.listener(Self::on_key_down))
                            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                            .on_scroll(cx.listener(Self::on_scroll))
                            .child(self.drawing(cx)),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.status()),
            )
    }
}
