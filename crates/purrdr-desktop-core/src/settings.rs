use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::chats::{ChatKey, ChatSort};
use crate::connections::{ConnectionKind, ConnectionMethod, Connections};
use crate::files_windows::SavedFiles;
use crate::hidden_relays::HiddenRelays;
use crate::hosts::{Host, HostId, HostServiceId};
use crate::relays::KeptRelay;
use crate::traffic::TrafficLog;
use crate::unread::Unread;
use crate::usage_news::ToldUsage;
use crate::{
    ChatWindow, HostIcon, HostNotifications, LanguageChoice, Place, TerminalColors,
    TerminalTextSize, TextSize, WindowPlacement,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppearanceChoice {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingsPage {
    #[default]
    General,
    Appearance,
    Hosts,
    Notifications,
    Usage,
    About,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsTrouble {
    Damaged { kept_as: String },
    Unreadable,
}

#[derive(Clone, PartialEq, Serialize)]
pub(crate) struct SavedHost {
    id: HostId,
    name: String,
    #[serde(skip_serializing_if = "HostIcon::is_default")]
    icon: HostIcon,
    #[serde(skip_serializing_if = "Option::is_none")]
    host_service_id: Option<HostServiceId>,
    #[serde(skip_serializing_if = "HostNotifications::is_default")]
    notifications: HostNotifications,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_connected: Option<Timestamp>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    backup_declined: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    told_service_news: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    notes_allowed: bool,
    #[serde(flatten)]
    connections: Connections,
}

impl From<&Host> for SavedHost {
    fn from(host: &Host) -> Self {
        Self {
            id: host.id.clone(),
            name: host.name.clone(),
            icon: host.icon,
            host_service_id: host.service.clone(),
            notifications: host.notifications.clone(),
            last_connected: host.last_connected,
            backup_declined: host.backup_declined,
            told_service_news: host.told_service_news.clone(),
            notes_allowed: host.notes_allowed,
            connections: host.connections.to_save(),
        }
    }
}

impl From<SavedHost> for Host {
    fn from(saved: SavedHost) -> Self {
        Self {
            icon: saved.icon,
            service: saved.host_service_id,
            notifications: saved.notifications,
            last_connected: saved.last_connected,
            backup_declined: saved.backup_declined,
            told_service_news: saved.told_service_news,
            notes_allowed: saved.notes_allowed,
            ..Self::new(saved.id, saved.name, saved.connections)
        }
    }
}

#[derive(Clone, Default, PartialEq, Serialize)]
pub(crate) struct Settings {
    pub language: LanguageChoice,
    pub appearance: AppearanceChoice,
    pub window: Option<WindowPlacement>,
    pub sidebar_width: Option<f32>,
    pub sidebar_hidden: bool,
    #[serde(skip_serializing_if = "TextSize::is_default")]
    pub conversation_text_size: TextSize,

    pub panel_width: Option<f32>,
    pub panel_open: bool,
    pub settings_page: SettingsPage,
    pub shows_usage_left: bool,
    pub shows_account_email: bool,
    #[serde(rename = "notifications")]
    pub notifies: bool,
    pub notifies_silently: bool,
    pub notifies_with_message: bool,
    pub notifies_about_usage: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub told_usage: Vec<ToldUsage>,
    pub token_notifications_off: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub relays: Vec<KeptRelay>,
    #[serde(skip_serializing_if = "HiddenRelays::is_empty")]
    pub relays_hidden: HiddenRelays,
    pub relay_unsettled: bool,
    pub traffic: TrafficLog,
    pub asked_about_notifications: bool,
    pub menu_bar_icon_hidden: bool,
    pub dock_number_hidden: bool,
    pub knows_about_tray: bool,
    pub daily_check_off: bool,
    pub offline_content_off: bool,
    pub put_off_version: Option<String>,
    pub hosts: Vec<SavedHost>,
    pub pinned_chats: Vec<ChatKey>,
    pub muted_chats: Vec<ChatKey>,
    #[serde(flatten)]
    pub unread: Unread,
    pub chat_sort: ChatSort,
    pub shown_host: Option<HostId>,
    pub open_chat: Option<ChatKey>,
    pub place: Option<Place>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chat_windows: Vec<SavedWindow>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<SavedFiles>,
    pub terminal_text: TerminalTextSize,
    pub terminal_colors: TerminalColors,
    pub status_bar_hidden: bool,
    pub knows_shells_go_on: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedWindow {
    chat: ChatKey,
    placement: Option<WindowPlacement>,
}

impl From<&ChatWindow> for SavedWindow {
    fn from(window: &ChatWindow) -> Self {
        Self {
            chat: window.chat.clone(),
            placement: window.placement.clone(),
        }
    }
}

impl From<SavedWindow> for ChatWindow {
    fn from(saved: SavedWindow) -> Self {
        Self::new(saved.chat, saved.placement)
    }
}

impl Settings {
    pub fn with_connections(mut self, host: &HostId, connections: &Connections) -> Self {
        if let Some(host) = self.hosts.iter_mut().find(|kept| kept.id == *host) {
            host.connections = connections.clone();
        }
        self
    }

    pub fn differs_only_in_traffic(&self, other: &Self) -> bool {
        let mut same = self.clone();
        same.traffic = other.traffic.clone();
        self != other && same == *other
    }

    pub fn differs_only_in_what_was_seen(&self, other: &Self) -> bool {
        let mut same = self.clone();
        same.unread.first_seen = other.unread.first_seen.clone();
        same.traffic = other.traffic.clone();
        for (host, other) in same.hosts.iter_mut().zip(&other.hosts) {
            host.last_connected = other.last_connected;
        }
        self != other && same == *other
    }

    pub fn read(contents: &[u8]) -> (Self, bool) {
        let values = serde_json::from_slice::<Map<String, Value>>(contents);
        let mut values = Values {
            is_whole: values.is_ok(),
            left: values.unwrap_or_default(),
        };
        let settings = Self {
            language: values.take("language"),
            appearance: values.take("appearance"),
            window: values.take("window"),
            sidebar_width: values.take("sidebar_width"),
            sidebar_hidden: values.take("sidebar_hidden"),
            conversation_text_size: values.take("conversation_text_size"),
            panel_width: values.take("panel_width"),
            panel_open: values.take("panel_open"),
            settings_page: values.take("settings_page"),
            shows_usage_left: values.take("shows_usage_left"),
            shows_account_email: values.take("shows_account_email"),
            notifies: values.take("notifications"),
            notifies_silently: values.take("notifies_silently"),
            notifies_with_message: values.take("notifies_with_message"),
            notifies_about_usage: values.take("notifies_about_usage"),
            told_usage: values.take_each("told_usage"),
            token_notifications_off: values.take("token_notifications_off"),
            relays: values.take_each("relays"),
            relays_hidden: HiddenRelays::restored(values.take("relays_hidden")),
            relay_unsettled: values.take("relay_unsettled"),
            traffic: values.take("traffic"),
            asked_about_notifications: values.take("asked_about_notifications"),
            menu_bar_icon_hidden: values.take("menu_bar_icon_hidden"),
            dock_number_hidden: values.take("dock_number_hidden"),
            knows_about_tray: values.take("knows_about_tray"),
            daily_check_off: values.take("daily_check_off"),
            offline_content_off: values.take("offline_content_off"),
            put_off_version: values.take("put_off_version"),
            hosts: values.take_hosts(),
            pinned_chats: values.take_each("pinned_chats"),
            muted_chats: values.take_each("muted_chats"),
            unread: Unread {
                first_seen: values.take_each("hosts_first_seen"),
                read_until: values.take_each("chats_read_until"),
                last_open: values.take_each("chats_last_open"),
                marked: values.take_each("chats_marked_unread"),
            },
            chat_sort: values.take("chat_sort"),
            shown_host: values.take("shown_host"),
            open_chat: values.take("open_chat"),
            place: values.take("place"),
            chat_windows: values.take_each("chat_windows"),
            files: values.take_each("files"),
            terminal_text: values.take("terminal_text"),
            terminal_colors: values.take("terminal_colors"),
            status_bar_hidden: values.take("status_bar_hidden"),
            knows_shells_go_on: values.take("knows_shells_go_on"),
        };
        (settings, values.is_whole)
    }
}

struct Values {
    left: Map<String, Value>,
    is_whole: bool,
}

impl Values {
    fn take<T: DeserializeOwned + Default>(&mut self, name: &str) -> T {
        self.left
            .remove(name)
            .and_then(|value| self.decoded(value))
            .unwrap_or_default()
    }

    fn take_each<T: DeserializeOwned>(&mut self, name: &str) -> Vec<T> {
        let values: Vec<Value> = self.take(name);
        let entries = values.into_iter();
        entries.filter_map(|value| self.decoded(value)).collect()
    }

    fn take_hosts(&mut self) -> Vec<SavedHost> {
        let hosts: Vec<Value> = self.take("hosts");
        let hosts = hosts.into_iter();
        hosts.filter_map(|host| self.host(host)).collect()
    }

    fn host(&mut self, value: Value) -> Option<SavedHost> {
        let mut values = Values {
            left: self.decoded(value)?,
            is_whole: true,
        };
        let id: Option<HostId> = values.take("id");
        let name: Option<String> = values.take("name");
        let saved = id.zip(name).map(|(id, name)| SavedHost {
            icon: values.take("icon"),
            host_service_id: values.take("host_service_id"),
            notifications: values.take("notifications"),
            last_connected: values.take("last_connected"),
            backup_declined: values.take("backup_declined"),
            told_service_news: values.take_each("told_service_news"),
            notes_allowed: values.take("notes_allowed"),
            connections: values.connections(&id),
            id,
            name,
        });
        self.is_whole &= values.is_whole && saved.is_some();
        saved
    }

    fn connections(&mut self, host: &HostId) -> Connections {
        let only_relay = || {
            let relay = ConnectionMethod::first_of(host, ConnectionKind::Relay, None);
            Connections::only(relay)
        };
        if !self.left.contains_key("connections") {
            return only_relay();
        }
        let methods = self.take_each("connections");
        let current = self.take("current_connection");
        let (mut connections, is_whole) =
            Connections::restored(methods, current).unwrap_or_else(|| (only_relay(), false));
        connections.try_others(self.take("backup"));
        connections.try_relay(self.take("backup_over_relay"));
        self.is_whole &= is_whole;
        connections
    }

    fn decoded<T: DeserializeOwned>(&mut self, value: Value) -> Option<T> {
        let decoded = serde_json::from_value(value).ok();
        self.is_whole &= decoded.is_some();
        decoded
    }
}
