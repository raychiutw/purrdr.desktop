use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Role, div};
use jiff::{Timestamp, ZonedDateTime};
use purrdr_desktop_core::{
    ClearedDevices, ConnectionKind, DeviceTransport, DevicesUpkeep, Host, HostPart, HostUpkeep,
    LastConnected, PairedDevice, State, Text, Token, UpkeepAct, UpkeepTrouble, is_connected,
    listed, told_moment, told_time,
};

use crate::controls::{ButtonLook as _, CheckBox};
use crate::parts::{Words, device_name, labelled, note, small_note, small_trouble};
use crate::system_panels::Question;
use crate::upkeep_parts::{
    Door, Mark, act, door, group, offline, outcome, read_again, read_only, reading, too_old, why,
};
use crate::{app, layout, theme};

pub fn entrance(state: &State, host: &Host, words: &Words, cx: &App) -> Option<Button> {
    let now = &state.host_upkeep.as_ref()?.devices.now;
    let known = now.known.as_ref();
    let known = known.filter(|_| host.is_reached || !host.read_only);
    let value = known.map(|known| match host.read_only {
        true => words.get(Text::OnlyToLook).to_owned(),
        false => known.len().to_string(),
    });
    let is_too_old = now.trouble == Some(UpkeepTrouble::HostTooOld);
    let told = is_too_old.then_some(Text::UpdateHostServiceFirst);
    let waits = state.new_devices_for(&host.id).next().is_some();
    let told = told.or_else(|| waits.then_some(Text::SomeDeviceWaits));
    let shown = Door {
        id: "open-devices".into(),
        part: HostPart::Devices,
        name: words.get(Text::PairedDevices).to_owned(),
        value,
        told,
        opens_offline: false,
    };
    Some(door(shown, host, words, cx))
}

fn asking(state: &State, host: &Host, words: &Words, cx: &App) -> Option<Div> {
    let waiting = state.new_devices_for(&host.id).enumerate();
    let waiting = waiting.map(|(place, device)| {
        let key = device.key;
        let title = words.about(
            Text::NamedDeviceWantsToJoin,
            device_name(&device.name, words),
        );
        let answer = words.asking(Text::AnswerNewDeviceEllipsis, cx);
        h_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .child(
                labelled(("new-device", place), Role::Status, title.clone().into())
                    .flex_1()
                    .min_w_0()
                    .child(title.clone()),
            )
            .child(
                Button::new(("answer-new-device", place))
                    .plain(cx)
                    .flex_none()
                    .accessibility_label(format!("{title}, {answer}"))
                    .label(answer)
                    .on_click(move |_, _, cx| app::show_new_device(key, cx)),
            )
            .into_any_element()
    });
    let waiting: Vec<_> = waiting.collect();
    (!waiting.is_empty()).then(|| group(waiting, cx))
}

fn cannot_let_in(host: &Host, words: &Words, cx: &App) -> Option<Div> {
    if host.read_only {
        let why = words.get(Text::ReadOnlyCannotApprove);
        return Some(v_flex().w_full().child(note(why, cx)));
    }
    let needs_update = Text::ApprovingNeedsHostUpdate;
    (!host.lets_devices_in).then(|| too_old(host, needs_update, words, cx))
}

pub fn page(state: &State, host: &Host, upkeep: &HostUpkeep, words: &Words, cx: &App) -> Div {
    let devices = &upkeep.devices;
    let page = v_flex()
        .w_full()
        .gap(layout::GUIDE_GAP)
        .children(offline(host, words, cx))
        .children(read_only(host, Text::CannotClearReadOnly, words, cx))
        .children(asking(state, host, words, cx));
    let trouble = devices.now.trouble;
    let trouble = trouble.filter(|trouble| *trouble != UpkeepTrouble::Offline);
    let trouble = trouble.map(|trouble| match trouble {
        UpkeepTrouble::HostTooOld => too_old(host, Text::DevicesNeedHostUpdate, words, cx),
        trouble => {
            let title = words.get(Text::CouldNotLoadDevices);
            let again = read_again(&host.id, Text::TryAgain, words, cx);
            let told = words.get(why(trouble));
            outcome(Mark::Trouble, title, Some(told), Some(again), cx)
        }
    });
    let Some(known) = &devices.now.known else {
        let reads = trouble.is_none() && host.is_reached;
        return page
            .children(trouble)
            .when(reads, |page| page.child(reading(words, cx)))
            .children(cannot_let_in(host, words, cx));
    };
    let may_change = host.is_reached && !host.read_only && !devices.is_clearing();
    let picks = devices.picked.is_some();
    let rows = known.iter().enumerate().map(|(place, device)| {
        let row = match picks {
            true => choice(host, devices, place, device, may_change, words, cx),
            false => row(host, devices, place, device, may_change, words, cx),
        };
        row.into_any_element()
    });
    let is_told_whole = devices.tells_last_connected();
    page.child(group(rows, cx))
        .children(footer(host, devices, may_change, words, cx))
        .children(result(host, devices, may_change, words, cx))
        .children(trouble)
        .children(cannot_let_in(host, words, cx))
        .when(!picks, |page| {
            page.child(note(&words.asking(Text::HowToRemoveThisComputer, cx), cx))
        })
        .when(!is_told_whole, |page| {
            page.child(note(words.get(Text::LastConnectedNeedsUpdate), cx))
        })
}

