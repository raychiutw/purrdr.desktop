use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, div};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{
    Action, Host, HostPart, HostUpkeep, LinkCommand, PairingCommands, SourceId, State, Text,
    ToolOnHost, ToolStanding, UpkeepAct, UpkeepTrouble,
};

use crate::add_host::step;
use crate::controls::ButtonLook as _;
use crate::host_status::moment_in_a_sentence;
use crate::parts::{Command, Copies, Words, card, heading, note, small_note};
use crate::system::{System, running};
use crate::upkeep_parts::{
    Door, Mark, act, check_again, door, doors, fact, group, not_read, offline, outcome, too_old,
};
use crate::{app, backup, herdr_page, layout};

pub fn section(state: &State, host: &Host, words: &Words, cx: &App) -> Option<Div> {
    let upkeep = state.host_upkeep.as_ref()?;
    let tools = &upkeep.tools;
    let herdr = || herdr_page::entrance(&upkeep.herdr, host, words, cx);
    let shown = match tools.tools() {
        Some(tools) => {
            let rows = tools.iter().enumerate().map(|(place, tool)| {
                if tool.is_herdr() {
                    return herdr();
                }
                let shown = Door {
                    id: ("open-tool", place).into(),
                    part: HostPart::Tool(tool.id.clone()),
                    name: tool.name.clone(),
                    value: Some(in_brief(tool, words)),
                    told: None,
                    opens_offline: false,
                };
                door(shown, host, words, cx)
            });
            doors(rows.collect::<Vec<_>>(), cx)
        }
        None => doors([herdr()], cx),
    };
    let needs_update = host.is_reached && tools.now.trouble == Some(UpkeepTrouble::HostTooOld);
    Some(
        v_flex()
            .w_full()
            .gap(layout::GAP)
            .child(heading(words.get(Text::Tools), layout::BODY_TEXT))
            .child(shown)
            .when(tools.none_is_set_up(), |section| {
                section.child(note(words.get(Text::SetUpOneTool), cx))
            })
            .when(needs_update, |section| {
                section.child(too_old(host, Text::ToolsNeedHostUpdate, words, cx))
            }),
    )
}

fn standing_name(standing: ToolStanding) -> Text {
    match standing {
        ToolStanding::Ready => Text::ToolPaired,
        ToolStanding::NotRunning => Text::ToolDoesNotRun,
        ToolStanding::NeedsPairingAgain => Text::ToolNeedsPairingAgain,
        ToolStanding::TooOld => Text::HerdrTooOldInBrief,
        ToolStanding::NotPaired => Text::ToolNotPaired,
        ToolStanding::NotInstalled => Text::HerdrNotInstalled,
        ToolStanding::Unknown => Text::HerdrUnknown,
    }
}

fn in_brief(tool: &ToolOnHost, words: &Words) -> String {
    let standing = words.get(standing_name(tool.standing));
    match (&tool.version, tool.standing) {
        (Some(version), ToolStanding::Ready) => version.clone(),
        (None, _) | (_, ToolStanding::NotPaired | ToolStanding::NotInstalled) => {
            standing.to_owned()
        }
        (Some(version), _) => format!("{version} · {standing}"),
    }
}

pub fn name(upkeep: &HostUpkeep, id: &SourceId) -> String {
    let tool = upkeep.tools.tool(id);
    tool.map_or_else(|| id.as_str().to_owned(), |tool| tool.name.clone())
}

pub fn page(host: &Host, upkeep: &HostUpkeep, id: &SourceId, words: &Words, cx: &App) -> Div {
    let page = v_flex().w_full().gap(layout::GUIDE_GAP);
    let name = name(upkeep, id);
    let tools = &upkeep.tools;
    let Some(tool) = tools.tool(id) else {
        return page.child(cannot_tell(host, &name, words, cx));
    };
    let standing = words.get(standing_name(tool.standing));
    let version = tool.version.as_deref();
    let version = version.map(|version| fact(Text::Version, version, None, words, cx));
    let status = fact(Text::Status, standing, None, words, cx);
    let facts = [status].into_iter().chain(version);
    let page = page
        .children(was_before(host, standing, words, cx))
        .child(group(facts.map(IntoElement::into_any_element), cx));
    if !host.is_reached {
        return page;
    }
    let trouble = tools.now.trouble;
    let trouble = trouble.filter(|trouble| *trouble != UpkeepTrouble::Offline);
    page.children(trouble.map(|trouble| not_read(host, trouble, words, cx)))
        .children(
            if tools.is_checking && tool.standing == ToolStanding::Unknown {
                let title = words.about(Text::CheckingTool, &name);
                Some(outcome(Mark::Busy, &title, None, None, cx))
            } else {
                told(host, tool, words, cx)
            },
        )
        .children(pairing_again(host, upkeep, tool, words, cx))
        .when(tools.shows_pairing(tool), |page| {
            page.child(
                v_flex()
                    .w_full()
                    .gap(layout::GAP)
                    .child(heading(
                        &words.about(Text::PairTool, &name),
                        layout::BODY_TEXT,
                    ))
                    .child(card(cx).child(pairing_steps(tool, words, cx)))
                    .child(note(&words.about(Text::PairingUpdatesPage, &name), cx)),
            )
        })
        .when(tool.standing == ToolStanding::Ready, |page| {
            page.child(note(&words.about(Text::WhatAToolAdds, &name), cx))
        })
}

