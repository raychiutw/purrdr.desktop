use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Role, div};
use purrdr_desktop_core::{
    ActivationItem, ActivationItemKind, ActivationItemState, ActivationProblem, AgentNote,
    AgentOnHost, Host, HostPart, HostUpkeep, State, Text, Token, UpkeepAct, UpkeepTrouble,
};

use crate::controls::{ButtonLook as _, Switch};
use crate::parts::{Command, Words, labelled, note, small_note};
use crate::upkeep_parts::{
    Door, Mark, act, door, group, not_read, offline, read_only, reading, too_old, why,
};
use crate::{layout, theme};

pub fn entrance(state: &State, host: &Host, words: &Words, cx: &App) -> Option<Button> {
    let agents = &state.host_upkeep.as_ref()?.agents;
    let known = agents.agents();
    let known = known.filter(|_| host.is_reached || !host.read_only);
    let value = known.map(|known| {
        let on = known.iter().filter(|agent| agent.is_on).count();
        match on {
            _ if host.read_only => words.get(Text::OnlyToLook).to_owned(),
            0 => words.get(Text::NoAgentOn).to_owned(),
            on => words.counted(Text::AgentsOn, on),
        }
    });
    let is_too_old = agents.now.trouble == Some(UpkeepTrouble::HostTooOld);
    let shown = Door {
        id: "open-agents".into(),
        part: HostPart::Agents,
        name: words.get(Text::AgentIntegration).to_owned(),
        value,
        told: is_too_old.then_some(Text::UpdateHostServiceFirst),
        opens_offline: false,
    };
    Some(door(shown, host, words, cx))
}

pub fn page(host: &Host, upkeep: &HostUpkeep, words: &Words, cx: &App) -> Div {
    let agents = &upkeep.agents;
    let page = v_flex()
        .w_full()
        .gap(layout::GUIDE_GAP)
        .children(offline(host, words, cx))
        .children(read_only(host, words, cx));
    let trouble = agents.now.trouble;
    let trouble = trouble.filter(|trouble| *trouble != UpkeepTrouble::Offline);
    let trouble = trouble.map(|trouble| match trouble {
        UpkeepTrouble::HostTooOld => too_old(host, Text::AgentsNeedHostUpdate, words, cx),
        trouble => not_read(host, trouble, words, cx),
    });
    let page = match agents.agents() {
        Some(known) => {
            let rows = known.iter().map(|agent| row(host, agent, words, cx));
            page.child(group(rows.map(IntoElement::into_any_element), cx))
                .children(trouble)
        }
        None if trouble.is_some() => page.children(trouble),
        None => page.when(host.is_reached, |page| page.child(reading(words, cx))),
    };
    page.child(note(words.get(Text::WhatAgentIntegrationIs), cx))
}

fn row(host: &Host, agent: &AgentOnHost, words: &Words, cx: &App) -> Div {
    let (key, name) = (agent.kind.as_str(), &agent.name);
    let told = agent.note.as_ref().map(|note| told(note, name, words));
    let label = match &told {
        Some((_, told)) => format!("{name}, {told}"),
        None => name.clone(),
    };
    let may_change = host.is_reached && !host.read_only;
    let is_turning = matches!(agent.note, Some(AgentNote::Turning { .. }));
    let (id, kind) = (host.id.clone(), agent.kind.clone());
    let switch = Switch::new(
        format!("turn-agent-{key}"),
        name.clone(),
        agent.is_on,
        move |on, _, cx| act(&id, UpkeepAct::TurnAgent(kind.clone(), on), cx),
    );
    let command = agent
        .note
        .as_ref()
        .and_then(|note| note.command(&agent.kind));
    let command = command.filter(|_| !host.read_only);
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(
            h_flex()
                .w_full()
                .gap(layout::WIDE_GAP)
                .child(
                    labelled(format!("agent-{key}"), Role::Label, label.into())
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(name.clone())
                        .children(told.map(|(mark, told)| status(mark, told, cx))),
                )
                .children(next(host, agent, words, cx).filter(|_| may_change))
                .when(is_turning, |row| {
                    let quiet = cx.theme().muted_foreground;
                    row.child(Spinner::new().small().color(quiet))
                })
                .child(switch.small().disabled(!may_change || agent.waits())),
        )
        .children(command.map(|command| {
            v_flex()
                .w_full()
                .gap(layout::TAG_GAP)
                .child(small_note(words.get(Text::IfItKeepsFailing), cx))
                .child(Command::new(
                    format!("set-up-{key}-command"),
                    command,
                    words,
                ))
        }))
}

