use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div};
use purrdr_desktop_core::{
    HerdrByCommand, HerdrNeed, HerdrOnHost, HerdrSetupFailure, HerdrStanding, HerdrUpdate,
    HerdrUpdateFailure, HerdrUpdateNews, HerdrUpkeep, Host, HostPart, HostUpkeep, NewestHerdr,
    SettingChange, Text, UpkeepAct, UpkeepTrouble,
};

use crate::controls::ButtonLook as _;
use crate::layout;
use crate::parts::{Command, Copies, Words, note};
use crate::system_panels::Question;
use crate::upkeep_parts::{
    Door, Mark, act, check_again, door, fact, group, not_read, offline, outcome, read_again,
    read_only, reading, why,
};

pub const HERDR: &str = "herdr";
const INSTALL: &str = "curl -fsSL https://herdr.dev/install.sh | sh";
const INSTALL_ON_WINDOWS: &str =
    r#"powershell -ExecutionPolicy Bypass -c "irm https://herdr.dev/install.ps1 | iex""#;
const START: &str = "herdr";
const UPDATE: &str = "herdr update";

pub fn entrance(herdr: &HerdrUpkeep, host: &Host, words: &Words, cx: &App) -> Button {
    let known = herdr.now.known.as_ref();
    let value = known.map(|known| {
        let is_ready = known.standing == HerdrStanding::Ready;
        let standing = match herdr.is_being_set_up() {
            true => Text::SettingUp,
            false => standing_name(known.standing),
        };
        let standing = words.get(standing);
        match &known.version {
            Some(version) if is_ready => version.clone(),
            Some(version) => format!("{version} · {standing}"),
            None => standing.to_owned(),
        }
    });
    let shown = Door {
        id: "open-herdr".into(),
        part: HostPart::Herdr,
        name: HERDR.to_owned(),
        value,
        told: None,
        opens_offline: false,
    };
    door(shown, host, words, cx)
}

fn standing_name(standing: HerdrStanding) -> Text {
    match standing {
        HerdrStanding::Ready => Text::HerdrRuns,
        HerdrStanding::TooOld => Text::HerdrTooOldInBrief,
        HerdrStanding::NotInstalled => Text::HerdrNotInstalled,
        HerdrStanding::NotRunning => Text::HerdrDoesNotRun,
        HerdrStanding::Unknown => Text::HerdrUnknown,
    }
}

pub fn page(host: &Host, upkeep: &HostUpkeep, words: &Words, cx: &App) -> Div {
    let herdr = &upkeep.herdr;
    let page = v_flex()
        .w_full()
        .gap(layout::GUIDE_GAP)
        .children(offline(host, words, cx));
    let trouble = herdr.now.trouble;
    let trouble = trouble.filter(|trouble| *trouble != UpkeepTrouble::Offline);
    let page = match (&herdr.now.known, trouble) {
        (Some(known), trouble) => {
            let version = known.version.as_deref();
            let version = version.map(|version| fact(Text::Version, version, None, words, cx));
            let standing = words.get(standing_name(known.standing));
            let standing = fact(Text::Status, standing, None, words, cx);
            let newest = newest(host, herdr, known, words, cx);
            let facts = version.into_iter().chain(newest).chain([standing]);
            page.child(group(facts.map(IntoElement::into_any_element), cx))
                .children(setting_up(host, herdr, known, words, cx))
                .children(updating(host, herdr, known, words, cx))
                .children(trouble.map(|trouble| not_read(host, trouble, words, cx)))
        }
        (None, Some(UpkeepTrouble::HostTooOld)) => page.children(without_help(host, words, cx)),
        (None, Some(trouble)) => page.child(not_read(host, trouble, words, cx)),
        (None, None) => page.when(host.is_reached, |page| page.child(reading(words, cx))),
    };
    page.children(read_only(host, Text::CannotChangeReadOnly, words, cx))
        .child(note(words.get(Text::WhatHerdrIs), cx))
}

