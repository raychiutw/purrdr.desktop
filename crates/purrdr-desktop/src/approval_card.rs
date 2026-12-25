use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Div, Pixels, Role, SharedString, Window};
use purrdr_desktop_core::{
    ActionKind, ApprovalAsked, Choice, RequestAct, RequestCard, Text, Token, Verdict,
};

use crate::parts::{Words, labelled, note, paragraph, text_button, warning};
use crate::request_frame::{Card, Field, Shown, boxed, does, giving_way, id, is_short};
use crate::{layout, theme};

pub struct ApprovalCard<'a> {
    pub card: &'a RequestCard,
    pub asked: &'a ApprovalAsked,
}

impl Card for ApprovalCard<'_> {
    fn title(&self) -> Text {
        Text::NeedsApproval
    }

    fn needs_a_look(&self) -> bool {
        !self.asked.is_all_shown || self.asked.has_unexplained_choices
    }

    fn field(&self) -> Option<Field> {
        let note = self.card.draft.note.as_ref();
        note.map(|note| Field::Note(note.verdict))
    }

    fn written(&self, _: Field) -> &str {
        let note = self.card.draft.note.as_ref();
        note.map_or("", |note| &note.text)
    }

    fn on_enter(&self, _: Field) -> Option<RequestAct> {
        self.card.can_send_note().then_some(RequestAct::SendNote)
    }

    fn scrolls_as_one(&self, window: &Window) -> bool {
        is_short(window)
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
        let height = on.height();
        let has_lasting = asked.choices.iter().any(|choice| choice.is_remembered);
        let (room, lasting_room) = if is_short(on.window) {
            (height * layout::REQUEST_SHARE_WHEN_SHORT, None)
        } else if has_lasting {
            let room = height * layout::REQUEST_SHARE_WITH_CHOICES;
            (room, Some(room))
        } else {
            (height * layout::REQUEST_SHARE, None)
        };
        let wants = match asked.kind {
            ActionKind::Command => Text::WantsToRun,
            ActionKind::Path => Text::WantsToUseFile,
            ActionKind::Paths => Text::WantsToUseFiles,
            ActionKind::Link => Text::WantsToOpenLink,
            ActionKind::Other => Text::WantsToUse,
        };
        let folder = asked.folder.as_deref();
        let folder = folder.map(|folder| words.about(Text::InFolder, folder));
        let wants = match asked.is_from_screen {
            true => asked.tool.clone(),
            false => words.about(wants, &asked.tool),
        };
        let part = |text: &Option<String>| text.as_deref().map(paragraph);
        let text = asked.text.as_ref().map(|text| {
            let text = SharedString::from(text.clone());
            labelled("request-text", Role::Label, text.clone())
                .w_full()
                .font_family(cx.theme().mono_font_family.clone())
                .child(text)
        });
        let parts = v_flex()
            .w_full()
            .p(layout::WIDE_GAP)
            .gap(layout::GAP)
            .children(part(&asked.summary))
            .children(text)
            .children(part(&asked.note))
            .children(part(&asked.question));
        let shown = giving_way()
            .gap(layout::GAP)
            .child(paragraph(&wants))
            .map(|this| match asked.says_nothing() {
                true if asked.is_cut || asked.hid_letters => this,
                true if asked.is_unreadable => {
                    this.child(warning(words.get(Text::HostDidNotSay), cx))
                }
                true => this.child(note(words.get(Text::NoOtherDetails), cx)),
                false => this.child(
                    boxed(cx)
                        .flex()
                        .flex_col()
                        .flex_initial()
                        .min_h(layout::REQUEST_LEAST)
                        .child(scrolls.asked.wrap("request-scroll", parts, room)),
                ),
            })
            .when(asked.is_all_shown && scrolls.asked.overflows(cx), |this| {
                this.child(note(words.get(Text::ScrollToSeeAll), cx))
            })
            .children(folder.map(|folder| note(&folder, cx)))
            .when(asked.is_only_a_question && !asked.is_cut, |this| {
                this.child(warning(words.get(Text::OnlyAQuestion), cx))
            })
            .when(asked.is_cut, |this| {
                this.child(warning(words.get(Text::OnlyPartOfIt), cx))
            })
            .when(asked.hid_letters, |this| {
                this.child(warning(words.get(Text::ActionHidLetters), cx))
            })
            .map(|this| match &card.draft.note {
                Some(_) => this.child(self.note_field(on)),
                None => this
                    .child(self.verdicts(on))
                    .children(self.lasting(on, lasting_room)),
            })
            .when(asked.has_unexplained_choices, |this| {
                this.child(note(words.get(Text::MoreChoicesInTerminal), cx))
            });
        Some(shown)
    }
}

