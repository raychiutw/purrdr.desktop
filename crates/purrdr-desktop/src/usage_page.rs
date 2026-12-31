use std::f32::consts::TAU;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, Div, FontWeight, Hsla, Path, PathBuilder, Pixels, Role, canvas, div,
    point, px,
};
use jiff::{Timestamp, ZonedDateTime};
use purrdr_desktop_core::{
    Action, HostId, HostPart, ModelGroup, NeedsUpdate, NoUsage, OldUsage, Plan, PlanLimit, State,
    Text, Token, UpkeepAct, UsageAgent, UsageCard, UsageLevel, UsagePeriod, listed, told_moment,
    told_reset,
};

use crate::controls::ButtonLook as _;
use crate::parts::{Words, bordered_card, heading, labelled, note, small_note, switch};
use crate::system::habits;
use crate::{app, layout, relay_quota, theme, traffic_view};

pub struct Shown<'a> {
    state: &'a State,
    words: &'a Words,
    now: ZonedDateTime,
}

pub fn page(state: &State, words: &Words, cx: &App) -> Div {
    v_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(title(state, words, cx))
        .child(plans(state, words, cx))
        .child(relay_quota::section(state, words, cx))
        .child(traffic_view::section(state, words, cx))
}

fn plans(state: &State, words: &Words, cx: &App) -> Div {
    if state.plan_usage.is_empty() {
        return nothing_yet(words, cx);
    }
    let shown = Shown::new(state, words);
    let cards = state.plan_usage.iter().enumerate();
    let has_plans = cards
        .clone()
        .any(|(_, card)| matches!(card, UsageCard::Plan(_)));
    let cards = div()
        .grid()
        .grid_cols(layout::USAGE_COLUMNS)
        .items_start()
        .gap(layout::GAP)
        .children(cards.map(|(place, card)| shown.card(place, card, cx)));
    let plans = v_flex().w_full().gap(layout::WIDE_GAP).child(cards);
    plans.when(has_plans, |plans| {
        let show = switch(
            "show-account-email",
            Text::ShowFullEmail,
            state.shows_account_email,
            Action::ShowAccountEmail,
            words,
        );
        plans.child(
            h_flex()
                .w_full()
                .gap(layout::WIDE_GAP)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(note(words.get(Text::OnePlanOnce), cx)),
                )
                .child(words.get(Text::ShowFullEmail))
                .child(show.small()),
        )
    })
}

fn title(state: &State, words: &Words, cx: &App) -> Div {
    let tab = |name| Tab::new().label(words.get(name));
    let tabs = TabBar::new("used-or-left")
        .segmented()
        .when(habits(cx).mac_look, |tabs| tabs.rounded_full())
        .selected_index(usize::from(state.shows_usage_left))
        .on_click(|place, _, cx| app::apply_later(Action::ShowUsageLeft(*place == 1), cx))
        .child(tab(Text::UsageUsed))
        .child(tab(Text::UsageLeft));
    let choices = words.get(Text::UsedOrLeft).into();
    h_flex()
        .w_full()
        .justify_between()
        .gap(layout::WIDE_GAP)
        .child(heading(words.get(Text::PlanUsage), layout::BODY_TEXT))
        .child(
            labelled("used-or-left-choices", Role::Group, choices)
                .flex_none()
                .child(tabs),
        )
}

fn nothing_yet(words: &Words, cx: &App) -> Div {
    let title = words.get(Text::NoUsageYet);
    let next = words.get(Text::NoUsageYetNext);
    let quiet = cx.theme().muted_foreground;
    v_flex()
        .w_full()
        .items_center()
        .py(layout::PAGE_INSET)
        .child(
            labelled("no-usage", Role::Status, format!("{title}. {next}").into())
                .flex()
                .flex_col()
                .items_center()
                .text_center()
                .gap(layout::GAP)
                .child(
                    Icon::new(MoreIcons::Gauge)
                        .size(layout::OUTCOME_ICON)
                        .text_color(quiet),
                )
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(div().text_color(quiet).child(next)),
        )
}

fn usage_card(name: &str, cx: &App) -> Div {
    let name = div()
        .font_weight(FontWeight::SEMIBOLD)
        .child(name.to_owned());
    bordered_card(cx).min_w_0().gap(layout::GAP).child(name)
}

fn go(host: HostId, part: HostPart, cx: &mut App) {
    app::apply_later(Action::ShowHostPage(host.clone()), cx);
    app::apply_later(Action::OnHost(host, UpkeepAct::Show(part)), cx);
}