fn without_help(host: &Host, words: &Words, cx: &App) -> Vec<Div> {
    let told = words.get(Text::HerdrNeedsHostUpdate);
    match host.herdr_status().herdr_need() {
        Some(need) => vec![by_hand(host, need, told, words, cx)],
        None => vec![outcome(Mark::Info, told, None, None, cx)],
    }
}

fn by_hand(host: &Host, need: HerdrNeed, why: &str, words: &Words, cx: &App) -> Div {
    let title = match need {
        HerdrNeed::Install => Text::InstallHerdrThere,
        HerdrNeed::Start => Text::StartHerdrThere,
    };
    let told = format!("{why}\n{}", words.about(Text::RunThisOn, &host.name));
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(outcome(Mark::Info, words.get(title), Some(&told), None, cx))
        .child(commands(need, words, cx))
}

fn commands(need: HerdrNeed, words: &Words, cx: &App) -> Div {
    let shown = v_flex().w_full().gap(layout::GAP);
    match need {
        HerdrNeed::Start => shown.child(Command::new("start-herdr-command", START, words)),
        HerdrNeed::Install => shown
            .child(note(words.get(Text::OnMacAndLinux), cx))
            .child(
                Command::new("install-herdr-command", INSTALL, words)
                    .told_as(Copies::CommandFor(Text::OnMacAndLinux)),
            )
            .child(note(words.get(Text::OnWindows), cx))
            .child(
                Command::new(
                    "install-herdr-on-windows-command",
                    INSTALL_ON_WINDOWS,
                    words,
                )
                .told_as(Copies::CommandFor(Text::OnWindows)),
            ),
    }
}

fn setting_up(
    host: &Host,
    herdr: &HerdrUpkeep,
    known: &HerdrOnHost,
    words: &Words,
    cx: &App,
) -> Option<Div> {
    if let Some(need) = herdr.under_way() {
        let (title, told) = match need {
            HerdrNeed::Start => (Text::StartingHerdr, Text::PageUpdatesItself),
            HerdrNeed::Install => (Text::InstallingHerdr, Text::StartsByItself),
        };
        let title = words.about(title, &host.name);
        let told = Some(words.get(told));
        return Some(outcome(Mark::Busy, &title, told, None, cx));
    }
    if herdr.update.is_under_way() {
        return None;
    }
    if known.standing == HerdrStanding::Unknown {
        let title = words.get(Text::CannotTellAboutHerdr);
        let again = check_again(&host.id, words, cx);
        return Some(outcome(Mark::Caution, title, None, Some(again), cx));
    }
    let need = known.standing.need()?;
    if let Some(SettingChange::NotChanged(trouble)) = herdr.asked {
        return Some(not_asked(host, need, trouble, words, cx));
    }
    if let Some(failure) = known.failure() {
        return Some(failed(host, need, failure, words, cx));
    }
    if !known.host_can_set_up {
        let told = words.get(Text::HerdrNeedsHostUpdate);
        return Some(by_hand(host, need, told, words, cx));
    }
    let (mark, title, told) = match need {
        HerdrNeed::Install => (Mark::Info, Text::NoHerdrOnHost, Text::PurrdrCanInstallHerdr),
        HerdrNeed::Start => (Mark::Caution, Text::HerdrIsStopped, Text::ChatsWaitForHerdr),
    };
    let next = ask(host, need, words, cx);
    let (title, told) = (words.get(title), words.get(told));
    Some(outcome(mark, title, Some(told), next, cx))
}

