use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Role, Window};
use jiff::{Timestamp, ZonedDateTime};
use purrdr_desktop_core::{
    Host, HostPart, HostServiceStatus, HostUpkeep, Interrupted, LastUpdate, ServiceUpdate,
    ServiceUpkeep, SettingChange, State, Text, UpdateChannel, UpdateStep, UpkeepAct, UpkeepTrouble,
    told_moment,
};

use crate::controls::{ButtonLook as _, Switch};
use crate::layout;
use crate::menu::{Choice, Menu, pop_up_button};
use crate::parts::{Command, UPDATE, Words, labelled, small_note, small_trouble};
use crate::system_panels::Question;
use crate::upkeep_parts::{
    Door, Mark, act, check_again, door, doors, fact, group, not_read, offline, outcome, read_only,
    reading, steps, why,
};

const BETA: &str = "Beta";

pub fn entrance(state: &State, host: &Host, words: &Words, cx: &App) -> Option<Div> {
    let service = &state.host_upkeep.as_ref()?.service;
    let known = service.status.known.as_ref();
    let value = known.map(|known| {
        let news = match (service.is_updating(), known.has_update) {
            (true, _) => Some(Text::UpdatingNow),
            (false, true) => Some(Text::UpdateAvailable),
            (false, false) => None,
        };
        match news.filter(|_| host.is_reached) {
            Some(news) => format!("{} · {}", known.running, words.get(news)),
            None => known.running.clone(),
        }
    });
    let shown = Door {
        id: "open-host-service",
        part: HostPart::HostService,
        name: words.get(Text::HostService).to_owned(),
        value,
        told: host.read_only.then_some(Text::LookNotUpdate),
        opens_offline: false,
    };
    Some(doors([door(shown, host, words, cx)], cx))
}

pub fn page(state: &State, host: &Host, upkeep: &HostUpkeep, words: &Words, cx: &App) -> Div {
    let service = &upkeep.service;
    let page = v_flex().w_full().gap(layout::GUIDE_GAP);
    let trouble = service.status.trouble;
    let Some(known) = &service.status.known else {
        let page = page.children(offline(host, words, cx));
        if !host.is_reached {
            return page;
        }
        let trouble = trouble.filter(|trouble| *trouble != UpkeepTrouble::Offline);
        let shown = match trouble {
            None => return page.child(reading(words, cx)),
            Some(UpkeepTrouble::HostTooOld) => too_old(words, cx),
            Some(UpkeepTrouble::NotManaged) => return page.child(not_managed(words, cx)),
            Some(trouble) => not_read(host, trouble, words, cx),
        };
        return page.child(shown).children(read_only(host, words, cx));
    };
    let may_change = host.is_reached && !host.read_only && !service.is_busy();
    let trouble = trouble.filter(|trouble| *trouble != UpkeepTrouble::Offline);
    page.children(offline(host, words, cx))
        .child(versions(state, host, service, known, may_change, words, cx))
        .children(update(state, host, service, known, may_change, words, cx))
        .children(trouble.map(|trouble| not_read(host, trouble, words, cx)))
        .children(read_only(host, words, cx))
        .child(settings(host, service, known, may_change, words, cx))
}

fn too_old(words: &Words, cx: &App) -> Div {
    let title = words.get(Text::UpdateItOnce);
    let told = words.get(Text::ManagingNeedsUpdate);
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(outcome(Mark::Info, title, Some(told), None, cx))
        .child(Command::new("update-host-command", UPDATE, words))
}

fn not_managed(words: &Words, cx: &App) -> Div {
    let title = words.get(Text::NotTheInstalledCopy);
    outcome(Mark::Info, title, None, None, cx)
}

fn versions(
    state: &State,
    host: &Host,
    service: &ServiceUpkeep,
    known: &HostServiceStatus,
    may_change: bool,
    words: &Words,
    cx: &App,
) -> Div {
    let latest = match &known.latest {
        Some(_) if !known.has_update => words.get(Text::IsUpToDate).to_owned(),
        Some(latest) => latest.clone(),
        None => words.get(Text::CouldNotCheck).to_owned(),
    };
    let next = match &known.latest {
        None => {
            let again = check_again(&host.id, words, cx);
            Some(again.disabled(!host.is_reached || !service.status.is_settled()))
        }
        Some(latest) if known.has_update && !host.read_only => {
            let label = words.asking(Text::UpdateToEllipsis, cx);
            let button = Button::new("update-host-service")
                .main(cx)
                .label(label.replace("{name}", latest))
                .disabled(!may_change);
            Some(asks_to_update(button, state, host, words))
        }
        Some(_) => None,
    };
    let version = fact(Text::Version, &known.running, None, words, cx);
    let latest = fact(Text::NewestVersion, &latest, next, words, cx);
    let rows = group([version.into_any_element(), latest.into_any_element()], cx);
    let error = known
        .latest_error
        .as_deref()
        .filter(|_| known.latest.is_none());
    let why = error.map(|error| small_note(&words.about(Text::TheHostSays, error), cx));
    v_flex().w_full().gap(layout::GAP).child(rows).children(why)
}