impl<'a> Shown<'a> {
    pub fn new(state: &'a State, words: &'a Words) -> Self {
        Self {
            state,
            words,
            now: ZonedDateTime::now(),
        }
    }

    fn card(&self, place: usize, card: &UsageCard, cx: &App) -> AnyElement {
        let words = self.words;
        let shown = match card {
            UsageCard::Plan(plan) => self.plan(place, plan, cx),
            UsageCard::Reading(agent) => {
                let quiet = cx.theme().muted_foreground;
                let reading = words.get(Text::ReadingUsage);
                let label = format!("{}, {reading}", agent.name());
                usage_card(agent.name(), cx).child(
                    labelled(("reading-usage", place), Role::Status, label.into())
                        .flex()
                        .items_center()
                        .gap(layout::GAP)
                        .text_color(quiet)
                        .child(Spinner::new().small().color(quiet))
                        .child(reading),
                )
            }
            UsageCard::Nothing {
                agent,
                host,
                name,
                why,
                is_reading,
            } => {
                let next = self.next(place, *agent, host, *why, *is_reading, cx);
                let told = self.why(*agent, name, *why);
                self.told(place, agent.name(), &told, next, cx)
            }
            UsageCard::HostTooOld { host, name } => {
                let id = host.clone();
                let next = Button::new(("update-host-for-usage", place))
                    .plain(cx)
                    .label(words.asking(Text::UpdateHostServiceEllipsis, cx))
                    .on_click(move |_, _, cx| go(id.clone(), HostPart::HostService, cx));
                let gap = self.state.version_gap(host, NeedsUpdate::Usage);
                let told =
                    words.version_gap(gap, Text::UsageNeedsVersion, Text::UsageNeedsHostUpdate);
                self.told(place, name, &told, Some(next), cx)
            }
        };
        shown.into_any_element()
    }

    fn told(&self, place: usize, title: &str, told: &str, next: Option<Button>, cx: &App) -> Div {
        let label = format!("{title}, {told}");
        let told = labelled(("no-plan-usage", place), Role::Label, label.into())
            .flex_1()
            .min_w_0()
            .text_color(cx.theme().muted_foreground)
            .child(told.to_owned());
        usage_card(title, cx).child(
            h_flex()
                .w_full()
                .gap(layout::WIDE_GAP)
                .child(told)
                .children(next.map(Styled::flex_none)),
        )
    }

    fn why(&self, agent: UsageAgent, name: &str, why: NoUsage) -> String {
        let told = match why {
            NoUsage::NotSignedIn => Text::UsageNotSignedIn,
            NoUsage::NotEnabled => Text::UsageNeedsIntegration,
            NoUsage::NoNumbers => Text::NoUsageNumbers,
            NoUsage::NotRead => Text::UsageNotRead,
        };
        let told = self.words.about(told, name);
        told.replace("{agent}", agent.program())
    }

    fn next(
        &self,
        place: usize,
        agent: UsageAgent,
        host: &HostId,
        why: NoUsage,
        is_reading: bool,
        cx: &App,
    ) -> Option<Button> {
        let id = host.clone();
        let next = match why {
            NoUsage::NotEnabled => Button::new(("go-to-agents", place))
                .plain(cx)
                .label(self.words.asking(Text::GoToAgentIntegration, cx))
                .on_click(move |_, _, cx| go(id.clone(), HostPart::Agents, cx)),
            _ => Button::new(("try-usage-again", place))
                .plain(cx)
                .label(self.words.get(Text::TryAgain))
                .disabled(is_reading)
                .on_click(move |_, _, cx| {
                    app::apply_later(Action::ReadUsageAgain(agent, id.clone()), cx);
                }),
        };
        Some(next)
    }

    pub fn moment(&self, at: Timestamp) -> String {
        let zoned = at.to_zoned_datetime(self.now.time_zone().clone());
        if zoned.date() == self.now.date() {
            return format!("{:02}:{:02}", zoned.hour(), zoned.minute());
        }
        told_moment(at, &self.now, self.words.0)
    }

    fn plan(&self, place: usize, plan: &Plan, cx: &App) -> Div {
        let limits = plan.limits.iter().enumerate();
        let limits = limits.map(|(number, limit)| {
            let id = format!("plan-{place}-limit-{number}");
            self.limit(id, plan.agent, limit, cx)
        });
        bordered_card(cx)
            .min_w_0()
            .child(
                h_flex()
                    .w_full()
                    .gap(layout::GAP)
                    .child(self.about(place, plan, cx))
                    .children(self.again(place, plan, cx)),
            )
            .children(self.old(place, plan, cx))
            .child(
                div()
                    .grid()
                    .grid_cols(layout::USAGE_COLUMNS)
                    .gap(layout::WIDE_GAP)
                    .when(plan.old.is_some(), |rings| rings.opacity(layout::OLD_USAGE))
                    .children(limits),
            )
    }

