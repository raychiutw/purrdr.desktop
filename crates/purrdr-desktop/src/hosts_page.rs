use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::{
    Button, ButtonCustomVariant, ButtonVariant, ButtonVariants as _,
};
use gpui_kit::component::dialog::DialogButtonProps;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, Subscription, Window};
use purrdr_desktop_core::{Action, Desktop, Host, HostId, HostStatus, Text, Token};

use crate::parts::{Words, card, left_on_host, note, paragraph};
use crate::{app, layout, theme};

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
            .py(layout::WIDE_GAP)
            .when(index > 0, |row| {
                row.border_t_1().border_color(cx.theme().border)
            });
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
                        .secondary()
                        .label(words.get(Text::Cancel))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.renaming = None;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("save-host-name")
                        .primary()
                        .label(words.get(Text::Save))
                        .on_click(cx.listener(|this, _, _, cx| this.save_name(cx))),
                );
        }
        let (status, troubled) = status(host.status);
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
                .child(paragraph(&host.name))
                .child(note(words.get(status), cx)),
        )
        .child(
            Button::new(("rename-host", index))
                .ghost()
                .small()
                .text_color(theme::color(Token::AccentText, cx))
                .label(words.get(Text::Rename))
                .accessibility_label(words.about(Text::RenameHost, &host.name))
                .disabled(removing)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.rename(&renamed, window, cx);
                })),
        )
        .child(
            Button::new(("remove-host", index))
                .ghost()
                .small()
                .text_color(cx.theme().danger)
                .label(words.get(Text::RemoveEllipsis))
                .accessibility_label(words.about(Text::RemoveHostEllipsis, &host.name))
                .disabled(removing)
                .on_click({
                    let words = *words;
                    move |_, window, cx| ask_to_remove(&removed, words, window, cx)
                }),
        )
    }
}

impl Render for HostsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let hosts = state.hosts.iter().enumerate();
        v_flex()
            .w_full()
            .items_start()
            .gap(layout::GUIDE_GAP)
            .child(
                card(cx)
                    .when(!state.hosts.is_empty(), |card| card.p_0())
                    .when(state.hosts.is_empty(), |card| {
                        card.child(note(words.get(Text::NoHostsYet), cx))
                    })
                    .children(hosts.map(|(index, host)| self.row(index, host, &words, cx))),
            )
            .child(
                Button::new("add-host-from-settings")
                    .secondary()
                    .icon(IconName::Plus)
                    .label(words.get(Text::AddHost))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(crate::menus::AddHost), cx)
                    }),
            )
            .children(
                state
                    .left_on_host
                    .map(|left| left_on_host(&left, &words, cx)),
            )
    }
}

fn status(status: HostStatus) -> (Text, bool) {
    match status {
        HostStatus::Checking => (Text::CheckingHost, false),
        HostStatus::Ready => (Text::ThroughRelay, false),
        HostStatus::CredentialsUnreadable => (Text::CredentialsUnreadable, true),
        HostStatus::CredentialsMissing => (Text::CredentialsMissing, true),
        HostStatus::Removing => (Text::RemovingHost, false),
        HostStatus::NotRemoved => (Text::HostNotRemoved, true),
    }
}

fn ask_to_remove(host: &Host, words: Words, window: &mut Window, cx: &mut App) {
    let host = host.clone();
    window.open_alert_dialog(cx, move |dialog, _, cx| {
        let id = host.id.clone();
        dialog
            .title(words.about(Text::AskToRemove, &host.name))
            .description(words.get(Text::WhatRemovingDoes))
            .width(layout::DIALOG_WIDTH)
            .centered()
            .confirm()
            .button_props(
                DialogButtonProps::default()
                    .cancel_text(words.get(Text::Cancel))
                    .ok_text(words.get(Text::Remove))
                    .cancel_variant(ButtonVariant::Secondary)
                    .ok_variant(ButtonVariant::Custom(
                        ButtonCustomVariant::new(cx)
                            .color(cx.theme().secondary)
                            .foreground(cx.theme().danger)
                            .hover(cx.theme().secondary_hover)
                            .active(cx.theme().secondary_active),
                    )),
            )
            .on_ok(move |_, _, cx| {
                app::apply_later(Action::RemoveHost(id.clone()), cx);
                true
            })
    });
}
