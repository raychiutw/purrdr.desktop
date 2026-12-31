use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Role, SharedString, Stateful, Window, div};
use purrdr_desktop_core::{Action, Host, NotificationKind, State, Text, Token, listed};

use crate::controls::{ButtonLook as _, CheckBox, Switch};
use crate::login_item_note::{WhereItStarts, login_item_note};
use crate::parts::{
    Words, card, choice, heading, note, set_apart, small_note, switch, told_choice,
};
use crate::permission_note::{dock_number_note, permission_note};
use crate::system::{System, habits, running};
use crate::tray_note::tray_note;
use crate::{app, layout, theme};

pub fn page(state: &State, words: &Words, cx: &App) -> Div {
    let notify = switch(
        "notify",
        Text::Notifications,
        state.notifies,
        Action::TurnNotifications,
        words,
    );
    let notify = choice(
        Text::Notifications,
        Text::HowNotificationsWork,
        notify,
        words,
        cx,
    );
    v_flex()
        .gap(layout::WIDE_GAP)
        .children(tray_note(words, cx))
        .children(permission_note(state, words, cx))
        .child(
            card(cx)
                .p_0()
                .child(notify)
                .child(divider(cx))
                .child(sound(state, words, cx))
                .child(divider(cx))
                .child(with_message(state, words, cx))
                .child(divider(cx))
                .child(about_usage(state, words, cx))
                .child(divider(cx))
                .child(about_tokens(state, words, cx))
                .child(divider(cx))
                .child(test(state, words, cx)),
        )
        .when(!state.hosts.is_empty(), |page| {
            let hosts = state.hosts.iter().enumerate();
            page.child(section(Text::EachHost, words)).children(
                hosts.map(|(index, host)| about_host(index, host, state.notifies, words, cx)),
            )
        })
        .child(section(Text::InBackground, words))
        .child(in_background(state, words, cx))
        .children(dock_number_note(state, words, cx))
}

fn in_background(state: &State, words: &Words, cx: &App) -> Div {
    let name = match running(cx) {
        System::Mac => Text::OpenAtLoginOnMac,
        System::Windows | System::Linux => Text::OpenAtLogin,
    };
    let is_on = state.login_item.is_on();
    let open = Switch::new("open-at-login", words.get(name), is_on, |is_on, _, cx| {
        app::open_at_login(is_on, cx);
    });
    let starts = WhereItStarts {
        in_menu_bar: Text::StartsInMenuBar,
        in_dock: Text::StartsInDock,
        in_tray: Text::StartsInTray,
        with_window: Text::StartsWithWindow,
    };
    let told = login_item_note(state, starts, cx);
    card(cx)
        .p_0()
        .child(choice(name, told, open.small(), words, cx))
        .when(habits(cx).can_hide_tray_icon, |card| {
            let show = switch(
                "show-in-menu-bar",
                Text::ShowInMenuBar,
                !state.menu_bar_icon_hidden,
                Action::ShowInMenuBar,
                words,
            );
            let show = choice(
                Text::ShowInMenuBar,
                Text::StillInTheDock,
                show.small(),
                words,
                cx,
            );
            card.child(divider(cx)).child(show)
        })
        .when(habits(cx).has_dock_number, |card| {
            let show = switch(
                "show-dock-number",
                Text::ShowDockNumber,
                !state.dock_number_hidden,
                Action::ShowDockNumber,
                words,
            );
            let (name, told) = (Text::ShowDockNumber, Text::WhatTheDockNumberIs);
            card.child(divider(cx))
                .child(choice(name, told, show.small(), words, cx))
        })
}

fn sound(state: &State, words: &Words, cx: &App) -> Div {
    let can_choose = state.notifies && state.system_has_sound;
    let told = if state.system_has_sound {
        Text::OnlyNeedsYouHasSound
    } else {
        Text::NoNotificationSound
    };
    let sound = switch(
        "notify-sound",
        Text::NotificationSound,
        state.system_has_sound && !state.notifies_silently,
        Action::TurnNotificationSound,
        words,
    );
    let sound = sound.small().disabled(!can_choose);
    choice(Text::NotificationSound, told, sound, words, cx).when(!can_choose, |row| {
        row.text_color(cx.theme().muted_foreground)
    })
}

