use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, FontWeight, Hsla, Role, div};
use jiff::Timestamp;
use purrdr_desktop_core::{
    Action, ChatContext, ChatPlan, ChatUsage, ContextShare, NoUsage, State, Text, UsageAgent,
    told_tokens,
};

use crate::chat_panel_view::section;
use crate::controls::ButtonLook as _;
use crate::parts::{Command, UPDATE, Words, labelled, small_note, title_bar_button};
use crate::usage_page::{Gauge, Shown};
use crate::{app, layout};

const CONTEXT: &str = "Context";

struct Told {
    icon: IconName,
    color: Hsla,
    title: String,
    told: String,
}

pub fn shown(state: &State, words: &Words, cx: &App) -> Option<AnyElement> {
    let usage = state.chat_usage()?;
    let shown = Shown::new(state, words);
    let context = context(usage, &shown, state, words, cx);
    let (rings, notes) = match context {
        Ok(ring) => (Some(ring), None),
        Err(note) => (None, note),
    };
    let limits = match (&usage.plan, usage.agent) {
        (ChatPlan::Known(plan), Some(agent)) => Some((plan, agent)),
        _ => None,
    };
    let limits = limits.into_iter().flat_map(|(plan, agent)| {
        plan.limits.iter().enumerate().map({
            let shown = &shown;
            move |(number, limit)| {
                let ring = shown.limit(format!("chat-limit-{number}"), agent, limit, cx);
                faded(ring, plan.old.is_some())
            }
        })
    });
    let rings: Vec<_> = rings.into_iter().chain(limits).collect();
    let rings = (!rings.is_empty()).then(|| {
        div()
            .grid()
            .grid_cols(layout::PANEL_RINGS)
            .items_start()
            .gap(layout::GAP)
            .children(rings)
    });
    let body = v_flex()
        .gap(layout::WIDE_GAP)
        .children(rings)
        .children(notes.map(|note| faded(small_note(&note, cx), is_old(&usage.context))))
        .children(old_context(&usage.context, &shown, words, cx))
        .children(context_too_old(usage, words, cx))
        .children(plan(usage, &shown, words, cx))
        .children(read_at(usage, &shown, words).map(|told| {
            labelled("chat-usage-read", Role::Label, told.clone().into())
                .text_size(layout::SMALL_TEXT)
                .text_color(cx.theme().muted_foreground)
                .child(told)
        }));
    let title = words.get(Text::UsageAndContext);
    let reload = reload(usage, words, cx);
    Some(section(title, Some(reload), body, cx).into_any_element())
}

fn is_old(context: &ChatContext) -> bool {
    matches!(context, ChatContext::Known(context) if context.is_old)
}

fn old_context(
    context: &ChatContext,
    shown: &Shown,
    words: &Words,
    cx: &App,
) -> Option<AnyElement> {
    let ChatContext::Known(context) = context else {
        return None;
    };
    let read_at = context.read_at.filter(|_| context.is_old)?;
    let title = words.get(Text::ContextNotUpdated);
    let told = words.about(Text::ContextFrom, &shown.moment(read_at));
    let label = format!("{title}. {told}");
    let shown = labelled("chat-context-old", Role::Status, label.into())
        .text_size(layout::SMALL_TEXT)
        .text_color(cx.theme().muted_foreground)
        .child(format!("{title} · {told}"));
    Some(shown.into_any_element())
}

fn context_too_old(usage: &ChatUsage, words: &Words, cx: &App) -> Option<AnyElement> {
    let is_told_by_the_plan = usage.plan == ChatPlan::HostTooOld;
    let is_too_old = usage.context == ChatContext::HostTooOld && !is_told_by_the_plan;
    is_too_old.then(|| update(Text::UpdateToSeeContext, &usage.host_name, words, cx))
}

fn update(title: Text, host: &str, words: &Words, cx: &App) -> AnyElement {
    let told = Told {
        icon: IconName::Info,
        color: cx.theme().muted_foreground,
        title: words.get(title).to_owned(),
        told: words.about(Text::RunOnNamedHost, host),
    };
    let command = Command::new("update-for-chat-usage", UPDATE, words);
    told.shown(None, cx).child(command).into_any_element()
}

fn faded(ring: impl IntoElement, is_old: bool) -> AnyElement {
    div()
        .min_w_0()
        .when(is_old, |ring| ring.opacity(layout::OLD_USAGE))
        .child(ring)
        .into_any_element()
}

fn reload(usage: &ChatUsage, words: &Words, cx: &App) -> AnyElement {
    if usage.is_reading {
        let reading = words.get(Text::ReadingUsage);
        return labelled("reading-chat-usage", Role::Status, reading.into())
            .flex_none()
            .p(layout::TAG_GAP)
            .child(Spinner::new().small().color(cx.theme().muted_foreground))
            .into_any_element();
    }
    let name = words.get(Text::ReloadChatUsage);
    title_bar_button("reload-chat-usage", MoreIcons::RefreshCw, name, cx)
        .small()
        .disabled(usage.is_offline)
        .tooltip(name)
        .on_click(|_, _, cx| app::apply_later(Action::ReloadChatUsage, cx))
        .into_any_element()
}

