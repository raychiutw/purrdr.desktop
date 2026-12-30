use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div};
use purrdr_desktop_core::{
    Host, HostId, RelayAct, RelayRemoval, RelayService, RelayStanding, RelayUpkeep, State, Text,
    listed, relay_service_version,
};

use crate::controls::ButtonLook as _;
use crate::host_status::method;
use crate::parts::{Words, heading, small_note};
use crate::relay_rows::act;
use crate::system_panels::Question;
use crate::upkeep_parts::{Mark, fact, group, outcome};
use crate::{app, layout, web_pages};

const CLOUDFLARE_TOKENS: &str = "https://dash.cloudflare.com/profile/api-tokens";

fn is_busy(service: &RelayService) -> bool {
    let upkeep = service.upkeep.as_ref();
    upkeep.is_some_and(RelayUpkeep::is_under_way)
}

fn named(hosts: &[&Host], words: &Words) -> String {
    let names: Vec<_> = hosts.iter().map(|host| host.name.as_str()).collect();
    listed(&names, words.0)
}

fn button(
    id: &'static str,
    label: Text,
    to_do: impl Fn(String) -> RelayAct + 'static,
    service: &RelayService,
    words: &Words,
    cx: &App,
) -> Button {
    let address = service.address.clone();
    Button::new(id)
        .plain(cx)
        .label(words.get(label))
        .on_click(move |_, _, cx| act(to_do(address.clone()), cx))
}

pub fn latest(service: &RelayService, state: &State, words: &Words, cx: &App) -> Option<Div> {
    if service.standing != RelayStanding::HasUpdate {
        return None;
    }
    let version = relay_service_version();
    let (address, words) = (service.address.clone(), *words);
    let hosts = state.hosts.iter();
    let dropped: Vec<_> = hosts
        .filter(|host| host.connects_through(&address))
        .collect();
    let told = match dropped.len() {
        0 => words.get(Text::RelayUpdateDropsNone),
        1 => words.get(Text::RelayUpdateDrops),
        _ => words.get(Text::RelayUpdateDropsSeveral),
    };
    let told = told.replace("{names}", &named(&dropped, &words));
    let update = Button::new("update-relay")
        .main(cx)
        .small()
        .label(words.asking(Text::UpdateRelayEllipsis, cx))
        .disabled(is_busy(service))
        .on_click(move |_, window, cx| {
            let address = address.clone();
            let title = words.get(Text::AskToUpdateRelay);
            let title = title.replace("{version}", version);
            Question::new(title, told.clone(), words.get(Text::UpdateNow))
                .or(words.get(Text::Cancel))
                .ask(window, cx, move |_, cx| {
                    act(RelayAct::Update(address.clone()), cx);
                });
        });
    let update = service.token.is_some().then_some(update);
    Some(fact(Text::NewestVersion, version, update, &words, cx))
}

fn connected_again(dropped: &[HostId], state: &State, words: &Words) -> Option<String> {
    let hosts = state.hosts.iter();
    let hosts: Vec<_> = hosts.filter(|host| dropped.contains(&host.id)).collect();
    let told = match hosts.len() {
        0 => return None,
        1 => Text::ConnectedAgain,
        _ => Text::ConnectedAgainSeveral,
    };
    let all_back = hosts.iter().all(|host| host.is_reached);
    all_back.then(|| words.get(told).replace("{names}", &named(&hosts, words)))
}

pub fn news(service: &RelayService, state: &State, words: &Words, cx: &App) -> Option<Div> {
    let Some(upkeep) = &service.upkeep else {
        return (service.standing == RelayStanding::NewerThanPurrdr).then(|| {
            let check = Button::new("check-for-updates")
                .plain(cx)
                .label(words.get(Text::CheckForUpdates))
                .on_click(|_, _, cx| cx.defer(app::check_for_updates));
            let title = words.get(Text::RelayIsNewer);
            let told = words.get(Text::RelayIsNewerNext);
            outcome(Mark::Info, title, Some(told), Some(check), cx)
        });
    };
    let again = |to_do: fn(String) -> RelayAct| {
        let (id, label) = ("try-relay-again", Text::TryAgain);
        button(id, label, to_do, service, words, cx)
    };
    let look = || {
        let (id, label) = ("look-at-relay-again", Text::CheckAgain);
        button(id, label, RelayAct::LookAgain, service, words, cx)
    };
    let failed = |mark, title, told, next| {
        let (title, told) = (words.get(title), words.get(told));
        let version = service.version.as_deref();
        let version = version.unwrap_or(words.get(Text::RelayVersionUnknown));
        let told = told.replace("{version}", version);
        outcome(mark, title, Some(&told), next, cx)
    };
    Some(match upkeep {
        RelayUpkeep::Updating => {
            let title = words.about(Text::UpdatingTo, relay_service_version());
            let told = words.get(Text::RelayConnectionsDrop);
            outcome(Mark::Busy, &title, Some(told), None, cx)
        }
        RelayUpkeep::Updated { version, dropped } => {
            let title = words.get(Text::RelayUpdatedTo);
            let title = title.replace("{version}", version);
            let told = connected_again(dropped, state, words);
            outcome(Mark::Good, &title, told.as_deref(), None, cx)
        }
        RelayUpkeep::NotUpdated => failed(
            Mark::Trouble,
            Text::RelayNotUpdated,
            Text::RelayNotUpdatedNext,
            Some(again(RelayAct::Update)),
        ),
        RelayUpkeep::NotSureUpdated => failed(
            Mark::Caution,
            Text::NotSureRelayUpdated,
            Text::NotSureRelayUpdatedNext,
            Some(look()),
        ),
        RelayUpkeep::Deleting => {
            outcome(Mark::Busy, words.get(Text::DeletingRelay), None, None, cx)
        }
        RelayUpkeep::NotDeleted => failed(
            Mark::Trouble,
            Text::RelayNotDeleted,
            Text::RelayNotDeletedNext,
            Some(again(RelayAct::DeleteFromCloudflare)),
        ),
        RelayUpkeep::NotSureDeleted => failed(
            Mark::Caution,
            Text::NotSureRelayDeleted,
            Text::NotSureRelayDeletedNext,
            Some(look()),
        ),
        RelayUpkeep::Looking => {
            outcome(Mark::Busy, words.get(Text::LookingAtRelay), None, None, cx)
        }
        RelayUpkeep::NotInCloudflare => failed(
            Mark::Caution,
            Text::RelayNotInCloudflare,
            Text::RelayNotInCloudflareNext,
            None,
        ),
    })
}

