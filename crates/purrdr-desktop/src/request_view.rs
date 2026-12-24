use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Enter, Input, InputEvent, InputState};
use gpui_kit::component::radio::Radio;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FocusHandle, FontWeight, Pixels,
    Role, ScrollHandle, SharedString, Subscription, Window, canvas, div,
};
use purrdr_desktop_core::{
    Action, ActionKind, ApprovalAsked, Asked, Choice, Desktop, Hindrance, LookElsewhere, Problem,
    QuestionAsked, QuestionsAsked, RequestAct, RequestCard, RequestKey, RequestNotice, Text, Token,
    Typed, Verdict, is_too_long,
};

use crate::parts::{Command, UPDATE, Words, labelled, note, paragraph, text_button, warning};
use crate::{app, layout, theme};

pub struct RequestView {
    desktop: Entity<Desktop>,
    conversation: FocusHandle,
    inside: FocusHandle,
    shown: Option<RequestKey>,
    typing: Option<Typing>,
    asked: Scrolling,
    choices: Scrolling,
    whole: ScrollHandle,
}

struct Typing {
    key: RequestKey,
    field: Field,
    input: Entity<InputState>,
    text: String,
    _changed: Subscription,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Note(Verdict),
    Answer(usize),
}

struct Scrolling {
    handle: ScrollHandle,
    overflows: Entity<bool>,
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
            asked: Scrolling::new(cx),
            choices: Scrolling::new(cx),
            whole: ScrollHandle::new(),
        }
    }

    pub fn input(&self) -> Option<Entity<InputState>> {
        self.typing.as_ref().map(|typing| typing.input.clone())
    }

    fn follow(
        &mut self,
        card: Option<&RequestCard>,
        words: &Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_keyboard = self.inside.contains_focused(window, cx);
        let key = card.map(|card| card.key);
        let is_new = std::mem::replace(&mut self.shown, key) != key;
        if is_new {
            self.asked = Scrolling::new(cx);
            self.choices = Scrolling::new(cx);
            self.whole = ScrollHandle::new();
        }
        let field = card.and_then(|card| Some((card.key, field(card)?)));
        let typing = self.typing.as_ref();
        let typed_in = typing.map(|typing| (typing.key, typing.field));
        if typed_in != field {
            self.typing = field.map(|(key, field)| self.type_in(key, field, words, window, cx));
        }
        if let Some((typing, card)) = self.typing.as_mut().zip(card) {
            let written = written(card, typing.field);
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
        let placeholder = match field {
            Field::Note(_) => Text::NoteHint,
            Field::Answer(_) => Text::TypeAnswer,
        };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(words.get(placeholder)));
        let changed = cx.subscribe(&input, move |this, input, event, cx| match event {
            InputEvent::Change => {
                let text = input.read(cx).value().to_string();
                if let Some(typing) = &mut this.typing {
                    typing.text.clone_from(&text);
                }
                let text = Typed::new(text);
                let act = match field {
                    Field::Note(_) => RequestAct::WriteNote(text),
                    Field::Answer(question) => RequestAct::Write { question, text },
                };
                on(key, act, cx);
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
        let Some(card) = state.request().filter(|card| card.key == key) else {
            return;
        };
        let act = match (field, &card.asked) {
            (Field::Note(_), _) if card.can_send_note() => RequestAct::SendNote,
            (Field::Answer(question), Asked::Questions(asked)) => {
                let is_last = question + 1 == asked.questions.len();
                if is_last && card.can_send_answers() {
                    RequestAct::SendAnswers
                } else if !is_last && is_answered(card, asked, question) {
                    RequestAct::ShowQuestion(question + 1)
                } else {
                    return;
                }
            }
            _ => return,
        };
        on(key, act, cx);
    }

    fn approval(
        &self,
        card: &RequestCard,
        asked: &ApprovalAsked,
        words: &Words,
        window: &Window,
        cx: &App,
    ) -> Div {
        let height = window.viewport_size().height;
        let has_lasting = asked.choices.iter().any(|choice| choice.is_remembered);
        let (room, lasting_room) = if is_short(window) {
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
        let shown = v_flex()
            .w_full()
            .p(layout::WIDE_GAP)
            .gap(layout::GAP)
            .children(part(&asked.summary))
            .children(text)
            .children(part(&asked.note))
            .children(part(&asked.question));
        giving_way()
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
                        .child(self.asked.wrap("request-scroll", shown, room)),
                ),
            })
            .when(asked.is_all_shown && self.asked.overflows(cx), |this| {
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
                Some(_) => this.child(self.note_field(card, words, cx)),
                None => this
                    .child(verdicts(card, asked, words, cx))
                    .children(self.lasting(card, asked, words, lasting_room, cx)),
            })
            .when(asked.has_unexplained_choices, |this| {
                this.child(note(words.get(Text::MoreChoicesInTerminal), cx))
            })
    }

    fn note_field(&self, card: &RequestCard, words: &Words, cx: &App) -> Div {
        let key = card.key;
        let input = self.typing.as_ref().map(|typing| &typing.input);
        let is_too_long = card
            .draft
            .note
            .as_ref()
            .is_some_and(|note| is_too_long(&note.text));
        let can_send = card.can_send_note();
        let denies = matches!(&card.draft.note, Some(note) if note.verdict == Verdict::Deny);
        let send = match denies {
            true => Text::DenyAndSend,
            false => Text::Send,
        };
        v_flex()
            .flex_none()
            .w_full()
            .gap(layout::GAP)
            .children(input.map(|input| {
                Input::new(input)
                    .id(id(key, "note"))
                    .aria_label(words.get(Text::NoteHint))
                    .disabled(!card.can_write())
            }))
            .when(is_too_long, |this| {
                this.child(warning(words.get(Text::TooLong), cx))
            })
            .child(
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
                            .disabled(!can_send)
                            .on_click(does(key, RequestAct::SendNote)),
                    ),
            )
    }

    fn lasting(
        &self,
        card: &RequestCard,
        asked: &ApprovalAsked,
        words: &Words,
        room: Option<Pixels>,
        cx: &App,
    ) -> Option<Div> {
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
                        .child(self.choices.wrap("choices-scroll", shown, room))
                        .when(self.choices.overflows(cx), |this| {
                            this.child(note(words.get(Text::ScrollToSeeAll), cx))
                        }),
                })
        })
    }

    fn questions(
        &self,
        card: &RequestCard,
        asked: &QuestionsAsked,
        words: &Words,
        room: Pixels,
        cx: &App,
    ) -> Div {
        let key = card.key;
        let only_look = card.hindrance == Some(Hindrance::OnlyInTerminal);
        let shown = if only_look {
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
                .children(question.map(|question| to_answer(card, place, question, words, cx)))
        };
        giving_way()
            .gap(layout::GAP)
            .child(self.asked.wrap("request-scroll", shown, room))
            .when(self.asked.overflows(cx), |this| {
                this.child(note(words.get(Text::ScrollToSeeAll), cx))
            })
            .when(asked.hid_letters, |this| {
                this.child(warning(words.get(Text::HidLetters), cx))
            })
            .when(!only_look, |this| {
                let input = self.typing.as_ref().map(|typing| &typing.input);
                let place = card.draft.question;
                let answer = card.draft.answers.get(place);
                let is_too_long = answer.is_some_and(|answer| is_too_long(&answer.text));
                this.children(input.map(|input| {
                    Input::new(input)
                        .id(id(key, "own-answer"))
                        .aria_label(words.get(Text::OwnAnswer))
                        .disabled(!card.can_write())
                }))
                .when(is_too_long, |this| {
                    this.child(warning(words.get(Text::TooLong), cx))
                })
                .child(steps(card, asked, words, cx))
            })
    }

    fn card(&self, card: &RequestCard, words: &Words, window: &Window, cx: &App) -> Div {
        let height = window.viewport_size().height;
        let (title, step) = match &card.asked {
            Asked::Questions(asked) => {
                let count = asked.questions.len();
                let only_look = card.hindrance == Some(Hindrance::OnlyInTerminal);
                let step = (count > 1 && !only_look).then(|| {
                    let place =
                        words.about(Text::QuestionOf, &(card.draft.question + 1).to_string());
                    place.replace("{count}", &count.to_string())
                });
                (Text::HasQuestion, step)
            }
            Asked::Approval(_) => (Text::NeedsApproval, None),
            Asked::Unknown => (Text::NeedsYouHere, None),
        };
        let content = match &card.asked {
            Asked::Approval(asked) => Some(self.approval(card, asked, words, window, cx)),
            Asked::Questions(asked) => {
                Some(self.questions(card, asked, words, height * layout::REQUEST_SHARE, cx))
            }
            Asked::Unknown => None,
        };
        let more = (card.more > 0).then(|| words.about(Text::MoreWaiting, &card.more.to_string()));
        let offers_terminal = matches!(
            card.hindrance,
            Some(Hindrance::OnlyInTerminal | Hindrance::Changed | Hindrance::HostTooOld)
        ) || needs_a_look(&card.asked);
        let too_old = card.hindrance == Some(Hindrance::HostTooOld);
        let scrolls_as_one = is_short(window) && matches!(card.asked, Asked::Approval(_));
        washed(cx)
            .when(scrolls_as_one, Styled::flex_none)
            .child(title_row(words.get(title), step, cx))
            .children(content)
            .children(
                card.hindrance
                    .map(|hindrance| note(words.get(hindered(hindrance)), cx)),
            )
            .children(
                card.problem
                    .map(|problem| warning(words.get(went_wrong(problem)), cx)),
            )
            .when(card.is_sending(), |this| {
                this.child(note(words.get(Text::SendingAnswer), cx))
            })
            .when(too_old, |this| {
                this.child(Command::new("request-update-command", UPDATE, words))
            })
            .when(offers_terminal, |this| this.child(open_terminal(words)))
            .children(more.map(|more| note(&more, cx)))
    }
}