fn was_before(host: &Host, standing: &str, words: &Words, cx: &App) -> Option<Div> {
    let Some(at) = host.last_connected.filter(|_| !host.is_reached) else {
        return offline(host, words, cx);
    };
    let time = moment_in_a_sentence(at, &ZonedDateTime::now(), words);
    let told = words.get(Text::ToolWasThen).replace("{time}", &time);
    let told = told.replace("{status}", standing);
    let title = words.get(Text::HostNotReachedNow);
    let id = host.id.clone();
    let retry = backup::can_retry(host).then(|| {
        Button::new("try-shown-host")
            .plain(cx)
            .label(words.get(Text::TryAgain))
            .accessibility_label(words.about(Text::TryHostAgain, &host.name))
            .on_click(move |_, _, cx| app::apply_later(Action::TryHostAgain(id.clone()), cx))
    });
    Some(outcome(Mark::Info, title, Some(&told), retry, cx))
}

fn cannot_tell(host: &Host, name: &str, words: &Words, cx: &App) -> Div {
    let title = words.about(Text::CannotTellAboutTool, name);
    let told = words.about(Text::ToolMayStillRun, name);
    let again = check_again(&host.id, words, cx);
    outcome(Mark::Info, &title, Some(&told), Some(again), cx)
}

fn told(host: &Host, tool: &ToolOnHost, words: &Words, cx: &App) -> Option<Div> {
    let (mark, title, told) = match tool.standing {
        ToolStanding::Ready | ToolStanding::NotPaired | ToolStanding::NeedsPairingAgain => {
            return None;
        }
        ToolStanding::Unknown => return Some(cannot_tell(host, &tool.name, words, cx)),
        ToolStanding::NotInstalled => (Mark::Info, Text::NoToolOnHost, Text::InstallToolThere),
        ToolStanding::NotRunning => (Mark::Caution, Text::ToolIsStopped, Text::OpenToolThere),
        ToolStanding::TooOld => (Mark::Caution, Text::ToolIsTooOld, Text::UpdateToolThere),
    };
    let version = tool.version.as_deref().unwrap_or_default();
    let title = words.about(title, &tool.name).replace("{version}", version);
    let told = words.about(told, &tool.name);
    Some(outcome(mark, &title, Some(&told), None, cx))
}

fn pairing_again(
    host: &Host,
    upkeep: &HostUpkeep,
    tool: &ToolOnHost,
    words: &Words,
    cx: &App,
) -> Option<Div> {
    let shows = upkeep.tools.shows_pairing(tool);
    let (host, id) = (host.id.clone(), tool.id.clone());
    let button = |shown: bool| {
        Button::new("pair-again").on_click(move |_, _, cx| {
            act(&host, UpkeepAct::ShowPairing(id.clone(), shown), cx);
        })
    };
    match tool.standing {
        ToolStanding::NeedsPairingAgain => {
            let title = words.about(Text::ToolLostPairing, &tool.name);
            let told = words.about(Text::PairToolAgain, &tool.name);
            let next = (!shows).then(|| {
                let label = words.asking(Text::PairToolAgainEllipsis, cx);
                button(true).main(cx).label(label)
            });
            Some(outcome(Mark::Caution, &title, Some(&told), next, cx))
        }
        ToolStanding::Ready => {
            let title = words.get(Text::PairToolAgainTitle);
            let told = words.about(Text::WhenToPairAgain, &tool.name);
            let icon = match shows {
                true => IconName::ChevronDown,
                false => IconName::ChevronRight,
            };
            let button = button(!shows)
                .ghost()
                .w_full()
                .h_auto()
                .px(layout::CARD_INSET)
                .py(layout::GAP)
                .accessibility_label(format!("{title}, {told}"))
                .aria_expanded(shows)
                .child(
                    h_flex()
                        .w_full()
                        .gap(layout::GAP)
                        .child(Icon::new(icon).small())
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .items_start()
                                .child(title)
                                .child(small_note(&told, cx)),
                        ),
                );
            Some(doors([button], cx))
        }
        _ => None,
    }
}

pub fn pairing_steps(tool: &ToolOnHost, words: &Words, cx: &App) -> Div {
    let PairingCommands {
        make_a_link,
        hand_over,
    } = tool.pairing_commands();
    let [make, copy, paste] = match running(cx) {
        System::Mac => [
            Text::MakePairingLinkOnMac,
            Text::CopyPairingLink,
            Text::HandOverLinkOnMac,
        ],
        System::Windows | System::Linux => [
            Text::MakePairingLink,
            Text::CopyPairingLink,
            Text::HandOverLink,
        ],
    };
    let commands = v_flex().w_full().gap(layout::GAP);
    let commands = match make_a_link {
        LinkCommand::ForThisHost(command) => commands.child(
            Command::new("make-link-command", command, words).told_as(Copies::CommandInStep("1")),
        ),
        LinkCommand::BySystem {
            on_mac_and_windows,
            on_linux,
        } => commands
            .child(note(words.get(Text::HostOnMacOrWindows), cx))
            .child(
                Command::new("make-link-command", on_mac_and_windows, words)
                    .told_as(Copies::CommandFor(Text::HostOnMacOrWindows)),
            )
            .child(note(words.get(Text::HostOnLinux), cx))
            .child(
                Command::new("make-link-on-linux-command", on_linux, words)
                    .told_as(Copies::CommandFor(Text::HostOnLinux)),
            ),
    };
    let hand_over = Command::new("hand-over-link-command", hand_over, words)
        .told_as(Copies::CommandInStep("3"));
    v_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(step("1", &words.about(make, &tool.name), commands, cx))
        .child(step("2", &words.copying(copy, cx), div(), cx))
        .child(step("3", words.get(paste), hand_over, cx))
        .child(note(words.get(Text::PairingLinkIsAPassword), cx))
}
