use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, Subscription, Window, div};
use purrdr_desktop_core::{Action, Desktop, Host, HostId, HostStatus, Text, Token};

use crate::controls::ButtonLook as _;
use crate::host_status::told;
use crate::parts::{
    Words, ask_to_remove, card, left_on_host, note, paragraph, set_apart, try_again,
};
use crate::{app, backup, connections_page, layout, theme};

fn line(cx: &App) -> Div {
    div()
        .mx(layout::CARD_INSET)
        .h(layout::LINE)
        .bg(cx.theme().border)
}

struct Renaming {
    host: HostId,
    input: Entity<InputState>,
    _pressed_enter: Subscription,
}

pub struct HostsPage {
    desktop: Entity<Desktop>,
    renaming: Option<Renaming>,
}

impl HostsPage {
    pub fn new(desktop: Entity<Desktop>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        Self {
            desktop,
            renaming: None,
        }
    }

    fn rename(&mut self, host: &Host, window: &mut Window, cx: &mut Context<Self>) {
        let name = host.name.clone();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        input.update(cx, |input, cx| input.focus(window, cx));
        let pressed_enter = cx.subscribe(&input, |this, _, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.save_name(cx);
            }
        });
        self.renaming = Some(Renaming {
            host: host.id.clone(),
            input,
            _pressed_enter: pressed_enter,
        });
        cx.notify();
    }

    fn save_name(&mut self, cx: &mut Context<Self>) {
        if let Some(renaming) = self.renaming.take() {
            let name = renaming.input.read(cx).value().to_string();
            app::apply_later(Action::RenameHost(renaming.host, name), cx);
        }
        cx.notify();
    }

    fn row(&self, index: usize, host: &Host, words: &Words, cx: &Context<Self>) -> Div {
        let row = h_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .px(layout::CARD_INSET)
            .py(layout::WIDE_GAP);
        if let Some(renaming) = &self.renaming
            && renaming.host == host.id
        {
            return row
                .child(
                    Input::new(&renaming.input)
                        .id("new-host-name")
                        .aria_label(words.get(Text::HostName)),
                )
                .child(
                    Button::new("cancel-renaming")
                        .plain(cx)
                        .label(words.get(Text::Cancel))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.renaming = None;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("save-host-name")
                        .main(cx)
                        .label(words.get(Text::Save))
                        .on_click(cx.listener(|this, _, _, cx| this.save_name(cx))),
                );
        }
        let told = told(host);
        let troubled = told.troubled;
        let removing = host.status == HostStatus::Removing;
        let (renamed, removed) = (host.clone(), host.clone());
        let icon: Icon = if troubled {
            IconName::TriangleAlert.into()
        } else {
            MoreIcons::Monitor.into()
        };
        row.child(icon.flex_none().text_color(if troubled {
            cx.theme().danger
        } else {
            theme::color(Token::AccentText, cx)
        }))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(layout::TIGHT_GAP)
                .child(set_apart("host-name", paragraph(&host.name)))
                .child(note(&backup::status(host, words), cx)),
        )
        .when(backup::can_retry(host), |row| {
            row.child(try_again(("try-host-again", index), host, words, cx))
        })
        .child(
            Button::new(("rename-host", index))
                .plain(cx)
                .h(layout::CONTROL_SIZE)
                .label(words.get(Text::Rename))
                .accessibility_label(words.about(Text::RenameHost, &host.name))
                .disabled(removing)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.rename(&renamed, window, cx);
                })),
        )
        .child(
            Button::new(("remove-host", index))
                .plain(cx)
                .h(layout::CONTROL_SIZE)
                .label(words.asking(Text::RemoveEllipsis, cx))
                .accessibility_label(
                    words
                        .asking(Text::RemoveHostEllipsis, cx)
                        .replace("{name}", &host.name),
                )
                .disabled(removing)
                .on_click({
                    let words = *words;
                    move |_, window, cx| {
                        let title = words.about(Text::AskToRemove, &removed.name);
                        let told = words.get(Text::WhatRemovingDoes).to_owned();
                        let remove = Action::RemoveHost(removed.id.clone());
                        ask_to_remove(title, told, remove, words, window, cx);
                    }
                }),
        )
    }
}

impl Render for HostsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        if let Some(host) = connections_page::shown(&state) {
            return connections_page::page(&state, host, &words, cx);
        }
        let hosts = state.hosts.iter().enumerate();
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
                            .child(self.row(index, host, &words, cx))
                            .child(line(cx))
                            .child(connections_page::summary(index, host, &words, cx))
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
            .children(
                state
                    .left_on_host
                    .map(|left| left_on_host(&left, &words, cx)),
            )
    }
}
