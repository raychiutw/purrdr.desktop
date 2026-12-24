use std::ops::RangeInclusive;
use std::path::PathBuf;

use crate::settings::Settings;
use crate::{
    AppearanceChoice, Columns, Language, LanguageChoice, Panes, SettingsPage, WindowPlacement,
};

pub const SIDEBAR_WIDTHS: RangeInclusive<f32> = 240. ..=400.;

const DEFAULT_SIDEBAR_WIDTH: f32 = 290.;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    ChooseLanguage(LanguageChoice),
    ChooseAppearance(AppearanceChoice),
    PlaceWindow(WindowPlacement),
    ResizeSidebar(f32),
    ShowSettingsPage(SettingsPage),
    ToggleSidebar(Columns),
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub language_choice: LanguageChoice,
    pub language: Language,
    pub appearance: AppearanceChoice,
    pub window: Option<WindowPlacement>,
    pub sidebar_width: f32,
    pub settings_page: SettingsPage,
    pub settings_saved: bool,
    sidebar_hidden: bool,
    sidebar_in_front: bool,
}

impl State {
    pub fn panes(&self, columns: Columns) -> Panes {
        match columns {
            Columns::One => Panes {
                sidebar: self.sidebar_in_front,
                content: !self.sidebar_in_front,
            },
            Columns::Two => Panes {
                sidebar: !self.sidebar_hidden,
                content: true,
            },
        }
    }
}

pub struct Desktop {
    settings_file: Option<PathBuf>,
    system_languages: Vec<String>,
    state: State,
}

impl Desktop {
    pub fn open(settings_file: Option<PathBuf>, system_languages: Vec<String>) -> Self {
        let settings = settings_file
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        let state = State {
            language_choice: settings.language,
            language: settings.language.language(&system_languages),
            appearance: settings.appearance,
            window: settings.window,
            sidebar_width: sidebar_width(settings.sidebar_width.unwrap_or(DEFAULT_SIDEBAR_WIDTH)),
            settings_page: settings.settings_page,
            settings_saved: true,
            sidebar_hidden: settings.sidebar_hidden,
            sidebar_in_front: false,
        };
        Self {
            settings_file,
            system_languages,
            state,
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn apply(&mut self, action: Action) {
        match action {
            Action::ChooseLanguage(choice) => {
                self.state.language_choice = choice;
                self.state.language = choice.language(&self.system_languages);
            }
            Action::ChooseAppearance(choice) => self.state.appearance = choice,
            Action::PlaceWindow(placement) => self.state.window = Some(placement),
            Action::ResizeSidebar(width) => self.state.sidebar_width = sidebar_width(width),
            Action::ShowSettingsPage(page) => self.state.settings_page = page,
            Action::ToggleSidebar(Columns::One) => {
                self.state.sidebar_in_front = !self.state.sidebar_in_front;
                return;
            }
            Action::ToggleSidebar(Columns::Two) => {
                self.state.sidebar_hidden = !self.state.sidebar_hidden;
            }
        }
        self.state.settings_saved = self.save();
    }

    fn save(&self) -> bool {
        let settings = Settings {
            language: self.state.language_choice,
            appearance: self.state.appearance,
            window: self.state.window.clone(),
            sidebar_width: Some(self.state.sidebar_width),
            sidebar_hidden: self.state.sidebar_hidden,
            settings_page: self.state.settings_page,
        };
        self.settings_file
            .as_deref()
            .is_some_and(|file| settings.save(file).is_ok())
    }
}

fn sidebar_width(width: f32) -> f32 {
    width.clamp(*SIDEBAR_WIDTHS.start(), *SIDEBAR_WIDTHS.end())
}