fn names<'a>(devices: impl IntoIterator<Item = &'a PairedDevice>, words: &Words) -> String {
    let devices = devices.into_iter();
    let names = devices.map(|device| device_name(&device.name, words));
    let names: Vec<_> = names.collect();
    listed(&names, words.0)
}

fn told(device: &PairedDevice, words: &Words) -> [Option<String>; 2] {
    let now = ZonedDateTime::now();
    let paired = device.paired_at.parse::<Timestamp>().ok();
    let paired = paired.map(|at| words.about(Text::PairedOn, &told_time(at, &now, words.0)));
    let kind = [
        device.is_this_device.then_some(Text::ThisDevice),
        device.is_read_only.then_some(Text::ReadOnlyInBrief),
    ];
    let kind = kind.into_iter().flatten();
    let kind = kind.map(|text| words.get(text).to_owned());
    let about: Vec<_> = kind.chain(paired).collect();
    let about = Some(about.join(" · ")).filter(|about| !about.is_empty());
    [about, last_connected(device, &now, words)]
}

fn last_connected(device: &PairedDevice, now: &ZonedDateTime, words: &Words) -> Option<String> {
    let ways = device.connected_by.as_deref().unwrap_or_default();
    if !ways.is_empty() {
        let ways: Vec<_> = ways
            .iter()
            .map(|way| match way {
                DeviceTransport::Https => ConnectionKind::Https.name(words.0),
                DeviceTransport::Ssh => ConnectionKind::Ssh.name(words.0),
                DeviceTransport::Relay => ConnectionKind::Relay.name(words.0),
                _ => words.get(Text::AnotherWay),
            })
            .collect();
        return Some(words.about(Text::ConnectedNowBy, &listed(&ways, words.0)));
    }
    match &device.last_connected {
        LastConnected::At(at) => {
            let at = told_moment(at.parse().ok()?, now, words.0);
            Some(words.about(Text::LastConnectedAt, &at))
        }
        LastConnected::Never => Some(words.get(Text::NeverConnected).to_owned()),
        LastConnected::Unknown => None,
    }
}

fn trouble_of(device: &PairedDevice, devices: &DevicesUpkeep, words: &Words) -> Option<String> {
    let outcome = devices.outcome.as_ref();
    let outcome = outcome.filter(|outcome| outcome.is_about_one())?;
    if outcome.unsure.contains(device) {
        return Some(words.get(Text::DeviceMaybeCleared).to_owned());
    }
    let mut failed = outcome.not_cleared.iter();
    let (_, trouble) = failed.find(|(failed, _)| failed == device)?;
    let title = words.get(Text::DeviceNotCleared);
    Some(words.one_after_another(title, words.get(why_not(*trouble))))
}

fn icon(cx: &App) -> Icon {
    Icon::new(MoreIcons::MonitorSmartphone)
        .size(layout::DEVICE_ICON)
        .flex_none()
        .text_color(theme::color(Token::AccentText, cx))
}