    fn about(&self, place: usize, plan: &Plan, cx: &App) -> impl IntoElement + use<> {
        let words = self.words;
        let shows_email = self.state.shows_account_email;
        let email = plan.email(shows_email);
        let workspace = plan.workspace(shows_email).map(str::to_owned);
        let hosts: Vec<_> = plan.hosts.iter().map(|(_, name)| name.as_str()).collect();
        let hosts = listed(&hosts, words.0);
        let read_at = plan.read_at.filter(|_| plan.old.is_none());
        let read_at = read_at.map(|at| words.about(Text::ReadAt, &self.moment(at)));
        let heard_email = email.clone().map(|email| match shows_email {
            true => email,
            false => words.get(Text::EmailIsHidden).to_owned(),
        });
        let label = [
            Some(plan.agent.name().to_owned()),
            workspace.clone(),
            heard_email,
            Some(hosts.clone()),
            read_at.clone(),
        ];
        let label: Vec<_> = label.into_iter().flatten().collect();
        let quiet = cx.theme().muted_foreground;
        let line = |shown: String| div().w_full().truncate().child(shown);
        labelled(("plan", place), Role::Label, label.join(", ").into())
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(layout::TIGHT_GAP)
            .child(
                h_flex()
                    .w_full()
                    .gap(layout::TAG_GAP)
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(plan.agent.name()),
                    )
                    .children(workspace.map(|name| line(name).text_color(quiet))),
            )
            .child(
                v_flex()
                    .w_full()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(quiet)
                    .children(email.map(line))
                    .child(line(hosts))
                    .children(read_at.map(line)),
            )
    }

    fn again(&self, place: usize, plan: &Plan, cx: &App) -> Option<AnyElement> {
        let quiet = cx.theme().muted_foreground;
        if plan.is_reading {
            let reading = self.words.get(Text::ReadingUsage);
            let reading = labelled(("reading-plan", place), Role::Status, reading.into())
                .flex_none()
                .p(layout::TAG_GAP)
                .child(Spinner::new().small().color(quiet));
            return Some(reading.into_any_element());
        }
        let (agent, (host, _)) = (plan.agent, plan.hosts.first()?);
        let host = host.clone();
        let name = self.words.about(Text::ReadUsageAgain, agent.name());
        let again = Button::new(("read-usage-again", place))
            .ghost()
            .small()
            .flex_none()
            .icon(MoreIcons::RefreshCw)
            .accessibility_label(name.clone())
            .tooltip(name)
            .disabled(!plan.may_refresh)
            .on_click(move |_, _, cx| {
                app::apply_later(Action::ReadUsageAgain(agent, host.clone()), cx);
            });
        Some(again.into_any_element())
    }

    pub fn old(&self, place: usize, plan: &Plan, cx: &App) -> Option<impl IntoElement + use<>> {
        let words = self.words;
        let read_at = plan.read_at.map(|at| self.moment(at));
        let (icon, color, title, told) = match plan.old.as_ref()? {
            OldUsage::Offline(name) => (
                IconName::Info,
                cx.theme().muted_foreground,
                words.about(Text::NameOffline, name),
                read_at.map(|at| words.about(Text::UsageFromLastTime, &at)),
            ),
            OldUsage::NotUpdated => (
                IconName::TriangleAlert,
                theme::color(Token::StatusNeedsYou, cx),
                words.get(Text::UsageNotUpdated).to_owned(),
                read_at.map(|at| words.about(Text::ReadAt, &at)),
            ),
            OldUsage::TurnedOff => (
                IconName::Info,
                cx.theme().muted_foreground,
                words.get(Text::UsageTurnedOff).to_owned(),
                read_at.map(|at| words.about(Text::ReadAt, &at)),
            ),
        };
        let label = match &told {
            Some(told) => format!("{title} {told}"),
            None => title.clone(),
        };
        let old = labelled(("old-usage", place), Role::Status, label.into())
            .flex()
            .items_start()
            .w_full()
            .gap(layout::GAP)
            .text_size(layout::SMALL_TEXT)
            .child(
                Icon::new(icon)
                    .size(layout::TROUBLE_MARK)
                    .flex_none()
                    .mt(layout::TIGHT_GAP)
                    .text_color(color),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .children(told.map(|told| small_note(&told, cx))),
            );
        Some(old)
    }

    pub fn limit(
        &self,
        id: String,
        agent: UsageAgent,
        limit: &PlanLimit,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let words = self.words;
        let period = words.get(match limit.period {
            UsagePeriod::FiveHours => Text::FiveHours,
            UsagePeriod::Week => Text::SevenDays,
            _ => Text::OneMonth,
        });
        let models = limit.models.map(|models| {
            words.get(match models {
                ModelGroup::Gemini => Text::GeminiModels,
                _ => Text::OtherModels,
            })
        });
        let reset = match limit.resets_at {
            _ if limit.is_over => Some(words.get(Text::AlreadyReset).to_owned()),
            Some(at) => {
                let at = told_reset(at, &self.now, words.0);
                Some(words.about(Text::ResetsAt, &at))
            }
            None => None,
        };
        let gauge = Gauge {
            of: Some(agent.name()),
            models,
            name: period,
            share: limit.shown(self.state.shows_usage_left),
            level: limit.level(),
            told: reset,
        };
        self.gauge(id, gauge, cx)
    }

    pub fn gauge(&self, id: String, gauge: Gauge, cx: &App) -> impl IntoElement + use<> {
        let kind = self.words.get(match self.state.shows_usage_left {
            true => Text::UsageLeft,
            false => Text::UsageUsed,
        });
        let share = format!("{}%", gauge.share);
        let label = [
            gauge.of.map(str::to_owned),
            gauge.models.map(str::to_owned),
            Some(gauge.name.to_owned()),
            Some(format!("{kind} {share}")),
            gauge.told.clone(),
        ];
        let label: Vec<_> = label.into_iter().flatten().collect();
        let quiet = cx.theme().muted_foreground;
        let color = match gauge.level {
            UsageLevel::Fine => theme::color(Token::AccentText, cx),
            UsageLevel::High => theme::color(Token::StatusNeedsYou, cx),
            UsageLevel::VeryHigh => cx.theme().danger,
        };
        let warns = gauge.level > UsageLevel::Fine;
        labelled(id, Role::Label, label.join(", ").into())
            .flex()
            .flex_col()
            .items_center()
            .min_w_0()
            .gap(layout::TIGHT_GAP)
            .child(
                ring(gauge.share, color, cx).child(
                    v_flex()
                        .items_center()
                        .child(
                            div()
                                .text_size(layout::RING_TEXT)
                                .font_weight(FontWeight::BOLD)
                                .child(share),
                        )
                        .child(
                            div()
                                .text_size(layout::RING_KIND_TEXT)
                                .text_color(quiet)
                                .child(kind),
                        ),
                ),
            )
            .child(
                h_flex()
                    .gap(layout::TAG_GAP)
                    .children(warns.then(|| {
                        Icon::new(IconName::TriangleAlert)
                            .size(layout::TROUBLE_MARK)
                            .text_color(color)
                    }))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(gauge.name)),
            )
            .children(gauge.models.map(|models| small(models.to_owned(), quiet)))
            .children(gauge.told.map(|told| small(told, quiet)))
    }
}

