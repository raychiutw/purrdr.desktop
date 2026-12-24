use std::path::PathBuf;

use crate::settings::Settings;
use crate::{AppearanceChoice, Language, LanguageChoice, WindowPlacement};

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    ChooseLanguage(LanguageChoice),
    ChooseAppearance(AppearanceChoice),
    PlaceWindow(WindowPlacement),
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub language_choice: LanguageChoice,
    pub language: Language,
    pub appearance: AppearanceChoice,
    pub window: Option<WindowPlacement>,
    pub settings_saved: bool,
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
            settings_saved: true,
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
        }
        self.state.settings_saved = self.save();
    }

    fn save(&self) -> bool {
        let settings = Settings {
            language: self.state.language_choice,
            appearance: self.state.appearance,
            window: self.state.window.clone(),
        };
        self.settings_file
            .as_deref()
            .is_some_and(|file| settings.save(file).is_ok())
    }
}
