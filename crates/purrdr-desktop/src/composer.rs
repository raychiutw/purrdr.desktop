use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::input::{Enter, InputEvent, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EntityInputHandler as _, Focusable as _, KeyContext, Role,
    SharedString, Window, div,
};
use purrdr_desktop_core::{
    Action, Blocked, Chat, ChatKey, ChatStatus, Desktop, ForceQuit, SourceTrouble, StopTold,
    Stopping, Text, Token, Typed, Viewer,
};

use crate::force_quit_view::force_quit;
use crate::keys::{KeepComposing, NewLine, NextField, PreviousField};
use crate::outgoing_view::why_not_sent;
use crate::parts::{Words, labelled};
use crate::system::habits;
use crate::system_panels::Question;
use crate::{app, layout, note_view, platform_ime, theme};

const MOST_LINES: usize = 8;
const MOST_LINES_BESIDE_A_REQUEST: usize = 3;

pub struct Composer {
    desktop: Entity<Desktop>,
    viewer: Viewer,
    input: Entity<TextareaState>,
    chat: Option<ChatKey>,
    draft: Arc<str>,
    name: SharedString,
    most_lines: usize,
    whole_note: Option<String>,
}

impl Composer {
    pub fn new(
        desktop: Entity<Desktop>,
        viewer: Viewer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, MOST_LINES)
                .submit_on_enter(true)
        });
        let focus = input.focus_handle(cx);
        cx.on_blur(&focus, window, |_, window, cx| {
            if window.is_window_active() {
                platform_ime::cancel_composition(window, cx);
            }
        })
        .detach();
        cx.subscribe(&input, |this, _, event, cx| {
            if let InputEvent::PressEnter { shift: false, .. } = event {
                this.send(cx);
            }
        })
        .detach();
        cx.observe(&input, Self::typed).detach();
        cx.observe_in(&desktop, window, Self::changed).detach();
        cx.observe_window_bounds(window, |this, window, cx| this.leave_room(window, cx))
            .detach();
        let mut this = Self {
            desktop: desktop.clone(),
            viewer,
            input,
            chat: None,
            draft: Arc::default(),
            name: SharedString::default(),
            most_lines: MOST_LINES,
            whole_note: None,
        };
        this.changed(desktop, window, cx);
        this
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    pub fn input(&self) -> Entity<TextareaState> {
        self.input.clone()
    }

    fn typed(&mut self, input: Entity<TextareaState>, cx: &mut Context<Self>) {
        let typed = input.read(cx).value();
        if *typed != *self.draft
            && let Some(chat) = self.chat.clone()
        {
            self.draft = typed.as_ref().into();
            app::apply(Action::Write(chat, Typed::new(typed.to_string())), cx);
        }
        cx.notify();
    }

    fn changed(&mut self, desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) {
        let state = desktop.read(cx).state();
        let Some(view) = state.view(&self.viewer) else {
            return;
        };
        let shown = state.chat_in(&self.viewer);
        let agent = shown.and_then(|chat| chat.posts_to().or(chat.agent.as_deref()));
        let name = Words(state.language).about(Text::MessageTo, agent.unwrap_or("Agent"));
        let chat = shown.map(|chat| chat.key.clone());
        let draft = view.composer.draft.clone();
        let is_other_chat = chat != self.chat;
        if *name != *self.name {
            self.name = name.into();
            let name = self.name.clone();
            self.input
                .update(cx, |input, cx| input.set_placeholder(name, window, cx));
        }
        if is_other_chat || draft != self.draft {
            self.chat = chat;
            self.draft = draft.clone();
            self.input.update(cx, |input, cx| {
                if input.is_composing() {
                    platform_ime::cancel_composition(window, cx);
                    input.unmark_text(window, cx);
                }
                input.set_value(SharedString::from(draft), window, cx);
                let end = input.value().len();
                input.set_selected_range(end..end, cx);
            });
        }
        self.leave_room(window, cx);
        cx.notify();
    }

    fn leave_room(&mut self, window: &Window, cx: &mut Context<Self>) {
        let view = self.desktop.read(cx).state().view(&self.viewer);
        let is_beside_a_request = view.is_some_and(|view| view.request.is_some());
        let is_short = window.viewport_size().height < layout::SHORT_WINDOW;
        let most = if is_beside_a_request && is_short {
            MOST_LINES_BESIDE_A_REQUEST
        } else {
            MOST_LINES
        };
        if std::mem::replace(&mut self.most_lines, most) != most {
            self.input
                .update(cx, |input, cx| input.set_auto_grow(1, most, cx));
        }
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        if self.input.read(cx).is_composing() {
            return;
        }
        if let Some(chat) = self.chat.clone() {
            app::apply(Action::Send(chat), cx);
        }
    }

    fn new_line(&mut self, _: &NewLine, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            if input.is_editable() {
                input.replace("\n", window, cx);
            }
        });
    }

    fn at_the_moment(&self, words: &Words, cx: &App) -> Option<AnyElement> {
        let state = self.desktop.read(cx).state();
        let composer = &state.view(&self.viewer)?.composer;
        let chat = state.chat_in(&self.viewer);
        let is_working = chat.is_some_and(|chat| chat.status == ChatStatus::Working);
        let ends_more = chat.is_some_and(Chat::stopping_may_end_more);
        let has_field = chat.is_none_or(|chat| chat.abilities.writes());
        let stopping = match composer.stopping {
            Stopping::Ready => None,
            Stopping::Asking if ends_more => {
                Some(words.get(Text::StoppingWithBackground).to_owned())
            }
            Stopping::Asking => Some(words.get(Text::Stopping).to_owned()),
            Stopping::Told(told) => Some(match chat.filter(|chat| !chat.abilities.has_tab) {
                Some(chat) if told == StopTold::NotStopped => {
                    words.about(Text::DidNotStopInSource, chat.source_name())
                }
                _ => told_about_stopping(told, words),
            }),
        };
        let is_working = is_working
            && !matches!(
                composer.stopping,
                Stopping::Asking | Stopping::Told(StopTold::Stopped { .. })
            );
        if !is_working && stopping.is_none() {
            return None;
        }
        let line = h_flex()
            .w_full()
            .min_w_0()
            .flex_wrap()
            .gap(layout::GAP)
            .when(is_working, |line| line.child(at_work(words, cx)))
            .children(stopping.map(|text| {
                labelled("stopping", Role::Status, text.clone().into())
                    .min_w_0()
                    .text_color(cx.theme().muted_foreground)
                    .child(text)
            }))
            .children((!has_field).then(|| self.stop_button(words, cx)).flatten());
        Some(line.into_any_element())
    }

    pub fn show_whole_note(&mut self, cx: &mut Context<Self>) {
        let view = self.desktop.read(cx).state().view(&self.viewer);
        let note = view.and_then(|view| view.note.as_ref());
        self.whole_note = note.map(|note| note.text.clone());
        cx.notify();
    }

    fn note(&self, words: &Words, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let state = self.desktop.read(cx).state();
        let view = state.view(&self.viewer)?;
        let (note, chat) = (view.note.as_ref()?, state.chat_in(&self.viewer)?);
        let has_room =
            view.request.is_none() && window.viewport_size().height >= layout::SHORT_WINDOW;
        let is_whole = has_room || self.whole_note.as_deref() == Some(&*note.text);
        Some(match is_whole {
            true => note_view::whole(note, &chat.key, words, cx),
            false => note_view::short(note, words, cx),
        })
    }

    fn stop_button(&self, words: &Words, cx: &App) -> Option<Button> {
        let state = self.desktop.read(cx).state();
        let chat = state.chat_in(&self.viewer)?;
        let composer = &state.view(&self.viewer)?.composer;
        let may_stop = chat.abilities.stops && composer.blocked.is_none();
        if chat.status != ChatStatus::Working || !may_stop {
            return None;
        }
        let question = chat.stopping_may_end_more().then(|| {
            let agent = chat.agent.as_deref().unwrap_or("Agent");
            let title = words.about(Text::AskToStopAgent, agent);
            let told = words.about(Text::StoppingEndsMore, chat.source_name());
            Question::new(title, told, words.get(Text::Stop))
                .or(words.get(Text::Cancel))
                .destructive()
        });
        let key = chat.key.clone();
        let is_asking = composer.stopping == Stopping::Asking
            || composer.force_quit == Some(ForceQuit::UnderWay);
        let square = div()
            .size(layout::STOP_SQUARE)
            .rounded(layout::TIGHT_GAP)
            .bg(cx.theme().foreground)
            .when(is_asking, |square| square.opacity(0.4));
        let button = round("stop", Token::DisabledFill, Token::Ink, cx)
            .accessibility_label(words.get(Text::Stop))
            .tooltip(words.get(Text::Stop))
            .disabled(is_asking)
            .child(square)
            .on_click(move |_, window, cx| {
                let key = key.clone();
                match question.clone() {
                    Some(question) => question.ask(window, cx, move |_, cx| {
                        app::apply_later(Action::Stop(key.clone()), cx);
                    }),
                    None => app::apply_later(Action::Stop(key), cx),
                }
            });
        Some(button)
    }

    fn send_button(&self, is_ready: bool, words: &Words, cx: &Context<Self>) -> Button {
        let (fill, ink) = if is_ready {
            (Token::Accent, Token::OnAccent)
        } else {
            (Token::DisabledFill, Token::InkSecondary)
        };
        round("send", fill, ink, cx)
            .icon(IconName::ArrowUp)
            .accessibility_label(words.get(Text::Send))
            .tooltip(words.get(Text::Send))
            .disabled(!is_ready)
            .on_click(cx.listener(|this, _, window, cx| {
                this.send(cx);
                this.focus(window, cx);
            }))
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let chat = state.chat_in(&self.viewer);
        let blocked = state
            .view(&self.viewer)
            .and_then(|view| view.composer.blocked);
        let refused = state
            .view(&self.viewer)
            .and_then(|view| view.composer.refused);
        let has_field = chat.is_none_or(|chat| chat.abilities.writes());
        let group = chat.and_then(Chat::posts_to).map(str::to_owned);
        let group = group.filter(|_| blocked.is_none());
        let input = self.input.read(cx);
        let (is_empty, is_composing) = (input.value().is_empty(), input.is_composing());
        let is_ready = blocked.is_none() && !is_composing && !input.value().trim().is_empty();
        let mut context = KeyContext::default();
        context.add("Composer");
        if is_empty {
            context.add("empty");
        }
        if is_composing {
            context.add("composing");
        }
        let source = chat.map_or("", |chat| chat.source_name());
        let field = h_flex()
            .w_full()
            .items_end()
            .gap(layout::GAP)
            .pl(layout::GAP)
            .pr(layout::COMPOSER_INSET)
            .py(layout::COMPOSER_INSET)
            .rounded(habits(cx).composer_radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(
                div().flex_1().min_w_0().child(
                    Textarea::new(&self.input)
                        .appearance(false)
                        .bordered(false)
                        .readonly(blocked.is_some())
                        .aria_label(self.name.clone()),
                ),
            )
            .children(self.stop_button(&words, cx))
            .child(self.send_button(is_ready, &words, cx));
        v_flex()
            .key_context(context)
            .on_action(cx.listener(Self::new_line))
            .on_action(|_: &KeepComposing, _, _| {})
            .on_action(|_: &Enter, _, _| {})
            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
            .on_action(|_: &PreviousField, window, cx| window.focus_prev(cx))
            .w_full()
            .gap(layout::GAP)
            .children(self.at_the_moment(&words, cx))
            .children(force_quit(state, &self.viewer, &words, cx))
            .children(self.note(&words, window, cx))
            .children(refused.map(|why| {
                let text = format!(
                    "{} {}",
                    words.about(why_not_sent(why, true), source),
                    words.get(Text::NotTakenStaysHere)
                );
                labelled("not-sent", Role::Alert, text.clone().into())
                    .w_full()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(cx.theme().danger)
                    .child(text)
            }))
            .children(has_field.then_some(field))
            .children(group.map(|name| {
                let text = SharedString::from(words.about(Text::GroupSeesThis, &name));
                labelled("group-note", Role::Status, text.clone())
                    .w_full()
                    .text_center()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(cx.theme().muted_foreground)
                    .child(text)
            }))
            .children(blocked.map(|blocked| {
                let text = why(blocked);
                let text = SharedString::from(words.about(text, source));
                labelled("composer-note", Role::Status, text.clone())
                    .w_full()
                    .text_center()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(cx.theme().muted_foreground)
                    .child(text)
            }))
    }
}