fn newest(
    host: &Host,
    herdr: &HerdrUpkeep,
    known: &HerdrOnHost,
    words: &Words,
    cx: &App,
) -> Option<Div> {
    if known.standing == HerdrStanding::NotInstalled {
        return None;
    }
    let update = &herdr.update;
    let (told, next) = match &update.versions.known.as_ref()?.newest {
        NewestHerdr::Newer(version) => {
            let is_told = known.standing == HerdrStanding::TooOld || update.news().is_some();
            let offers = !is_told && update.may_be_asked();
            let next = offers
                .then(|| ask_to_update(host, herdr, words, cx))
                .flatten();
            (version.as_str(), next)
        }
        NewestHerdr::UpToDate => (words.get(Text::IsUpToDate), None),
        _ => {
            let is_settled = update.versions.is_settled();
            let again = read_again(&host.id, Text::TryAgain, words, cx);
            let again = again.disabled(!host.is_reached || !is_settled);
            (words.get(Text::CouldNotCheck), Some(again))
        }
    };
    Some(fact(Text::NewestVersion, told, next, words, cx))
}

fn updating(
    host: &Host,
    herdr: &HerdrUpkeep,
    known: &HerdrOnHost,
    words: &Words,
    cx: &App,
) -> Option<Div> {
    let update = &herdr.update;
    if known.standing == HerdrStanding::NotInstalled || herdr.is_being_set_up() {
        return None;
    }
    if let Some(news) = update.news() {
        return Some(told_news(host, herdr, news, words, cx));
    }
    let is_unknown = update.newer().is_some() && update.way_is_unknown();
    let by_command = update.by_command().map(|(command, reason)| {
        let why = match reason {
            HerdrByCommand::NeedsPermission => Text::HerdrNeedsAdmin,
            HerdrByCommand::SessionsMustStop => Text::HerdrMustStop,
            _ => Text::HerdrFromPackages,
        };
        (command, words.get(why))
    });
    if known.standing == HerdrStanding::TooOld {
        return Some(too_old(host, herdr, known, by_command, words, cx));
    }
    if let Some((command, why)) = by_command.filter(|_| update.newer().is_some()) {
        let title = words.get(Text::UpdateHerdrThere);
        return Some(update_there(
            host,
            (Mark::Info, title),
            why,
            command,
            words,
            cx,
        ));
    }
    let needs_host = update.versions.trouble == Some(UpkeepTrouble::HostTooOld);
    let why = match (needs_host, is_unknown) {
        (true, _) => Text::HerdrUpdateNeedsHost,
        (false, true) => Text::HerdrUpdateWayUnknown,
        (false, false) => return None,
    };
    let shown = (Mark::Info, words.get(Text::UpdateHerdrThere));
    Some(update_there(host, shown, words.get(why), UPDATE, words, cx))
}

fn update_there(
    host: &Host,
    (mark, title): (Mark, &str),
    why: &str,
    command: &str,
    words: &Words,
    cx: &App,
) -> Div {
    let told = format!("{why}\n{}", words.about(Text::RunThisOn, &host.name));
    let command = command.to_owned();
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(outcome(mark, title, Some(&told), None, cx))
        .child(Command::new("update-herdr-command", command, words))
}

fn too_old(
    host: &Host,
    herdr: &HerdrUpkeep,
    known: &HerdrOnHost,
    by_command: Option<(&str, &str)>,
    words: &Words,
    cx: &App,
) -> Div {
    let version = known.version.as_deref().unwrap_or_default();
    let title = words.about(Text::HerdrIsTooOld, version);
    let needs = words.get(Text::HerdrNeedsNewer);
    let next = herdr.update.may_be_asked();
    let next = next
        .then(|| ask_to_update(host, herdr, words, cx))
        .flatten();
    if next.is_some() {
        return outcome(Mark::Caution, &title, Some(needs), next, cx);
    }
    let (command, why) = match by_command {
        Some((command, why)) => (command, format!("{needs}\n{why}")),
        None => (UPDATE, needs.to_owned()),
    };
    update_there(host, (Mark::Caution, &title), &why, command, words, cx)
}