impl Scrolling {
    fn new(cx: &mut Context<RequestView>) -> Self {
        let overflows = cx.new(|_| false);
        cx.observe(&overflows, |_, _, cx| cx.notify()).detach();
        Self {
            handle: ScrollHandle::new(),
            overflows,
        }
    }

    fn overflows(&self, cx: &App) -> bool {
        *self.overflows.read(cx)
    }

    fn wrap(&self, id: &'static str, content: impl IntoElement, room: Pixels) -> Div {
        let (handle, known) = (self.handle.clone(), self.overflows.clone());
        let measure = move |_, _: &mut Window, cx: &mut App| {
            let overflows = handle.max_offset().y > layout::BARELY;
            if *known.read(cx) != overflows {
                cx.defer(move |cx| {
                    known.update(cx, |known, cx| {
                        *known = overflows;
                        cx.notify();
                    });
                });
            }
        };
        v_flex()
            .relative()
            .w_full()
            .flex_initial()
            .min_h(layout::REQUEST_LEAST)
            .child(
                div()
                    .id(id)
                    .w_full()
                    .flex_initial()
                    .min_h_0()
                    .max_h(room)
                    .overflow_y_scroll()
                    .track_scroll(&self.handle)
                    .child(content),
            )
            .child(canvas(measure, |_, (), _, _| {}).absolute().size_0())
            .vertical_scrollbar(&self.handle)
    }
}