fn affected(service: &RelayService, state: &State, words: &Words) -> Vec<(String, String)> {
    let using = state.hosts.iter();
    let using = using.filter(|host| service.hosts.contains(&host.id));
    let rows = using.map(|host| {
        let told = match host.way_without(&service.address) {
            Some(other) => {
                let told = words.get(Text::UsesAnotherWay);
                told.replace("{method}", method(other.kind, words))
            }
            None => words.get(Text::CannotConnectWithoutRelay).to_owned(),
        };
        (host.name.clone(), told)
    });
    rows.collect()
}

fn chore(name: Text, does: Text, button: Button, words: &Words, cx: &App) -> Div {
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(words.get(name))
                .child(small_note(words.get(does), cx)),
        )
        .child(button.small().flex_none())
}

pub fn maintenance(service: &RelayService, state: &State, words: &Words, cx: &App) -> Div {
    let words = *words;
    let remove = {
        let address = service.address.clone();
        let told = match service.token {
            Some(_) => Text::WhatRemovingRelayDoes,
            None => Text::RemoveRelayHereDoes,
        };
        Button::new("remove-relay")
            .plain(cx)
            .label(words.asking(Text::RemoveEllipsis, cx))
            .accessibility_label(words.get(Text::RemoveRelayHere))
            .disabled(is_busy(service))
            .on_click(move |_, window, cx| {
                let address = address.clone();
                Question::new(
                    words.get(Text::AskToRemoveRelay),
                    words.get(told),
                    words.get(Text::Remove),
                )
                .or(words.get(Text::Cancel))
                .destructive()
                .ask(window, cx, move |_, cx| {
                    act(RelayAct::Remove(address.clone()), cx);
                });
            })
    };
    let delete = {
        let address = service.address.clone();
        let hosts = affected(service, state, &words);
        Button::new("delete-relay")
            .plain(cx)
            .text_color(cx.theme().danger)
            .label(words.asking(Text::DeleteEllipsis, cx))
            .accessibility_label(words.get(Text::DeleteRelayFromCloudflare))
            .disabled(is_busy(service) || service.token.is_none())
            .on_click(move |_, window, cx| {
                let address = address.clone();
                Question::new(
                    words.get(Text::AskToDeleteRelay),
                    words.get(Text::WhatDeletingRelayDoes),
                    words.get(Text::DeleteRelay),
                )
                .or(words.get(Text::Cancel))
                .destructive()
                .listing(words.get(Text::HostsHereThatUseRelay), hosts.clone())
                .ask(window, cx, move |_, cx| {
                    act(RelayAct::DeleteFromCloudflare(address.clone()), cx);
                });
            })
    };
    let rows = [
        chore(
            Text::RemoveRelayHere,
            Text::RemoveRelayHereDoes,
            remove,
            &words,
            cx,
        ),
        chore(
            Text::DeleteRelayFromCloudflare,
            Text::DeleteRelayDoes,
            delete,
            &words,
            cx,
        ),
    ];
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(heading(words.get(Text::Maintenance), layout::BODY_TEXT))
        .child(group(rows.map(Div::into_any_element), cx))
}

pub fn farewell(state: &State, words: &Words, cx: &App) -> Vec<Div> {
    let Some(farewell) = &state.relay_farewell else {
        return Vec::new();
    };
    let title = match farewell.from {
        RelayRemoval::ThisComputer => Text::RelayRemovedHere,
        RelayRemoval::Cloudflare => Text::RelayDeletedFromCloudflare,
    };
    let (title, told) = (words.get(title), words.get(Text::RevokeTheToken));
    let open = Button::new("open-cloudflare")
        .plain(cx)
        .label(words.get(Text::OpenCloudflare))
        .on_click(|_, _, cx| web_pages::open(CLOUDFLARE_TOKENS, cx));
    let mut shown = vec![match farewell.had_token {
        true => outcome(Mark::Good, title, Some(told), Some(open), cx),
        false => outcome(Mark::Good, title, None, None, cx),
    }];
    let stranded = state.hosts.iter();
    let stranded = stranded.filter(|host| farewell.stranded.contains(&host.id));
    shown.extend(stranded.enumerate().map(|(place, host)| {
        let id = host.id.clone();
        let add = Button::new(("add-connection-for", place))
            .plain(cx)
            .label(words.asking(Text::AddConnection, cx))
            .on_click(move |_, _, cx| app::add_connection(id.clone(), cx));
        let title = words.about(Text::HostHasNoConnection, &host.name);
        let told = words.get(Text::HostHasNoConnectionNext);
        outcome(Mark::Caution, &title, Some(told), Some(add), cx)
    }));
    shown
}
