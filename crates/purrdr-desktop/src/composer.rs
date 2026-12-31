use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::input::{
    Enter, Escape, InputEvent, MoveDown, MoveUp, TextDecoration, Textarea, TextareaState,
};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EntityInputHandler as _, Focusable as _, HighlightStyle,
    KeyContext, Role, ScrollHandle, SharedString, Window, div,
};
use purrdr_desktop_core::{
    Action, AlsoStopped, Blocked, CannotQueue, Caret, Chat, ChatKey, ChatStatus, Columns,
    Composer as Writing, Desktop, ForceQuit, SlashAct, SlashMenu, SourceTrouble, State, StopTold,
    Stopping, Text, Token, Typed, Viewer,
};

use crate::agent_settings_view::{agent_settings_bar, agent_settings_note};
use crate::agents_view::{Ticks, at_work, told_without_the_panel};
use crate::attachments_view::{
    ask_about_quota, attach_button, attached, cannot_wait, keep_pictures, paste, upload_note,
    what_went_wrong,
};
use crate::force_quit_view::force_quit;
use crate::keys::{KeepComposing, NewLine, NextField, PreviousField};
use crate::outgoing_view::why_not_sent;
use crate::parts::{Words, card, heading, labelled, note, stop_square};
use crate::quote_view::{quote, suggestion};
use crate::slash_menu_view::{runs_on_host, slash_menu};
use crate::system::habits;
use crate::system_panels::Question;
use crate::{app, layout, note_view, platform_ime, theme};

const MOST_LINES: usize = 8;
const MOST_LINES_BESIDE_A_REQUEST: usize = 1;

