use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FontWeight, Role, SharedString, Window,
    WindowVisibility, div,
};
use purrdr_desktop_core::{
    Action, Desktop, HostId, HostPart, NeedsUpdate, ShellAct, ShellBarrier, ShellKey,
    ShellQuestion, ShellWindow, State, TerminalEnd, TerminalStatus, Text, VersionGap, Viewer,
};

use crate::controls::{ButtonLook as _, tool_button};
use crate::parts::{Words, heading, labelled, note, over_the_top, title_bar};
use crate::system::habits;
use crate::system_panels::Question;
use crate::terminal_view::TerminalView;
use crate::work_windows::{self, WorkWindow, shell_name, shell_title};
use crate::{app, layout};

pub struct ShellWindowView {
    desktop: Entity<Desktop>,
    key: ShellKey,
    title: String,
    terminal: Entity<TerminalView>,
    question: Option<ShellQuestion>,
    is_full: bool,
}

pub fn act(host: &HostId, act: ShellAct, cx: &mut App) {
    app::apply_later(Action::OnShell(host.clone(), act), cx);
}

pub fn ask(
    question: ShellQuestion,
    host: &HostId,
    words: &Words,
    window: &mut Window,
    cx: &mut App,
) {
    let host = host.clone();
    match question {
        ShellQuestion::End { number, .. } => {
            Question::new(
                words.about(Text::AskToEndShell, &shell_name(number, words)),
                words.get(Text::AskToEndShellTold),
                words.get(Text::EndShell),
            )
            .or(words.get(Text::Cancel))
            .destructive()
            .ask_either(window, cx, move |ends, _, cx| {
                act(&host, ShellAct::Answer(ends), cx);
            });
        }
        ShellQuestion::GoesOn(_) => {
            Question::new(
                words.get(Text::ShellGoesOn),
                words.asking(Text::ShellGoesOnTold, cx),
                words.get(Text::Ok),
            )
            .ask_either(window, cx, move |_, _, cx| {
                act(&host, ShellAct::Answer(true), cx);
            });
        }
    }
}

fn is_about(question: &ShellQuestion, key: &ShellKey) -> bool {
    match question {
        ShellQuestion::End { window, .. } => window.as_ref() == Some(key),
        ShellQuestion::GoesOn(asked) => asked == key,
    }
}

fn is_full(shell: &ShellWindow, state: &State) -> bool {
    let view = state.view(&Viewer::Shell(shell.key.clone()));
    let ended = TerminalStatus::Ended(TerminalEnd::TooManyShells);
    let was_refused = view.is_some_and(|view| view.terminal == Some(ended));
    was_refused || shell.shell.is_none() && shell.barrier == Some(ShellBarrier::TooMany)
}

impl ShellWindowView {
    pub fn new(
        desktop: Entity<Desktop>,
        key: ShellKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let viewer = Viewer::Shell(key.clone());
        let terminal = cx.new(|cx| TerminalView::new(desktop.clone(), viewer, window, cx));
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.changed(window, cx);
        })
        .detach();
        cx.observe_window_visibility(window, |this, visibility, _, cx| {
            let visible = visibility == WindowVisibility::Visible;
            this.terminal
                .update(cx, |terminal, cx| terminal.set_visible(visible, cx));
        })
        .detach();
        work_windows::follow(WorkWindow::Shell(key.clone()), window, cx);
        terminal.update(cx, |terminal, cx| terminal.focus(window, cx));
        let mut this = Self {
            desktop,
            key,
            title: String::new(),
            terminal,
            question: None,
            is_full: false,
        };
        this.changed(window, cx);
        this
    }

    pub fn terminal(&self) -> Entity<TerminalView> {
        self.terminal.clone()
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let Some(shell) = state.shell_window(&self.key).cloned() else {
            return;
        };
        let words = Words(state.language);
        let question = state.shell_question.clone();
        let question = question.filter(|question| is_about(question, &self.key));
        let is_full = is_full(&shell, state);
        let title = shell_title(&shell, &words);
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        if std::mem::replace(&mut self.question, question.clone()) != question
            && let Some(question) = question
        {
            ask(question, self.key.host(), &words, window, cx);
        }
        if std::mem::replace(&mut self.is_full, is_full) != is_full && is_full {
            self.tell_there_are_too_many(&words, window, cx);
        }
        cx.notify();
    }

    fn tell_there_are_too_many(&self, words: &Words, window: &mut Window, cx: &mut App) {
        let key = self.key.clone();
        Question::new(
            words.get(Text::TooManyShells),
            words.get(Text::TooManyShellsTold),
            words.get(Text::SeeOpenShells),
        )
        .or(words.get(Text::Cancel))
        .ask_either(window, cx, move |sees, _, cx| {
            let host = key.host().clone();
            act(&host, ShellAct::Close(key.clone()), cx);
            if sees {
                app::show_host_part(host, HostPart::Shells, cx);
            }
        });
    }
}

