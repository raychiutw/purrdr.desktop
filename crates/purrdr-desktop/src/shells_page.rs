use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, Role, div};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{
    Host, HostPart, NeedsUpdate, ShellAct, ShellBarrier, ShellOnHost, State, Text, Token,
    told_moment, told_time,
};

use crate::controls::{ButtonLook as _, row_button};
use crate::files_parts::why;
use crate::parts::{Words, card, heading, labelled, note, small_note, small_trouble};
use crate::shell_window::{act, barrier};
use crate::upkeep_parts::{Door, door, group, reading};
use crate::work_windows::shell_name;
use crate::{layout, theme};

pub fn entrance(state: &State, host: &Host, words: &Words, cx: &App) -> Button {
    let known = state.host_shells.shells.as_ref().map(Vec::len);
    let barrier = state.host_shells.barrier;
    let value = known.filter(|count| *count > 0);
    let value = value.map(|count| words.counted(Text::ShellsOpenCount, count));
    let is_refused = host.read_only && host.is_reached;
    let value = match is_refused {
        true => Some(words.get(Text::ShellUnavailable).to_owned()),
        false => value,
    };
    let told = match barrier {
        _ if is_refused => Some(Text::ShellsNeedFullPairing),
        Some(ShellBarrier::HostTooOld) => Some(Text::UpdateHostServiceFirst),
        Some(ShellBarrier::ThroughRelay) => Some(Text::ShellsNotThroughRelay),
        _ => None,
    };
    let shown = Door {
        id: "open-shells".into(),
        part: HostPart::Shells,
        name: words.get(Text::LoginShell).to_owned(),
        value,
        told,
        opens_offline: false,
    };
    door(shown, host, words, cx).when(is_refused, |door| door.disabled(true))
}

pub fn page(state: &State, host: &Host, words: &Words, cx: &App) -> Div {
    let shown = &state.host_shells;
    let page = v_flex().w_full().gap(layout::GUIDE_GAP);
    if let Some(stands) = shown
        .barrier
        .filter(|stands| *stands != ShellBarrier::TooMany)
    {
        let gap = host.version_gap(NeedsUpdate::Shells);
        let shown = barrier(stands, &host.id, &host.name, gap, words, cx);
        return page.child(v_flex().w_full().items_center().child(shown));
    }
    let trouble = shown.trouble.map(|trouble| (Text::ShellsNotRead, trouble));
    let not_ended = shown
        .not_ended
        .map(|trouble| (Text::ShellNotEnded, trouble));
    let troubles = [trouble, not_ended].into_iter().flatten();
    let troubles = troubles.map(|(told, trouble)| {
        let told = words.get(told).replace("{reason}", &why(trouble, words));
        small_trouble(&told, cx).into_any_element()
    });
    let troubles: Vec<_> = troubles.collect();
    let Some(shells) = &shown.shells else {
        return page
            .when(troubles.is_empty(), |page| page.child(reading(words, cx)))
            .children(troubles);
    };
    let rows: Vec<_> = shells
        .iter()
        .enumerate()
        .map(|(place, shell)| row(host, place, shell, words, cx))
        .collect();
    let listed = if rows.is_empty() {
        card(cx).child(note(words.get(Text::NoOpenShells), cx))
    } else {
        group(rows, cx)
    };
    let id = host.id.clone();
    let open = Button::new("open-shell")
        .main(cx)
        .flex_none()
        .label(words.get(Text::OpenShell))
        .disabled(shown.barrier.is_some())
        .on_click(move |_, _, cx| act(&id, ShellAct::Open, cx));
    page.child(
        v_flex()
            .w_full()
            .gap(layout::GAP)
            .child(heading(words.get(Text::OpenShells), layout::BODY_TEXT))
            .child(listed),
    )
    .children(troubles)
    .child(
        h_flex()
            .w_full()
            .items_start()
            .gap(layout::WIDE_GAP)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(note(words.get(Text::ShellsListedTold), cx)),
            )
            .child(open),
    )
}

fn row(host: &Host, place: usize, shell: &ShellOnHost, words: &Words, cx: &App) -> AnyElement {
    let name = shell_name(shell.number, words);
    let has_window = shell.window.is_some();
    let told = if has_window {
        Text::ShellHasWindow
    } else {
        Text::ShellIsRunning
    };
    let now = ZonedDateTime::now();
    let at = shell.opened_at.map(|at| {
        let is_today = at.to_zoned_datetime(now.time_zone().clone()).date() >= now.date();
        let tell = if is_today { told_time } else { told_moment };
        tell(at, &now, words.0)
    });
    let told = words.get(told).replace("{time}", &at.unwrap_or_default());
    let show = if has_window {
        Text::ShowShellWindow
    } else {
        Text::ReconnectShell
    };
    let (to_show, to_end) = (host.id.clone(), host.id.clone());
    let (shown, ended) = (shell.id.clone(), shell.id.clone());
    let show = row_button(("show-shell", place), cx)
        .label(words.get(show))
        .accessibility_label(format!("{}, {name}", words.get(show)))
        .disabled(shell.is_ending)
        .on_click(move |_, _, cx| act(&to_show, ShellAct::Reattach(shown.clone()), cx));
    let label = words.asking(Text::EndEllipsis, cx);
    let end = row_button(("end-shell", place), cx)
        .accessibility_label(format!("{label}, {name}"))
        .label(label)
        .text_color(cx.theme().danger)
        .disabled(shell.is_ending)
        .on_click(move |_, _, cx| act(&to_end, ShellAct::End(ended.clone()), cx));
    let said = format!("{name}, {told}");
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(
            Icon::new(MoreIcons::SquareTerminal)
                .small()
                .flex_none()
                .text_color(theme::color(Token::AccentText, cx)),
        )
        .child(
            labelled(("shell", place), Role::ListItem, said.into())
                .flex_1()
                .min_w_0()
                .child(name)
                .child(small_note(&told, cx)),
        )
        .when(shell.is_ending, |row| {
            row.child(Spinner::new().small().color(cx.theme().muted_foreground))
        })
        .child(h_flex().flex_none().gap(layout::GAP).child(show).child(end))
        .into_any_element()
}
