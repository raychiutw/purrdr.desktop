use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Pixels, Role, SharedString, Stateful, Window, div};
use purrdr_desktop_core::{
    ActionKind, ApprovalAsked, Choice, Problem, RequestAct, RequestCard, Text, Token, Verdict,
    Withheld,
};

use crate::controls::ButtonLook as _;
use crate::parts::{
    Command, UPDATE, Words, labelled, note, paragraph, reason, set_apart, text_button, warning,
};
use crate::request_frame::{
    Card, Field, Shown, boxed, does, giving_way, id, is_short, terminal_button,
};
use crate::{layout, theme};

impl Card for ApprovalAsked {
    fn title(&self) -> Text {
        Text::NeedsApproval
    }

    fn needs_a_look(&self) -> bool {
        !self.is_all_shown() || self.has_unexplained_choices
    }

    fn has_terminal_button(&self, card: &RequestCard) -> bool {
        !self.is_all_shown() && card.draft.note.is_none()
    }

    fn field<'a>(&self, card: &'a RequestCard) -> Option<Field<'a>> {
        let note = card.draft.note.as_ref()?;
        Some(Field {
            name: "note",
            place: 0,
            label: Text::NoteHint,
            hint: Text::NoteHint,
            text: &note.text,
            takes_focus: true,
            write: |_, text| RequestAct::WriteNote(text),
            on_enter: card.can_send_note().then_some(RequestAct::SendNote),
        })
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
        let height = on.height();
        let has_lasting =
            !self.has_only_choices && self.choices.iter().any(|choice| choice.is_remembered);
        let (room, lasting_room) = if is_short(on.window) {
            (height * layout::REQUEST_SHARE_WHEN_SHORT, None)
        } else if has_lasting {
            let room = height * layout::REQUEST_SHARE_WITH_CHOICES;
            (room, Some(room))
        } else {
            (height * layout::REQUEST_SHARE, None)
        };
        let wants = match self.kind {
            ActionKind::Command => Text::WantsToRun,
            ActionKind::Path => Text::WantsToUseFile,
            ActionKind::Paths => Text::WantsToUseFiles,
            ActionKind::Link => Text::WantsToOpenLink,
            ActionKind::Other => Text::WantsToUse,
        };
        let folder = self.folder.as_deref();
        let folder = folder.map(|folder| words.about(Text::InFolder, folder));
        let wants = match self.is_from_screen {
            true => self.tool.clone(),
            false => words.about(wants, &self.tool),
        };
        let part = |id: &'static str, text: &Option<String>| {
            let text = text.as_deref();
            text.map(|text| set_apart(id, paragraph(text)))
        };
        let text = self.text.as_ref().map(|text| {
            let text = SharedString::from(text.clone());
            labelled("request-text", Role::Label, text.clone())
                .w_full()
                .font_family(cx.theme().mono_font_family.clone())
                .child(text)
        });
        let tail = self.tail.clone();
        let is_shortened = self.withheld == Some(Withheld::Shortened);
        let tail = tail.or_else(|| is_shortened.then(|| words.get(Text::MoreNotShown).to_owned()));
        let tail = tail.map(|tail| {
            div()
                .w_full()
                .pt(layout::GAP)
                .border_t_1()
                .border_dashed()
                .border_color(cx.theme().border)
                .child(set_apart("request-tail", note(&tail, cx)))
        });
        let parts = v_flex()
            .w_full()
            .p(layout::WIDE_GAP)
            .gap(layout::GAP)
            .children(part("request-summary", &self.summary))
            .children(text)
            .children(tail)
            .children(part("request-note", &self.note))
            .children(part("request-question", &self.question));
        let is_changed = card.problem == Some(Problem::ChangedBeforeAllowing);
        let why = [
            is_changed.then(|| words.get(Text::AllowNotSent).to_owned()),
            self.withheld
                .filter(|withheld| !is_changed || *withheld == Withheld::HostTooOld)
                .map(|withheld| told(withheld, on)),
        ];
        let explains = !is_short(on.window) || card.draft.note.is_none();
        let is_too_old = self.withheld == Some(Withheld::HostTooOld);
        let shown = giving_way()
            .gap(layout::GAP)
            .child(set_apart("request-tool", paragraph(&wants)))
            .map(|this| match self.says_nothing() {
                true if self.is_all_shown() => {
                    this.child(note(words.get(Text::NoOtherDetails), cx))
                }
                true => this,
                false => this.child(
                    boxed(cx)
                        .flex()
                        .flex_col()
                        .flex_initial()
                        .min_h(layout::REQUEST_LEAST)
                        .child(scrolls.asked.wrap("request-scroll", parts, room)),
                ),
            })
            .when(self.is_all_shown() && scrolls.asked.overflows(cx), |this| {
                this.child(note(words.get(Text::ScrollToSeeAll), cx))
            })
            .children(folder.map(|folder| note(&folder, cx)))
            .children(
                why.into_iter()
                    .flatten()
                    .filter(|_| explains)
                    .enumerate()
                    .map(|(line, why)| set_apart(("request-withheld", line), reason(&why, cx))),
            )
            .when(is_too_old && explains, |this| {
                this.child(Command::new("request-check-command", UPDATE, words))
            })
            .when(self.hid_letters, |this| {
                let told = on
                    .source
                    .tells(Text::ActionHidLetters, Text::HidLettersInSource, words);
                this.child(reason(&told, cx))
            })
            .when(self.shows_only_paths() && self.is_all_shown(), |this| {
                this.child(reason(words.get(Text::OnlyThePath), cx))
            })
            .map(|this| match &card.draft.note {
                Some(_) => this.child(note_field(on)),
                None => this
                    .child(verdicts(self, on))
                    .children(lasting(self, on, lasting_room)),
            })
            .when(self.has_unexplained_choices, |this| {
                let more = on.source.tells(
                    Text::MoreChoicesInTerminal,
                    Text::MoreChoicesInSource,
                    words,
                );
                this.child(note(&more, cx))
            });
        Some(shown)
    }
}