fn asks_to_update(button: Button, state: &State, host: &Host, words: &Words) -> Button {
    let question = ask_to_update(state, host, words);
    let id = host.id.clone();
    button.on_click(move |_, window, cx| {
        let id = id.clone();
        question.clone().ask(window, cx, move |_, cx| {
            act(&id, UpkeepAct::Update, cx);
        });
    })
}

fn ask_to_update(state: &State, host: &Host, words: &Words) -> Question {
    let interrupted = state.interrupted_by_updating(&host.id);
    let (who, working) = match interrupted {
        Interrupted::NoOne => (words.get(Text::NoAgentToInterrupt).to_owned(), Vec::new()),
        Interrupted::MaybeSomeone => (words.get(Text::MayInterruptAgents).to_owned(), Vec::new()),
        Interrupted::Chats(working) => (
            words.counted(Text::AgentsToInterrupt, working.len()),
            working,
        ),
    };
    let names = working.iter().map(|chat| match &chat.agent {
        Some(agent) => format!("{} · {agent}", chat.name),
        None => chat.name.clone(),
    });
    let what = words.get(Text::WhatUpdatingDoes);
    let told = [format!("{who}{what}")].into_iter().chain(names);
    let told = told.collect::<Vec<_>>().join("\n");
    Question::new(
        words.get(Text::AskToUpdateHost),
        told,
        words.get(Text::UpdateNow),
    )
    .or(words.get(Text::Cancel))
}

fn update(
    state: &State,
    host: &Host,
    service: &ServiceUpkeep,
    known: &HostServiceStatus,
    may_change: bool,
    words: &Words,
    cx: &App,
) -> Option<Div> {
    let again = || check_again(&host.id, words, cx);
    let latest = || known.latest.clone().unwrap_or_default();
    let shown = match service.update.as_ref()? {
        ServiceUpdate::UnderWay { is_ours: false, .. } => outcome(
            Mark::Busy,
            words.get(Text::AlreadyUpdating),
            Some(words.get(Text::ResultShowsHere)),
            None,
            cx,
        ),
        ServiceUpdate::UnderWay { to, step, .. } => {
            let is_away = *step == UpdateStep::Reconnecting;
            let to = to.clone().unwrap_or_else(latest);
            let title = match is_away {
                true => words.get(Text::ReconnectingAfterUpdate).to_owned(),
                false => words.about(Text::UpdatingTo, &to),
            };
            let told = is_away.then(|| words.get(Text::NotUpdatedTwice));
            let named = UpdateStep::ALL.map(|step| (step, name_of(step)));
            let steps = steps(Text::UpdateSteps, named, *step, words, cx);
            outcome(Mark::Busy, &title, told, None, cx).child(steps)
        }
        ServiceUpdate::Updated(version) => {
            let title = words.about(Text::HostWasUpdated, version);
            outcome(Mark::Good, &title, None, None, cx)
        }
        ServiceUpdate::UpToDate => {
            let title = words.get(Text::HostIsUpToDate);
            outcome(Mark::Good, title, None, None, cx)
        }
        ServiceUpdate::RolledBack { from, to } => {
            let title = words.about(Text::HostWentBack, from).replace("{old}", to);
            let told = words.get(Text::KeepUsingTheOldOne);
            outcome(Mark::Caution, &title, Some(told), None, cx)
        }
        ServiceUpdate::Failed(reason) => {
            let title = words.get(Text::HostWasNotUpdated);
            let next = words.get(Text::MakeSureItIsOnline);
            let told = match reason {
                Some(reason) => format!("{}\n{next}", words.about(Text::TheHostSays, reason)),
                None => next.to_owned(),
            };
            outcome(Mark::Trouble, title, Some(&told), None, cx)
        }
        ServiceUpdate::NotStarted(trouble) => {
            let title = words.get(Text::UpdateDidNotStart);
            let told = match trouble {
                UpkeepTrouble::Failed => Text::MakeSureItIsOnline,
                trouble => why(*trouble),
            };
            let again = known.has_update && !host.read_only;
            let again = again.then(|| {
                let button = Button::new("try-updating-again").plain(cx);
                let button = button
                    .label(words.get(Text::TryAgain))
                    .disabled(!may_change);
                asks_to_update(button, state, host, words)
            });
            outcome(Mark::Trouble, title, Some(words.get(told)), again, cx)
        }
        ServiceUpdate::Unsure(to) => {
            let to = to.clone().unwrap_or_else(latest);
            let title = words.about(Text::CouldNotConfirmUpdate, &to);
            let told = words.get(Text::CheckingOnlyLooks);
            outcome(Mark::Caution, &title, Some(told), Some(again()), cx)
        }
    };
    Some(shown)
}

