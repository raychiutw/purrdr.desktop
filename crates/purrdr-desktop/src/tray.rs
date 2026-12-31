use std::fmt;
use std::rc::Rc;

use async_channel::{Receiver, Sender, unbounded};
use purrdr_desktop_core::{ChatKey, State, Text, cut_to};

use crate::parts::Words;
use crate::system::System;

#[cfg(target_os = "linux")]
#[path = "tray/linux.rs"]
mod area;
#[cfg(not(target_os = "linux"))]
#[path = "tray/main_thread.rs"]
mod area;
mod drawn;

const MOST_CHATS: usize = 5;
const LONGEST_NAME: usize = 25;

pub trait Tray {
    fn listen(&self, events: TrayEvents);
    fn show(&self, look: Option<&TrayLook>);
    fn presence(&self) -> TrayPresence;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayPresence {
    Unknown,
    There,
    Missing,
}

#[derive(Clone, PartialEq)]
pub struct TrayLook {
    pub needs_you: bool,
    pub told: String,
    pub items: Vec<TrayItem>,
}

impl fmt::Debug for TrayLook {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TrayLook")
            .field("needs_you", &self.needs_you)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq)]
pub enum TrayItem {
    Heading(String),
    Separator,
    Choice { name: String, choice: TrayChoice },
}

#[derive(Clone, PartialEq)]
pub enum TrayChoice {
    Chat(ChatKey),
    OpenPurrdr,
    Settings,
    Quit,
}

pub(crate) enum TrayEvent {
    Picked(TrayChoice),
    AskedAgain,
}

#[derive(Clone)]
pub struct TrayEvents(Sender<TrayEvent>);

impl TrayEvents {
    pub(crate) fn new() -> (Self, Receiver<TrayEvent>) {
        let (events, happened) = unbounded();
        (Self(events), happened)
    }

    pub fn pick(&self, choice: TrayChoice) {
        self.0.try_send(TrayEvent::Picked(choice)).ok();
    }

    pub fn ask_again(&self) {
        self.0.try_send(TrayEvent::AskedAgain).ok();
    }
}

pub(crate) fn look(system: System, state: &State) -> Option<TrayLook> {
    if state.menu_bar_icon_hidden && system.habits().can_hide_tray_icon {
        return None;
    }
    let words = Words(state.language);
    let waiting = state.chats_needing_you();
    let heading = match waiting.len() {
        0 => None,
        1..=MOST_CHATS => Some(words.get(Text::NeedsYou).to_owned()),
        count => {
            let told = words.get(Text::ChatsNeedYou);
            Some(told.replace("{count}", &count.to_string()))
        }
    };
    let told = match &heading {
        Some(heading) => format!("Purrdr · {heading}"),
        None => "Purrdr".to_owned(),
    };
    let mut items = Vec::new();
    if let Some(heading) = heading {
        items.push(TrayItem::Heading(heading));
        let listed = waiting.iter().take(MOST_CHATS);
        items.extend(listed.map(|chat| TrayItem::Choice {
            name: format!(
                "{} · {}",
                cut_to(LONGEST_NAME, &chat.name),
                cut_to(LONGEST_NAME, &chat.host)
            ),
            choice: TrayChoice::Chat(chat.key.clone()),
        }));
        items.push(TrayItem::Separator);
    }
    let choice = |name, choice| TrayItem::Choice {
        name: system.writes(name, state.language),
        choice,
    };
    let (open, settings) = match system {
        System::Mac => (Text::OpenPurrdrOnMac, Text::OpenSettings),
        System::Windows | System::Linux => (Text::OpenPurrdr, Text::Settings),
    };
    items.extend([
        choice(open, TrayChoice::OpenPurrdr),
        choice(settings, TrayChoice::Settings),
        TrayItem::Separator,
        choice(Text::Quit, TrayChoice::Quit),
    ]);
    Some(TrayLook {
        needs_you: !waiting.is_empty(),
        told,
        items,
    })
}

pub fn system_tray() -> Rc<dyn Tray> {
    Rc::new(area::SystemTray::default())
}
