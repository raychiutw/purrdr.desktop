use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, FontWeight, Hsla, Role, div, relative};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use purrdr_desktop_core::{
    Action, HostPart, HostRelayUsage, NoRelayUsage, QuotaLevel, RelayAct, RelayQuota, SettingsPage,
    State, Text, Token, UpkeepAct, listed,
};

use crate::controls::ButtonLook as _;
use crate::parts::{Words, bordered_card, heading, labelled, set_apart, small_note};
use crate::relay_rows::shown_address;
use crate::upkeep_parts::{Mark, outcome};
use crate::{app, layout, relay_rows, theme};

struct Shown<'a> {
    place: usize,
    quota: &'a RelayQuota,
    words: &'a Words,
}

pub fn section(state: &State, words: &Words, cx: &App) -> Div {
    let quotas = state.relay_quotas.iter().enumerate();
    let quotas = quotas.map(|(place, quota)| {
        let shown = Shown {
            place,
            quota,
            words,
        };
        shown.service(cx)
    });
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(heading(words.get(Text::RelayUsage), layout::BODY_TEXT))
        .children(quotas)
        .when(state.relay_quotas.is_empty(), |section| {
            let set_up = Button::new("set-up-relay-for-usage")
                .plain(cx)
                .label(words.asking(Text::SetUpRelayEllipsis, cx))
                .on_click(|_, _, cx| {
                    app::apply_later(Action::ShowSettingsPage(SettingsPage::Hosts), cx);
                    relay_rows::act(RelayAct::SetUp, cx);
                });
            section.child(outcome(
                Mark::Info,
                words.get(Text::NoRelayInUse),
                Some(words.get(Text::NoRelayInUseNext)),
                Some(set_up),
                cx,
            ))
        })
}

fn clock(at: Timestamp) -> String {
    let at = at.to_zoned_datetime(TimeZone::system());
    format!("{:02}:{:02}", at.hour(), at.minute())
}

fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut shown = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            shown.push(',');
        }
        shown.push(digit);
    }
    shown
}

#[expect(clippy::cast_precision_loss, reason = "只用來畫長度")]
fn length(part: u64, whole: u64) -> f32 {
    (part as f32 / whole.max(1) as f32).min(1.)
}

fn bar(share: f32, color: Hsla) -> Div {
    div()
        .h_full()
        .w(relative(share))
        .rounded(layout::QUOTA_BAR / 2.)
        .bg(color)
}