impl Render for RequestView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        self.follow(state.request(), &words, window, cx);
        let notices = state.request_notices().iter();
        let notices = notices.map(|notice| told(*notice, &words, cx));
        let card = state
            .request()
            .map(|card| self.card(card, &words, window, cx));
        let elsewhere = state.look_elsewhere().filter(|_| card.is_none());
        let elsewhere = elsewhere.map(|look| look_there(look, &words, cx));
        let is_empty = card.is_none() && elsewhere.is_none() && notices.len() == 0;
        let shown = v_flex()
            .id("request")
            .flex_initial()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.whole)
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
            .vertical_scrollbar(&self.whole)
    }
}

fn field(card: &RequestCard) -> Option<Field> {
    if let Some(note) = &card.draft.note {
        return Some(Field::Note(note.verdict));
    }
    let Asked::Questions(asked) = &card.asked else {
        return None;
    };
    let question = asked.questions.get(card.draft.question)?;
    let answers = question.takes_text && card.hindrance != Some(Hindrance::OnlyInTerminal);
    answers.then_some(Field::Answer(card.draft.question))
}

fn written(card: &RequestCard, field: Field) -> &str {
    let text = match field {
        Field::Note(_) => card.draft.note.as_ref().map(|note| &note.text),
        Field::Answer(question) => card.draft.answers.get(question).map(|answer| &answer.text),
    };
    text.map_or("", String::as_str)
}

