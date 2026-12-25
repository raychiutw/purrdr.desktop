use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, Div, ElementId, Entity, FontWeight, Pixels, Role, ScrollHandle,
    SharedString, Window, canvas, div,
};
use purrdr_desktop_core::{
    Action, Hindrance, Problem, RequestAct, RequestCard, RequestKey, Text, Token, Typed, Verdict,
    is_too_long,
};

use crate::parts::{Command, UPDATE, Words, labelled, note, warning};
use crate::{app, layout, theme};

pub trait Card {
    fn title(&self) -> Text;

    fn needs_a_look(&self) -> bool;

    fn step(&self, _: &Words) -> Option<String> {
        None
    }

    fn field(&self) -> Option<Field> {
        None
    }

    fn written(&self, _: Field) -> &str {
        ""
    }

    fn on_enter(&self, _: Field) -> Option<RequestAct> {
        None
    }

    fn scrolls_as_one(&self, _: &Window) -> bool {
        false
    }

    fn content(&self, _: &Shown) -> Option<Div> {
        None
    }
}

pub struct Shown<'a> {
    pub card: &'a RequestCard,
    pub words: &'a Words,
    pub scrolls: &'a Scrolls,
    pub input: Option<&'a Entity<InputState>>,
    pub window: &'a Window,
    pub cx: &'a App,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Field {
    Note(Verdict),
    Answer(usize),
}

pub struct Scrolls {
    pub asked: Scrolling,
    pub choices: Scrolling,
    pub whole: ScrollHandle,
}

pub struct Scrolling {
    handle: ScrollHandle,
    overflows: Entity<bool>,
}

impl Field {
    pub fn hint(self) -> Text {
        match self {
            Self::Note(_) => Text::NoteHint,
            Self::Answer(_) => Text::TypeAnswer,
        }
    }

    pub fn write(self, text: Typed) -> RequestAct {
        match self {
            Self::Note(_) => RequestAct::WriteNote(text),
            Self::Answer(question) => RequestAct::Write { question, text },
        }
    }
}

impl Scrolls {
    pub fn new<T: 'static>(cx: &mut Context<T>) -> Self {
        Self {
            asked: Scrolling::new(cx),
            choices: Scrolling::new(cx),
            whole: ScrollHandle::new(),
        }
    }
}

impl Scrolling {
    fn new<T: 'static>(cx: &mut Context<T>) -> Self {
        let overflows = cx.new(|_| false);
        cx.observe(&overflows, |_, _, cx| cx.notify()).detach();
        Self {
            handle: ScrollHandle::new(),
            overflows,
        }
    }

    pub fn overflows(&self, cx: &App) -> bool {
        *self.overflows.read(cx)
    }

    pub fn wrap(&self, id: &'static str, content: impl IntoElement, room: Pixels) -> Div {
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

impl Shown<'_> {
    pub fn height(&self) -> Pixels {
        self.window.viewport_size().height
    }

    pub fn with_field(&self, this: Div, name: &str, label: Text, text: Option<&str>) -> Div {
        let input = self.input.map(|input| {
            Input::new(input)
                .id(id(self.card.key, name))
                .aria_label(self.words.get(label))
                .disabled(!self.card.can_write())
        });
        this.children(input)
            .when(text.is_some_and(is_too_long), |this| {
                this.child(warning(self.words.get(Text::TooLong), self.cx))
            })
    }
}

pub fn framed(kind: &dyn Card, on: &Shown) -> Div {
    let Shown {
        card, words, cx, ..
    } = *on;
    let more = (card.more > 0).then(|| words.about(Text::MoreWaiting, &card.more.to_string()));
    let offers_terminal = matches!(
        card.hindrance,
        Some(Hindrance::OnlyInTerminal | Hindrance::Changed | Hindrance::HostTooOld)
    ) || kind.needs_a_look();
    let too_old = card.hindrance == Some(Hindrance::HostTooOld);
    washed(cx)
        .when(kind.scrolls_as_one(on.window), Styled::flex_none)
        .child(title_row(words.get(kind.title()), kind.step(words), cx))
        .children(kind.content(on))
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

pub fn tell(key: RequestKey, act: RequestAct, cx: &mut App) {
    app::apply_later(Action::OnRequest(key, act), cx);
}

pub fn does(key: RequestKey, act: RequestAct) -> impl Fn(&ClickEvent, &mut Window, &mut App) {
    move |_, _, cx| tell(key, act.clone(), cx)
}

pub fn id(key: RequestKey, name: &str) -> ElementId {
    ElementId::from(SharedString::from(format!("{key}-{name}")))
}

pub fn boxed(cx: &App) -> Div {
    div()
        .w_full()
        .rounded(layout::CONTROL_RADIUS)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
}

pub fn giving_way() -> Div {
    v_flex().w_full().flex_initial().min_h_0()
}

pub fn washed(cx: &App) -> Div {
    giving_way()
        .max_w(layout::REQUEST_WIDTH)
        .gap(layout::GAP)
        .p(layout::CARD_INSET)
        .rounded(layout::CARD_RADIUS)
        .bg(theme::color(Token::NeedsYouWash, cx))
}

pub fn title_row(title: &str, step: Option<String>, cx: &App) -> Div {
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

pub fn open_terminal(words: &Words) -> Div {
    h_flex().child(
        Button::new("request-open-terminal")
            .outline()
            .label(words.get(Text::OpenTerminal))
            .on_click(|_, _, cx| app::apply_later(Action::ShowTerminal, cx)),
    )
}

pub fn is_short(window: &Window) -> bool {
    window.viewport_size().height < layout::SHORT_WINDOW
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