fn told_news(
    host: &Host,
    herdr: &HerdrUpkeep,
    news: HerdrUpdateNews,
    words: &Words,
    cx: &App,
) -> Div {
    let again = || check_again(&host.id, words, cx);
    let may_retry = herdr.update.may_be_asked();
    let retry = || {
        may_retry
            .then(|| ask_to_update(host, herdr, words, cx))
            .flatten()
    };
    let try_again = || {
        let label = words.asking(Text::TryAgainEllipsis, cx);
        retry().map(|button| button.plain(cx).label(label))
    };
    match news {
        HerdrUpdateNews::Updating => {
            let title = words.about(Text::UpdatingHerdr, &host.name);
            outcome(Mark::Busy, &title, None, None, cx)
        }
        HerdrUpdateNews::Updated => {
            outcome(Mark::Good, words.get(Text::HerdrWasUpdated), None, None, cx)
        }
        HerdrUpdateNews::NeedsRestart => {
            let title = words.get(Text::HerdrWasUpdated);
            let told = words.get(Text::RestartHerdrThere);
            outcome(Mark::Good, title, Some(told), Some(again()), cx)
        }
        HerdrUpdateNews::NotSure => {
            let title = words.get(Text::NotSureHerdrUpdated);
            let (told, next) = match retry() {
                Some(retry) => (Text::HerdrMayBeUpdatedAgain, retry),
                None => (Text::CheckingReadsHerdr, again()),
            };
            outcome(Mark::Caution, title, Some(words.get(told)), Some(next), cx)
        }
        HerdrUpdateNews::NotAsked(UpkeepTrouble::Unsure) => {
            let title = words.get(Text::NotSureHerdrUpdated);
            let told = words.get(Text::CheckingReadsHerdr);
            outcome(Mark::Caution, title, Some(told), Some(again()), cx)
        }
        HerdrUpdateNews::NotAsked(trouble) => {
            let title = words.get(Text::HerdrWasNotUpdated);
            outcome(
                Mark::Trouble,
                title,
                Some(words.get(why(trouble))),
                try_again(),
                cx,
            )
        }
        HerdrUpdateNews::NotUpdated {
            reason,
            detail,
            command,
        } => {
            let title = words.get(Text::HerdrWasNotUpdated);
            let told = with_detail(words.get(why_not_updated(reason)), detail.as_deref(), words);
            let failed = outcome(Mark::Trouble, title, Some(&told), try_again(), cx);
            let shown = v_flex().w_full().gap(layout::GAP).child(failed);
            match command {
                Some(command) => shown
                    .child(note(&words.about(Text::OrRunThisOn, &host.name), cx))
                    .child(Command::new("update-herdr-command", command, words)),
                None => shown,
            }
        }
    }
}

fn why_not_updated(reason: HerdrUpdateFailure) -> Text {
    match reason {
        HerdrUpdateFailure::Network => Text::HerdrNotDownloaded,
        HerdrUpdateFailure::Verification => Text::HerdrNotVerified,
        HerdrUpdateFailure::PermissionDenied => Text::HerdrNotPermitted,
        HerdrUpdateFailure::PackageManager => Text::HerdrFromPackages,
        HerdrUpdateFailure::SessionsMustStop => Text::HerdrMustStop,
        HerdrUpdateFailure::NotInstalled => Text::HerdrNotInstalled,
        HerdrUpdateFailure::TimedOut => Text::HerdrTookTooLong,
        _ => Text::HerdrFailedSomehow,
    }
}

fn with_detail(why: &str, detail: Option<&str>, words: &Words) -> String {
    match detail.map(str::trim).filter(|detail| !detail.is_empty()) {
        Some(detail) => format!("{why}\n{}", words.about(Text::TheHostSays, detail)),
        None => why.to_owned(),
    }
}