fn round(id: &'static str, fill: Token, ink: Token, cx: &App) -> Button {
    let fill = theme::color(fill, cx);
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(fill)
                .foreground(theme::color(ink, cx))
                .hover(fill.opacity(0.85))
                .active(fill.opacity(0.7)),
        )
        .flex_none()
        .size(layout::COMPOSER_BUTTON)
        .p_0()
        .rounded(layout::COMPOSER_BUTTON)
        .mb(layout::COMPOSER_BUTTON_LIFT)
        .bg(fill)
}

fn at_work(words: &Words, cx: &App) -> impl IntoElement + use<> {
    let text = words.get(Text::Working);
    labelled("at-work", Role::Status, text.into())
        .flex()
        .flex_none()
        .items_center()
        .gap(layout::GAP)
        .text_color(theme::color(Token::StatusWorking, cx))
        .child(Icon::new(IconName::LoaderCircle).size(layout::BADGE_ICON))
        .child(text)
}

fn why(blocked: Blocked) -> Text {
    match blocked {
        Blocked::ChatClosed => Text::ChatClosed,
        Blocked::ReadOnly => Text::WatchingCannotSend,
        Blocked::HostTooOld => Text::UpdateToSend,
        Blocked::Herdr => Text::HerdrToSend,
        Blocked::Offline => Text::ReconnectToSend,
        Blocked::NotOffered => Text::NotOfferedToSend,
        Blocked::Source(SourceTrouble::NotRunning) => Text::SourceToSend,
        Blocked::Source(SourceTrouble::ReconnectRequired) => Text::PairSourceToSend,
        Blocked::Source(SourceTrouble::UnsupportedVersion) => Text::UpdateSourceToSend,
        Blocked::Source(SourceTrouble::Unknown) => Text::SourceUnclearToSend,
    }
}

fn told_about_stopping(told: StopTold, words: &Words) -> String {
    let text = match told {
        StopTold::Stopped { still_running: 0 } => Text::Stopped,
        StopTold::Stopped { still_running: 1 } => Text::StoppedButOne,
        StopTold::Stopped { still_running } => {
            let text = words.get(Text::StoppedButSome);
            return text.replace("{count}", &still_running.to_string());
        }
        StopTold::Requested => Text::AskedToStop,
        StopTold::NothingRunning => Text::NothingToStop,
        StopTold::OnlyBackground => Text::OnlyBackgroundLeft,
        StopTold::NeedsAnswer => Text::WaitingNotStopped,
        StopTold::NotStopped => Text::DidNotStop,
        StopTold::ChatChanged => Text::NotStoppedChatChanged,
        StopTold::ReadOnly => Text::TerminalReadOnly,
        StopTold::HostTooOld => Text::UpdateToStop,
        StopTold::Unknown => Text::MayHaveStopped,
    };
    words.get(text).to_owned()
}
