use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, ClickEvent, Div, ElementId, Window};
use purrdr_desktop_core::{
    Action, RelayAct, RelayService, RelayStanding, State, Text, Token, TokenNotice,
};

use crate::controls::ButtonLook as _;
use crate::parts::{Words, card, heading, set_apart, small_note, text_button};
use crate::relay_upkeep::farewell;
use crate::system::habits;
use crate::upkeep_parts::{Mark, divider, outcome};
use crate::{app, layout, theme};

pub fn act(act: RelayAct, cx: &mut App) {
    app::apply_later(Action::OnRelay(act), cx);
}

pub fn shown_address(address: &str) -> &str {
    address.strip_prefix("https://").unwrap_or(address)
}

pub fn told_standing(standing: RelayStanding) -> Option<Text> {
    match standing {
        RelayStanding::Current => Some(Text::RelayUpToDate),
        RelayStanding::HasUpdate => Some(Text::RelayHasUpdate),
        RelayStanding::NewerThanPurrdr | RelayStanding::Unknown => None,
    }
}

fn in_brief(service: &RelayService, words: &Words) -> String {
    let version = match &service.version {
        Some(version) => words
            .get(Text::RelayVersionIs)
            .replace("{version}", version),
        None => words.get(Text::RelayVersionUnknown).to_owned(),
    };
    let has_update = service.standing == RelayStanding::HasUpdate;
    let has_update = has_update.then(|| words.get(Text::RelayHasUpdate).to_owned());
    let used = match service.hosts.len() {
        0 => words.get(Text::RelayUsedByNone).to_owned(),
        1 => words.get(Text::RelayUsedByOne).to_owned(),
        count => words.counted(Text::RelayUsedBy, count),
    };
    let parts = [Some(version), has_update, Some(used)];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

fn door(id: impl Into<ElementId>, name: &str, told: &str, cx: &App) -> Button {
    Button::new(id)
        .ghost()
        .w_full()
        .h_auto()
        .px(layout::CARD_INSET)
        .py(layout::GAP)
        .rounded(habits(cx).card_radius)
        .accessibility_label(format!("{name}, {told}"))
        .child(
            h_flex()
                .w_full()
                .gap(layout::WIDE_GAP)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .items_start()
                        .child(name.to_owned())
                        .child(small_note(told, cx)),
                )
                .child(
                    Icon::new(IconName::ChevronRight)
                        .small()
                        .flex_none()
                        .text_color(cx.theme().muted_foreground),
                ),
        )
}

pub fn renew(id: impl Into<ElementId>, address: &str, words: &Words, cx: &App) -> Button {
    let address = address.to_owned();
    Button::new(id)
        .plain(cx)
        .label(words.asking(Text::RenewTokenEllipsis, cx))
        .on_click(move |_, _, cx| act(RelayAct::RenewToken(address.clone()), cx))
}

pub fn token_notice(place: usize, service: &RelayService, words: &Words, cx: &App) -> Option<Div> {
    let notice = service.token.as_ref()?.notice?;
    let (mark, title, next) = match notice {
        TokenNotice::DaysLeft(days) => {
            let title = match days {
                0 => words.get(Text::TokenExpiresToday).to_owned(),
                1 => words.get(Text::TokenExpiresTomorrow).to_owned(),
                days => words.counted(Text::TokenExpiresIn, days),
            };
            (Mark::Caution, title, Text::RenewTokenNext)
        }
        TokenNotice::Expired => {
            let title = words.get(Text::TokenHasExpired).to_owned();
            (Mark::Trouble, title, Text::RenewDeadTokenNext)
        }
        TokenNotice::NoLongerWorks => {
            let title = words.get(Text::TokenNoLongerWorks).to_owned();
            (Mark::Trouble, title, Text::RenewDeadTokenNext)
        }
    };
    let renew = renew(("renew-expiring-token", place), &service.address, words, cx);
    Some(outcome(
        mark,
        &title,
        Some(words.get(next)),
        Some(renew),
        cx,
    ))
}

pub fn services(state: &State, words: &Words, cx: &App) -> Div {
    let services = state.relays.iter().enumerate();
    let notices = services
        .clone()
        .filter_map(|(place, service)| token_notice(place, service, words, cx));
    let rows = services.map(|(place, service)| {
        let address = service.address.clone();
        let name = shown_address(&service.address);
        let row = door(("show-relay", place), name, &in_brief(service, words), cx)
            .on_click(move |_, _, cx| act(RelayAct::Show(address.clone()), cx));
        v_flex()
            .w_full()
            .when(place > 0, |shown| shown.child(divider(cx)))
            .child(row)
    });
    let set_up = |_: &ClickEvent, _: &mut Window, cx: &mut App| {
        act(RelayAct::SetUp, cx);
    };
    let another = match state.relays.is_empty() {
        true => {
            let (name, told) = (Text::RelayNotSetUp, Text::WhatRelayDoes);
            door("set-up-relay", words.get(name), words.get(told), cx)
                .on_click(set_up)
                .into_any_element()
        }
        false => h_flex()
            .w_full()
            .px(layout::CARD_INSET)
            .py(layout::GAP)
            .child(
                text_button("set-up-relay", theme::color(Token::AccentText, cx), cx)
                    .label(words.asking(Text::SetUpAnotherRelayEllipsis, cx))
                    .on_click(set_up),
            )
            .into_any_element(),
    };
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(heading(words.get(Text::RelayServices), layout::BODY_TEXT))
        .children(farewell(state, words, cx))
        .children(
            notices
                .enumerate()
                .map(|(place, it)| set_apart(("token-notice", place), it)),
        )
        .child(
            card(cx)
                .p_0()
                .children(rows)
                .when(!state.relays.is_empty(), |card| card.child(divider(cx)))
                .child(another),
        )
}
