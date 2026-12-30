use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, FontWeight, div};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{Action, Host, Language, State, Text};

use crate::controls::ButtonLook as _;
use crate::host_status::{in_brief, method, moment_in_a_sentence, trouble_mark};
use crate::parts::{Words, card, left_on_host, note, paragraph, set_apart, warning};
use crate::system::habits;
use crate::{app, host_icon, layout, relay_rows};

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

fn not_read(state: &State, words: &Words, cx: &App) -> Option<Div> {
    let hosts = state.hosts_not_reloaded();
    let title = match &hosts[..] {
        [] => return None,
        [host] => words.about(Text::HostNotRead, &host.name),
        hosts => words
            .get(Text::HostsNotRead)
            .replace("{count}", &hosts.len().to_string()),
    };
    let now = ZonedDateTime::now();
    let why = hosts.iter().map(|host| {
        let read_at = host.not_reloaded.and_then(|kept| kept.read_at);
        match read_at.filter(|_| host.is_reached) {
            Some(at) => words
                .about(Text::HostShowsWhatWasRead, &host.name)
                .replace("{time}", &moment_in_a_sentence(at, &now, words)),
            None if host.is_reached => words.about(Text::HostDidNotReport, &host.name),
            None => words.about(Text::HostOutOfReach, &host.name),
        }
    });
    let between = match words.0 {
        Language::English => " ",
        Language::TraditionalChinese => "",
    };
    let why = why.collect::<Vec<_>>().join(between);
    let again = Button::new("reload-hosts")
        .plain(cx)
        .flex_none()
        .label(words.get(Text::TryAgain))
        .accessibility_label(words.get(Text::TryHostsAgain))
        .on_click(|_, _, cx| app::apply_later(Action::ReloadHosts, cx));
    let shown = card(cx).child(
        h_flex()
            .gap(layout::WIDE_GAP)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_start()
                    .gap(layout::GAP)
                    .child(trouble_mark(cx).mt(layout::TIGHT_GAP))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .items_start()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(warning(&title, cx)),
                            )
                            .child(note(&why, cx)),
                    ),
            )
            .child(again),
    );
    Some(shown)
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
        .children(not_read(state, words, cx))
        .child(
            Button::new("add-host-from-settings")
                .plain(cx)
                .icon(IconName::Plus)
                .label(words.asking(Text::AddHostEllipsis, cx))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(crate::commands::AddHost), cx)
                }),
        )
        .child(relay_rows::services(state, words, cx))
        .children(left.map(|left| left_on_host(left, words, cx)))
}
