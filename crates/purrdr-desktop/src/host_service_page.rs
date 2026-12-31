use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Role, Window};
use jiff::{Timestamp, ZonedDateTime};
use purrdr_desktop_core::{
    Host, HostPart, HostServiceStatus, HostUpkeep, Interrupted, LastUpdate, NeedsUpdate,
    ServiceRemoval, ServiceUpdate, ServiceUpkeep, SettingChange, SetupStopped, SetupTrouble, State,
    Text, UpdateChannel, UpdateStep, UpkeepAct, UpkeepTrouble, told_moment,
};

use crate::add_ssh::explain;
use crate::controls::{ButtonLook as _, Switch};
use crate::host_page::remove;
use crate::install_host::host_says;
use crate::menu::{Choice, Menu, pop_up_button};
use crate::parts::{
    Command, STATUS, UNINSTALL, UPDATE, Words, heading, labelled, small_note, small_trouble,
};
use crate::system_panels::Question;
use crate::upkeep_parts::{
    Door, Mark, act, check_again, door, doors, fact, group, not_read, offline, outcome, read_again,
    read_only, reading, steps, why,
};
use crate::{app, layout};

const BETA: &str = "Beta";

pub fn entrance(state: &State, host: &Host, words: &Words, cx: &App) -> Option<Div> {
    let service = &state.host_upkeep.as_ref()?.service;
    let removal = match &service.removal {
        Some(ServiceRemoval::Removed { .. }) => Some(Text::ServiceIsGone),
        Some(ServiceRemoval::UnderWay) => Some(Text::ServiceBeingRemoved),
        _ if host.lost_its_service() => Some(Text::ServiceIsMissing),
        Some(ServiceRemoval::NotRemoved(stopped)) if stopped.trouble == SetupTrouble::Unsure => {
            Some(Text::ServiceMaybeRemoved)
        }
        Some(ServiceRemoval::NotRemoved(_)) | None => None,
    };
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
        id: "open-host-service".into(),
        part: HostPart::HostService,
        name: words.get(Text::HostService).to_owned(),
        value: removal
            .map(|removal| words.get(removal).to_owned())
            .or(value),
        told: host.read_only.then_some(Text::LookNotUpdate),
        opens_offline: removal.is_some(),
    };
    Some(doors([door(shown, host, words, cx)], cx))
}

pub fn page(state: &State, host: &Host, upkeep: &HostUpkeep, words: &Words, cx: &App) -> Div {
    let service = &upkeep.service;
    let page = v_flex().w_full().gap(layout::GUIDE_GAP);
    if let Some(ServiceRemoval::Removed { warnings }) = &service.removal {
        return page.child(removed(host, warnings, words, cx));
    }
    if host.lost_its_service() && service.removal != Some(ServiceRemoval::UnderWay) {
        let title = words.get(Text::HostHasNoServiceNow);
        let told = words.get(Text::ReinstallToUseIt);
        return page.child(without_service(host, Mark::Caution, title, told, words, cx));
    }
    let trouble = service.status.trouble;
    let Some(known) = &service.status.known else {
        let page = page.children(offline(host, words, cx));
        if !host.is_reached {
            return page.children(removal(host, service, false, words, cx));
        }
        let trouble = trouble.filter(|trouble| *trouble != UpkeepTrouble::Offline);
        let shown = match trouble {
            None => return page.child(reading(words, cx)),
            Some(UpkeepTrouble::HostTooOld) => too_old(host, words, cx),
            Some(UpkeepTrouble::NotManaged) => return page.child(not_managed(words, cx)),
            Some(trouble) => not_read(host, trouble, words, cx),
        };
        let may_change = !host.read_only && !service.is_busy();
        return page
            .child(shown)
            .children(read_only(host, Text::CannotUpdateReadOnly, words, cx))
            .children(removal(host, service, may_change, words, cx));
    };
    let is_removing = service.removal == Some(ServiceRemoval::UnderWay);
    let may_change = host.is_reached && !host.read_only && !service.is_busy();
    let trouble = trouble.filter(|trouble| *trouble != UpkeepTrouble::Offline);
    let offline = offline(host, words, cx).filter(|_| !is_removing);
    page.children(offline)
        .child(versions(state, host, service, known, may_change, words, cx))
        .children(update(state, host, service, known, may_change, words, cx))
        .children(trouble.map(|trouble| not_read(host, trouble, words, cx)))
        .children(read_only(host, Text::CannotUpdateReadOnly, words, cx))
        .child(settings(host, service, known, may_change, words, cx))
        .children(removal(host, service, may_change, words, cx))
}

