use std::sync::Arc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FocusHandle, FontWeight, Role,
    ScrollHandle, SharedString, Window, div,
};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{
    Action, Barrier, Desktop, NewChat, NewChatAct, SessionAct, SessionChoice, SessionPicker,
    SessionsStage, State, Step, Text, Token, Typed, told_time,
};

use crate::controls::{ButtonLook as _, capsule};
use crate::host_status;
use crate::keys::{ResumeSession, SessionDown, SessionUp};
use crate::parts::{Command, UPDATE, Words, card, heading, note, small_note};
use crate::system::habits;
use crate::{app, layout, theme};

pub const CONTEXT: &str = "Sessions";

pub struct SessionView {
    desktop: Entity<Desktop>,
    search: Entity<InputState>,
    hint: &'static str,
    typed: Arc<str>,
    list: FocusHandle,
    scroll: ScrollHandle,
    selected: Option<String>,
}

impl SessionView {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).clean_on_escape());
        cx.subscribe_in(
            &search,
            window,
            |this, search, event, window, cx| match event {
                InputEvent::Change => {
                    let typed = search.read(cx).value();
                    if *typed != *this.typed {
                        this.typed = typed.as_ref().into();
                        tell(SessionAct::Search(Typed::new(typed.to_string())), cx);
                    }
                }
                InputEvent::PressEnter { .. } => this.list.focus(window, cx),
                _ => {}
            },
        )
        .detach();
        cx.observe_in(&desktop, window, Self::changed).detach();
        let list = cx.focus_handle().tab_stop(true);
        cx.on_focus(&list, window, |_, _, cx| cx.notify()).detach();
        cx.on_blur(&list, window, |_, _, cx| cx.notify()).detach();
        cx.observe_window_activation(window, |_, _, cx| cx.notify())
            .detach();
        let mut this = Self {
            desktop: desktop.clone(),
            search,
            hint: "",
            typed: Arc::default(),
            list,
            scroll: ScrollHandle::new(),
            selected: None,
        };
        this.changed(desktop, window, cx);
        this
    }

    fn changed(&mut self, desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) {
        let state = desktop.read(cx).state();
        let hint = Words(state.language).get(Text::SearchSessions);
        let sessions = state.new_chat().and_then(|it| it.sessions.as_ref());
        let typed = sessions.map_or_else(Arc::default, |shown| shown.search.clone());
        let selected = sessions.and_then(|shown| shown.selected.clone());
        let place = sessions.and_then(|shown| {
            let mut listed = shown.sessions().iter();
            listed.position(|session| Some(&session.id) == selected.as_ref())
        });
        if std::mem::replace(&mut self.selected, selected.clone()) != selected
            && let Some(place) = place
        {
            self.scroll.scroll_to_item(place);
        }
        if std::mem::replace(&mut self.hint, hint) != hint {
            self.search
                .update(cx, |search, cx| search.set_placeholder(hint, window, cx));
        }
        if typed != self.typed {
            self.typed = typed.clone();
            self.search.update(cx, |search, cx| {
                search.set_value(SharedString::from(typed), window, cx);
            });
        }
        cx.notify();
    }

    fn search(&self, can_edit: bool, words: &Words, cx: &App) -> impl IntoElement + use<> {
        let quiet = theme::color(Token::InkPlaceholder, cx);
        let search = Input::new(&self.search)
            .id("search-sessions")
            .aria_label(words.get(Text::SearchSessions))
            .disabled(!can_edit)
            .cleanable(true)
            .prefix(Icon::new(IconName::Search).text_color(quiet));
        match habits(cx).mac_look {
            true => capsule(search, cx).h(layout::SEARCH_HEIGHT),
            false => search,
        }
    }

    fn row(
        &self,
        session: &SessionChoice,
        now: &ZonedDateTime,
        words: &Words,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let is_selected = self.selected.as_ref() == Some(&session.id);
        let is_in_front = window.is_window_active() && self.list.is_focused(window);
        let (fill, text, quiet) = match (is_selected, is_in_front) {
            (true, true) => {
                let text = theme::color(Token::OnFill, cx);
                (Some(theme::color(Token::SelectedFill, cx)), text, text)
            }
            (is_selected, _) => (
                is_selected.then(|| theme::color(Token::SurfaceSelected, cx)),
                cx.theme().foreground,
                cx.theme().muted_foreground,
            ),
        };
        let title = session.title.as_deref();
        let title = title.unwrap_or(words.get(Text::UntitledSession)).to_owned();
        let place = [Some(session.agent.as_str()), session.folder.as_deref()];
        let place = place.into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let time = session.last_active.map(|at| told_time(at, now, words.0));
        let time = time.unwrap_or_default();
        let label = [title.as_str(), &place, &time].into_iter();
        let label = label.filter(|part| !part.is_empty()).collect::<Vec<_>>();
        let id = session.id.clone();
        h_flex()
            .id(ElementId::Name(id.clone().into()))
            .role(Role::ListBoxOption)
            .aria_label(label.join(", "))
            .aria_selected(is_selected)
            .test_support()
            .flex_none()
            .h(layout::SESSION_ROW_HEIGHT)
            .px(layout::CHAT_ROW_INSET)
            .gap(layout::GAP)
            .rounded(layout::CONTROL_RADIUS)
            .text_color(text)
            .when_some(fill, |row, fill| row.bg(fill))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .when(is_selected, |title| title.font_weight(FontWeight::SEMIBOLD))
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(layout::SMALL_TEXT)
                            .text_color(quiet)
                            .child(place),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(quiet)
                    .child(time),
            )
            .on_click(move |event: &ClickEvent, _, cx| {
                tell(SessionAct::Select(id.clone()), cx);
                if event.click_count() > 1 {
                    app::apply_later(Action::OnNewChat(NewChatAct::Start), cx);
                }
            })
            .into_any_element()
    }

    fn list(
        &self,
        sessions: &[SessionChoice],
        words: &Words,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let now = ZonedDateTime::now();
        let rows = sessions.iter();
        let rows = rows.map(|session| self.row(session, &now, words, window, cx));
        card(cx)
            .p(layout::COMPOSER_INSET)
            .id("sessions")
            .role(Role::ListBox)
            .aria_label(words.get(Text::OldSessions))
            .test_support()
            .track_focus(&self.list)
            .key_context(CONTEXT)
            .on_action(|_: &SessionUp, _, cx| tell(SessionAct::Step(Step::Previous), cx))
            .on_action(|_: &SessionDown, _, cx| tell(SessionAct::Step(Step::Next), cx))
            .on_action(|_: &ResumeSession, _, cx| {
                app::apply_later(Action::OnNewChat(NewChatAct::Start), cx);
            })
            .track_scroll(&self.scroll)
            .max_h(layout::SESSIONS_HEIGHT)
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .children(rows)
    }

    fn picker(
        &self,
        state: &State,
        new_chat: &NewChat,
        picker: &SessionPicker,
        words: &Words,
        window: &Window,
        cx: &App,
    ) -> Div {
        let host = new_chat.host_name();
        let whole = v_flex().w_full().gap(layout::WIDE_GAP);
        match (new_chat.barrier, &picker.stage) {
            (Some(Barrier::ReadOnly), _) => {
                return whole.child(
                    middle()
                        .child(
                            Icon::new(MoreIcons::Lock)
                                .large()
                                .text_color(cx.theme().muted_foreground),
                        )
                        .child(heading(
                            &words.about(Text::SessionsOnlyWatching, host),
                            layout::BODY_TEXT,
                        ))
                        .child(note(&words.about(Text::PairAgainToResume, host), cx)),
                );
            }
            (Some(Barrier::HostTooOld), _) | (None, SessionsStage::HostTooOld) => {
                return whole.child(
                    middle()
                        .child(heading(words.get(Text::UpdateToResume), layout::BODY_TEXT))
                        .child(note(&words.about(Text::RunOnNamedHost, host), cx))
                        .child(Command::new("update-to-resume", UPDATE, words)),
                );
            }
            _ => {}
        }
        let search = self.search(new_chat.can_edit(), words, cx);
        let whole = whole.child(search);
        let offline = (new_chat.barrier == Some(Barrier::Offline)).then(|| {
            let mut hosts = state.hosts.iter();
            let host = hosts.find(|kept| kept.id == new_chat.host);
            host.map_or(Text::SessionsUnreadableTold, |host| {
                host_status::told(host).help
            })
        });
        if let Some(why) = offline {
            return whole.child(unreadable(why, words, cx));
        }
        match &picker.stage {
            SessionsStage::Shown(sessions) => {
                let lacks_folder = picker.chosen().is_some_and(|it| it.folder.is_none());
                whole
                    .child(self.list(sessions, words, window, cx))
                    .child(small_note(words.get(Text::OnlyRecentSessions), cx))
                    .children(picker.some_may_be_open.then(|| may_be_open(words, cx)))
                    .children(lacks_folder.then(|| note(words.get(Text::SessionFolderUnknown), cx)))
            }
            SessionsStage::Loading | SessionsStage::HostTooOld => whole.child(
                middle().child(
                    h_flex()
                        .gap(layout::GAP)
                        .child(Spinner::new().small())
                        .child(note(words.get(Text::LoadingSessions), cx)),
                ),
            ),
            SessionsStage::NoneOnHost => whole.child(
                middle()
                    .child(heading(words.get(Text::NoSessions), layout::BODY_TEXT))
                    .child(note(words.get(Text::NoSessionsTold), cx)),
            ),
            SessionsStage::NothingFound => {
                let found = words.about(Text::NoSessionsFound, picker.search.trim());
                whole.child(
                    middle()
                        .child(heading(&found, layout::BODY_TEXT))
                        .child(note(words.get(Text::NoSessionsFoundTold), cx)),
                )
            }
            SessionsStage::Unreadable => {
                whole.child(unreadable(Text::SessionsUnreadableTold, words, cx))
            }
        }
    }
}

