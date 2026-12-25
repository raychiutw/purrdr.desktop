use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Enter, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, FocusHandle, Role, Subscription, Window};
use purrdr_desktop_core::{
    Action, Asked, Desktop, LookElsewhere, RequestCard, RequestKey, RequestNotice, Text, Typed,
};

use crate::approval_card::ApprovalCard;
use crate::parts::{Command, UPDATE, Words, labelled, paragraph};
use crate::question_card::QuestionCard;
use crate::request_frame::{
    Card, Field, Scrolls, Shown, framed, open_terminal, tell, title_row, washed,
};
use crate::{app, layout};

pub struct RequestView {
    desktop: Entity<Desktop>,
    conversation: FocusHandle,
    inside: FocusHandle,
    shown: Option<RequestKey>,
    typing: Option<Typing>,
    scrolls: Scrolls,
}

struct Typing {
    key: RequestKey,
    field: Field,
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
        conversation: FocusHandle,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        Self {
            desktop,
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
        card: Option<&RequestCard>,
        kind: Option<&dyn Card>,
        words: &Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_keyboard = self.inside.contains_focused(window, cx);
        let key = card.map(|card| card.key);
        let is_new = std::mem::replace(&mut self.shown, key) != key;
        if is_new {
            self.scrolls = Scrolls::new(cx);
        }
        let field = key.zip(kind.and_then(Card::field));
        let typing = self.typing.as_ref();
        let typed_in = typing.map(|typing| (typing.key, typing.field));
        if typed_in != field {
            self.typing = field.map(|(key, field)| self.type_in(key, field, words, window, cx));
        }
        if let Some((typing, kind)) = self.typing.as_mut().zip(kind) {
            let written = kind.written(typing.field);
            if typing.text != written {
                typing.text = written.to_owned();
                let text = typing.text.clone();
                typing
                    .input
                    .update(cx, |input, cx| input.set_value(text, window, cx));
            }
        }
        let starts_note = typed_in != field && matches!(field, Some((_, Field::Note(_))));
        if starts_note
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
        &self,
        key: RequestKey,
        field: Field,
        words: &Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Typing {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(words.get(field.hint())));
        let changed = cx.subscribe(&input, move |this, input, event, cx| match event {
            InputEvent::Change => {
                let text = input.read(cx).value().to_string();
                if let Some(typing) = &mut this.typing {
                    typing.text.clone_from(&text);
                }
                tell(key, field.write(Typed::new(text)), cx);
            }
            InputEvent::PressEnter { .. } => {
                this.go_on(key, field, cx);
            }
            _ => {}
        });
        Typing {
            key,
            field,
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

    fn go_on(&self, key: RequestKey, field: Field, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let card = state.request().filter(|card| card.key == key);
        if let Some(act) = card.and_then(|card| card_for(card).on_enter(field)) {
            tell(key, act, cx);
        }
    }
}

impl Render for RequestView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let card = state.request();
        let kind = card.map(card_for);
        self.follow(card, kind.as_deref(), &words, window, cx);
        let notices = state.request_notices().iter();
        let notices = notices.map(|notice| told(*notice, &words, cx));
        let card = card.zip(kind).map(|(card, kind)| {
            let shown = Shown {
                card,
                words: &words,
                scrolls: &self.scrolls,
                input: self.typing.as_ref().map(|typing| &typing.input),
                window,
                cx,
            };
            framed(&*kind, &shown)
        });
        let elsewhere = state.look_elsewhere().filter(|_| card.is_none());
        let elsewhere = elsewhere.map(|look| look_there(look, &words, cx));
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
    }
}

fn card_for(card: &RequestCard) -> Box<dyn Card + '_> {
    match &card.asked {
        Asked::Approval(asked) => Box::new(ApprovalCard { card, asked }),
        Asked::Questions(asked) => Box::new(QuestionCard { card, asked }),
        Asked::Unknown => Box::new(UnknownCard),
    }
}

fn told(notice: RequestNotice, words: &Words, cx: &App) -> Div {
    let text = words.get(match notice {
        RequestNotice::AnsweredElsewhere => Text::AnsweredElsewhere,
        RequestNotice::TextNotDelivered => Text::NoteNotDelivered,
        RequestNotice::TooLate => Text::AnswerTooLate,
        RequestNotice::Gone => Text::RequestGone,
        RequestNotice::Unconfirmed => Text::AnswerUnconfirmed,
        RequestNotice::ScreenChanged => Text::ScreenChanged,
    });
    v_flex()
        .w_full()
        .max_w(layout::REQUEST_WIDTH)
        .gap(layout::GAP)
        .p(layout::WIDE_GAP)
        .rounded(layout::CARD_RADIUS)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
        .child(
            labelled("request-notice", Role::Status, text.into())
                .w_full()
                .child(text),
        )
        .child(
            h_flex()
                .justify_end()
                .gap(layout::GAP)
                .when(notice.needs_a_look(), |this| {
                    this.child(open_terminal(words))
                })
                .child(
                    Button::new("dismiss-request-notice")
                        .outline()
                        .label(words.get(Text::GotIt))
                        .on_click(|_, _, cx| {
                            app::apply_later(Action::DismissRequestNotices, cx);
                        }),
                ),
        )
}

fn look_there(look: LookElsewhere, words: &Words, cx: &App) -> Div {
    let text = match look {
        LookElsewhere::Terminal => Text::WaitingInTerminal,
        LookElsewhere::UpdateHost => Text::UpdateToAnswer,
    };
    washed(cx)
        .child(title_row(words.get(Text::NeedsYouHere), None, cx))
        .child(paragraph(words.get(text)))
        .when(look == LookElsewhere::UpdateHost, |this| {
            this.child(Command::new("request-update-command", UPDATE, words))
        })
        .child(open_terminal(words))
}