fn ask_to_update(host: &Host, herdr: &HerdrUpkeep, words: &Words, cx: &App) -> Option<Button> {
    let HerdrUpdate { versions, .. } = &herdr.update;
    let from = versions.known.as_ref()?.installed.as_deref();
    let to = herdr.update.newer().filter(|_| !host.read_only)?;
    let from = from.unwrap_or_else(|| words.get(Text::HerdrUnknown));
    let told = words.about(Text::WhatUpdatingHerdrDoes, to);
    let question = Question::new(
        words.get(Text::AskToUpdateHerdr),
        told.replace("{old}", from),
        words.get(Text::UpdateNow),
    )
    .or(words.get(Text::Cancel));
    let id = host.id.clone();
    let button = Button::new("update-herdr")
        .main(cx)
        .label(words.asking(Text::UpdateHerdrEllipsis, cx))
        .disabled(!host.is_reached || herdr.is_being_set_up())
        .on_click(move |_, window, cx| {
            let id = id.clone();
            question.clone().ask(window, cx, move |_, cx| {
                act(&id, UpkeepAct::UpdateHerdr, cx);
            });
        });
    Some(button)
}

fn not_asked(host: &Host, need: HerdrNeed, trouble: UpkeepTrouble, words: &Words, cx: &App) -> Div {
    if trouble == UpkeepTrouble::Unsure {
        let title = words.get(Text::NotSureHerdrStarted);
        let told = words.get(Text::ReadsAgainWhenBack);
        let again = check_again(&host.id, words, cx);
        return outcome(Mark::Caution, title, Some(told), Some(again), cx);
    }
    let title = words.get(not_done(need));
    let next = ask(host, need, words, cx);
    outcome(
        Mark::Trouble,
        title,
        Some(words.get(why(trouble))),
        next,
        cx,
    )
}

fn not_done(need: HerdrNeed) -> Text {
    match need {
        HerdrNeed::Install => Text::HerdrWasNotInstalled,
        HerdrNeed::Start => Text::HerdrDidNotStart,
    }
}

fn failed(
    host: &Host,
    need: HerdrNeed,
    (reason, detail): (HerdrSetupFailure, Option<&str>),
    words: &Words,
    cx: &App,
) -> Div {
    let why = words.get(match reason {
        HerdrSetupFailure::Network => Text::HerdrNotDownloaded,
        HerdrSetupFailure::Verification => Text::HerdrNotVerified,
        HerdrSetupFailure::PermissionDenied => Text::HerdrNotPermitted,
        HerdrSetupFailure::SystemUnsupported => Text::HerdrSystemUnsupported,
        HerdrSetupFailure::NotStarted => Text::HerdrInstalledNotStarted,
        HerdrSetupFailure::TimedOut => Text::HerdrTookTooLong,
        _ => Text::HerdrFailedSomehow,
    });
    let told = with_detail(why, detail, words);
    let can_retry = reason != HerdrSetupFailure::SystemUnsupported;
    let next = can_retry.then(|| ask(host, need, words, cx)).flatten();
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(outcome(
            Mark::Trouble,
            words.get(not_done(need)),
            Some(&told),
            next,
            cx,
        ))
        .child(note(&words.about(Text::OrRunThisOn, &host.name), cx))
        .child(commands(need, words, cx))
}

fn ask(host: &Host, need: HerdrNeed, words: &Words, cx: &App) -> Option<Button> {
    if host.read_only {
        return None;
    }
    let (label, title, told, yes) = match need {
        HerdrNeed::Install => (
            Text::InstallHerdrEllipsis,
            Text::AskToInstallHerdr,
            Text::WhatInstallingHerdrDoes,
            Text::Install,
        ),
        HerdrNeed::Start => (
            Text::StartHerdrEllipsis,
            Text::AskToStartHerdr,
            Text::WhatStartingHerdrDoes,
            Text::Start,
        ),
    };
    let question = Question::new(
        words.about(title, &host.name),
        words.get(told),
        words.get(yes),
    )
    .or(words.get(Text::Cancel));
    let id = host.id.clone();
    let button = Button::new("set-up-herdr")
        .main(cx)
        .label(words.asking(label, cx))
        .disabled(!host.is_reached)
        .on_click(move |_, window, cx| {
            let id = id.clone();
            question.clone().ask(window, cx, move |_, cx| {
                act(&id, UpkeepAct::SetUpHerdr, cx);
            });
        });
    Some(button)
}