impl Render for SessionView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let new_chat = state.new_chat();
        let picker = new_chat.and_then(|it| Some((it, it.sessions.as_ref()?)));
        let picker = picker.map(|(it, picker)| self.picker(state, it, picker, &words, window, cx));
        div().w_full().children(picker)
    }
}

fn tell(act: SessionAct, cx: &mut App) {
    app::apply_later(Action::OnNewChat(NewChatAct::OnSessions(act)), cx);
}

fn look_again(id: &'static str, text: Text, words: &Words, cx: &App) -> Button {
    Button::new(id)
        .plain(cx)
        .label(words.get(text))
        .on_click(|_, _, cx| app::apply_later(Action::OnNewChat(NewChatAct::LookAgain), cx))
}

fn middle() -> Div {
    v_flex()
        .w_full()
        .min_h(layout::SESSIONS_HEIGHT)
        .items_center()
        .justify_center()
        .text_center()
        .gap(layout::GAP)
}

fn unreadable(why: Text, words: &Words, cx: &App) -> Div {
    middle()
        .child(
            Icon::new(IconName::TriangleAlert)
                .large()
                .text_color(cx.theme().danger),
        )
        .child(heading(
            words.get(Text::SessionsUnreadable),
            layout::BODY_TEXT,
        ))
        .child(note(words.get(why), cx))
        .child(look_again("read-sessions-again", Text::TryAgain, words, cx))
}

fn may_be_open(words: &Words, cx: &App) -> Div {
    h_flex()
        .w_full()
        .items_start()
        .gap(layout::GAP)
        .child(
            Icon::new(IconName::TriangleAlert)
                .small()
                .flex_none()
                .text_color(theme::color(Token::StatusNeedsYou, cx)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(layout::TIGHT_GAP)
                .child(heading(words.get(Text::SomeMayBeOpen), layout::BODY_TEXT))
                .child(note(words.get(Text::SomeMayBeOpenTold), cx)),
        )
        .child(look_again(
            "read-sessions-again",
            Text::ReadAgain,
            words,
            cx,
        ))
}