fn removal(
    host: &Host,
    service: &ServiceUpkeep,
    may_change: bool,
    words: &Words,
    cx: &App,
) -> Option<Div> {
    let shown = v_flex().w_full().gap(layout::GAP);
    match &service.removal {
        Some(ServiceRemoval::UnderWay) => {
            let title = words.get(Text::RemovingHostService);
            let told = words.get(Text::ConnectionEndsThen);
            return Some(shown.child(outcome(Mark::Busy, title, Some(told), None, cx)));
        }
        Some(ServiceRemoval::NotRemoved(stopped)) if stopped.trouble == SetupTrouble::Unsure => {
            let title = words.get(Text::NotSureItWasRemoved);
            let told = words.get(Text::SeeOnTheHost);
            return Some(
                shown
                    .child(outcome(Mark::Caution, title, Some(told), None, cx))
                    .child(Command::new("status-command", STATUS, words)),
            );
        }
        Some(ServiceRemoval::NotRemoved(_) | ServiceRemoval::Removed { .. }) | None => {}
    }
    if host.read_only || host.connections.over_ssh().is_none() {
        return None;
    }
    let failed = match &service.removal {
        Some(ServiceRemoval::NotRemoved(stopped)) => Some(not_removed(stopped, words, cx)),
        _ => None,
    };
    let id = host.id.clone();
    let question = Question::new(
        words.get(Text::AskToRemoveHostService),
        words.get(Text::WhatRemovingTheServiceDoes),
        words.get(Text::Remove),
    )
    .or(words.get(Text::Cancel))
    .destructive();
    let button = Button::new("remove-host-service")
        .plain(cx)
        .flex_none()
        .text_color(cx.theme().danger)
        .label(words.asking(Text::RemoveEllipsis, cx))
        .accessibility_label(words.asking(Text::RemoveHostServiceEllipsis, cx))
        .disabled(!may_change)
        .on_click(move |_, window, cx| {
            let id = id.clone();
            question.clone().ask(window, cx, move |_, cx| {
                act(&id, UpkeepAct::RemoveService, cx);
            });
        });
    let row = h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(words.get(Text::RemoveHostService))
                .child(small_note(words.get(Text::ReinstallAfterRemoving), cx)),
        )
        .child(button)
        .into_any_element();
    Some(
        shown
            .child(heading(words.get(Text::Maintenance), layout::BODY_TEXT))
            .child(group([row], cx))
            .children(failed),
    )
}

fn not_removed(stopped: &SetupStopped, words: &Words, cx: &App) -> Div {
    let (told, has_command) = match stopped.trouble {
        SetupTrouble::Ssh(trouble) => (explain(trouble).1, false),
        SetupTrouble::NothingInstalled => (Text::NothingToRemoveThere, false),
        SetupTrouble::CutOff => (Text::RemovalCutOff, false),
        SetupTrouble::NotAllowedHere => (Text::HostDoesNotAllowIt, true),
        SetupTrouble::AnotherHost => (Text::LeadsToAnotherHost, true),
        SetupTrouble::HostNotConfirmed => (Text::HostNotConfirmed, true),
        _ => (Text::RemoveItOnTheHost, true),
    };
    let says = host_says(stopped.detail.as_deref(), words);
    let told: Vec<_> = says.into_iter().chain([words.get(told).into()]).collect();
    let title = words.get(Text::ServiceWasNotRemoved);
    let shown = outcome(Mark::Trouble, title, Some(&told.join("\n")), None, cx);
    let command = has_command.then(|| Command::new("uninstall-command", UNINSTALL, words));
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(shown)
        .children(command)
}

fn removed(host: &Host, warnings: &[String], words: &Words, cx: &App) -> Div {
    let title = words.get(Text::ServiceWasRemoved);
    let next = words.get(Text::HostStaysInTheList).to_owned();
    let warnings = warnings.iter();
    let says = warnings.map(|warning| words.about(Text::TheHostSays, warning));
    let told: Vec<_> = [next].into_iter().chain(says).collect();
    without_service(host, Mark::Good, title, &told.join("\n"), words, cx)
}

fn without_service(
    host: &Host,
    mark: Mark,
    title: &str,
    told: &str,
    words: &Words,
    cx: &App,
) -> Div {
    let id = host.id.clone();
    let again = Button::new("reinstall-host-service")
        .plain(cx)
        .label(words.asking(Text::ReinstallEllipsis, cx))
        .on_click(move |_, _, cx| app::reinstall_host_service(id.clone(), cx));
    v_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(outcome(mark, title, Some(told), None, cx))
        .child(
            h_flex()
                .justify_end()
                .gap(layout::GAP)
                .child(remove(host, words, cx))
                .child(again),
        )
}

fn too_old(host: &Host, words: &Words, cx: &App) -> Div {
    let title = words.get(Text::UpdateItOnce);
    let gap = host.version_gap(NeedsUpdate::HostService);
    let told = words.version_gap(gap, Text::ManagingNeedsVersion, Text::ManagingNeedsUpdate);
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(outcome(Mark::Info, title, Some(&told), None, cx))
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
            let again = read_again(&host.id, Text::TryAgain, words, cx);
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
    let working = working.iter().map(|chat| {
        let agent = chat.agent.as_ref().map(ToString::to_string);
        (chat.name.clone(), agent.unwrap_or_default())
    });
    let what = words.get(Text::WhatUpdatingDoes);
    Question::new(
        words.get(Text::AskToUpdateHost),
        format!("{who}{what}"),
        words.get(Text::UpdateNow),
    )
    .listing(words.get(Text::AgentsAtWork), working.collect())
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
            v_flex()
                .w_full()
                .gap(layout::WIDE_GAP)
                .child(outcome(Mark::Busy, &title, told, None, cx))
                .child(steps)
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
                    .label(words.asking(Text::TryAgainEllipsis, cx))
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
        let told = words.one_after_another(words.get(title), words.get(told));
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