fn is_answered(card: &RequestCard, asked: &QuestionsAsked, question: usize) -> bool {
    let asked = asked.questions.get(question);
    let both = asked.zip(card.draft.answers.get(question));
    both.is_some_and(|(asked, answer)| asked.is_answered(answer))
}

fn needs_a_look(asked: &Asked) -> bool {
    match asked {
        Asked::Approval(asked) => !asked.is_all_shown || asked.has_unexplained_choices,
        Asked::Questions(asked) => asked.hid_letters,
        Asked::Unknown => true,
    }
}

fn on(key: RequestKey, act: RequestAct, cx: &mut App) {
    app::apply_later(Action::OnRequest(key, act), cx);
}

fn does(key: RequestKey, act: RequestAct) -> impl Fn(&ClickEvent, &mut Window, &mut App) {
    move |_, _, cx| on(key, act.clone(), cx)
}

fn id(key: RequestKey, name: &str) -> ElementId {
    ElementId::from(SharedString::from(format!("{key}-{name}")))
}

fn verdicts(card: &RequestCard, asked: &ApprovalAsked, words: &Words, cx: &App) -> Div {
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

fn to_answer(
    card: &RequestCard,
    place: usize,
    question: &QuestionAsked,
    words: &Words,
    cx: &App,
) -> Div {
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
        let pick = move |_: &bool, _: &mut Window, cx: &mut App| on(key, act.clone(), cx);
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

fn steps(card: &RequestCard, asked: &QuestionsAsked, words: &Words, cx: &App) -> Div {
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

fn boxed(cx: &App) -> Div {
    div()
        .w_full()
        .rounded(layout::CONTROL_RADIUS)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
}

fn is_short(window: &Window) -> bool {
    window.viewport_size().height < layout::SHORT_WINDOW
}

fn giving_way() -> Div {
    v_flex().w_full().flex_initial().min_h_0()
}

fn washed(cx: &App) -> Div {
    giving_way()
        .max_w(layout::REQUEST_WIDTH)
        .gap(layout::GAP)
        .p(layout::CARD_INSET)
        .rounded(layout::CARD_RADIUS)
        .bg(theme::color(Token::NeedsYouWash, cx))
}

fn title_row(title: &str, step: Option<String>, cx: &App) -> Div {
    let title = SharedString::from(title.to_owned());
    let color = theme::color(Token::StatusNeedsYou, cx);
    h_flex()
        .flex_none()
        .w_full()
        .gap(layout::GAP)
        .child(
            Icon::new(IconName::TriangleAlert)
                .small()
                .flex_none()
                .text_color(color),
        )
        .child(
            labelled("request-title", Role::Heading, title.clone())
                .flex_1()
                .min_w_0()
                .text_color(color)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(step.map(|step| note(&step, cx)))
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

fn open_terminal(words: &Words) -> Div {
    h_flex().child(
        Button::new("request-open-terminal")
            .outline()
            .label(words.get(Text::OpenTerminal))
            .on_click(|_, _, cx| app::apply_later(Action::ShowTerminal, cx)),
    )
}

fn hindered(hindrance: Hindrance) -> Text {
    match hindrance {
        Hindrance::ReadOnly => Text::CanOnlyLook,
        Hindrance::OnlyInTerminal => Text::OnlyInTerminal,
        Hindrance::Offline => Text::CannotAnswerOffline,
        Hindrance::HostTooOld => Text::UpdateToAnswer,
        Hindrance::Herdr => Text::HerdrToAnswer,
        Hindrance::Changed => Text::WaitingForNewScreen,
    }
}

fn went_wrong(problem: Problem) -> Text {
    match problem {
        Problem::NotSent => Text::AnswerNotSent,
        Problem::NotAccepted => Text::AnswerNotAccepted,
        Problem::MaybeNotReceived => Text::AnswerMaybeLost,
    }
}