fn name_of(step: UpdateStep) -> Text {
    match step {
        UpdateStep::Starting => Text::HostStartsUpdating,
        UpdateStep::Restarting => Text::HostRestarts,
        UpdateStep::Reconnecting => Text::PurrdrReconnects,
        UpdateStep::Checking => Text::PurrdrChecksVersion,
    }
}

fn settings(
    host: &Host,
    service: &ServiceUpkeep,
    known: &HostServiceStatus,
    may_change: bool,
    words: &Words,
    cx: &App,
) -> Div {
    let channel = known.channel.map(|current| {
        let shown = named(
            Text::UpdateChannel,
            Text::WhatBetaIs,
            service.channel,
            words,
            cx,
        );
        shown
            .child(channels(host, current, may_change, words, cx))
            .into_any_element()
    });
    let automatic = {
        let id = host.id.clone();
        let name = words.get(Text::AutomaticUpdates);
        let switch = Switch::new("update-automatically", name, known.auto_update, {
            move |is_on, _, cx| act(&id, UpkeepAct::TurnAutoUpdate(is_on), cx)
        });
        named(
            Text::AutomaticUpdates,
            Text::HowHostUpdatesItself,
            service.auto_update,
            words,
            cx,
        )
        .child(switch.small().disabled(!may_change))
        .into_any_element()
    };
    let last = known.last_update.as_ref();
    let last = last.map(|last| {
        let told = last_update(last, words);
        fact(Text::LastUpdateCheck, &told, None, words, cx).into_any_element()
    });
    let troubles = [
        (service.channel, Text::ChannelNotChanged),
        (service.auto_update, Text::AutoUpdateNotChanged),
    ];
    let troubles = troubles.into_iter().filter_map(|(change, title)| {
        let Some(SettingChange::NotChanged(trouble)) = change else {
            return None;
        };
        let title = match trouble {
            UpkeepTrouble::Unsure => Text::UpkeepUnsure,
            _ => title,
        };
        let told = match trouble {
            UpkeepTrouble::Unsure => Text::ReadsAgainWhenBack,
            trouble => why(trouble),
        };
        let told = format!("{}\n{}", words.get(title), words.get(told));
        Some(small_trouble(&told, cx))
    });
    let rows = channel.into_iter().chain([automatic]).chain(last);
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(group(rows, cx))
        .children(troubles)
}

fn named(name: Text, told: Text, change: Option<SettingChange>, words: &Words, cx: &App) -> Div {
    let is_changing = change == Some(SettingChange::UnderWay);
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(words.get(name))
                .child(small_note(words.get(told), cx)),
        )
        .when(is_changing, |row| {
            let quiet = cx.theme().muted_foreground;
            let label = words.get(Text::WaitingForHost);
            row.child(
                labelled("waiting-for-host", Role::Status, label.into())
                    .flex_none()
                    .child(Spinner::new().small().color(quiet)),
            )
        })
}

fn channel_name(channel: UpdateChannel, words: &Words) -> &'static str {
    match channel {
        UpdateChannel::Stable => words.get(Text::StableChannel),
        UpdateChannel::Beta => BETA,
    }
}

fn channels(
    host: &Host,
    current: UpdateChannel,
    may_change: bool,
    words: &Words,
    cx: &App,
) -> impl IntoElement + use<> {
    let shown = channel_name(current, words);
    let label = format!("{}: {shown}", words.get(Text::UpdateChannel));
    let (id, words) = (host.id.clone(), *words);
    let menu = move |_: &mut Window, _: &mut App| {
        let choices = [UpdateChannel::Stable, UpdateChannel::Beta];
        choices.into_iter().fold(Menu::new(), |menu, channel| {
            let id = id.clone();
            let choice = Choice::new(channel_name(channel, &words)).checked(channel == current);
            menu.choice(choice.on_choose(move |window, cx| {
                if channel == current {
                    return;
                }
                let id = id.clone();
                ask_to_switch(channel, &words).ask(window, cx, move |_, cx| {
                    act(&id, UpkeepAct::ChooseChannel(channel), cx);
                });
            }))
        })
    };
    pop_up_button("update-channel", label, shown, !may_change, menu, cx)
}

fn ask_to_switch(channel: UpdateChannel, words: &Words) -> Question {
    let (title, told, yes) = match channel {
        UpdateChannel::Beta => (
            Text::AskToJoinBeta,
            Text::WhatJoiningBetaDoes,
            Text::JoinBeta,
        ),
        UpdateChannel::Stable => (
            Text::AskToLeaveBeta,
            Text::WhatLeavingBetaDoes,
            Text::LeaveBeta,
        ),
    };
    Question::new(words.get(title), words.get(told), words.get(yes)).or(words.get(Text::Cancel))
}

fn last_update(last: &LastUpdate, words: &Words) -> String {
    match last.at.parse::<Timestamp>() {
        Ok(at) => {
            let at = told_moment(at, &ZonedDateTime::now(), words.0);
            format!("{at} · {}", last.result)
        }
        Err(_) => last.result.clone(),
    }
}