impl Shown<'_> {
    fn service(&self, cx: &App) -> Div {
        let quota = self.quota;
        let outdated = quota.hosts.iter().enumerate();
        let outdated = outdated.filter(|(_, host)| host.why == Some(NoRelayUsage::HostTooOld));
        let outdated: Vec<_> = outdated
            .map(|(number, host)| self.outdated(number, host, cx))
            .collect();
        v_flex()
            .w_full()
            .gap(layout::GAP)
            .children(self.whole(cx))
            .children(outdated)
    }

    fn name(&self) -> &str {
        let address = shown_address(&self.quota.address);
        self.quota
            .account
            .as_ref()
            .map_or(address, |account| &account.name)
    }

    fn whole(&self, cx: &App) -> Vec<AnyElement> {
        let (quota, words) = (self.quota, self.words);
        if quota.has_numbers() {
            return vec![self.today(cx).into_any_element(), self.by_host(cx)];
        }
        let told = if quota.hosts.is_empty() {
            let title = words.get(Text::NoHostOnRelay);
            let next = words.get(Text::NoHostOnRelayNext);
            Some(outcome(Mark::Info, title, Some(next), None, cx))
        } else if quota.is_reading {
            let reading = words.get(Text::ReadingRelayUsage);
            Some(outcome(Mark::Busy, reading, None, None, cx))
        } else {
            self.not_read(cx)
        };
        let told = told.map(|told| set_apart(("no-relay-usage", self.place), told));
        told.into_iter()
            .map(IntoElement::into_any_element)
            .collect()
    }

    fn not_read(&self, cx: &App) -> Option<Div> {
        let hosts = &self.quota.hosts;
        let is = |why| hosts.iter().any(|host| host.why == Some(why));
        let is_offline = is(NoRelayUsage::Offline);
        if !is_offline && !is(NoRelayUsage::NotRead) {
            return None;
        }
        let next = self.words.get(Text::UpkeepOffline);
        Some(outcome(
            Mark::Caution,
            self.words.get(Text::RelayUsageNotRead),
            is_offline.then_some(next),
            Some(self.try_again(cx)),
            cx,
        ))
    }

    fn try_again(&self, cx: &App) -> Button {
        let address = self.quota.address.clone();
        Button::new(("try-relay-usage-again", self.place))
            .plain(cx)
            .label(self.words.get(Text::TryAgain))
            .disabled(!self.quota.may_refresh)
            .on_click(move |_, _, cx| {
                app::apply_later(Action::ReadRelayQuotaAgain(address.clone()), cx);
            })
    }

    fn outdated(&self, number: usize, host: &HostRelayUsage, cx: &App) -> impl IntoElement + use<> {
        let id = host.host.clone();
        let next = Button::new("update-host-for-relay-usage")
            .plain(cx)
            .label(self.words.asking(Text::UpdateHostServiceEllipsis, cx))
            .on_click(move |_, _, cx| {
                app::apply_later(Action::ShowHostPage(id.clone()), cx);
                let show = UpkeepAct::Show(HostPart::HostService);
                app::apply_later(Action::OnHost(id.clone(), show), cx);
            });
        let told = self.words.get(Text::UsageNeedsHostUpdate);
        let told = outcome(Mark::Info, &host.name, Some(told), Some(next), cx);
        set_apart(format!("outdated-{}-{number}", self.place), told)
    }

    fn today(&self, cx: &App) -> Div {
        let (quota, words) = (self.quota, self.words);
        let is_old = quota.is_old();
        bordered_card(cx)
            .gap(layout::GAP)
            .child(self.about(cx))
            .when(is_old, |card| {
                let again = self.try_again(cx);
                let title = words.get(Text::RelayUsageNotUpdated);
                let told = outcome(Mark::Caution, title, None, Some(again), cx);
                card.child(set_apart(("old-relay-usage", self.place), told))
            })
            .child(
                self.free_quota(cx)
                    .when(is_old, |quota| quota.opacity(layout::OLD_USAGE)),
            )
            .children(self.warning(cx))
            .children(self.not_counted(cx))
            .child(small_note(words.get(Text::OnlyHostsHere), cx))
    }

    fn about(&self, cx: &App) -> Div {
        let words = self.words;
        let quiet = cx.theme().muted_foreground;
        let read_at = self.quota.read_at;
        let read_at = read_at.map(|at| words.about(Text::ReadAt, &clock(at)));
        let name = self.name().to_owned();
        let label = [Some(name.clone()), read_at.clone()];
        let label: Vec<_> = label.into_iter().flatten().collect();
        let again = if self.quota.is_reading {
            let reading = words.get(Text::ReadingRelayUsage);
            labelled(
                ("reading-relay-usage", self.place),
                Role::Status,
                reading.into(),
            )
            .flex_none()
            .p(layout::TAG_GAP)
            .child(Spinner::new().small().color(quiet))
            .into_any_element()
        } else {
            let address = self.quota.address.clone();
            let again = words.get(Text::ReadRelayUsageAgain);
            Button::new(("read-relay-usage-again", self.place))
                .ghost()
                .small()
                .flex_none()
                .icon(MoreIcons::RefreshCw)
                .accessibility_label(again)
                .tooltip(again)
                .disabled(!self.quota.may_refresh)
                .on_click(move |_, _, cx| {
                    app::apply_later(Action::ReadRelayQuotaAgain(address.clone()), cx);
                })
                .into_any_element()
        };
        h_flex()
            .w_full()
            .items_start()
            .gap(layout::GAP)
            .child(
                labelled(
                    ("relay-quota-of", self.place),
                    Role::Label,
                    label.join(", ").into(),
                )
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .children(read_at.map(|at| {
                    div()
                        .text_size(layout::SMALL_TEXT)
                        .text_color(quiet)
                        .child(at)
                })),
            )
            .child(again)
    }

    fn color(&self, cx: &App) -> Hsla {
        match self.quota.level() {
            QuotaLevel::Fine => theme::color(Token::AccentText, cx),
            QuotaLevel::NearlyUsed => theme::color(Token::StatusNeedsYou, cx),
            QuotaLevel::UsedUp => cx.theme().danger,
        }
    }

    fn free_quota(&self, cx: &App) -> Div {
        let (quota, words) = (self.quota, self.words);
        let title = words.get(Text::FreeQuotaToday);
        let share = quota.told_share();
        let told = words
            .about(Text::QuotaUsed, &clock(quota.resets_at))
            .replace("{used}", &grouped(quota.used()))
            .replace("{total}", &grouped(RelayQuota::DAILY));
        let color = self.color(cx);
        let warns = quota.level() != QuotaLevel::Fine;
        let label = format!("{title}, {share}, {told}");
        div().w_full().child(
            labelled(("relay-quota", self.place), Role::Label, label.into())
                .flex()
                .flex_col()
                .w_full()
                .gap(layout::TAG_GAP)
                .child(
                    h_flex()
                        .w_full()
                        .gap(layout::TAG_GAP)
                        .child(div().flex_1().min_w_0().child(title))
                        .children(warns.then(|| {
                            Icon::new(IconName::TriangleAlert)
                                .size(layout::TROUBLE_MARK)
                                .text_color(color)
                        }))
                        .child(
                            div()
                                .text_size(layout::TITLE_TEXT)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(share),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(layout::QUOTA_BAR)
                        .rounded(layout::QUOTA_BAR / 2.)
                        .bg(cx.theme().border)
                        .child(bar(length(quota.used(), RelayQuota::DAILY), color)),
                )
                .child(
                    div()
                        .text_size(layout::SMALL_TEXT)
                        .text_color(cx.theme().muted_foreground)
                        .child(told),
                ),
        )
    }

    fn warning(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let (quota, words) = (self.quota, self.words);
        let told = match quota.level() {
            QuotaLevel::Fine => return None,
            QuotaLevel::NearlyUsed => words.about(Text::RelayNearlyUsed, &quota.told_share()),
            QuotaLevel::UsedUp => words.about(Text::RelayUsedUp, &clock(quota.resets_at)),
        };
        let told = labelled(
            ("relay-quota-warning", self.place),
            Role::Status,
            told.clone().into(),
        )
        .w_full()
        .child(told);
        Some(told)
    }

    fn not_counted(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        if self.quota.is_reading {
            return None;
        }
        let names: Vec<_> = self
            .quota
            .not_counted()
            .map(|host| host.name.as_str())
            .collect();
        if names.is_empty() {
            return None;
        }
        let names = listed(&names, self.words.0);
        let told = self.words.about(Text::HostsNotCounted, &names);
        Some(small_note(&told, cx))
    }

    fn by_host(&self, cx: &App) -> AnyElement {
        let words = self.words;
        let hosts = self.quota.hosts.iter();
        let most = hosts.clone().filter_map(|host| host.messages).max();
        let most = most.unwrap_or(0);
        let hosts = hosts.enumerate();
        bordered_card(cx)
            .gap(layout::GAP)
            .child(
                h_flex()
                    .w_full()
                    .gap(layout::GAP)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(words.get(Text::UsageByHost)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .child(small_note(words.get(Text::ApproximateNumbers), cx)),
                    ),
            )
            .children(hosts.map(|(number, host)| self.host(number, host, most, cx)))
            .into_any_element()
    }

    fn host(
        &self,
        number: usize,
        host: &HostRelayUsage,
        most: u64,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let words = self.words;
        let count = |count| words.counted(Text::MessagesUsed, grouped(count));
        let why = host.why.map(|why| match why {
            NoRelayUsage::Offline => Text::HostIsOffline,
            NoRelayUsage::HostTooOld => Text::HostServiceTooOld,
            NoRelayUsage::NotRead => Text::UsageMissing,
        });
        let why = why.map(|why| words.get(why).to_owned());
        let shown = match (host.messages, why) {
            (Some(messages), None) => count(messages),
            (Some(messages), Some(why)) => format!("{} · {why}", count(messages)),
            (None, Some(why)) => why,
            (None, None) => words.get(Text::ReadingRelayUsage).to_owned(),
        };
        let quiet = cx.theme().muted_foreground;
        let color = theme::color(Token::AccentText, cx);
        let share = host.messages.map(|messages| length(messages, most));
        let label = format!("{}, {shown}", host.name);
        let id = format!("relay-usage-{}-{number}", self.place);
        labelled(id, Role::Label, label.into())
            .flex()
            .items_center()
            .w_full()
            .gap(layout::GAP)
            .text_size(layout::SMALL_TEXT)
            .child(
                div()
                    .w(layout::USAGE_HOST_NAME)
                    .flex_none()
                    .truncate()
                    .child(host.name.clone()),
            )
            .child(div().flex_1().min_w_0().h(layout::USAGE_HOST_BAR).children(
                share.filter(|share| *share > 0.).map(|share| {
                    div()
                        .h_full()
                        .w(relative(share))
                        .min_w(layout::TIGHT_GAP)
                        .rounded_r(layout::TAG_GAP)
                        .bg(color)
                }),
            ))
            .child(
                div()
                    .flex_none()
                    .text_right()
                    .when(host.messages.is_none(), |shown| shown.text_color(quiet))
                    .child(shown),
            )
    }
}
