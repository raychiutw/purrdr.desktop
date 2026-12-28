use gpui_kit::component::button::Button;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, div};
use purrdr_desktop_core::{
    Action, ConnectionId, Host, HostStatus, HostTrouble, MethodTrouble, Pause, Text,
};

use crate::connections_page::name_of;
use crate::host_status::{help, told};
use crate::parts::{Words, card, note, paragraph, warning};
use crate::{app, layout};

pub fn status(host: &Host, words: &Words) -> String {
    if host.nothing_works() {
        return words.get(Text::NothingWorks).to_owned();
    }
    match host.status {
        HostStatus::Connected => using_instead(host, words),
        _ => None,
    }
    .unwrap_or_else(|| words.get(help(host)).to_owned())
}

pub fn can_retry(host: &Host) -> bool {
    told(host.status).can_retry || host.nothing_works()
}

fn using_instead(host: &Host, words: &Words) -> Option<String> {
    let connections = &host.connections;
    let instead = name_of(connections, &host.using_instead()?.id, words);
    let current = name_of(connections, &connections.current().id, words);
    let told = words.about(Text::UsingInstead, &instead);
    Some(told.replace("{current}", &current))
}

pub fn notice(host: &Host, words: &Words, cx: &App) -> Option<Div> {
    let told = using_instead(host, words)?;
    let connections = &host.connections;
    let current = name_of(connections, &connections.current().id, words);
    let id = host.id.clone();
    let paused = host.trouble_of(&connections.current().id);
    let paused = paused.is_some_and(|trouble| trouble.pause == Some(Pause::UntilFixed));
    let what_next = if paused {
        Text::WhenFixedSwitchBack
    } else {
        Text::WhenItGoesBack
    };
    let shown = v_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .p(layout::CARD_INSET)
        .rounded(layout::CARD_RADIUS)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
        .child(paragraph(&told))
        .child(note(words.get(what_next), cx))
        .child(
            h_flex().justify_end().child(
                Button::new("switch-back")
                    .outline()
                    .label(words.get(Text::SwitchBack))
                    .accessibility_label(words.about(Text::SwitchBackTo, &current))
                    .on_click(move |_, _, cx| {
                        app::apply_later(Action::SwitchBack(id.clone()), cx);
                    }),
            ),
        );
    Some(shown)
}

pub fn choices(host: &Host, is_settled: bool, words: &Words, cx: &App) -> Option<Div> {
    let connections = &host.connections;
    if !connections.has_others() {
        return None;
    }
    let tries_others = connections.tries_others();
    let others = Choice {
        id: "try-other-connections",
        name: Text::TryOthers,
        told: Text::HowTryingOthersWorks,
        is_on: tries_others,
        is_open: is_settled,
        action: Action::TryOtherConnections,
    };
    let relay = Choice {
        id: "try-relay-too",
        name: Text::TryRelayToo,
        told: Text::RelayHasLimits,
        is_on: connections.tries_relay(),
        is_open: is_settled && tries_others,
        action: Action::TryRelayToo,
    };
    let shown = card(cx).p_0().child(others.element(host, words, cx)).when(
        connections.has_relay(),
        |shown| {
            let relay = relay.element(host, words, cx);
            shown.child(relay.border_t_1().border_color(cx.theme().border))
        },
    );
    Some(shown)
}

struct Choice {
    id: &'static str,
    name: Text,
    told: Text,
    is_on: bool,
    is_open: bool,
    action: fn(purrdr_desktop_core::HostId, bool) -> Action,
}

impl Choice {
    fn element(self, host: &Host, words: &Words, cx: &App) -> Div {
        let id = host.id.clone();
        let action = self.action;
        h_flex()
            .w_full()
            .items_start()
            .gap(layout::WIDE_GAP)
            .px(layout::CARD_INSET)
            .py(layout::WIDE_GAP)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(layout::TIGHT_GAP)
                    .child(words.get(self.name))
                    .child(note(words.get(self.told), cx)),
            )
            .child(
                div().flex_none().child(
                    Switch::new(self.id)
                        .checked(self.is_on)
                        .disabled(!self.is_open)
                        .accessibility_label(words.get(self.name))
                        .on_change(move |is_on, _, cx| {
                            app::apply_later(action(id.clone(), *is_on), cx);
                        }),
                ),
            )
    }
}

pub fn trouble(host: &Host, method: &ConnectionId, words: &Words, cx: &App) -> Option<AnyElement> {
    let MethodTrouble { why, pause, .. } = host.trouble_of(method)?;
    let reason = words.get(match why {
        HostStatus::Troubled(HostTrouble::DifferentHost) => Text::MethodLeadsElsewhere,
        HostStatus::Troubled(HostTrouble::Removed) | HostStatus::CredentialsMissing => {
            Text::MethodNotSignedIn
        }
        why => told(*why).help,
    });
    let about = |text| words.get(text).replace("{reason}", reason);
    Some(match pause {
        None => note(reason, cx).into_any_element(),
        Some(Pause::ForNow) => note(&about(Text::MethodRests), cx).into_any_element(),
        Some(Pause::UntilFixed) => warning(&about(Text::MethodPaused), cx).into_any_element(),
    })
}

pub fn is_paused(host: &Host, method: &ConnectionId) -> bool {
    let trouble = host.trouble_of(method);
    trouble.is_some_and(|trouble| trouble.pause.is_some())
}