fn status(mark: Mark, told: String, cx: &App) -> Div {
    let quiet = cx.theme().muted_foreground;
    let (warns, color) = match mark {
        Mark::Trouble => (Some(cx.theme().danger), cx.theme().danger),
        Mark::Caution => (Some(theme::color(Token::StatusNeedsYou, cx)), quiet),
        _ => (None, quiet),
    };
    h_flex()
        .w_full()
        .items_start()
        .gap(layout::TAG_GAP)
        .text_size(layout::SMALL_TEXT)
        .text_color(color)
        .children(warns.map(|color| {
            Icon::new(IconName::TriangleAlert)
                .size(layout::TROUBLE_MARK)
                .flex_none()
                .mt(layout::TIGHT_GAP)
                .text_color(color)
        }))
        .child(div().flex_1().min_w_0().child(told))
}

fn next(host: &Host, agent: &AgentOnHost, words: &Words, cx: &App) -> Option<Button> {
    let note = agent.note.as_ref()?;
    let (id, kind) = (host.id.clone(), agent.kind.clone());
    let (key, name) = (kind.as_str(), &agent.name);
    if note.is_unsure() {
        return Some(
            Button::new(format!("check-{key}-again"))
                .plain(cx)
                .flex_none()
                .label(words.get(Text::CheckAgain))
                .accessibility_label(words.about(Text::CheckAgentAgain, name))
                .on_click(move |_, _, cx| act(&id, UpkeepAct::CheckAgain, cx)),
        );
    }
    let on = note.may_be_tried_again()?;
    Some(
        Button::new(format!("try-{key}-again"))
            .plain(cx)
            .flex_none()
            .label(words.get(Text::TryAgain))
            .accessibility_label(words.about(Text::TryAgentAgain, name))
            .on_click(move |_, _, cx| act(&id, UpkeepAct::TurnAgent(kind.clone(), on), cx)),
    )
}

fn told(note: &AgentNote, name: &str, words: &Words) -> (Mark, String) {
    let plain = |text: Text| words.get(text).to_owned();
    match note {
        AgentNote::Turning { on: true } => (Mark::Busy, plain(Text::SettingUp)),
        AgentNote::Turning { on: false } => (Mark::Busy, plain(Text::TurningOffAgent)),
        note if note.is_unsure() => (Mark::Caution, plain(Text::UpkeepUnsure)),
        AgentNote::NotTurned { on, trouble } => {
            let what = match on {
                true => Text::AgentWasNotTurnedOn,
                false => Text::AgentWasNotTurnedOff,
            };
            let told = format!("{}\n{}", words.get(what), words.get(why(*trouble)));
            (Mark::Trouble, told)
        }
        AgentNote::NotSetUp(item) => {
            let told = with_reason(Text::AgentNotSetUp, item, name, words);
            (Mark::Trouble, told)
        }
        AgentNote::Blocked(item) => {
            let told = with_reason(Text::AgentIsBlocked, item, name, words);
            (Mark::Caution, told)
        }
        AgentNote::NeedsRestart => (Mark::Caution, words.about(Text::AgentNeedsRestart, name)),
        AgentNote::OtherDevices(1) => (Mark::Info, plain(Text::OneOtherDevice)),
        AgentNote::OtherDevices(count) => (Mark::Info, words.counted(Text::OtherDevices, count)),
        AgentNote::Found => (Mark::Info, plain(Text::AgentFound)),
        AgentNote::NotFound => (Mark::Info, plain(Text::AgentNotFound)),
    }
}

fn with_reason(what: Text, item: &ActivationItem, name: &str, words: &Words) -> String {
    let (ActivationItemState::Failed(problem) | ActivationItemState::Blocked(problem)) = item.state
    else {
        return words.get(what).to_owned();
    };
    let settings = match item.kind {
        ActivationItemKind::AntigravityApprovals => words.get(Text::AntigravityApprovals),
        ActivationItemKind::AntigravityUsage => words.get(Text::AntigravityUsage),
        _ => name,
    };
    let reason = match problem {
        ActivationProblem::HerdrNotFound => Some(words.get(Text::AgentNeedsHerdr).to_owned()),
        ActivationProblem::HerdrTooOld => Some(words.get(Text::AgentNeedsNewerHerdr).to_owned()),
        ActivationProblem::AgentNotFound => Some(words.about(Text::AgentHasNoSettings, name)),
        ActivationProblem::AgentUnsupported => Some(words.about(Text::HerdrDoesNotKnowAgent, name)),
        ActivationProblem::PermissionDenied => Some(words.get(Text::AgentMayNotWrite).to_owned()),
        ActivationProblem::ClaudeSettings => Some(words.get(Text::ClaudeSettingsBlock).to_owned()),
        ActivationProblem::SettingsUnreadable => {
            Some(words.about(Text::AgentSettingsUnreadable, settings))
        }
        ActivationProblem::SettingsReadOnly => {
            Some(words.about(Text::AgentSettingsNotEditable, settings))
        }
        _ => None,
    };
    let tells_more = reason.is_none() || problem == ActivationProblem::ClaudeSettings;
    let detail = item.detail.as_ref().filter(|_| tells_more);
    let detail = detail.map(|detail| words.about(Text::TheHostSays, detail));
    let told = [Some(words.get(what).to_owned()), reason, detail];
    told.into_iter().flatten().collect::<Vec<_>>().join("\n")
}