fn row(
    host: &Host,
    devices: &DevicesUpkeep,
    place: usize,
    device: &PairedDevice,
    may_change: bool,
    words: &Words,
    cx: &App,
) -> Div {
    let shown = device_name(&device.name, words).to_owned();
    let told = told(device, words);
    let told: Vec<_> = told.into_iter().flatten().collect();
    let label = [shown.clone()].into_iter().chain(told.iter().cloned());
    let label = label.collect::<Vec<_>>().join(", ");
    let is_clearing = devices.is_being_cleared(device);
    let trouble = trouble_of(device, devices, words);
    let is_unsure = devices
        .outcome
        .as_ref()
        .is_some_and(|outcome| outcome.unsure.contains(device));
    let may_be_cleared = !device.is_this_device && !host.read_only && !is_clearing && !is_unsure;
    let quiet = cx.theme().muted_foreground;
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(icon(cx))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    labelled(("paired-device", place), Role::Label, label.into())
                        .flex()
                        .flex_col()
                        .child(shown.clone())
                        .children(told.into_iter().map(|line| {
                            div()
                                .text_size(layout::SMALL_TEXT)
                                .text_color(quiet)
                                .child(line)
                        })),
                )
                .children(trouble.map(|trouble| small_trouble(&trouble, cx))),
        )
        .when(is_clearing, |row| {
            let label = words.get(Text::ClearingDevice);
            row.child(
                labelled("clearing-device", Role::Status, label.into())
                    .flex_none()
                    .child(Spinner::new().small().color(quiet)),
            )
        })
        .when(may_be_cleared, |row| {
            let question = ask_about(device, words);
            let (id, device) = (host.id.clone(), device.clone());
            row.child(
                Button::new(("clear-device", place))
                    .plain(cx)
                    .flex_none()
                    .label(words.asking(Text::ClearAuthorization, cx))
                    .accessibility_label(words.about(Text::ClearAuthorizationOf, &shown))
                    .disabled(!may_change)
                    .on_click(move |_, window, cx| {
                        let (id, device) = (id.clone(), device.clone());
                        question.clone().ask(window, cx, move |_, cx| {
                            act(&id, UpkeepAct::ClearDevices(vec![device.clone()]), cx);
                        });
                    }),
            )
        })
}

fn choice(
    host: &Host,
    devices: &DevicesUpkeep,
    place: usize,
    device: &PairedDevice,
    may_change: bool,
    words: &Words,
    cx: &App,
) -> Div {
    let [about, last] = told(device, words);
    let last = match device.is_this_device {
        true => Some(words.asking(Text::ThisCannotBeSelected, cx)),
        false => last,
    };
    let told = [about, last].into_iter().flatten().collect::<Vec<_>>();
    let told = told.join("\n");
    let trouble = trouble_of(device, devices, words);
    let (id, picked) = (host.id.clone(), device.clone());
    let check = CheckBox::new(
        ("pick-device", place),
        device_name(&device.name, words).to_owned(),
        devices.is_picked(device),
        move |is_picked, _, cx| {
            act(&id, UpkeepAct::PickDevice(picked.clone(), is_picked), cx);
        },
    );
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    check
                        .picture(
                            div()
                                .id(("device-icon", place))
                                .test_support()
                                .child(icon(cx)),
                        )
                        .told(small_note(&told, cx))
                        .disabled(device.is_this_device || !may_change),
                )
                .children(trouble.map(|trouble| small_trouble(&trouble, cx))),
        )
        .when(devices.is_being_cleared(device), |row| {
            let quiet = cx.theme().muted_foreground;
            row.child(Spinner::new().small().color(quiet))
        })
}

fn footer(
    host: &Host,
    devices: &DevicesUpkeep,
    may_change: bool,
    words: &Words,
    cx: &App,
) -> Option<Div> {
    if host.read_only {
        return None;
    }
    let id = host.id.clone();
    let Some(picked) = &devices.picked else {
        let button = Button::new("select-devices")
            .plain(cx)
            .label(words.asking(Text::SelectDevicesEllipsis, cx))
            .disabled(!may_change)
            .on_click(move |_, _, cx| act(&id, UpkeepAct::PickDevices(true), cx));
        return devices
            .may_pick_several()
            .then(|| h_flex().w_full().child(button));
    };
    let told = match picked.len() {
        _ if devices.is_clearing() => words.get(Text::ClearingDevice).to_owned(),
        0 => words.get(Text::SelectDevicesToClear).to_owned(),
        count => words.counted(Text::DevicesSelected, count),
    };
    let question = match picked.as_slice() {
        [only] => ask_about(only, words),
        many => ask_about_many(many, words),
    };
    let (picked, clears) = (picked.clone(), host.id.clone());
    Some(
        h_flex()
            .w_full()
            .gap(layout::GAP)
            .child(
                labelled("devices-selected", Role::Status, told.clone().into())
                    .flex_1()
                    .min_w_0()
                    .text_color(cx.theme().muted_foreground)
                    .child(told),
            )
            .child(
                Button::new("stop-selecting-devices")
                    .plain(cx)
                    .flex_none()
                    .label(words.get(Text::Cancel))
                    .disabled(devices.is_clearing())
                    .on_click(move |_, _, cx| act(&id, UpkeepAct::PickDevices(false), cx)),
            )
            .child(
                Button::new("clear-selected-devices")
                    .plain(cx)
                    .flex_none()
                    .text_color(cx.theme().danger)
                    .label(words.asking(Text::ClearSelectedEllipsis, cx))
                    .disabled(!may_change || picked.is_empty())
                    .on_click(move |_, window, cx| {
                        let (id, picked) = (clears.clone(), picked.clone());
                        question.clone().ask(window, cx, move |_, cx| {
                            act(&id, UpkeepAct::ClearDevices(picked.clone()), cx);
                        });
                    }),
            ),
    )
}

