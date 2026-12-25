use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, FontWeight, Role, SharedString, Window};
use purrdr_desktop_core::{
    Hindrance, QuestionAsked, QuestionsAsked, RequestAct, RequestCard, Text, Token,
};

use crate::parts::{Words, labelled, note, text_button, warning};
use crate::request_frame::{Card, Field, Shown, boxed, does, giving_way, id, tell};
use crate::{layout, theme};

pub struct QuestionCard<'a> {
    pub card: &'a RequestCard,
    pub asked: &'a QuestionsAsked,
}

impl Card for QuestionCard<'_> {
    fn title(&self) -> Text {
        Text::HasQuestion
    }

    fn needs_a_look(&self) -> bool {
        self.asked.hid_letters
    }

    fn step(&self, words: &Words) -> Option<String> {
        let count = self.asked.questions.len();
        (count > 1 && !self.is_only_to_read()).then(|| {
            let place = (self.card.draft.question + 1).to_string();
            let step = words.about(Text::QuestionOf, &place);
            step.replace("{count}", &count.to_string())
        })
    }

    fn field(&self) -> Option<Field> {
        let place = self.card.draft.question;
        let question = self.asked.questions.get(place)?;
        let answers = question.takes_text && !self.is_only_to_read();
        answers.then_some(Field::Answer(place))
    }

    fn written(&self, field: Field) -> &str {
        let Field::Answer(question) = field else {
            return "";
        };
        let answer = self.card.draft.answers.get(question);
        answer.map_or("", |answer| &answer.text)
    }

    fn on_enter(&self, field: Field) -> Option<RequestAct> {
        let Field::Answer(question) = field else {
            return None;
        };
        if question + 1 == self.asked.questions.len() {
            let can_send = self.card.can_send_answers();
            can_send.then_some(RequestAct::SendAnswers)
        } else {
            let can_go_on = self.is_answered(question);
            can_go_on.then_some(RequestAct::ShowQuestion(question + 1))
        }
    }

    fn content(&self, on: &Shown) -> Option<Div> {
        let Shown {
            card,
            words,
            scrolls,
            cx,
            ..
        } = *on;
        let asked = self.asked;
        let room = on.height() * layout::REQUEST_SHARE;
        let only_look = self.is_only_to_read();
        let parts = if only_look {
            let questions = asked.questions.iter();
            v_flex()
                .w_full()
                .gap(layout::MESSAGE_GAP)
                .children(questions.map(|question| to_read(question, cx)))
        } else {
            let place = card.draft.question;
            let question = asked.questions.get(place);
            v_flex()
                .w_full()
                .children(question.map(|question| to_answer(on, place, question)))
        };
        let shown = giving_way()
            .gap(layout::GAP)
            .child(scrolls.asked.wrap("request-scroll", parts, room))
            .when(scrolls.asked.overflows(cx), |this| {
                this.child(note(words.get(Text::ScrollToSeeAll), cx))
            })
            .when(asked.hid_letters, |this| {
                this.child(warning(words.get(Text::HidLetters), cx))
            })
            .when(!only_look, |this| {
                let answer = card.draft.answers.get(card.draft.question);
                let text = answer.map(|answer| answer.text.as_str());
                on.with_field(this, "own-answer", Text::OwnAnswer, text)
                    .child(self.steps(on))
            });
        Some(shown)
    }
}

impl QuestionCard<'_> {
    fn is_only_to_read(&self) -> bool {
        self.card.hindrance == Some(Hindrance::OnlyInTerminal)
    }

    fn is_answered(&self, question: usize) -> bool {
        let asked = self.asked.questions.get(question);
        let both = asked.zip(self.card.draft.answers.get(question));
        both.is_some_and(|(asked, answer)| asked.is_answered(answer))
    }

    fn steps(&self, on: &Shown) -> Div {
        let Shown {
            card, words, cx, ..
        } = *on;
        let asked = self.asked;
        let key = card.key;
        let place = card.draft.question;
        let is_last = place + 1 >= asked.questions.len();
        let go_on = if is_last {
            Button::new(id(key, "send"))
                .label(words.get(Text::SendAnswers))
                .disabled(!card.can_send_answers())
                .on_click(does(key, RequestAct::SendAnswers))
        } else {
            Button::new(id(key, "next"))
                .label(words.get(Text::NextQuestion))
                .disabled(!self.is_answered(place))
                .on_click(does(key, RequestAct::ShowQuestion(place + 1)))
        };
        let back = (place > 0).then(|| {
            Button::new(id(key, "previous"))
                .secondary()
                .label(words.get(Text::PreviousQuestion))
                .on_click(does(key, RequestAct::ShowQuestion(place - 1)))
        });
        let discuss = asked.can_discuss.then(|| {
            text_button(id(key, "discuss"), theme::color(Token::AccentText, cx), cx)
                .h(layout::CONTROL_SIZE)
                .label(words.get(Text::DiscussFirst))
                .disabled(!card.can_answer())
                .on_click(does(key, RequestAct::Discuss))
        });
        h_flex()
            .flex_none()
            .w_full()
            .flex_wrap()
            .gap(layout::GAP)
            .children(back)
            .child(go_on.primary())
            .children(discuss)
    }
}

fn to_answer(on: &Shown, place: usize, question: &QuestionAsked) -> Div {
    let Shown {
        card, words, cx, ..
    } = *on;
    let key = card.key;
    let picked = card.draft.answers.get(place).map(|answer| &answer.picked);
    let options = question.options.iter().enumerate().map(|(number, option)| {
        let is_picked = picked.is_some_and(|picked| picked.contains(&number));
        let name = id(key, &format!("option-{place}-{number}"));
        let label = SharedString::from(option.label.clone());
        let more = [&option.description, &option.preview];
        let more = more.into_iter().flatten().map(|text| note(text, cx));
        let more = v_flex()
            .w_full()
            .gap(layout::TIGHT_GAP)
            .children(more)
            .into_any_element();
        let act = RequestAct::Pick {
            question: place,
            option: number,
        };
        let pick = move |_: &bool, _: &mut Window, cx: &mut App| tell(key, act.clone(), cx);
        let row: AnyElement = if question.multiple {
            Checkbox::new(name)
                .label(label)
                .checked(is_picked)
                .disabled(!card.can_write())
                .on_change(pick)
                .child(more)
                .into_any_element()
        } else {
            Radio::new(name)
                .label(label)
                .checked(is_picked)
                .disabled(!card.can_write())
                .on_change(pick)
                .child(more)
                .into_any_element()
        };
        boxed(cx).p(layout::WIDE_GAP).child(row)
    });
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(asked_text(question, cx))
        .when(question.multiple, |this| {
            this.child(note(words.get(Text::PickSeveral), cx))
        })
        .children(options)
}

fn to_read(question: &QuestionAsked, cx: &App) -> Div {
    let options = question.options.iter();
    let options = options.map(|option| note(&format!("• {}", option.label), cx));
    v_flex()
        .w_full()
        .gap(layout::TIGHT_GAP * 2.)
        .child(asked_text(question, cx))
        .children(options)
}

fn asked_text(question: &QuestionAsked, cx: &App) -> Div {
    let title = question.title.as_deref().filter(|title| !title.is_empty());
    let text = SharedString::from(question.text.clone());
    v_flex()
        .w_full()
        .gap(layout::TIGHT_GAP)
        .children(title.map(|title| note(title, cx)))
        .child(
            labelled(text.clone(), Role::Label, text.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .child(text),
        )
}
