use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Selectable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Background, Div, FontWeight, Pixels, Role, SharedString, Window, div,
    pattern_slash, px,
};
use jiff::civil::Date;
use purrdr_desktop_core::{
    Action, DayTraffic, HostTraffic, NetworkTraffic, State, Text, Token, TrafficAct, TrafficPeriod,
    told_bytes, told_date,
};

use crate::controls::ButtonLook as _;
use crate::menu::{Choice, Menu, pop_up_button};
use crate::parts::{Words, bordered_card, heading, labelled, set_apart, small_note};
use crate::system::habits;
use crate::system_panels::Question;
use crate::upkeep_parts::group;
use crate::{app, host_icon, layout, theme};

fn act(act: TrafficAct, cx: &mut App) {
    app::apply_later(Action::OnTraffic(act), cx);
}

pub fn section(state: &State, words: &Words, cx: &App) -> Div {
    let traffic = &state.traffic;
    let shown = v_flex().w_full().gap(layout::GAP);
    if traffic.is_empty() {
        let empty = bordered_card(cx)
            .items_center()
            .py(layout::WIDE_GAP)
            .child(small_note(words.get(Text::NoTrafficYet), cx));
        return shown
            .child(heading(words.get(Text::NetworkTraffic), layout::BODY_TEXT))
            .child(set_apart("no-traffic", empty));
    }
    shown
        .child(title(traffic, words, cx))
        .child(chart(traffic, words, cx))
        .child(table(traffic, words, cx))
        .child(foot(traffic, words, cx))
}

fn title(traffic: &NetworkTraffic, words: &Words, cx: &App) -> Div {
    let tab = |name| Tab::new().label(words.get(name));
    let periods = TabBar::new("traffic-period")
        .segmented()
        .when(habits(cx).mac_look, |tabs| tabs.rounded_full())
        .selected_index(usize::from(traffic.period == TrafficPeriod::Month))
        .on_click(|place, _, cx| {
            let period = match place {
                1 => TrafficPeriod::Month,
                _ => TrafficPeriod::Week,
            };
            act(TrafficAct::ShowPeriod(period), cx);
        })
        .child(tab(Text::SevenDaysOfTraffic))
        .child(tab(Text::ThirtyDaysOfTraffic));
    let name = words.get(Text::TrafficDays).into();
    h_flex()
        .w_full()
        .justify_between()
        .gap(layout::WIDE_GAP)
        .child(heading(words.get(Text::NetworkTraffic), layout::BODY_TEXT))
        .child(
            h_flex()
                .flex_none()
                .gap(layout::GAP)
                .child(which_host(traffic, words, cx))
                .child(
                    labelled("traffic-periods", Role::Group, name)
                        .flex_none()
                        .child(periods),
                ),
        )
}

fn which_host(traffic: &NetworkTraffic, words: &Words, cx: &App) -> AnyElement {
    let every = words.get(Text::EveryHost);
    let hosts = traffic.hosts.iter();
    let hosts = hosts.map(|host| (Some(host.host.clone()), host.name.clone()));
    let choices: Vec<_> = [(None, every.to_owned())]
        .into_iter()
        .chain(hosts)
        .collect();
    let only = traffic.only.clone();
    let shown = choices.iter().find(|(host, _)| *host == only);
    let shown = shown.map_or_else(|| every.to_owned(), |(_, name)| name.clone());
    let label = format!("{}: {shown}", words.get(Text::TrafficHosts));
    let menu = move |_: &mut Window, _: &mut App| {
        let mut menu = Menu::new();
        for (place, (host, name)) in choices.iter().enumerate() {
            if place == 1 {
                menu = menu.separator();
            }
            let (chosen, is_current) = (host.clone(), *host == only);
            menu = menu.choice(
                Choice::new(name.clone())
                    .checked(is_current)
                    .on_choose(move |_, cx| act(TrafficAct::ShowHost(chosen.clone()), cx)),
            );
        }
        menu
    };
    pop_up_button("traffic-host", label, shown, false, menu, cx)
}

fn received(cx: &App) -> Background {
    theme::color(Token::AccentText, cx).into()
}

