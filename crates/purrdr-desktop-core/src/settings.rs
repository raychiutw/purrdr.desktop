use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::chats::ChatKey;
use crate::hosts::{Host, HostId, HostStatus};
use crate::{LanguageChoice, Place, WindowPlacement};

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
    About,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsTrouble {
    Damaged { kept_as: String },
    Unreadable,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedHost {
    id: HostId,
    name: String,
}

impl From<&Host> for SavedHost {
    fn from(host: &Host) -> Self {
        Self {
            id: host.id.clone(),
            name: host.name.clone(),
        }
    }
}

impl From<SavedHost> for Host {
    fn from(SavedHost { id, name }: SavedHost) -> Self {
        Self {
            id,
            name,
            status: HostStatus::default(),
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
    pub settings_page: SettingsPage,
    pub hosts: Vec<SavedHost>,
    pub pinned_chats: Vec<ChatKey>,
    pub open_chat: Option<ChatKey>,
    pub place: Option<Place>,
}

impl Settings {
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
            settings_page: values.take("settings_page"),
            hosts: values.take_each("hosts"),
            pinned_chats: values.take_each("pinned_chats"),
            open_chat: values.take("open_chat"),
            place: values.take("place"),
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

    fn decoded<T: DeserializeOwned>(&mut self, value: Value) -> Option<T> {
        let decoded = serde_json::from_value(value).ok();
        self.is_whole &= decoded.is_some();
        decoded
    }
}