pub struct Gauge {
    pub of: Option<&'static str>,
    pub models: Option<&'static str>,
    pub name: &'static str,
    pub share: u8,
    pub level: UsageLevel,
    pub told: Option<String>,
}

fn small(text: String, color: Hsla) -> Div {
    div()
        .text_size(layout::SMALL_TEXT)
        .text_color(color)
        .text_center()
        .child(text)
}

fn ring(share: u8, color: Hsla, cx: &App) -> Div {
    let track = cx.theme().border;
    let parts = [(100, track), (share, color)];
    h_flex()
        .relative()
        .justify_center()
        .flex_none()
        .size(layout::RING)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    for (share, color) in parts {
                        if let Some(arc) = arc(bounds, f32::from(share) / 100.) {
                            window.paint_path(arc, color);
                        }
                    }
                },
            )
            .absolute()
            .size_full(),
        )
}

fn arc(bounds: Bounds<Pixels>, share: f32) -> Option<Path> {
    let center = bounds.center();
    let radius = (bounds.size.width - layout::RING_LINE) / 2.;
    let at = |share: f32| {
        let angle = TAU * share;
        point(
            center.x + radius * angle.sin(),
            center.y - radius * angle.cos(),
        )
    };
    let mut path = PathBuilder::stroke(layout::RING_LINE);
    path.move_to(at(0.));
    let half = share.min(0.5);
    for end in [half, share] {
        path.arc_to(point(radius, radius), px(0.), false, true, at(end));
    }
    path.build().ok().filter(|_| share > 0.)
}