fn sent(cx: &App) -> Background {
    pattern_slash(
        theme::color(Token::AccentText, cx),
        layout::STRIPE,
        layout::STRIPE_GAP,
    )
}

fn today(traffic: &NetworkTraffic) -> Date {
    traffic.days.last().map(|day| day.date).unwrap_or_default()
}

fn chart(traffic: &NetworkTraffic, words: &Words, cx: &App) -> Div {
    let step = traffic.step();
    let days = traffic.days.iter().enumerate();
    let bars = days.map(|(place, day)| bar(place, day, traffic, words, cx));
    let lines = [0., 0.5, 1.].map(|share| {
        let line = div().absolute().w_full().h(layout::LINE);
        line.top(layout::TRAFFIC_CHART * share)
            .bg(cx.theme().border)
    });
    let quiet = cx.theme().muted_foreground;
    let scale = [2, 1, 0].map(|times| {
        div()
            .text_right()
            .child(told_bytes(step.saturating_mul(times)))
    });
    let last = traffic.days.len() - 1;
    let marks = traffic.days.iter().enumerate().map(|(place, day)| {
        let is_marked = traffic.period == TrafficPeriod::Week || (last - place).is_multiple_of(7);
        let mark = div().flex_1().min_w_0().flex().justify_center();
        mark.children(is_marked.then(|| {
            let date = format!("{}/{}", day.date.month(), day.date.day());
            div()
                .flex_none()
                .whitespace_nowrap()
                .when(place == traffic.chosen, |mark| {
                    mark.font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                })
                .child(date)
        }))
    });
    bordered_card(cx)
        .gap(layout::GAP)
        .children(
            traffic
                .chosen_day()
                .map(|day| day_told(day, traffic, words, cx)),
        )
        .child(
            h_flex()
                .w_full()
                .items_start()
                .gap(layout::TAG_GAP)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .h(layout::TRAFFIC_CHART)
                                .children(lines)
                                .child(h_flex().size_full().items_end().children(bars)),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .pt(layout::TIGHT_GAP)
                                .text_size(layout::RING_KIND_TEXT)
                                .text_color(quiet)
                                .children(marks),
                        ),
                )
                .child(
                    v_flex()
                        .flex_none()
                        .w(layout::TRAFFIC_SCALE)
                        .h(layout::TRAFFIC_CHART)
                        .justify_between()
                        .text_size(layout::RING_KIND_TEXT)
                        .text_color(quiet)
                        .children(scale),
                ),
        )
}

fn day_told(day: &DayTraffic, traffic: &NetworkTraffic, words: &Words, cx: &App) -> Div {
    let date = told_date(day.date, today(traffic), words.0);
    let label = in_words(day, traffic, words);
    let part = |name, bytes| format!("{} {}", words.get(name), told_bytes(bytes));
    let key = |name, color: Background| {
        h_flex()
            .gap(layout::TAG_GAP)
            .child(
                div()
                    .size(layout::TRAFFIC_KEY)
                    .border_1()
                    .border_color(theme::color(Token::AccentText, cx))
                    .bg(color),
            )
            .child(words.get(name))
    };
    h_flex()
        .w_full()
        .justify_between()
        .gap(layout::WIDE_GAP)
        .text_size(layout::SMALL_TEXT)
        .child(
            labelled("chosen-day", Role::Status, label.into())
                .flex()
                .gap(layout::WIDE_GAP)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(date))
                .child(part(Text::TrafficReceived, day.received))
                .child(part(Text::TrafficSent, day.sent)),
        )
        .child(
            h_flex()
                .flex_none()
                .gap(layout::WIDE_GAP)
                .text_color(cx.theme().muted_foreground)
                .child(key(Text::TrafficReceived, received(cx)))
                .child(key(Text::TrafficSent, sent(cx))),
        )
}

fn in_words(day: &DayTraffic, traffic: &NetworkTraffic, words: &Words) -> String {
    let date = told_date(day.date, today(traffic), words.0);
    words
        .about(Text::TrafficOfDay, &date)
        .replace("{received}", &told_bytes(day.received))
        .replace("{sent}", &told_bytes(day.sent))
}