pub fn barrier(
    barrier: ShellBarrier,
    host: &HostId,
    host_name: &str,
    gap: Option<&VersionGap>,
    words: &Words,
    cx: &App,
) -> Div {
    let page = |icon: Icon, title: String, told: Option<String>, next: Option<Button>| {
        v_flex()
            .max_w(layout::EMPTY_PAGE_WIDTH)
            .items_center()
            .text_center()
            .gap(layout::GAP)
            .child(icon.large().text_color(cx.theme().muted_foreground))
            .child(heading(&title, layout::BODY_TEXT))
            .children(told.map(|told| note(&told, cx)))
            .children(next)
    };
    let id = host.clone();
    match barrier {
        ShellBarrier::ThroughRelay => page(
            Icon::new(MoreIcons::Cloud),
            words.get(Text::ShellsNotThroughRelay).to_owned(),
            Some(words.about(Text::ShellsNotThroughRelayTold, host_name)),
            Some(
                Button::new("see-connections")
                    .plain(cx)
                    .label(words.get(Text::SeeConnections))
                    .on_click(move |_, _, cx| app::show_host_page(id.clone(), cx)),
            ),
        ),
        ShellBarrier::ReadOnly => page(
            Icon::new(MoreIcons::Lock),
            words.get(Text::ShellsReadOnly).to_owned(),
            Some(words.about(Text::ShellsReadOnlyTold, host_name)),
            None,
        ),
        ShellBarrier::HostTooOld => page(
            Icon::new(MoreIcons::RotateCw),
            words.get(Text::UpdateToUseShells).to_owned(),
            Some(words.service_is_old(host_name, gap)),
            Some(
                Button::new("update-host-service")
                    .main(cx)
                    .label(words.asking(Text::UpdateHostServiceEllipsis, cx))
                    .on_click(move |_, _, cx| app::show_host_service(id.clone(), cx)),
            ),
        ),
        ShellBarrier::Offline => page(
            Icon::new(MoreIcons::WifiOff),
            words.about(Text::NamedHostIsOffline, host_name),
            None,
            None,
        ),
        ShellBarrier::TooMany => page(
            Icon::new(MoreIcons::SquareTerminal),
            words.get(Text::TooManyShells).to_owned(),
            Some(words.get(Text::TooManyShellsTold).to_owned()),
            None,
        ),
    }
}

fn standing_in_the_way(shell: &ShellWindow) -> Option<ShellBarrier> {
    let barrier = shell.barrier?;
    let is_only_away = shell.shell.is_some() && barrier == ShellBarrier::Offline;
    (!is_only_away && !shell.is_over()).then_some(barrier)
}

impl Render for ShellWindowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let terminal = self.terminal.read(cx);
        let has_keyboard = terminal.has_keyboard(window);
        let selected = has_keyboard.then(|| terminal.has_selection(cx));
        app::show_what_can_be_copied(selected, window, cx);
        work_windows::looks_like(&WorkWindow::Shell(self.key.clone()), window, cx);
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let shell = state.shell_window(&self.key).cloned();
        let gap = state.version_gap(self.key.host(), NeedsUpdate::Shells);
        let gap = gap.cloned();
        let frame = div()
            .relative()
            .size_full()
            .bg(cx.theme().background)
            .text_size(layout::BODY_TEXT);
        let Some(shell) = shell else {
            return frame;
        };
        let content: AnyElement = match standing_in_the_way(&shell) {
            Some(stands) => {
                self.terminal
                    .update(cx, |terminal, cx| terminal.lose_sight(cx));
                v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .px(layout::PAGE_INSET)
                    .pt(habits(cx).title_bar_height)
                    .child(barrier(
                        stands,
                        self.key.host(),
                        &shell.host_name,
                        gap.as_ref(),
                        &words,
                        cx,
                    ))
                    .into_any_element()
            }
            None => self.terminal.clone().into_any_element(),
        };
        let title = self.title(&shell, &words, cx);
        frame.child(content).child(over_the_top(
            title_bar(title, cx).on_close_window(|_, window, cx| work_windows::close(window, cx)),
        ))
    }
}

impl ShellWindowView {
    fn title(&self, shell: &ShellWindow, words: &Words, cx: &App) -> Div {
        let name = SharedString::from(self.title.clone());
        let key = self.key.clone();
        let end = shell.is_running().then(|| {
            let end = Button::new("end-shell")
                .label(words.asking(Text::EndShellEllipsis, cx))
                .on_click(move |_, _, cx| act(key.host(), ShellAct::EndIn(key.clone()), cx));
            tool_button(end, cx).flex_none()
        });
        h_flex()
            .flex_1()
            .min_w_0()
            .gap(layout::GAP)
            .pl(layout::GAP)
            .pr(layout::WIDE_GAP)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        labelled("shell-title", Role::Heading, name.clone())
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(layout::SMALL_TEXT)
                            .text_color(cx.theme().muted_foreground)
                            .child(words.get(Text::ShellKeepsRunning)),
                    ),
            )
            .children(end)
    }
}
