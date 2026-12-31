use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Enter, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Entity, FocusHandle, Role, SharedString, Subscription, Window, div,
};
use purrdr_desktop_core::{
    Asked, Desktop, LookElsewhere, RequestKey, RequestNotice, Text, Typed, ViewAct, Viewer,
};

use crate::controls::ButtonLook as _;
use crate::parts::{Command, UPDATE, Words, labelled, paragraph};
use crate::request_frame::{
    Card, Field, Scrolls, Shown, Source, framed, open_terminal, tell, title_row, washed,
};
use crate::system::habits;
use crate::{app, layout};

pub struct RequestView {
    desktop: Entity<Desktop>,
    viewer: Viewer,
    conversation: FocusHandle,
    inside: FocusHandle,
    shown: Option<RequestKey>,
    typing: Option<Typing>,
    scrolls: Scrolls,
}

type Place = (RequestKey, &'static str, usize);

struct Typing {
    place: Place,
    input: Entity<InputState>,
    text: String,
    _changed: Subscription,
}

struct UnknownCard;

impl Card for UnknownCard {
    fn title(&self) -> Text {
        Text::NeedsYouHere
    }

    fn needs_a_look(&self) -> bool {
        true
    }
}

impl RequestView {
    pub fn new(
        desktop: Entity<Desktop>,
        viewer: Viewer,
        conversation: FocusHandle,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        Self {
            desktop,
            viewer,
            conversation,
            inside: cx.focus_handle(),
            shown: None,
            typing: None,
            scrolls: Scrolls::new(cx),
        }
    }

    pub fn input(&self) -> Option<Entity<InputState>> {
        self.typing.as_ref().map(|typing| typing.input.clone())
    }

    fn follow(
        &mut self,
        key: Option<RequestKey>,
        field: Option<&Field>,
        words: &Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_keyboard = self.inside.contains_focused(window, cx);
        let is_new = std::mem::replace(&mut self.shown, key) != key;
        if is_new {
            self.scrolls = Scrolls::new(cx);
        }
        let typed_in = self.typing.as_ref().map(|typing| typing.place);
        let place = key.zip(field).map(|(key, field)| place(key, field));
        if typed_in != place {
            let typing = key.zip(field);
            self.typing = typing.map(|(key, field)| Self::type_in(key, field, words, window, cx));
        }
        if let Some((typing, field)) = self.typing.as_mut().zip(field)
            && typing.text != field.text
        {
            typing.text = field.text.to_owned();
            let text = typing.text.clone();
            typing
                .input
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
        let takes_focus = typed_in != place && field.is_some_and(|field| field.takes_focus);
        if takes_focus
            && !is_new
            && let Some(typing) = &self.typing
        {
            let input = typing.input.clone();
            window.defer(cx, move |window, cx| {
                input.update(cx, |input, cx| input.focus(window, cx));
            });
        } else if had_keyboard && (is_new || typed_in.is_some() && field.is_none()) {
            let conversation = self.conversation.clone();
            window.defer(cx, move |window, cx| conversation.focus(window, cx));
        }
    }

    fn type_in(
        key: RequestKey,
        field: &Field,
        words: &Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Typing {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(words.get(field.hint)));
        let (place, number, write) = (place(key, field), field.place, field.write);
        let changed = cx.subscribe(&input, move |this, input, event, cx| match event {
            InputEvent::Change => {
                let text = input.read(cx).value().to_string();
                if let Some(typing) = &mut this.typing {
                    typing.text.clone_from(&text);
                }
                tell(key, write(number, Typed::new(text)), cx);
            }
            InputEvent::PressEnter { .. } => {
                this.go_on(place, cx);
            }
            _ => {}
        });
        Typing {
            place,
            input,
            text: String::new(),
            _changed: changed,
        }
    }

    fn leave_enter_to_ime(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        let input = self.typing.as_ref().map(|typing| typing.input.read(cx));
        if input.is_some_and(InputState::is_composing) {
            cx.stop_propagation();
        }
    }

    fn go_on(&self, typed_in: Place, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let view = state.view(&self.viewer);
        let Some(card) = view.and_then(|view| view.request.as_ref()) else {
            return;
        };
        let field = card_for(&card.asked).field(card);
        let field = field.filter(|field| place(card.key, field) == typed_in);
        if let Some(act) = field.and_then(|field| field.on_enter) {
            tell(card.key, act, cx);
        }
    }
}

impl Render for RequestView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let Some(view) = state.view(&self.viewer) else {
            return div().into_any_element();
        };
        let card = view.request.as_ref();
        let source = Source::of(state.chat_in(&self.viewer));
        let kind = card.map(|card| card_for(&card.asked));
        let field = card.zip(kind).and_then(|(card, kind)| kind.field(card));
        let key = card.map(|card| card.key);
        self.follow(key, field.as_ref(), &words, window, cx);
        let notices = view.request_notices.iter().enumerate();
        let notices = notices.map(|(index, notice)| {
            told(*notice, source, &self.viewer, &words, cx).id(("notice", index))
        });
        let card = card.zip(kind).map(|(card, kind)| {
            let input = self.typing.as_ref().map(|typing| &typing.input);
            let chat = state.chat_in(&self.viewer);
            let shown = Shown {
                card,
                words: &words,
                viewer: &self.viewer,
                host: chat.map_or("", |chat| chat.host.as_str()),
                source,
                scrolls: &self.scrolls,
                field: field.as_ref().zip(input),
                window,
                cx,
            };
            framed(kind, &shown)
        });
        let elsewhere = view.look_elsewhere.filter(|_| card.is_none());
        let elsewhere = elsewhere.map(|look| look_there(look, source, &self.viewer, &words, cx));
        let is_empty = card.is_none() && elsewhere.is_none() && notices.len() == 0;
        let shown = v_flex()
            .id("request")
            .flex_initial()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scrolls.whole)
            .w_full()
            .max_w(layout::CONVERSATION_WIDTH + layout::PAGE_INSET * 2.)
            .mx_auto()
            .px(layout::PAGE_INSET)
            .gap(layout::GAP)
            .when(!is_empty, |this| this.pt(layout::GAP))
            .children(notices)
            .children(card)
            .children(elsewhere);
        v_flex()
            .relative()
            .track_focus(&self.inside)
            .capture_action(cx.listener(Self::leave_enter_to_ime))
            .flex_initial()
            .min_h_0()
            .w_full()
            .child(shown)
            .vertical_scrollbar(&self.scrolls.whole)
            .into_any_element()
    }
}