fn context(
    usage: &ChatUsage,
    shown: &Shown,
    state: &State,
    words: &Words,
    cx: &App,
) -> Result<AnyElement, Option<String>> {
    let said = |text| Err(Some(words.get(text).to_owned()));
    match &usage.context {
        ChatContext::Reading if usage.is_offline => Err(None),
        ChatContext::Reading => said(Text::ReadingContext),
        ChatContext::NoneYet => said(Text::NoContextYet),
        ChatContext::NotRead => said(Text::ContextNotRead),
        ChatContext::HostTooOld | ChatContext::NotGiven => Err(None),
        ChatContext::Known(context) => {
            let tokens = told_tokens(context.tokens);
            let Some((used, limit)) = context.used().zip(context.limit) else {
                return Err(Some(words.counted(Text::TokensUsed, tokens)));
            };
            let told = words.counted(Text::CountOfTotal, tokens);
            let gauge = Gauge {
                of: None,
                models: None,
                name: CONTEXT,
                share: match state.shows_usage_left {
                    true => 100 - used,
                    false => used,
                },
                level: context.level(),
                told: Some(told.replace("{total}", &told_tokens(limit))),
            };
            let ring = shown.gauge("chat-context".to_owned(), gauge, cx);
            Ok(faded(ring, context.is_old))
        }
    }
}

fn plan(usage: &ChatUsage, shown: &Shown, words: &Words, cx: &App) -> Option<AnyElement> {
    let agent = usage.agent.map(UsageAgent::program).unwrap_or_default();
    let quiet = cx.theme().muted_foreground;
    let host = &usage.host_name;
    match &usage.plan {
        ChatPlan::Known(plan) => shown.old(0, plan, cx).map(IntoElement::into_any_element),
        ChatPlan::NotGiven => None,
        ChatPlan::NoneForAgent => {
            let told = small_note(words.get(Text::NoPlanForAgent), cx);
            Some(told.into_any_element())
        }
        ChatPlan::Reading if usage.is_offline => {
            let told = Told {
                icon: IconName::Info,
                color: quiet,
                title: words.about(Text::NameOffline, host),
                told: words.about(Text::UsageWaitsForHost, host),
            };
            Some(told.shown(None, cx).into_any_element())
        }
        ChatPlan::Reading => {
            let told = small_note(words.get(Text::ReadingUsage), cx);
            Some(told.into_any_element())
        }
        ChatPlan::HostTooOld => Some(update(Text::UpdateToSeePlanUsage, host, words, cx)),
        ChatPlan::Nothing(why) => Some(nothing(*why, agent, usage, words, cx)),
    }
}

fn nothing(why: NoUsage, agent: &str, usage: &ChatUsage, words: &Words, cx: &App) -> AnyElement {
    let quiet = cx.theme().muted_foreground;
    let host = &usage.host_name;
    let not_yet = |told: String| Told {
        icon: IconName::Info,
        color: quiet,
        title: words.about(Text::UsageNotAvailableYet, agent),
        told,
    };
    let about_both = |text| words.about(text, host).replace("{agent}", agent);
    let told = match why {
        NoUsage::NotEnabled if usage.read_only => {
            let told = words.about(Text::TurnOnUsageElsewhere, agent);
            not_yet(told.replace("{host}", host))
        }
        NoUsage::NotEnabled => not_yet(words.about(Text::UsageFollowsAgentSwitch, agent)),
        NoUsage::NotSignedIn => not_yet(about_both(Text::UsageNotSignedIn)),
        NoUsage::NoNumbers => not_yet(about_both(Text::NoUsageNumbers)),
        NoUsage::NotRead => Told {
            icon: IconName::TriangleAlert,
            color: cx.theme().danger,
            title: words.get(Text::CannotReadHostUsage).to_owned(),
            told: match usage.context {
                ChatContext::Known(_) => words.get(Text::ContextNotAffected).to_owned(),
                _ => String::new(),
            },
        },
    };
    let next = match why {
        NoUsage::NotEnabled if usage.read_only => None,
        NoUsage::NotEnabled => {
            let host = usage.host.clone();
            let next = Button::new("go-to-agent-integration")
                .plain(cx)
                .label(words.asking(Text::GoToAgentIntegration, cx))
                .on_click(move |_, _, cx| app::show_agent_integration(host.clone(), cx));
            Some(next)
        }
        _ => {
            let again = Button::new("try-chat-usage-again")
                .plain(cx)
                .label(words.get(Text::TryAgain))
                .disabled(usage.is_reading || usage.is_offline)
                .on_click(|_, _, cx| app::apply_later(Action::ReloadChatUsage, cx));
            Some(again)
        }
    };
    told.shown(next, cx).into_any_element()
}

impl Told {
    fn shown(self, next: Option<Button>, cx: &App) -> Div {
        let quiet = cx.theme().muted_foreground;
        let label = match self.told.as_str() {
            "" => format!("{}.", self.title),
            told => format!("{}. {told}", self.title),
        };
        let said = labelled("chat-usage-told", Role::Status, label.into())
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(layout::PANEL_TEXT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title),
            )
            .children((!self.told.is_empty()).then(|| {
                div()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(quiet)
                    .child(self.told)
            }));
        let icon = Icon::new(self.icon).small().flex_none();
        v_flex()
            .gap(layout::GAP)
            .child(
                h_flex()
                    .items_start()
                    .gap(layout::GAP)
                    .child(icon.mt(layout::TIGHT_GAP).text_color(self.color))
                    .child(said),
            )
            .children(next.map(|next| h_flex().child(next)))
    }
}

fn read_at(usage: &ChatUsage, shown: &Shown, words: &Words) -> Option<String> {
    if usage.is_reading {
        return Some(words.get(Text::ReadingUsage).to_owned());
    }
    let told = |name: &str, at: Timestamp| {
        let read_at = words.about(Text::ReadAt, &shown.moment(at));
        format!("{name} · {read_at}")
    };
    let plan = match (&usage.plan, usage.agent) {
        (ChatPlan::Known(plan), Some(agent)) => plan.read_at.map(|at| told(agent.program(), at)),
        _ => None,
    };
    plan.or_else(|| match &usage.context {
        ChatContext::Known(ContextShare { read_at, .. }) => read_at.map(|at| told(CONTEXT, at)),
        _ => None,
    })
}