#[expect(clippy::cast_precision_loss, reason = "只用來畫高度")]
fn height(bytes: u64, step: u64) -> Pixels {
    let shown = layout::TRAFFIC_CHART * (bytes as f32 / step.saturating_mul(2).max(1) as f32);
    match bytes {
        0 => px(0.),
        _ => shown.max(layout::LEAST_BAR),
    }
}

fn bar(
    place: usize,
    day: &DayTraffic,
    traffic: &NetworkTraffic,
    words: &Words,
    cx: &App,
) -> Button {
    let (date, step) = (day.date, traffic.step());
    let is_chosen = place == traffic.chosen;
    let color = theme::color(Token::AccentText, cx);
    let label = SharedString::from(in_words(day, traffic, words));
    let part = |bytes, color: Background| {
        div()
            .w_full()
            .max_w(layout::TRAFFIC_BAR)
            .h(height(bytes, step))
            .bg(color)
    };
    Button::new(("traffic-day", place))
        .ghost()
        .selected(is_chosen)
        .toggled(is_chosen)
        .flex_1()
        .min_w_0()
        .h_full()
        .px(layout::BARELY)
        .py(px(0.))
        .accessibility_label(label.clone())
        .tooltip(label)
        .on_click(move |_, _, cx| act(TrafficAct::ChooseDay(date), cx))
        .child(
            v_flex()
                .size_full()
                .items_center()
                .justify_end()
                .child(
                    part(day.sent, sent(cx))
                        .when(day.sent > 0, |part| part.border_1().border_color(color)),
                )
                .child(part(day.received, received(cx))),
        )
}

fn table(traffic: &NetworkTraffic, words: &Words, cx: &App) -> Div {
    let quiet = cx.theme().muted_foreground;
    let cell = || div().w(layout::TRAFFIC_COLUMN).flex_none().text_right();
    let head = h_flex()
        .w_full()
        .gap(layout::GAP)
        .text_size(layout::SMALL_TEXT)
        .text_color(quiet)
        .child(div().flex_1().child(words.get(Text::Host)))
        .child(cell().child(words.get(Text::TrafficReceived)))
        .child(cell().child(words.get(Text::TrafficSent)));
    let hosts = traffic.hosts.iter().enumerate();
    let hosts = hosts.map(|(place, host)| {
        let HostTraffic { received, sent, .. } = host;
        let (received, sent) = (told_bytes(*received), told_bytes(*sent));
        let label = words
            .about(Text::TrafficOfDay, &host.name)
            .replace("{received}", &received)
            .replace("{sent}", &sent);
        labelled(("traffic-of", place), Role::Label, label.into())
            .flex()
            .items_center()
            .w_full()
            .gap(layout::GAP)
            .child(host_icon::badge(host.icon, layout::SMALL_HOST_ICON, cx))
            .child(div().flex_1().min_w_0().truncate().child(host.name.clone()))
            .child(cell().child(received))
            .child(cell().child(sent))
            .into_any_element()
    });
    group([head.into_any_element()].into_iter().chain(hosts), cx)
}

fn foot(traffic: &NetworkTraffic, words: &Words, cx: &App) -> Div {
    let words = *words;
    let since = traffic.since.unwrap_or_else(|| today(traffic));
    let since = told_date(since, today(traffic), words.0);
    let reset = Button::new("reset-traffic")
        .plain(cx)
        .flex_none()
        .label(words.asking(Text::ResetTrafficEllipsis, cx))
        .on_click(move |_, window, cx| {
            Question::new(
                words.get(Text::AskToResetTraffic),
                words.get(Text::WhatResettingTrafficDoes),
                words.get(Text::ResetTraffic),
            )
            .or(words.get(Text::Cancel))
            .destructive()
            .ask(window, cx, |_, cx| act(TrafficAct::Reset, cx));
        });
    h_flex()
        .w_full()
        .items_start()
        .gap(layout::WIDE_GAP)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(layout::TIGHT_GAP)
                .child(small_note(&words.about(Text::TrafficSince, &since), cx))
                .child(small_note(words.get(Text::TrafficIsMessages), cx)),
        )
        .child(reset)
}
