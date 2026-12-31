use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, Role, div};
use purrdr_desktop_core::{Action, LinkedHost, Text, Token};

use crate::add_host::{self, cancel};
use crate::controls::ButtonLook as _;
use crate::parts::{Words, bordered_card, heading, labelled, note, row};
use crate::{app, layout, theme};

pub fn page(host: &LinkedHost, words: &Words, cx: &App) -> Div {
    let is_only_over_relay = host.addresses.is_empty();
    let addresses = match is_only_over_relay {
        true => told(
            "linked-address",
            Text::HostAddress,
            &[words.get(Text::OnlyOverRelay)],
            words,
            cx,
        ),
        false => told(
            "linked-address",
            Text::HostAddress,
            &host.addresses,
            words,
            cx,
        ),
    };
    let relay = words.get(match host.may_use_relay {
        true => Text::RelayAllowed,
        false => Text::RelayNotOffered,
    });
    let line = || div().w_full().h(layout::LINE).bg(cx.theme().border);
    add_host::page()
        .items_start()
        .child(heading(
            words.get(Text::AddHostWithLink),
            layout::WELCOME_TEXT,
        ))
        .child(
            v_flex()
                .w_full()
                .child(note(words.get(Text::LinkFilledThisIn), cx))
                .child(note(words.get(Text::ConnectsWhenAdded), cx)),
        )
        .child(
            bordered_card(cx)
                .child(row(words.get(Text::HostAddress), addresses))
                .child(line())
                .child(row(
                    words.get(Text::PairingCode),
                    told("linked-code", Text::PairingCode, &[&host.code], words, cx),
                ))
                .when(!is_only_over_relay, |card| {
                    card.child(line()).child(row(
                        words.get(Text::RelayIfUnreachable),
                        told(
                            "linked-relay",
                            Text::RelayIfUnreachable,
                            &[relay],
                            words,
                            cx,
                        ),
                    ))
                }),
        )
        .child(only_yours(words, cx))
        .child(note(words.get(Text::KeepHostScreenOpen), cx))
        .child(
            h_flex()
                .w_full()
                .justify_end()
                .gap(layout::GAP)
                .child(cancel(words, cx))
                .child(
                    Button::new("join-by-link")
                        .main(cx)
                        .label(words.get(Text::Join))
                        .on_click(|_, _, cx| app::apply_later(Action::JoinByLink, cx)),
                ),
        )
}

fn told(
    id: &'static str,
    name: Text,
    lines: &[impl AsRef<str>],
    words: &Words,
    cx: &App,
) -> AnyElement {
    let lines: Vec<String> = lines.iter().map(|line| line.as_ref().to_owned()).collect();
    let label = format!("{}: {}", words.get(name), lines.join(", "));
    labelled(id, Role::Label, label.into())
        .flex()
        .flex_col()
        .items_end()
        .min_w_0()
        .text_color(cx.theme().muted_foreground)
        .when(
            matches!(name, Text::HostAddress | Text::PairingCode),
            |told| told.font_family(cx.theme().mono_font_family.clone()),
        )
        .children(lines)
        .into_any_element()
}

fn only_yours(words: &Words, cx: &App) -> Div {
    h_flex()
        .w_full()
        .items_start()
        .gap(layout::GAP)
        .child(
            Icon::new(IconName::TriangleAlert)
                .flex_none()
                .mt(layout::TIGHT_GAP)
                .text_color(theme::color(Token::StatusNeedsYou, cx)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(heading(
                    words.get(Text::AddOnlyYourHosts),
                    layout::BODY_TEXT,
                ))
                .child(note(words.get(Text::AddOnlyYourHostsNext), cx)),
        )
}
