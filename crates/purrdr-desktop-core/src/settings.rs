use std::fs;
use std::io;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::hosts::Host;
use crate::{LanguageChoice, WindowPlacement};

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

#[derive(Default, Serialize)]
pub(crate) struct Settings {
    pub language: LanguageChoice,
    pub appearance: AppearanceChoice,
    pub window: Option<WindowPlacement>,
    pub sidebar_width: Option<f32>,
    pub sidebar_hidden: bool,
    pub settings_page: SettingsPage,
    pub hosts: Vec<Host>,
}

impl Settings {
    pub fn load(file: &Path) -> Self {
        let mut values: Map<String, Value> = fs::read(file)
            .ok()
            .and_then(|contents| serde_json::from_slice(&contents).ok())
            .unwrap_or_default();
        Self {
            language: take(&mut values, "language"),
            appearance: take(&mut values, "appearance"),
            window: take(&mut values, "window"),
            sidebar_width: take(&mut values, "sidebar_width"),
            sidebar_hidden: take(&mut values, "sidebar_hidden"),
            settings_page: take(&mut values, "settings_page"),
            hosts: take::<Vec<Value>>(&mut values, "hosts")
                .into_iter()
                .filter_map(|host| serde_json::from_value(host).ok())
                .collect(),
        }
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let unfinished = file.with_extension("tmp");
        fs::write(&unfinished, serde_json::to_vec_pretty(self)?)?;
        fs::rename(unfinished, file)
    }
}

fn take<T: DeserializeOwned + Default>(values: &mut Map<String, Value>, name: &str) -> T {
    values
        .remove(name)
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}
