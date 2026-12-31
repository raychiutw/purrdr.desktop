use std::cmp::Ordering;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, ElementId, FontWeight, Role, div};
use purrdr_desktop_core::{Action, Host, HostId, HostPart, Text, Token, UpkeepAct, UpkeepTrouble};

use crate::controls::ButtonLook as _;
use crate::parts::{Words, bordered_card, card, explained, labelled, small_note};
use crate::system::habits;
use crate::{app, layout, theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Busy,
    Good,
    Info,
    Caution,
    Trouble,
}

impl Mark {
    fn title_color(self) -> Token {
        match self {
            Self::Trouble => Token::Destructive,
            Self::Busy | Self::Good | Self::Info | Self::Caution => Token::Ink,
        }
    }
}

pub struct Door {
    pub id: ElementId,
    pub part: HostPart,
    pub name: String,
    pub value: Option<String>,
    pub told: Option<Text>,
    pub opens_offline: bool,
}

pub fn act(host: &HostId, act: UpkeepAct, cx: &mut App) {
    app::apply_later(Action::OnHost(host.clone(), act), cx);
}

pub fn door(door: Door, host: &Host, words: &Words, cx: &App) -> Button {
    let Door {
        id,
        part,
        name,
        value,
        told,
        opens_offline,
    } = door;
    let is_open = host.is_reached || opens_offline;
    let last = value.as_ref().filter(|_| !is_open);
    let last = last.map(|value| words.about(Text::LastTimeItWas, value));
    let told = last.or_else(|| told.map(|told| words.get(told).to_owned()));
    let value = value.filter(|_| is_open);
    let label: Vec<_> = [Some(name.as_str()), value.as_deref(), told.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    let host = host.id.clone();
    Button::new(id)
        .ghost()
        .w_full()
        .h_auto()
        .px(layout::CARD_INSET)
        .py(layout::GAP)
        .rounded(habits(cx).card_radius)
        .accessibility_label(label.join(", "))
        .disabled(!is_open)
        .child(
            h_flex()
                .w_full()
                .gap(layout::WIDE_GAP)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .items_start()
                        .child(name)
                        .children(told.map(|told| small_note(&told, cx))),
                )
                .child(
                    h_flex()
                        .flex_none()
                        .gap(layout::GAP)
                        .text_color(cx.theme().muted_foreground)
                        .children(value)
                        .when(is_open, |shown| {
                            shown.child(Icon::new(IconName::ChevronRight).small())
                        }),
                ),
        )
        .on_click(move |_, _, cx| act(&host, UpkeepAct::Show(part.clone()), cx))
}

pub fn doors(doors: impl IntoIterator<Item = Button>, cx: &App) -> Div {
    let doors = doors.into_iter().enumerate();
    card(cx).p_0().children(doors.map(|(place, door)| {
        v_flex()
            .w_full()
            .when(place > 0, |row| row.child(divider(cx)))
            .child(door)
    }))
}

fn done<Step: Ord>(step: Step, now: Step) -> Text {
    match step.cmp(&now) {
        Ordering::Less => Text::StepDone,
        Ordering::Equal => Text::StepNow,
        Ordering::Greater => Text::StepLater,
    }
}

pub fn steps<Step: Copy + Ord>(
    name: Text,
    steps: impl IntoIterator<Item = (Step, Text)>,
    now: Step,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let accent = theme::color(Token::AccentText, cx);
    let quiet = cx.theme().muted_foreground;
    let steps = steps.into_iter().map(|(step, name)| {
        let name = words.get(name);
        let result = words.get(done(step, now));
        let mark = if step < now {
            let check = Icon::new(IconName::Check).small().text_color(accent);
            Some(check.into_any_element())
        } else {
            let spinner = Spinner::new().small().color(accent);
            (step == now).then(|| spinner.into_any_element())
        };
        labelled(name, Role::ListItem, format!("{name}, {result}").into())
            .flex()
            .items_center()
            .gap(layout::GAP)
            .when(step > now, |row| row.text_color(quiet))
            .child(
                h_flex()
                    .flex_none()
                    .justify_center()
                    .size(layout::PART_MARK)
                    .children(mark),
            )
            .child(div().flex_1().min_w_0().child(name))
    });
    labelled("steps", Role::List, words.get(name).into())
        .flex()
        .flex_col()
        .w_full()
        .gap(layout::TAG_GAP)
        .children(steps)
        .into_any_element()
}

pub fn divider(cx: &App) -> Div {
    div()
        .mx(layout::CARD_INSET)
        .h(layout::LINE)
        .bg(cx.theme().border)
}

pub fn group(rows: impl IntoIterator<Item = AnyElement>, cx: &App) -> Div {
    let rows = rows.into_iter().enumerate();
    card(cx).p_0().children(rows.map(|(place, row)| {
        v_flex()
            .w_full()
            .when(place > 0, |shown| shown.child(divider(cx)))
            .child(
                h_flex()
                    .w_full()
                    .gap(layout::WIDE_GAP)
                    .px(layout::CARD_INSET)
                    .py(layout::GAP)
                    .child(row),
            )
    }))
}

