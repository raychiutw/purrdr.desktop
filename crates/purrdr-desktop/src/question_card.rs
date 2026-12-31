use gpui_kit::component::button::Button;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, FontWeight, Role, SharedString, Window};
use purrdr_desktop_core::{
    Hindrance, QuestionAsked, QuestionsAsked, RequestAct, RequestCard, Text, Token,
};

use crate::controls::{ButtonLook as _, CheckBox};
use crate::parts::{Words, labelled, note, set_apart, text_button, warning};
use crate::request_frame::{Card, Field, Shown, boxed, does, giving_way, id, tell};
use crate::{layout, theme};

impl Card for QuestionsAsked {
    fn title(&self) -> Text {
        Text::HasQuestion
    }

    fn needs_a_look(&self) -> bool {
        self.hid_letters
    }

    fn step(&self, card: &RequestCard, words: &Words) -> Option<String> {
        let count = self.questions.len();
        (count > 1 && !is_only_to_read(card)).then(|| {
            let place = (card.draft.question + 1).to_string();
            let step = words.about(Text::QuestionOf, &place);
            step.replace("{count}", &count.to_string())
        })
    }

    fn field<'a>(&self, card: &'a RequestCard) -> Option<Field<'a>> {
        let place = card.draft.question;
        let question = self.questions.get(place)?;
        if !question.takes_text || is_only_to_read(card) {
            return None;
        }
        let answer = card.draft.answers.get(place);
        let on_enter = if place + 1 == self.questions.len() {
            card.can_send_answers().then_some(RequestAct::SendAnswers)
        } else {
            is_answered(card, self, place).then_some(RequestAct::ShowQuestion(place + 1))
        };
        Some(Field {
            name: "own-answer",
            place,
            label: Text::OwnAnswer,
            hint: Text::TypeAnswer,
            text: answer.map_or("", |answer| &answer.text),
            takes_focus: false,
            write: |question, text| RequestAct::Write { question, text },
            on_enter,
        })
    }

    fn content(&self, on: &Shown) -> Option<Div> {
        let Shown {
            card,
            words,
            scrolls,
            cx,
            ..
        } = *on;
        let room = on.height() * layout::REQUEST_SHARE;
        let only_look = is_only_to_read(card);
        let parts = if only_look {
            let questions = self.questions.iter().enumerate();
            v_flex().w_full().gap(layout::MESSAGE_GAP).children(
                questions.map(|(place, question)| to_read(question, cx).id(("question", place))),
            )
        } else {
            let place = card.draft.question;
            let question = self.questions.get(place);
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
            .when(self.hid_letters, |this| {
                let source = on.source;
                let told = source.tells(Text::HidLetters, Text::HidLettersInSource, words);
                this.child(warning(&told, cx))
            })
            .when(!only_look, |this| {
                on.with_field(this).child(steps(self, on))
            });
        Some(shown)
    }
}

fn is_only_to_read(card: &RequestCard) -> bool {
    card.hindrance == Some(Hindrance::OnlyInTerminal)
}

fn is_answered(card: &RequestCard, asked: &QuestionsAsked, question: usize) -> bool {
    let asked = asked.questions.get(question);
    let both = asked.zip(card.draft.answers.get(question));
    both.is_some_and(|(asked, answer)| asked.is_answered(answer))
}

fn steps(asked: &QuestionsAsked, on: &Shown) -> Div {
    let Shown {
        card, words, cx, ..
    } = *on;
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
            .disabled(!is_answered(card, asked, place))
            .on_click(does(key, RequestAct::ShowQuestion(place + 1)))
    };
    let back = (place > 0).then(|| {
        Button::new(id(key, "previous"))
            .plain(cx)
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
        .child(go_on.main(cx))
        .children(discuss)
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
        let more = more.into_iter().flatten().enumerate();
        let more = more.map(|(line, text)| set_apart(("more", line), note(text, cx)));
        let more = v_flex()
            .w_full()
            .gap(layout::TIGHT_GAP)
            .children(more)
            .into_any_element();
        let act = RequestAct::Pick {
            question: place,
            option: number,
        };
        let pick = move |_: &mut Window, cx: &mut App| tell(key, act.clone(), cx);
        let row: AnyElement = if question.multiple {
            let pick = move |_, window: &mut Window, cx: &mut App| pick(window, cx);
            CheckBox::new(name, label, is_picked, pick)
                .disabled(!card.can_write())
                .told(more)
                .into_any_element()
        } else {
            Radio::new(name)
                .label(label)
                .checked(is_picked)
                .disabled(!card.can_write())
                .on_change(move |_, window, cx| pick(window, cx))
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
    let options = question.options.iter().enumerate();
    let options = options.map(|(number, option)| {
        let shown = note(&format!("• {}", option.label), cx);
        set_apart(("option", number), shown)
    });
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
        .children(title.map(|title| set_apart("question-title", note(title, cx))))
        .child(
            labelled("question-text", Role::Label, text.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .child(text),
        )
}
