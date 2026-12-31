use gpui_kit::assets::IconName as MoreIcons;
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
    Action, Chat, Hindrance, Problem, RequestAct, RequestCard, RequestKey, Text, Token, Typed,
    ViewAct, Viewer, is_too_long,
};

use crate::controls::ButtonLook as _;
use crate::parts::{Command, UPDATE, Words, labelled, note, warning};
use crate::system::habits;
use crate::{app, layout, theme};

pub trait Card {
    fn title(&self) -> Text;

    fn needs_a_look(&self) -> bool;

    fn has_terminal_button(&self, _: &RequestCard) -> bool {
        false
    }

    fn step(&self, _: &RequestCard, _: &Words) -> Option<String> {
        None
    }

    fn field<'a>(&self, _: &'a RequestCard) -> Option<Field<'a>> {
        None
    }

    fn scrolls_as_one(&self, _: &Window) -> bool {
        false
    }

    fn content(&self, _: &Shown) -> Option<Div> {
        None
    }
}

pub struct Field<'a> {
    pub name: &'static str,
    pub place: usize,
    pub label: Text,
    pub hint: Text,
    pub text: &'a str,
    pub takes_focus: bool,
    pub write: fn(usize, Typed) -> RequestAct,
    pub on_enter: Option<RequestAct>,
}

pub struct Shown<'a> {
    pub card: &'a RequestCard,
    pub viewer: &'a Viewer,
    pub words: &'a Words,
    pub host: &'a str,
    pub source: Source<'a>,
    pub scrolls: &'a Scrolls,
    pub field: Option<(&'a Field<'a>, &'a Entity<InputState>)>,
    pub window: &'a Window,
    pub cx: &'a App,
}

#[derive(Clone, Copy, Default)]
pub struct Source<'a> {
    pub name: &'a str,
    pub is_elsewhere: bool,
    pub has_terminal: bool,
}

impl<'a> Source<'a> {
    pub fn of(chat: Option<&'a Chat>) -> Self {
        chat.map_or_else(Self::default, |chat| Self {
            name: chat.source_name(),
            is_elsewhere: !chat.abilities.has_tab,
            has_terminal: chat.abilities.opens_terminal,
        })
    }

    pub fn tells(self, in_terminal: Text, elsewhere: Text, words: &Words) -> String {
        match self.is_elsewhere {
            true => words.about(elsewhere, self.name),
            false => words.get(in_terminal).to_owned(),
        }
    }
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

    pub fn with_field(&self, this: Div) -> Div {
        let Some((field, input)) = self.field else {
            return this;
        };
        let input = Input::new(input)
            .id(id(self.card.key, field.name))
            .aria_label(self.words.get(field.label))
            .disabled(!self.card.can_write());
        this.child(input).when(is_too_long(field.text), |this| {
            this.child(warning(self.words.get(Text::TooLong), self.cx))
        })
    }
}

pub fn framed(kind: &dyn Card, on: &Shown) -> Div {
    let Shown {
        card,
        words,
        source,
        cx,
        ..
    } = *on;
    let more = (card.more > 0).then(|| words.about(Text::MoreWaiting, &card.more.to_string()));
    let offers_terminal = matches!(
        card.hindrance,
        Some(Hindrance::OnlyInTerminal | Hindrance::Changed | Hindrance::HostTooOld)
    ) || kind.needs_a_look();
    let offers_terminal = offers_terminal && source.has_terminal && !kind.has_terminal_button(card);
    let too_old = card.hindrance == Some(Hindrance::HostTooOld);
    washed(cx)
        .when(kind.scrolls_as_one(on.window), Styled::flex_none)
        .child(title_row(
            words.get(kind.title()),
            kind.step(card, words),
            cx,
        ))
        .children(kind.content(on))
        .children(
            card.hindrance
                .map(|hindrance| note(&hindered(hindrance, source, words), cx)),
        )
        .children(
            card.problem
                .and_then(went_wrong)
                .map(|problem| warning(words.get(problem), cx)),
        )
        .when(card.is_sending(), |this| {
            this.child(note(words.get(Text::SendingAnswer), cx))
        })
        .when(too_old, |this| {
            this.child(Command::new("request-update-command", UPDATE, words))
        })
        .when(offers_terminal, |this| {
            this.child(open_terminal(on.viewer, words, cx))
        })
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

pub const REQUEST_BOX: Token = Token::SurfaceRaised;

pub fn boxed(cx: &App) -> Div {
    div()
        .w_full()
        .rounded(layout::CONTROL_RADIUS)
        .border_1()
        .border_color(cx.theme().border)
        .bg(theme::color(REQUEST_BOX, cx))
}

pub fn giving_way() -> Div {
    v_flex().w_full().flex_initial().min_h_0()
}

pub fn washed(cx: &App) -> Div {
    giving_way()
        .max_w(layout::REQUEST_WIDTH)
        .gap(layout::GAP)
        .p(layout::CARD_INSET)
        .rounded(habits(cx).card_radius)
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

pub fn open_terminal(viewer: &Viewer, words: &Words, cx: &App) -> Div {
    h_flex().child(terminal_button(viewer, words).plain(cx))
}

pub fn terminal_button(viewer: &Viewer, words: &Words) -> Button {
    let viewer = viewer.clone();
    Button::new("request-open-terminal")
        .icon(MoreIcons::SquareTerminal)
        .label(words.get(Text::OpenTerminal))
        .on_click(move |_, _, cx| app::act_later(&viewer, ViewAct::ShowTerminal, cx))
}

pub fn is_short(window: &Window) -> bool {
    window.viewport_size().height < layout::SHORT_WINDOW
}

fn hindered(hindrance: Hindrance, source: Source, words: &Words) -> String {
    let text = match hindrance {
        Hindrance::OnlyInTerminal if source.is_elsewhere => Text::OnlyInSource,
        Hindrance::ReadOnly => Text::CanOnlyLook,
        Hindrance::OnlyInTerminal => Text::OnlyInTerminal,
        Hindrance::Offline => Text::CannotAnswerOffline,
        Hindrance::HostTooOld => Text::UpdateToAnswer,
        Hindrance::Herdr => Text::HerdrToAnswer,
        Hindrance::Source(_) => Text::SourceToAnswer,
        Hindrance::Changed => Text::WaitingForNewScreen,
    };
    words.about(text, source.name)
}

fn went_wrong(problem: Problem) -> Option<Text> {
    match problem {
        Problem::NotSent => Some(Text::AnswerNotSent),
        Problem::NotAccepted => Some(Text::AnswerNotAccepted),
        Problem::MaybeNotReceived => Some(Text::AnswerMaybeLost),
        Problem::ChangedBeforeAllowing => None,
    }
}