fn with_message(state: &State, words: &Words, cx: &App) -> Div {
    let with_message = switch(
        "notify-with-message",
        Text::ShowMessageInNotifications,
        state.notifies_with_message,
        Action::ShowMessageInNotifications,
        words,
    );
    let with_message = with_message.small().disabled(!state.notifies);
    let (name, told) = (
        Text::ShowMessageInNotifications,
        Text::HowMessagesInNotificationsWork,
    );
    choice(name, told, with_message, words, cx).when(!state.notifies, |row| {
        row.text_color(cx.theme().muted_foreground)
    })
}

fn about_usage(state: &State, words: &Words, cx: &App) -> Div {
    let notify = switch(
        "notify-about-usage",
        Text::PlanUsageRunningLow,
        state.notifies_about_usage,
        Action::TurnUsageNotifications,
        words,
    );
    let too_old = state.hosts.iter().filter(|host| !host.reads_usage);
    let too_old: Vec<_> = too_old.map(|host| host.name.as_str()).collect();
    let told = match too_old[..] {
        [] => words.get(Text::WhenPlanUsageRunsLow).to_owned(),
        _ => words.about(
            Text::WhenSomeHostsCannotReadUsage,
            &listed(&too_old, words.0),
        ),
    };
    let notify = notify.small().disabled(!state.notifies);
    told_choice(Text::PlanUsageRunningLow, &told, notify, words, cx).when(!state.notifies, |row| {
        row.text_color(cx.theme().muted_foreground)
    })
}

fn about_tokens(state: &State, words: &Words, cx: &App) -> Div {
    let notify = switch(
        "notify-about-tokens",
        Text::TokenExpiring,
        state.notifies_about_tokens,
        Action::TurnTokenNotifications,
        words,
    );
    let notify = notify.small().disabled(!state.notifies);
    let (name, told) = (Text::TokenExpiring, Text::WhenTokenExpiringIsTold);
    choice(name, told, notify, words, cx).when(!state.notifies, |row| {
        row.text_color(cx.theme().muted_foreground)
    })
}

