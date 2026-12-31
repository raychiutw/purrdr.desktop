use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, div};
use purrdr_desktop_core::{Action, ConnectionId, Host, MethodTrouble, Pause, Text};

use crate::connections_page::{is_settled, name_of};
use crate::controls::{ButtonLook as _, Switch};
use crate::host_status::{told, why_not};
use crate::parts::{Words, bordered_card, card, note, paragraph, small_note, small_trouble};
use crate::{app, layout};

pub fn can_retry(host: &Host) -> bool {
    told(host).can_retry || host.nothing_works()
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
    let shown = bordered_card(cx)
        .child(paragraph(&told))
        .child(note(words.get(what_next), cx))
        .child(
            h_flex().justify_end().child(
                Button::new("switch-back")
                    .plain(cx)
                    .label(words.get(Text::SwitchBack))
                    .accessibility_label(words.about(Text::SwitchBackTo, &current))
                    .on_click(move |_, _, cx| {
                        app::apply_later(Action::SwitchBack(id.clone()), cx);
                    }),
            ),
        );
    Some(shown)
}

pub fn offer(host: &Host, words: &Words, cx: &App) -> Option<Div> {
    if !host.asks_about_backup {
        return None;
    }
    let answer = |button: Button, action: Action| {
        button.on_click(move |_, _, cx| app::apply_later(action.clone(), cx))
    };
    let decline = Button::new("decline-backup")
        .plain(cx)
        .label(words.get(Text::DoNotTryOthers));
    let accept = Button::new("accept-backup")
        .main(cx)
        .label(words.get(Text::TurnOn));
    let shown = bordered_card(cx)
        .child(paragraph(words.get(Text::OfferToTryOthers)))
        .child(
            h_flex()
                .justify_end()
                .gap(layout::GAP)
                .child(answer(decline, Action::DeclineBackup(host.id.clone())))
                .child(answer(
                    accept,
                    Action::TryOtherConnections(host.id.clone(), true),
                )),
        );
    Some(shown)
}

pub fn choices(host: &Host, words: &Words, cx: &App) -> Option<Div> {
    let connections = &host.connections;
    if !connections.has_others() {
        return None;
    }
    let is_settled = is_settled(host);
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
                    .child(small_note(words.get(self.told), cx)),
            )
            .child(
                div().flex_none().child(
                    Switch::new(
                        self.id,
                        words.get(self.name),
                        self.is_on,
                        move |is_on, _, cx| {
                            app::apply_later(action(id.clone(), is_on), cx);
                        },
                    )
                    .disabled(!self.is_open),
                ),
            )
    }
}

pub fn trouble(host: &Host, method: &ConnectionId, words: &Words, cx: &App) -> Option<AnyElement> {
    let MethodTrouble { why, pause, .. } = host.trouble_of(method)?;
    let reason = words.get(why_not(host, *why));
    let about = |text| words.get(text).replace("{reason}", reason);
    let told = match pause {
        None => reason.to_owned(),
        Some(Pause::ForNow) => about(Text::MethodRests),
        Some(Pause::UntilFixed) => about(Text::MethodPaused),
    };
    Some(small_trouble(&told, cx).into_any_element())
}

pub fn is_paused(host: &Host, method: &ConnectionId) -> bool {
    let trouble = host.trouble_of(method);
    trouble.is_some_and(|trouble| trouble.pause.is_some())
}