fn why_not(trouble: UpkeepTrouble) -> Text {
    match trouble {
        UpkeepTrouble::Offline => Text::CutOffWhileClearing,
        trouble => why(trouble),
    }
}

fn not_cleared(devices: &[(PairedDevice, UpkeepTrouble)], words: &Words) -> Option<String> {
    let mut troubles: Vec<_> = devices.iter().map(|(_, trouble)| *trouble).collect();
    let mut told = Vec::new();
    troubles.retain(|trouble| {
        let is_new = !told.contains(trouble);
        told.push(*trouble);
        is_new
    });
    let lines = troubles.into_iter().map(|trouble| {
        let alike = devices.iter().filter(|(_, other)| *other == trouble);
        let alike = names(alike.map(|(device, _)| device), words);
        let left = words.about(Text::WereNotCleared, &alike);
        format!("{left} {}", words.get(why_not(trouble)))
    });
    let lines: Vec<_> = lines.collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn ask_about(device: &PairedDevice, words: &Words) -> Question {
    let last = last_connected(device, &ZonedDateTime::now(), words);
    let told = match is_connected(device) {
        true => words.get(Text::WhatClearingAConnectedOneDoes).to_owned(),
        false => {
            let last = last.map(|last| words.about(Text::EndedSentence, &last));
            let what = Some(words.get(Text::WhatClearingDoes).to_owned());
            words.sentences([last, what].into_iter().flatten())
        }
    };
    let title = words.about(Text::AskToClearDevice, device_name(&device.name, words));
    ask(title, told, words)
}

fn ask_about_many(devices: &[PairedDevice], words: &Words) -> Question {
    let drops = devices.iter().any(is_connected);
    let lines = [
        Some(words.about(Text::EndedSentence, &names(devices, words))),
        Some(words.get(Text::WhatClearingManyDoes).to_owned()),
        drops.then(|| words.get(Text::SomeAreConnected).to_owned()),
    ];
    let told = words.sentences(lines.into_iter().flatten());
    let title = words.counted(Text::AskToClearDevices, devices.len());
    ask(title, told, words)
}

fn ask(title: String, told: String, words: &Words) -> Question {
    Question::new(title, told, words.get(Text::Clear))
        .or(words.get(Text::Cancel))
        .destructive()
}

fn result(
    host: &Host,
    devices: &DevicesUpkeep,
    may_change: bool,
    words: &Words,
    cx: &App,
) -> Option<Div> {
    let shown = devices.outcome.as_ref()?;
    let ClearedDevices {
        cleared,
        not_cleared: failed,
        unsure,
    } = shown;
    if shown.is_about_one() && cleared.is_empty() {
        return None;
    }
    let done = (!cleared.is_empty()).then(|| names(cleared, words));
    let left = not_cleared(failed, words);
    let done_told = done.as_ref();
    let done_told = done_told.map(|names| words.about(Text::WereCleared, names));
    if !unsure.is_empty() {
        let told = [
            done_told,
            left,
            Some(words.get(Text::NotClearedTwice).to_owned()),
        ];
        let told = told.into_iter().flatten().collect::<Vec<_>>().join("\n");
        let title = match unsure.len() {
            1 => words.get(Text::NotSureOneCleared).to_owned(),
            count => words.counted(Text::NotSureDevicesCleared, count),
        };
        return Some(outcome(Mark::Caution, &title, Some(&told), None, cx));
    }
    let Some(left) = left else {
        let title = match cleared.len() {
            1 => words.get(Text::ClearedOneDevice).to_owned(),
            count => words.counted(Text::ClearedDevices, count),
        };
        return Some(outcome(Mark::Good, &title, Some(&done?), None, cx));
    };
    let title = match cleared.len() {
        0 => words.counted(Text::NoneCleared, failed.len()),
        done => words
            .counted(Text::SomeNotCleared, failed.len())
            .replace("{done}", &done.to_string()),
    };
    let told = words.sentences([done_told, Some(left)].into_iter().flatten());
    let id = host.id.clone();
    let failed: Vec<_> = failed.iter().map(|(device, _)| device.clone()).collect();
    let again = Button::new("clear-devices-again")
        .plain(cx)
        .label(words.get(Text::TryAgain))
        .disabled(!may_change)
        .on_click(move |_, _, cx| act(&id, UpkeepAct::ClearDevices(failed.clone()), cx));
    Some(outcome(Mark::Trouble, &title, Some(&told), Some(again), cx))
}