fn test(state: &State, words: &Words, cx: &App) -> Div {
    let send = Button::new("send-test-notification")
        .label(words.get(Text::SendTestNotification))
        .plain(cx)
        .small()
        .disabled(!state.can_test_notifications())
        .on_click(|_, _, cx| app::apply_later(Action::SendTestNotification, cx));
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .when(!state.can_test_notifications(), |row| {
            row.text_color(cx.theme().muted_foreground)
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(words.get(Text::CheckNotifications)),
        )
        .child(div().flex_none().child(send))
}

fn divider(cx: &App) -> Div {
    div()
        .mx(layout::WIDE_GAP)
        .border_t_1()
        .border_color(cx.theme().border)
}

fn section(name: Text, words: &Words) -> Div {
    div()
        .pt(layout::GAP)
        .px(layout::WIDE_GAP)
        .child(heading(words.get(name), layout::BODY_TEXT))
}

fn about_host(index: usize, host: &Host, notifies: bool, words: &Words, cx: &App) -> Stateful<Div> {
    let is_on = host.notifications.is_on();
    let notify = host_switch(index, host, host.name.clone(), notifies);
    let row = h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .py(layout::GAP)
        .child(
            Icon::from(MoreIcons::Monitor)
                .flex_none()
                .text_color(theme::color(Token::AccentText, cx))
                .when(!notifies, |icon| icon.opacity(layout::DISABLED_ICON)),
        )
        .child(div().flex_1().min_w_0().child(host.name.clone()))
        .when(!notifies, |row| row.text_color(cx.theme().muted_foreground))
        .child(div().flex_none().child(notify));
    let kinds = NotificationKind::ALL.map(|kind| {
        let (choice, told) = kind_choice(index, host, kind, words);
        choice.told(set_apart("told", small_note(words.get(told), cx)))
    });
    card(cx)
        .py_0()
        .px(layout::WIDE_GAP)
        .id(("host-notifications", index))
        .role(Role::Group)
        .aria_label(host.name.clone())
        .child(row)
        .when(notifies && is_on, |shown| {
            shown.child(
                v_flex()
                    .w_full()
                    .gap(layout::GAP)
                    .py(layout::WIDE_GAP)
                    .pl(layout::KIND_INSET)
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(in_columns(kinds))
                    .children(too_old(index, host, words, cx)),
            )
        })
}

fn host_switch(index: usize, host: &Host, name: impl Into<SharedString>, notifies: bool) -> Switch {
    let id = host.id.clone();
    let turn = move |is_on, _: &mut Window, cx: &mut App| {
        app::apply_later(Action::TurnHostNotifications(id.clone(), is_on), cx);
    };
    let is_on = host.notifications.is_on();
    let notify = Switch::new(("notify-host", index), name, is_on, turn);
    notify.small().disabled(!notifies)
}

pub fn for_one_host(index: usize, host: &Host, notifies: bool, words: &Words, cx: &App) -> Div {
    let name = words.get(Text::NotificationsFromHost);
    let row = h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .py(layout::GAP)
        .child(div().flex_1().min_w_0().child(name))
        .when(!notifies, |row| row.text_color(cx.theme().muted_foreground))
        .child(
            div()
                .flex_none()
                .child(host_switch(index, host, name, notifies)),
        );
    let kinds = NotificationKind::ALL.map(|kind| kind_choice(index, host, kind, words).0);
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(heading(words.get(Text::Notifications), layout::BODY_TEXT))
        .child(
            card(cx)
                .py_0()
                .child(row)
                .when(notifies && host.notifications.is_on(), |shown| {
                    shown.child(
                        v_flex()
                            .w_full()
                            .gap(layout::GAP)
                            .py(layout::WIDE_GAP)
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(in_columns(kinds))
                            .children(too_old(index, host, words, cx)),
                    )
                }),
        )
        .when(!notifies, |shown| {
            shown.child(note(words.get(Text::NotificationsAreOff), cx))
        })
}

fn in_columns(kinds: impl IntoIterator<Item = CheckBox>) -> Div {
    div()
        .w_full()
        .grid()
        .grid_cols(layout::KIND_COLUMNS)
        .gap(layout::GAP)
        .children(kinds)
}

fn too_old(index: usize, host: &Host, words: &Words, cx: &App) -> Option<impl IntoElement> {
    let told = words.get(Text::UpdateServiceToUseThese);
    host.service_is_too_old
        .then(|| set_apart(("service-is-too-old", index), small_note(told, cx)))
}

fn kind_choice(
    index: usize,
    host: &Host,
    kind: NotificationKind,
    words: &Words,
) -> (CheckBox, Text) {
    let (id, name, told) = match kind {
        NotificationKind::NeedsYou => (
            "notify-when-needed",
            Text::NeedsYou,
            Text::WhenAnAgentNeedsYou,
        ),
        NotificationKind::Done => ("notify-when-done", Text::Done, Text::WhenAnAgentIsDone),
        NotificationKind::HostOffline => (
            "notify-when-offline",
            Text::HostOfflineAndBack,
            Text::WhenAHostIsOffline,
        ),
        NotificationKind::StillWaiting => (
            "notify-when-still-waiting",
            Text::StillWaitingForYou,
            Text::WhenAnAgentStillWaits,
        ),
        NotificationKind::HostServiceUpdate => (
            "notify-when-service-has-update",
            Text::HostServiceHasUpdate,
            Text::ClickOpensHostService,
        ),
    };
    let host_id = host.id.clone();
    let is_too_old = host.service_is_too_old && kind.needs_newer_service();
    let is_chosen = host.notifications.chooses(kind) && !is_too_old;
    let turn = move |is_chosen, _: &mut Window, cx: &mut App| {
        let action = Action::TurnNotificationKind(host_id.clone(), kind, is_chosen);
        app::apply_later(action, cx);
    };
    let choice = CheckBox::new((id, index), words.get(name), is_chosen, turn).disabled(is_too_old);
    (choice, told)
}