fn told(withheld: Withheld, on: &Shown) -> String {
    let words = on.words;
    let text = match withheld {
        Withheld::Collapsed { lines: Some(lines) } if lines > 1 && !on.source.is_elsewhere => {
            return words
                .get(Text::CollapsedLines)
                .replace("{count}", &lines.to_string());
        }
        Withheld::HostTooOld => return words.about(Text::MayBeIncomplete, on.host),
        _ if on.source.is_elsewhere => {
            let text = match withheld {
                Withheld::Collapsed { .. } | Withheld::Shortened | Withheld::PartlyOffscreen => {
                    Text::ShortenedInSource
                }
                _ => Text::UnclearInSource,
            };
            return words.about(text, on.source.name);
        }
        Withheld::Collapsed { .. } => Text::CollapsedAction,
        Withheld::Shortened => Text::ShortenedAction,
        Withheld::PartlyOffscreen => Text::OffscreenAction,
        Withheld::Unreadable => Text::UnreadableAction,
        Withheld::Unrecognized => Text::UnrecognizedAction,
        Withheld::NothingSaid => Text::AgentDidNotSay,
    };
    words.get(text).to_owned()
}

fn note_field(on: &Shown) -> Div {
    let Shown {
        card, words, cx, ..
    } = *on;
    let key = card.key;
    let written = card.draft.note.as_ref();
    let denies = written.is_some_and(|note| note.verdict == Verdict::Deny);
    let send = match denies {
        true => Text::DenyAndSend,
        false => Text::Send,
    };
    let field = v_flex().flex_none().w_full().gap(layout::GAP);
    on.with_field(field).child(
        h_flex()
            .justify_end()
            .gap(layout::GAP)
            .child(
                Button::new(id(key, "drop-note"))
                    .plain(cx)
                    .label(words.get(Text::Cancel))
                    .disabled(!card.can_write())
                    .on_click(does(key, RequestAct::DropNote)),
            )
            .child(
                Button::new(id(key, "send-note"))
                    .main(cx)
                    .label(words.get(send))
                    .disabled(!card.can_send_note())
                    .on_click(does(key, RequestAct::SendNote)),
            ),
    )
}

