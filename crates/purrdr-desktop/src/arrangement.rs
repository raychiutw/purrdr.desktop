use gpui_kit::component::button::Button;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, AnyElement, App, Role, SharedString, Window, div};
use purrdr_desktop_core::{Action, ChatSort, HostId, Language, State, Text, Token};

use crate::controls::round_button;
use crate::menu::{Choice, Menu, opens_menu};
use crate::parts::{Words, labelled, text_button};
use crate::{app, assets, layout, theme};

#[derive(Clone, PartialEq)]
pub struct Arrangement {
    hosts: Vec<(HostId, String)>,
    shown_host: Option<HostId>,
    sort: ChatSort,
}

pub struct Arranging {
    pub name: SharedString,
    pub is_chosen: bool,
    pub action: Action,
}

impl Arrangement {
    pub const EMPTY: Self = Self {
        hosts: Vec::new(),
        shown_host: None,
        sort: ChatSort::NeedsYouFirst,
    };

    pub fn has_hosts(&self) -> bool {
        !self.hosts.is_empty()
    }

    pub fn of(state: &State) -> Self {
        let hosts = state.hosts.iter();
        Self {
            hosts: hosts
                .map(|host| (host.id.clone(), host.name.clone()))
                .collect(),
            shown_host: state.shown_host.clone(),
            sort: state.chat_sort,
        }
    }

    pub fn hosts(&self, language: Language) -> Vec<Arranging> {
        let all = Arranging {
            name: Text::AllHosts.in_language(language).into(),
            is_chosen: self.shown_host.is_none(),
            action: Action::ShowHost(None),
        };
        let hosts = self.hosts.iter().map(|(host, name)| Arranging {
            name: name.clone().into(),
            is_chosen: self.shown_host.as_ref() == Some(host),
            action: Action::ShowHost(Some(host.clone())),
        });
        std::iter::once(all).chain(hosts).collect()
    }

    pub fn sorts(&self, language: Language) -> Vec<Arranging> {
        let sorts = ChatSort::ALL.into_iter().map(|sort| Arranging {
            name: sort_name(sort).in_language(language).into(),
            is_chosen: self.sort == sort,
            action: Action::SortChats(sort),
        });
        sorts.collect()
    }

    fn menu(&self, words: Words) -> Menu {
        let with = |menu: Menu, choices: Vec<Arranging>| {
            choices.into_iter().fold(menu, |menu, choice| {
                let action = choice.action;
                menu.choice(
                    Choice::new(choice.name)
                        .checked(choice.is_chosen)
                        .on_choose(move |_, cx| app::apply_later(action.clone(), cx)),
                )
            })
        };
        let menu = Menu::new().heading(words.get(Text::ShowHeading));
        let menu = with(menu, self.hosts(words.0)).separator();
        with(
            menu.heading(words.get(Text::SortHeading)),
            self.sorts(words.0),
        )
    }
}

fn sort_name(sort: ChatSort) -> Text {
    match sort {
        ChatSort::NeedsYouFirst => Text::NeedsYouFirst,
        ChatSort::RecentActivity => Text::RecentActivity,
        ChatSort::Host => Text::Host,
        ChatSort::Name => Text::Name,
    }
}

pub fn sort_and_filter(state: &State, words: Words, cx: &App) -> AnyElement {
    let arrangement = Arrangement::of(state);
    let name = words.get(Text::SortAndFilter);
    let button = Button::new("sort-and-filter")
        .icon(Icon::empty().path(assets::FILTER))
        .accessibility_label(name)
        .tooltip(name);
    opens_menu(
        round_button(button, state.shown_host.is_some(), cx),
        Anchor::TopLeft,
        move |_: &mut Window, _: &mut App| arrangement.menu(words),
        cx,
    )
}

pub fn only_one_host(state: &State, words: &Words, cx: &App) -> Option<impl IntoElement + use<>> {
    let shown = state.shown_host.as_ref()?;
    let host = state.hosts.iter().find(|host| host.id == *shown)?;
    let told = SharedString::from(words.about(Text::OnlyChatsOn, &host.name));
    let told = labelled("only-one-host", Role::Status, told.clone())
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(layout::SMALL_TEXT)
        .text_color(theme::color(Token::InkSecondary, cx))
        .child(told);
    let show_all = text_button("show-all-hosts", theme::color(Token::AccentText, cx), cx)
        .flex_none()
        .accessibility_label(words.get(Text::ShowAll))
        .child(
            div()
                .text_size(layout::SMALL_TEXT)
                .child(words.get(Text::ShowAll)),
        )
        .on_click(|_, _, cx| app::apply_later(Action::ShowHost(None), cx));
    Some(
        h_flex()
            .w_full()
            .gap(layout::GAP)
            .pl(layout::GAP)
            .child(told)
            .child(show_all),
    )
}