fn card_for(asked: &Asked) -> &dyn Card {
    match asked {
        Asked::Approval(asked) => &**asked,
        Asked::Questions(asked) => &**asked,
        Asked::Unknown => &UnknownCard,
    }
}

fn place(key: RequestKey, field: &Field) -> Place {
    (key, field.name, field.place)
}

fn told(notice: RequestNotice, source: Source, viewer: &Viewer, words: &Words, cx: &App) -> Div {
    let text = match notice {
        RequestNotice::TooLate if source.is_elsewhere => Text::TooLateInSource,
        RequestNotice::Unconfirmed if source.is_elsewhere => Text::UnconfirmedInSource,
        RequestNotice::HandedOver => Text::AnswerHandedOver,
        RequestNotice::AnsweredElsewhere => Text::AnsweredElsewhere,
        RequestNotice::TextNotDelivered => Text::NoteNotDelivered,
        RequestNotice::TooLate => Text::AnswerTooLate,
        RequestNotice::Gone => Text::RequestGone,
        RequestNotice::Unconfirmed => Text::AnswerUnconfirmed,
        RequestNotice::ScreenChanged => Text::ScreenChanged,
    };
    let text = SharedString::from(words.about(text, source.name));
    let dismissed = viewer.clone();
    v_flex()
        .w_full()
        .max_w(layout::REQUEST_WIDTH)
        .gap(layout::GAP)
        .p(layout::WIDE_GAP)
        .rounded(habits(cx).card_radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
        .child(
            labelled("request-notice", Role::Status, text.clone())
                .w_full()
                .child(text),
        )
        .child(
            h_flex()
                .justify_end()
                .gap(layout::GAP)
                .when(notice.needs_a_look() && source.has_terminal, |this| {
                    this.child(open_terminal(viewer, words, cx))
                })
                .child(
                    Button::new("dismiss-request-notice")
                        .plain(cx)
                        .label(words.get(Text::GotIt))
                        .on_click(move |_, _, cx| {
                            app::act_later(&dismissed, ViewAct::DismissRequestNotices, cx);
                        }),
                ),
        )
}

fn look_there(
    look: LookElsewhere,
    source: Source,
    viewer: &Viewer,
    words: &Words,
    cx: &App,
) -> Div {
    let text = match look {
        LookElsewhere::Terminal => Text::WaitingInTerminal,
        LookElsewhere::UpdateHost => Text::UpdateToAnswer,
        LookElsewhere::Source => Text::WaitingInSource,
    };
    washed(cx)
        .child(title_row(words.get(Text::NeedsYouHere), None, cx))
        .child(paragraph(&words.about(text, source.name)))
        .when(look == LookElsewhere::UpdateHost, |this| {
            this.child(Command::new("request-update-command", UPDATE, words))
        })
        .when(source.has_terminal, |this| {
            this.child(open_terminal(viewer, words, cx))
        })
}