pub fn fact(name: Text, value: &str, next: Option<Button>, words: &Words, cx: &App) -> Div {
    let name = words.get(name);
    let label = format!("{name}, {value}");
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(
            labelled(name, Role::Label, label.into())
                .flex()
                .flex_1()
                .min_w_0()
                .justify_between()
                .gap(layout::WIDE_GAP)
                .child(div().flex_none().child(name))
                .child(
                    div()
                        .min_w_0()
                        .text_color(cx.theme().muted_foreground)
                        .child(value.to_owned()),
                ),
        )
        .children(next.map(Button::flex_none))
}

pub fn mark(mark: Mark, cx: &App) -> AnyElement {
    let color = match mark {
        Mark::Busy | Mark::Good => theme::color(Token::AccentText, cx),
        Mark::Info => cx.theme().muted_foreground,
        Mark::Caution => theme::color(Token::StatusNeedsYou, cx),
        Mark::Trouble => cx.theme().danger,
    };
    let icon = match mark {
        Mark::Busy => return Spinner::new().small().color(color).into_any_element(),
        Mark::Good => IconName::Check,
        Mark::Info => IconName::Info,
        Mark::Caution | Mark::Trouble => IconName::TriangleAlert,
    };
    Icon::new(icon).small().text_color(color).into_any_element()
}

pub fn outcome(
    shown: Mark,
    title: &str,
    told: Option<&str>,
    next: Option<Button>,
    cx: &App,
) -> Div {
    let label = match told {
        Some(told) => format!("{title} {told}"),
        None => title.to_owned(),
    };
    let id = format!("outcome {title}");
    outcome_read_as(id, label, shown, title, told, next, cx)
}

pub fn outcome_read_as(
    id: impl Into<ElementId>,
    label: String,
    shown: Mark,
    title: &str,
    told: Option<&str>,
    next: Option<Button>,
    cx: &App,
) -> Div {
    let title = div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::color(shown.title_color(), cx))
        .child(title.to_owned());
    bordered_card(cx).child(
        h_flex()
            .w_full()
            .items_start()
            .gap(layout::WIDE_GAP)
            .child(
                div()
                    .flex_none()
                    .pt(layout::TIGHT_GAP)
                    .child(mark(shown, cx)),
            )
            .child(
                labelled(id, Role::Status, label.into())
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(layout::TIGHT_GAP)
                    .child(title)
                    .children(told.map(|told| {
                        let quiet = cx.theme().muted_foreground;
                        div().text_color(quiet).child(told.to_owned())
                    })),
            )
            .children(next.map(Button::flex_none)),
    )
}

pub fn check_again(host: &HostId, words: &Words, cx: &App) -> Button {
    let host = host.clone();
    Button::new("check-host-again")
        .plain(cx)
        .label(words.get(Text::CheckAgain))
        .on_click(move |_, _, cx| act(&host, UpkeepAct::CheckAgain, cx))
}

pub fn read_only(host: &Host, words: &Words, cx: &App) -> Option<Div> {
    let quiet = cx.theme().muted_foreground;
    let title = words.get(Text::ReadOnlyDevice);
    let why = words.get(Text::WhyReadOnly);
    host.read_only
        .then(|| explained(MoreIcons::Lock, quiet, title, why, None, cx))
}

pub fn offline(host: &Host, words: &Words, cx: &App) -> Option<Div> {
    let title = words.get(Text::HostNotReachedNow);
    let told = words.get(Text::WhatIsShownIsOld);
    (!host.is_reached).then(|| outcome(Mark::Info, title, Some(told), None, cx))
}

pub fn why(trouble: UpkeepTrouble) -> Text {
    match trouble {
        UpkeepTrouble::Offline => Text::UpkeepOffline,
        UpkeepTrouble::ReadOnly => Text::WhyReadOnly,
        UpkeepTrouble::HostTooOld => Text::UpkeepNeedsUpdate,
        UpkeepTrouble::HostBusy => Text::UpkeepHostBusy,
        UpkeepTrouble::NotManaged => Text::NotTheInstalledCopy,
        UpkeepTrouble::AlreadyUpdating => Text::AlreadyUpdating,
        UpkeepTrouble::Unsure => Text::UpkeepUnsure,
        UpkeepTrouble::Failed => Text::UpkeepFailed,
    }
}

pub fn not_read(host: &Host, trouble: UpkeepTrouble, words: &Words, cx: &App) -> Div {
    let title = words.get(Text::CouldNotRead);
    let again = check_again(&host.id, words, cx);
    let told = words.get(why(trouble));
    outcome(Mark::Trouble, title, Some(told), Some(again), cx)
}

pub fn reading(words: &Words, cx: &App) -> Div {
    outcome(Mark::Busy, words.get(Text::ReadingFromHost), None, None, cx)
}

pub fn too_old(host: &Host, title: Text, words: &Words, cx: &App) -> Div {
    let id = host.id.clone();
    let next = Button::new("go-to-host-service")
        .plain(cx)
        .label(words.asking(Text::UpdateHostServiceEllipsis, cx))
        .disabled(!host.is_reached)
        .on_click(move |_, _, cx| act(&id, UpkeepAct::Show(HostPart::HostService), cx));
    outcome(Mark::Info, words.get(title), None, Some(next), cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_failure_has_a_red_title() {
        assert_eq!(Mark::Trouble.title_color(), Token::Destructive);
        for calm in [Mark::Busy, Mark::Good, Mark::Info, Mark::Caution] {
            assert_eq!(calm.title_color(), Token::Ink, "{calm:?}");
        }
    }
}
