use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::{Action, MenuItem, NoAction, SharedString};
use purrdr_desktop_core::{HostPart, Language, NewItem, NewItems, NothingNew, Text};

use crate::commands::{NewChat, NewOf, OpenHostPage, Opens, WindowMenuItem};
use crate::menu::{Choice, Menu, Picture};
use crate::system::System;

enum Line<'a> {
    Tool(&'a str),
    Item(&'a NewItem),
    Between,
    Told(String),
    Opens(String, OpenHostPage),
}

pub fn name(item: &NewItem) -> Text {
    match item {
        NewItem::Chat | NewItem::PlainChat(_) => Text::NewChat,
        NewItem::InProject(_) => Text::NewInProjectEllipsis,
        NewItem::Bot(_) => Text::NewBotEllipsis,
        NewItem::BotGroup(_) => Text::NewBotGroupEllipsis,
    }
}

pub fn icon(item: &NewItem) -> Icon {
    match item {
        NewItem::Chat | NewItem::PlainChat(_) => Icon::new(MoreIcons::MessageSquare),
        NewItem::InProject(_) => Icon::new(IconName::Folder),
        NewItem::Bot(_) => Icon::new(MoreIcons::CircleUserRound),
        NewItem::BotGroup(_) => Icon::new(MoreIcons::UsersRound),
    }
}

fn symbol(item: &NewItem) -> &'static str {
    match item {
        NewItem::Chat | NewItem::PlainChat(_) => "bubble.left",
        NewItem::InProject(_) => "folder",
        NewItem::Bot(_) => "person.crop.circle",
        NewItem::BotGroup(_) => "person.3",
    }
}

fn instead(why: &NothingNew, system: System, language: Language) -> Vec<Line<'static>> {
    let about = |text: Text, name: &str| system.writes(text, language).replace("{name}", name);
    let told = |text, name| Line::Told(about(text, name));
    match why {
        NothingNew::ReadOnly { host } => vec![told(Text::HostIsViewOnly, host)],
        NothingNew::UpdateHost { host, tool } => {
            let page = OpenHostPage {
                host: host.clone(),
                part: Some(HostPart::HostService),
            };
            let update = system.writes(Text::UpdateHostServiceEllipsis, language);
            vec![
                told(Text::AddTheseOnTheHost, tool),
                Line::Opens(update, page),
            ]
        }
        NothingNew::NoTool { host, name } => {
            let page = OpenHostPage {
                host: host.clone(),
                part: None,
            };
            let choose = system.writes(Text::ChooseToolEllipsis, language);
            vec![
                told(Text::NameHasNoWorkingTool, name),
                Line::Opens(choose, page),
            ]
        }
        NothingNew::TurnedOff { tool } => vec![told(Text::ToolTurnedThisOff, tool)],
        NothingNew::NotOffered { host } => vec![told(Text::NothingToAddHere, host)],
    }
}

fn lines(new: &NewItems, system: System, language: Language) -> Vec<Line<'_>> {
    let names_tools = new.groups.len() > 1;
    let mut lines = Vec::new();
    for group in &new.groups {
        if !lines.is_empty() {
            lines.push(Line::Between);
        }
        lines.extend(names_tools.then_some(Line::Tool(&group.tool)));
        lines.extend(group.items.iter().map(Line::Item));
    }
    if let Some(why) = &new.instead {
        if !lines.is_empty() {
            lines.push(Line::Between);
        }
        lines.extend(instead(why, system, language));
    }
    lines
}

pub fn plus_menu(new: &NewItems, system: System, language: Language) -> Menu {
    let can_add = new.instead.is_none();
    let lines = lines(new, system, language).into_iter();
    lines.fold(Menu::new(), |menu, line| match line {
        Line::Tool(name) => menu.heading(name.to_owned()),
        Line::Between => menu.separator(),
        Line::Told(told) => menu.choice(Choice::new(told).disabled(true)),
        Line::Opens(name, page) => menu.choice(Choice::new(name).action(page)),
        Line::Item(item) => {
            let is_first = can_add && *item == new.first;
            let choice = Choice::new(system.writes(name(item), language))
                .disabled(!can_add)
                .picture(Picture {
                    icon: icon(item),
                    symbol: symbol(item),
                    shows_new_keys: is_first,
                });
            menu.choice(match is_first {
                true => choice.action(NewChat),
                false => choice.action(NewOf(item.clone())),
            })
        }
    })
}

struct Entry {
    name: SharedString,
    action: Option<Box<dyn Action>>,
    can_use: bool,
    starts_group: bool,
}

fn entries(new: &NewItems, system: System, language: Language) -> Vec<Entry> {
    let can_add = new.instead.is_none();
    let mut entries = Vec::new();
    let mut starts_group = false;
    for line in lines(new, system, language) {
        let (name, action, can_use): (_, Option<Box<dyn Action>>, _) = match line {
            Line::Between => {
                starts_group = true;
                continue;
            }
            Line::Item(item) if *item == new.first => continue,
            Line::Tool(_) if entries.is_empty() && !starts_group => continue,
            Line::Tool(name) => (name.to_owned(), None, false),
            Line::Told(told) => (told, None, false),
            Line::Opens(name, page) => (name, Some(Box::new(page)), true),
            Line::Item(item) => {
                let name = system.writes(self::name(item), language);
                (name, Some(Box::new(NewOf(item.clone()))), can_add)
            }
        };
        entries.push(Entry {
            name: name.into(),
            action,
            can_use,
            starts_group: std::mem::take(&mut starts_group),
        });
    }
    entries
}

pub fn after_first(new: &NewItems, system: System, language: Language) -> Vec<MenuItem> {
    let entries = entries(new, system, language).into_iter();
    let items = entries.flat_map(|entry| {
        let item = MenuItem::Action {
            name: entry.name,
            action: entry.action.unwrap_or_else(|| Box::new(NoAction)),
            os_action: None,
            checked: false,
            disabled: !entry.can_use,
        };
        let separator = entry.starts_group.then(MenuItem::separator);
        separator.into_iter().chain([item])
    });
    items.collect()
}

pub fn in_window(new: &NewItems, system: System, language: Language) -> Vec<WindowMenuItem> {
    let entries = entries(new, system, language).into_iter();
    let items = entries.map(|entry| WindowMenuItem {
        name: entry.name,
        opens: entry.action.map_or(Opens::Nothing, Opens::Action),
        usable: entry.can_use,
        starts_group: entry.starts_group,
    });
    items.collect()
}