fn verdicts(asked: &ApprovalAsked, on: &Shown) -> Div {
    let Shown {
        card, words, cx, ..
    } = *on;
    let key = card.key;
    let can_answer = card.can_answer();
    let once = asked
        .choices
        .iter()
        .filter(|choice| asked.has_only_choices || !choice.is_remembered)
        .enumerate()
        .map(|(place, choice)| {
            let told = choice.told(words.0).into_iter().enumerate();
            let told = told.map(|(line, told)| set_apart(("told", line), note(&told, cx)));
            v_flex()
                .id(("choice", place))
                .min_w_0()
                .gap(layout::TIGHT_GAP)
                .child(h_flex().child(choice_button(card, choice, words, cx)))
                .children(told)
                .when(choice.is_remembered, |this| {
                    this.child(note(words.get(Text::ThisIsRemembered), cx))
                })
        });
    h_flex()
        .flex_none()
        .w_full()
        .flex_wrap()
        .items_start()
        .gap(layout::GAP)
        .pt(layout::TIGHT_GAP * 2.)
        .when(!asked.is_all_shown() && on.source.has_terminal, |this| {
            this.child(terminal_button(on.viewer, words).main(cx))
        })
        .when(asked.can_allow_once, |this| {
            this.child(
                Button::new(id(key, "allow"))
                    .main(cx)
                    .label(words.get(Text::AllowOnce))
                    .disabled(!can_answer)
                    .on_click(does(key, RequestAct::Answer(Verdict::AllowOnce))),
            )
        })
        .when(asked.can_deny, |this| {
            this.child(
                Button::new(id(key, "deny"))
                    .plain(cx)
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
                    .label(words.asking(Text::DenyWithNote, cx))
                    .disabled(!can_answer)
                    .on_click(does(key, RequestAct::StartNote(Verdict::Deny))),
            )
        })
}

fn lasting(asked: &ApprovalAsked, on: &Shown, room: Option<Pixels>) -> Option<Stateful<Div>> {
    let Shown {
        card,
        words,
        scrolls,
        cx,
        ..
    } = *on;
    let lasting = asked.choices.iter();
    let lasting = lasting.filter(|choice| !asked.has_only_choices && choice.is_remembered);
    let lasting: Vec<_> = lasting
        .enumerate()
        .map(|(place, choice)| {
            let told = choice.told(words.0).into_iter().enumerate();
            let told = told.map(|(line, told)| set_apart(("told", line), paragraph(&told)));
            v_flex()
                .id(("remembered", place))
                .w_full()
                .gap(layout::TIGHT_GAP * 2.)
                .children(told)
                .when(choice.allows_anything(), |this| {
                    this.child(warning(words.get(Text::BeCareful), cx))
                })
                .child(h_flex().child(choice_button(card, choice, words, cx)))
        })
        .collect();
    let has_lasting = !lasting.is_empty();
    let shown = v_flex().w_full().gap(layout::WIDE_GAP).children(lasting);
    has_lasting.then(|| {
        giving_way()
            .id("lasting-choices")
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

fn choice_button(card: &RequestCard, choice: &Choice, words: &Words, cx: &App) -> Button {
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
        .plain(cx)
        .label(label)
        .accessibility_label(if choice.is_remembered {
            words.about(Text::IsRemembered, &name)
        } else {
            name
        })
        .disabled(!card.can_answer())
        .on_click(does(key, act))
}
