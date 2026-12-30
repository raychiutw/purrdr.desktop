use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, div};
use purrdr_desktop_core::{Action, Host, State, Text};

use crate::controls::ButtonLook as _;
use crate::host_status::{in_brief, method};
use crate::parts::{Words, card, left_on_host, note, paragraph, set_apart};
use crate::system::habits;
use crate::{app, host_icon, layout};

fn line(cx: &App) -> Div {
    div()
        .mx(layout::CARD_INSET)
        .h(layout::LINE)
        .bg(cx.theme().border)
}

fn row(index: usize, host: &Host, words: &Words, cx: &App) -> Button {
    let status = in_brief(host, words);
    let kind = method(host.method_in_use().kind, words);
    let id = host.id.clone();
    Button::new(("show-host", index))
        .ghost()
        .w_full()
        .h_auto()
        .px(layout::CARD_INSET)
        .py(layout::GAP)
        .rounded(habits(cx).card_radius)
        .accessibility_label(format!("{}, {}, {kind}", host.name, status.text))
        .child(
            h_flex()
                .w_full()
                .gap(layout::WIDE_GAP)
                .child(host_icon::badge(host.icon, layout::HOST_ICON, cx))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .items_start()
                        .child(set_apart("host-name", paragraph(&host.name)))
                        .child(status.element(cx)),
                )
                .child(
                    h_flex()
                        .flex_none()
                        .gap(layout::GAP)
                        .text_color(cx.theme().muted_foreground)
                        .child(kind)
                        .child(Icon::new(IconName::ChevronRight).small()),
                ),
        )
        .on_click(move |_, _, cx| app::apply_later(Action::ShowHostPage(id.clone()), cx))
}

pub fn page(state: &State, words: &Words, cx: &App) -> Div {
    let hosts = state.hosts.iter().enumerate();
    let left = state.left_on_host.as_ref();
    v_flex()
        .w_full()
        .items_start()
        .gap(layout::GUIDE_GAP)
        .child(
            card(cx)
                .id("section")
                .test_support()
                .when(!state.hosts.is_empty(), |card| card.p_0())
                .when(state.hosts.is_empty(), |card| {
                    card.child(note(words.get(Text::NoHostsYet), cx))
                })
                .children(hosts.map(|(index, host)| {
                    v_flex()
                        .id(("host", index))
                        .w_full()
                        .when(index > 0, |shown| shown.child(line(cx)))
                        .child(row(index, host, words, cx))
                })),
        )
        .child(
            Button::new("add-host-from-settings")
                .plain(cx)
                .icon(IconName::Plus)
                .label(words.asking(Text::AddHostEllipsis, cx))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(crate::commands::AddHost), cx)
                }),
        )
        .children(left.map(|left| left_on_host(left, words, cx)))
}