impl ApprovalCard<'_> {
    fn note_field(&self, on: &Shown) -> Div {
        let (card, words) = (self.card, on.words);
        let key = card.key;
        let written = card.draft.note.as_ref();
        let denies = written.is_some_and(|note| note.verdict == Verdict::Deny);
        let send = match denies {
            true => Text::DenyAndSend,
            false => Text::Send,
        };
        let field = v_flex().flex_none().w_full().gap(layout::GAP);
        let text = written.map(|note| note.text.as_str());
        on.with_field(field, "note", Text::NoteHint, text).child(
            h_flex()
                .justify_end()
                .gap(layout::GAP)
                .child(
                    Button::new(id(key, "drop-note"))
                        .secondary()
                        .label(words.get(Text::Cancel))
                        .disabled(!card.can_write())
                        .on_click(does(key, RequestAct::DropNote)),
                )
                .child(
                    Button::new(id(key, "send-note"))
                        .primary()
                        .label(words.get(send))
                        .disabled(!card.can_send_note())
                        .on_click(does(key, RequestAct::SendNote)),
                ),
        )
    }

    fn verdicts(&self, on: &Shown) -> Div {
        let Shown {
            card, words, cx, ..
        } = *on;
        let asked = self.asked;
        let key = card.key;
        let can_answer = card.can_answer();
        let once = asked
            .choices
            .iter()
            .filter(|choice| !choice.is_remembered)
            .map(|choice| {
                let told = choice.told(words.0);
                v_flex()
                    .min_w_0()
                    .gap(layout::TIGHT_GAP)
                    .child(h_flex().child(choice_button(card, choice, words)))
                    .children(told.iter().map(|told| note(told, cx)))
            });
        h_flex()
            .flex_none()
            .w_full()
            .flex_wrap()
            .items_start()
            .gap(layout::GAP)
            .pt(layout::TIGHT_GAP * 2.)
            .when(asked.can_allow_once, |this| {
                this.child(
                    Button::new(id(key, "allow"))
                        .primary()
                        .label(words.get(Text::AllowOnce))
                        .disabled(!can_answer)
                        .on_click(does(key, RequestAct::Answer(Verdict::AllowOnce))),
                )
            })
            .when(asked.can_deny, |this| {
                this.child(
                    Button::new(id(key, "deny"))
                        .secondary()
                        .label(words.get(Text::Deny))
                        .disabled(!can_answer)
                        .on_click(does(key, RequestAct::Answer(Verdict::Deny))),
                )
            })
            .children(once)
            .when(asked.can_explain, |this| {
                let color = theme::color(Token::AccentText, cx);
                this.child(
                    text_button(id(key, "deny-with-note"), color, cx)
                        .h(layout::CONTROL_SIZE)
                        .label(words.get(Text::DenyWithNote))
                        .disabled(!can_answer)
                        .on_click(does(key, RequestAct::StartNote(Verdict::Deny))),
                )
            })
    }

    fn lasting(&self, on: &Shown, room: Option<Pixels>) -> Option<Div> {
        let Shown {
            card,
            words,
            scrolls,
            cx,
            ..
        } = *on;
        let asked = self.asked;
        let lasting = asked.choices.iter().filter(|choice| choice.is_remembered);
        let lasting: Vec<_> = lasting
            .map(|choice| {
                let told = choice.told(words.0);
                let told = told.into_iter().map(|told| paragraph(&told));
                v_flex()
                    .w_full()
                    .gap(layout::TIGHT_GAP * 2.)
                    .children(told)
                    .when(choice.allows_anything(), |this| {
                        this.child(warning(words.get(Text::BeCareful), cx))
                    })
                    .child(h_flex().child(choice_button(card, choice, words)))
            })
            .collect();
        let shown = v_flex().w_full().gap(layout::WIDE_GAP).children(lasting);
        let has_lasting = asked.choices.iter().any(|choice| choice.is_remembered);
        has_lasting.then(|| {
            giving_way()
                .gap(layout::GAP)
                .pt(layout::WIDE_GAP)
                .mt(layout::TIGHT_GAP * 2.)
                .border_t_1()
                .border_color(cx.theme().border)
                .child(note(words.get(Text::TheseAreRemembered), cx))
                .map(|this| match room {
                    None => this.child(shown),
                    Some(room) => this
                        .child(scrolls.choices.wrap("choices-scroll", shown, room))
                        .when(scrolls.choices.overflows(cx), |this| {
                            this.child(note(words.get(Text::ScrollToSeeAll), cx))
                        }),
                })
        })
    }
}

fn choice_button(card: &RequestCard, choice: &Choice, words: &Words) -> Button {
    let key = card.key;
    let verdict = Verdict::Choose(choice.number);
    let label = choice.label(words.0).to_owned();
    let act = if choice.takes_text {
        RequestAct::StartNote(verdict)
    } else {
        RequestAct::Answer(verdict)
    };
    let mut name = vec![label.clone()];
    name.extend(choice.told(words.0));
    let name = name.join(", ");
    Button::new(id(key, &format!("choose-{}", choice.number)))
        .outline()
        .label(label)
        .accessibility_label(if choice.is_remembered {
            words.about(Text::IsRemembered, &name)
        } else {
            name
        })
        .disabled(!card.can_answer())
        .on_click(does(key, act))
}