pub struct Composer {
    desktop: Entity<Desktop>,
    viewer: Viewer,
    input: Entity<TextareaState>,
    chat: Option<ChatKey>,
    draft: Arc<str>,
    caret: Caret,
    was_in_front: bool,
    commands: ScrollHandle,
    shows_all_attached: bool,
    asked_about_quota: bool,
    name: SharedString,
    most_lines: usize,
    whole_note: Option<String>,
    ticks: Ticks,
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
        cx.on_blur(&focus, window, |this, window, cx| {
            if window.is_window_active() {
                platform_ime::cancel_composition(window, cx);
            }
            this.typed(this.input.clone(), window, cx);
        })
        .detach();
        cx.on_focus(&focus, window, |this, window, cx| {
            this.typed(this.input.clone(), window, cx);
        })
        .detach();
        cx.subscribe(&input, |this, _, event, cx| {
            if let InputEvent::PressEnter { shift: false, .. } = event {
                this.enter(cx);
            }
        })
        .detach();
        cx.observe_in(&input, window, Self::typed).detach();
        cx.observe_in(&desktop, window, Self::changed).detach();
        cx.observe_window_bounds(window, |this, window, cx| this.leave_room(window, cx))
            .detach();
        let mut this = Self {
            desktop: desktop.clone(),
            viewer,
            input,
            chat: None,
            draft: Arc::default(),
            caret: Caret::At(0),
            was_in_front: false,
            commands: ScrollHandle::new(),
            shows_all_attached: false,
            asked_about_quota: false,
            name: SharedString::default(),
            most_lines: MOST_LINES,
            whole_note: None,
            ticks: Ticks::new(Duration::from_secs(1)),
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

    fn writing<'a>(&self, state: &'a State) -> Option<&'a Writing> {
        state.view(&self.viewer).map(|view| &view.composer)
    }

    fn typed(&mut self, input: Entity<TextareaState>, window: &mut Window, cx: &mut Context<Self>) {
        let is_focused = input.focus_handle(cx).is_focused(window);
        let input = input.read(cx);
        let typed = input.value();
        let selected = input.selected_range();
        let caret = if input.is_composing() {
            Caret::Composing
        } else if is_focused && selected.is_empty() {
            Caret::At(selected.start)
        } else {
            Caret::Hidden
        };
        let is_in_front = self.desktop.read(cx).state().viewer_in_front() == self.viewer;
        let comes_to_front = !std::mem::replace(&mut self.was_in_front, is_in_front) && is_in_front;
        let is_moved = is_in_front && caret != self.caret || comes_to_front;
        if (*typed != *self.draft || is_moved)
            && let Some(chat) = self.chat.clone()
        {
            self.draft = typed.as_ref().into();
            self.caret = caret;
            let typed = Typed::new(typed.to_string());
            app::apply(Action::WriteAt(chat, typed, caret), cx);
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
        let words = Words(state.language);
        let name = match view.composer.blocked {
            Some(Blocked::ReadOnly) => words.get(Text::OnlyWatches).to_owned(),
            _ => words.about(Text::MessageTo, agent.unwrap_or("Agent")),
        };
        let chat = shown.map(|chat| chat.key.clone());
        let draft = view.composer.draft.clone();
        let caret = view.composer.caret;
        let is_timed = view.working_since.is_some();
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
                let end = caret.unwrap_or(input.value().len());
                input.set_selected_range(end..end, cx);
            });
        }
        let has_attached = self
            .writing(desktop.read(cx).state())
            .is_some_and(|writing| !writing.attaching.items.is_empty());
        if is_other_chat || !has_attached {
            self.shows_all_attached = false;
        }
        keep_pictures(&desktop, cx);
        self.ask_about_quota(&desktop, window, cx);
        self.color(&desktop, cx);
        let menu = self.writing(desktop.read(cx).state());
        let menu = menu.and_then(|writing| writing.slash_menu.as_ref());
        if let Some(place) = menu.and_then(SlashMenu::place) {
            self.commands.scroll_to_item(place);
        }
        self.leave_room(window, cx);
        let front = self.desktop.read(cx).state().viewer_in_front();
        if (front == self.viewer) != self.was_in_front {
            self.typed(self.input.clone(), window, cx);
        }
        self.ticks.follow(is_timed, cx);
        cx.notify();
    }

    fn ask_about_quota(
        &mut self,
        desktop: &Entity<Desktop>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = desktop.read(cx).state();
        let quota = state.view(&self.viewer);
        let quota = quota.and_then(|view| view.quota_to_use.clone());
        let words = Words(state.language);
        let was_asked = std::mem::replace(&mut self.asked_about_quota, quota.is_some());
        if let (Some(quota), Some(chat), false) = (quota, self.chat.clone(), was_asked) {
            ask_about_quota(&quota, self.viewer.clone(), chat, &words, window, cx);
        }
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

    fn color(&mut self, desktop: &Entity<Desktop>, cx: &mut Context<Self>) {
        let composer = self.writing(desktop.read(cx).state());
        let color = HighlightStyle::color(theme::color(Token::AccentText, cx));
        let named = composer
            .into_iter()
            .flat_map(|composer| composer.commands.clone());
        let named = named
            .map(|range| TextDecoration::new(range, color))
            .collect();
        self.input
            .update(cx, |input, cx| input.set_decorations(named, cx));
    }

    fn has_menu(&self, cx: &App) -> bool {
        let writing = self.writing(self.desktop.read(cx).state());
        writing.is_some_and(|writing| writing.slash_menu.is_some())
    }

    fn has_choices(&self, cx: &App) -> bool {
        let menu = self.writing(self.desktop.read(cx).state());
        let menu = menu.and_then(|writing| writing.slash_menu.as_ref());
        menu.is_some_and(|menu| menu.highlighted().is_some())
    }

    fn act_on_menu(&self, act: SlashAct, cx: &mut Context<Self>) {
        if self.has_menu(cx)
            && let Some(chat) = self.chat.clone()
        {
            app::apply(Action::OnSlashMenu(chat, act), cx);
        }
    }

    fn has_suggestion(&self, cx: &App) -> bool {
        let writing = self.writing(self.desktop.read(cx).state());
        writing.is_some_and(|writing| writing.suggestion.is_some())
    }

    fn take_suggestion(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chat) = self.chat.clone() {
            app::apply(Action::TakeSuggestion(chat), cx);
        }
        self.focus(window, cx);
    }

    fn enter(&mut self, cx: &mut Context<Self>) {
        if self.has_choices(cx) && !self.input.read(cx).is_composing() {
            self.act_on_menu(SlashAct::Choose, cx);
        } else {
            self.send(cx);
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

    fn argument_hint(&self, cx: &App) -> Option<AnyElement> {
        let composer = self.writing(self.desktop.read(cx).state())?;
        let hint = composer.argument_hint.clone()?;
        let input = self.input.read(cx);
        let (caret, line) = input.cursor_layout()?;
        let field = input.input_bounds().origin;
        let hint = labelled("argument-hint", Role::Label, hint.clone().into())
            .absolute()
            .left(caret.origin.x - field.x + layout::TIGHT_GAP + layout::BARELY)
            .top(caret.origin.y - field.y)
            .line_height(line)
            .text_color(cx.theme().muted_foreground)
            .child(hint);
        Some(hint.into_any_element())
    }

    fn at_the_moment(&self, words: &Words, cx: &App) -> Option<AnyElement> {
        let state = self.desktop.read(cx).state();
        let view = state.view(&self.viewer)?;
        let composer = &view.composer;
        let chat = state.chat_in(&self.viewer);
        let is_working = chat.is_some_and(|chat| chat.status == ChatStatus::Working);
        let is_elsewhere = chat.is_some_and(|chat| !chat.abilities.has_tab);
        let has_field = chat.is_none_or(|chat| chat.abilities.writes());
        let stopping = match composer.stopping {
            Stopping::Ready => None,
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
                Stopping::Asking
                    | Stopping::Told(StopTold::Stopped { .. } | StopTold::StoppedElsewhere(_))
            );
        if !is_working && stopping.is_none() {
            return None;
        }
        let stopping = stopping.map(|text| {
            let card = chat
                .filter(|_| is_elsewhere)
                .and_then(|_| stopping_card(composer, words, cx));
            card.unwrap_or_else(|| {
                labelled("stopping", Role::Status, text.clone().into())
                    .min_w_0()
                    .text_color(cx.theme().muted_foreground)
                    .child(text)
                    .into_any_element()
            })
        });
        let line = h_flex()
            .w_full()
            .min_w_0()
            .flex_wrap()
            .gap(layout::GAP)
            .when(is_working, |line| {
                let told = chat.and_then(|chat| chat.background);
                let agents = told.map(|told| told.agents);
                let agents = agents.unwrap_or(view.background.running() as u64);
                let doing = chat.and_then(|chat| chat.doing_now.as_ref());
                let doing = doing.map(|doing| doing.told(words.0));
                line.child(at_work(agents, doing, view.working_since, words, cx))
            })
            .children(stopping)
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
        let may_discuss = !view.composer.attaching.is_uploading;
        Some(match is_whole {
            true => note_view::whole(note, &chat.key, may_discuss, words, cx),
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
        let stop = stops(chat, words);
        let is_asking = composer.stopping == Stopping::Asking
            || composer.force_quit == Some(ForceQuit::UnderWay);
        let square = stop_square(cx).when(is_asking, |square| square.opacity(layout::DIMMED));
        let button = round("stop", theme::round_fill(!is_asking, cx), Token::Ink, cx)
            .accessibility_label(words.get(Text::Stop))
            .tooltip(words.get(Text::Stop))
            .disabled(is_asking)
            .child(square)
            .on_click(move |_, window, cx| stop(window, cx));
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

pub fn stops(chat: &Chat, words: &Words) -> impl Fn(&mut Window, &mut App) + 'static {
    let question = chat.stopping_may_end_more().then(|| {
        let agent = chat.agent.as_deref().unwrap_or("Agent");
        let title = words.about(Text::AskToStopAgent, agent);
        let told = match chat.background {
            Some(work) => words
                .about(Text::StoppingEndsThese, chat.source_name())
                .replace("{work}", &words.work_elsewhere(work)),
            None => words.about(Text::StoppingEndsMore, chat.source_name()),
        };
        Question::new(title, told, words.get(Text::Stop))
            .or(words.get(Text::Cancel))
            .destructive()
    });
    let key = chat.key.clone();
    move |window, cx| {
        let key = key.clone();
        match question.clone() {
            Some(question) => question.ask(window, cx, move |_, cx| {
                app::apply_later(Action::Stop(key.clone()), cx);
            }),
            None => app::apply_later(Action::Stop(key), cx),
        }
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let Some(writing) = self.writing(state) else {
            return v_flex();
        };
        let blocked = writing.blocked;
        let is_for_host = writing.runs_on_host;
        let shown = state.chat_in(&self.viewer);
        let has_field = shown.is_none_or(|chat| chat.abilities.writes());
        let has_tab = shown.is_none_or(|chat| chat.abilities.has_tab);
        let source = shown.map_or("", |chat| chat.source_name());
        let group = shown.and_then(Chat::posts_to).map(str::to_owned);
        let group = group.filter(|_| blocked.is_none());
        let members = shown.and_then(|chat| chat.group_members);
        let input = self.input.read(cx);
        let (is_empty, is_composing) = (input.value().is_empty(), input.is_composing());
        let viewer = &self.viewer;
        let attaching = &writing.attaching;
        let has_words = !input.value().trim().is_empty();
        let is_uploading = attaching.is_uploading;
        let has_failed = attaching.trouble.is_some();
        let has_attached = !attaching.items.is_empty();
        let has_to_wait = writing.queues() && has_attached;
        let tells_attachments_wait =
            has_to_wait && !has_failed && writing.cannot_queue == Some(CannotQueue::HasAttachments);
        let is_ready = !is_composing && writing.can_send(has_words);
        let can_write = writing.can_write();
        let room = input.input_bounds().size.width;
        let can_paste = writing.can_attach();
        let chat = self.chat.clone();
        let pasted_name = words.get(Text::PastedImage);
        let mut context = KeyContext::default();
        context.add("Composer");
        if is_empty {
            context.add("empty");
        }
        if is_composing {
            context.add("composing");
        }
        let width = window.viewport_size().width.as_f32();
        let is_narrow = Columns::for_width(width) == Columns::One;
        let controls = h_flex()
            .w_full()
            .min_w_0()
            .gap(layout::TIGHT_GAP)
            .children(has_tab.then(|| attach_button(state, viewer, &words, cx)))
            .children(agent_settings_bar(state, viewer, is_narrow, &words, cx))
            .child(div().flex_1())
            .child(
                h_flex()
                    .flex_none()
                    .gap(layout::GAP)
                    .children(self.stop_button(&words, cx))
                    .child(self.send_button(is_ready, &words, cx)),
            );
        let field = v_flex()
            .w_full()
            .gap(layout::TIGHT_GAP)
            .p(layout::COMPOSER_INSET)
            .rounded(habits(cx).composer_radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .children(attached(
                state,
                viewer,
                room,
                self.shows_all_attached,
                cx.listener(|this, _, _, cx| {
                    this.shows_all_attached = true;
                    cx.notify();
                }),
                &words,
                cx,
            ))
            .children(quote(state, viewer, &words, cx))
            .child(
                div()
                    .relative()
                    .w_full()
                    .px(layout::TIGHT_GAP)
                    .when(is_for_host, |field| {
                        field.font_family(cx.theme().mono_font_family.clone())
                    })
                    .children(self.argument_hint(cx))
                    .child(
                        Textarea::new(&self.input)
                            .appearance(false)
                            .bordered(false)
                            .readonly(!can_write || is_uploading)
                            .on_paste(move |item, _, cx| {
                                can_paste && paste(item, chat.as_ref(), pasted_name, cx)
                            })
                            .aria_label(self.name.clone()),
                    ),
            )
            .child(controls);
        v_flex()
            .key_context(context)
            .on_action(cx.listener(Self::new_line))
            .on_action(|_: &KeepComposing, _, _| {})
            .on_action(|_: &Enter, _, _| {})
            .on_action(cx.listener(|this, _: &NextField, window, cx| {
                if this.has_choices(cx) {
                    this.act_on_menu(SlashAct::Choose, cx);
                } else if this.has_suggestion(cx) && !this.input.read(cx).is_composing() {
                    this.take_suggestion(window, cx);
                } else {
                    window.focus_next(cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                if this.has_choices(cx) {
                    cx.stop_propagation();
                    this.act_on_menu(SlashAct::Up, cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                if this.has_choices(cx) {
                    cx.stop_propagation();
                    this.act_on_menu(SlashAct::Down, cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                if this.has_menu(cx) {
                    cx.stop_propagation();
                    this.act_on_menu(SlashAct::Close, cx);
                }
            }))
            .on_action(|_: &PreviousField, window, cx| window.focus_prev(cx))
            .w_full()
            .gap(layout::GAP)
            .children(told_without_the_panel(
                state,
                &self.viewer,
                &words,
                window,
                cx,
            ))
            .children(self.at_the_moment(&words, cx))
            .children(force_quit(state, &self.viewer, &words, cx))
            .children(self.note(&words, window, cx))
            .children(writing.refused.map(|why| {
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
            .children(runs_on_host(state, viewer, &words, cx))
            .children(what_went_wrong(state, viewer, &words, cx))
            .children(suggestion(
                writing.suggestion.as_deref().filter(|_| has_field),
                cx.listener(|this, _, window, cx| this.take_suggestion(window, cx)),
                &words,
                cx,
            ))
            .children(has_field.then(|| {
                div().relative().w_full().child(field).children(slash_menu(
                    state,
                    viewer,
                    &words,
                    &self.commands,
                    cx,
                ))
            }))
            .children(group.map(|name| {
                let text = match members {
                    Some(count) => words
                        .one_or_more(Text::GroupOfOneSeesThis, Text::GroupOfManySeesThis, count)
                        .replace("{name}", &name),
                    None => words.about(Text::GroupSeesThis, &name),
                };
                let text = SharedString::from(text);
                labelled("group-note", Role::Status, text.clone())
                    .w_full()
                    .text_center()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(cx.theme().muted_foreground)
                    .child(text)
            }))
            .children(agent_settings_note(state, viewer, &words, cx))
            .children(upload_note(state, viewer, &words, cx))
            .children(cannot_wait(state, viewer, &words, cx))
            .children(blocked.filter(|_| !tells_attachments_wait).map(|blocked| {
                let host = state.chat_in(viewer).map(|chat| chat.key.host());
                let host = host.and_then(|id| state.hosts.iter().find(|host| host.id == *id));
                let name = match blocked {
                    Blocked::NotOffered | Blocked::Source(_) => source,
                    _ => host.map_or("", |host| &host.name),
                };
                let why = match has_to_wait {
                    true => Text::AttachmentsWait,
                    false => why(blocked),
                };
                let text = SharedString::from(words.about(why, name));
                labelled("composer-note", Role::Status, text.clone())
                    .w_full()
                    .text_center()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(cx.theme().muted_foreground)
                    .child(text)
            }))
    }
}

pub fn round(id: &'static str, fill: Token, ink: Token, cx: &App) -> Button {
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
        .bg(fill)
}

fn why(blocked: Blocked) -> Text {
    match blocked {
        Blocked::ChatClosed => Text::ChatClosed,
        Blocked::ReadOnly => Text::PairAgainToSend,
        Blocked::HostTooOld => Text::UpdateToSend,
        Blocked::Herdr => Text::HerdrToSend,
        Blocked::Offline => Text::OfflineMessagesWait,
        Blocked::NotOffered => Text::NotOfferedToSend,
        Blocked::Source(SourceTrouble::NotRunning) => Text::SourceToSend,
        Blocked::Source(SourceTrouble::ReconnectRequired) => Text::PairSourceToSend,
        Blocked::Source(SourceTrouble::UnsupportedVersion) => Text::UpdateSourceToSend,
        Blocked::Source(SourceTrouble::Unknown) => Text::SourceUnclearToSend,
    }
}

fn stopping_card(composer: &Writing, words: &Words, cx: &App) -> Option<AnyElement> {
    let mark = |icon: IconName, color| Icon::new(icon).small().flex_none().text_color(color);
    let (label, mark, title, told) = match composer.stopping {
        Stopping::Asking => {
            let more = composer.stopping_may_end_more;
            let label = match more {
                true => Text::StoppingWithBackground,
                false => Text::Stopping,
            };
            (
                words.get(label).to_owned(),
                mark(
                    IconName::LoaderCircle,
                    theme::color(Token::StatusWorking, cx),
                ),
                Text::Stopping,
                more.then(|| words.get(Text::BackgroundStopsToo).to_owned()),
            )
        }
        Stopping::Told(told @ StopTold::StoppedElsewhere(also)) => (
            told_about_stopping(told, words),
            mark(IconName::Check, theme::color(Token::AccentText, cx)),
            Text::AgentStopped,
            also_stopped(also, words),
        ),
        _ => return None,
    };
    let shown = labelled("stopping-card", Role::Status, label.into())
        .w_full()
        .child(
            card(cx).child(
                h_flex()
                    .items_start()
                    .gap(layout::GAP)
                    .child(mark.mt(layout::TIGHT_GAP))
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(heading(words.get(title), layout::BODY_TEXT))
                            .children(told.map(|told| note(&told, cx))),
                    ),
            ),
        );
    Some(shown.into_any_element())
}

fn also_stopped(also: AlsoStopped, words: &Words) -> Option<String> {
    let told = match also {
        AlsoStopped::NothingElse => return None,
        AlsoStopped::These {
            stopped,
            more_may_run,
        } => {
            let these = words.get(Text::TheseStoppedToo);
            let these = these.replace("{work}", &words.work_elsewhere(stopped));
            let more = more_may_run.then(|| words.get(Text::MoreMayStillRun).to_owned());
            return Some(words.sentences([these].into_iter().chain(more)));
        }
        AlsoStopped::NoneSeen => Text::NoneSeenStopping,
        AlsoStopped::CannotTell => Text::CannotTellWhatStopped,
    };
    Some(words.get(told).to_owned())
}

fn told_about_stopping(told: StopTold, words: &Words) -> String {
    let text = match told {
        StopTold::Stopped { still_running: 0 } => Text::Stopped,
        StopTold::Stopped { still_running: 1 } => Text::StoppedButOne,
        StopTold::Stopped { still_running } => {
            let text = words.get(Text::StoppedButSome);
            return text.replace("{count}", &still_running.to_string());
        }
        StopTold::StoppedElsewhere(also) => {
            let stopped = words.get(Text::Stopped).to_owned();
            let also = also_stopped(also, words);
            return words.sentences([stopped].into_iter().chain(also));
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
