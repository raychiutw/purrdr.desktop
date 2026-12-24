use std::fs;
use std::path::{Path, PathBuf};

use purrdr_desktop_core::{
    Action, AppearanceChoice, Area, Desktop, Language, LanguageChoice, SettingsPage,
    WindowPlacement,
};
use tempfile::TempDir;

struct Computer {
    folder: TempDir,
}

impl Computer {
    fn new() -> Self {
        Self {
            folder: TempDir::new().expect("暫存資料夾"),
        }
    }

    fn settings_file(&self) -> PathBuf {
        self.folder.path().join("purrdr").join("settings.json")
    }

    fn with_settings(contents: impl AsRef<[u8]>) -> Self {
        let computer = Self::new();
        let file = computer.settings_file();
        fs::create_dir_all(file.parent().expect("上層資料夾")).expect("建立資料夾");
        fs::write(file, contents).expect("寫入設定檔");
        computer
    }

    fn open(&self) -> Desktop {
        open(&self.settings_file())
    }
}

fn open(settings_file: &Path) -> Desktop {
    Desktop::open(
        Some(settings_file.into()),
        vec!["zh-Hant-TW".into()],
        purrdr_desktop_testing::Computer::new().services(),
    )
}

fn placement() -> WindowPlacement {
    WindowPlacement {
        display: Some("monitor".into()),
        area: Area::new(12., 34., 900., 700.),
        maximized: true,
    }
}

fn assert_defaults(desktop: &Desktop) {
    let state = desktop.state();
    assert_eq!(state.language_choice, LanguageChoice::System);
    assert_eq!(state.language, Language::TraditionalChinese);
    assert_eq!(state.appearance, AppearanceChoice::System);
    assert_eq!(state.window, None);
    assert!(state.settings_saved);
}

#[test]
fn the_first_time_everything_follows_the_system() {
    assert_defaults(&Computer::new().open());
}

#[test]
fn choices_and_the_window_are_kept_after_reopening() {
    let computer = Computer::new();
    let mut desktop = computer.open();
    desktop.apply(Action::ChooseLanguage(LanguageChoice::Fixed(
        Language::English,
    )));
    desktop.apply(Action::ChooseAppearance(AppearanceChoice::Dark));
    desktop.apply(Action::PlaceWindow(placement()));
    assert_eq!(desktop.state().language, Language::English);

    let reopened = computer.open();
    assert_eq!(reopened.state(), desktop.state());
    assert_eq!(
        reopened.state().language_choice,
        LanguageChoice::Fixed(Language::English)
    );
    assert_eq!(reopened.state().appearance, AppearanceChoice::Dark);
    assert_eq!(reopened.state().window, Some(placement()));
}

#[test]
fn a_broken_settings_file_opens_with_defaults_and_can_be_saved_again() {
    for contents in [
        &b""[..],
        b"{\"language\":",
        b"\xff\xfe\x00",
        b"[1, 2, 3]",
        b"null",
    ] {
        let computer = Computer::with_settings(contents);
        let mut desktop = computer.open();
        assert_defaults(&desktop);
        desktop.apply(Action::ChooseAppearance(AppearanceChoice::Light));
        assert_eq!(computer.open().state().appearance, AppearanceChoice::Light);
    }
}

#[test]
fn one_unreadable_setting_does_not_reset_the_others() {
    let computer = Computer::with_settings(
        r#"{"language": "xx", "appearance": "dark", "window": {"area": 3}}"#,
    );
    let state = computer.open().state().clone();
    assert_eq!(state.language_choice, LanguageChoice::System);
    assert_eq!(state.appearance, AppearanceChoice::Dark);
    assert_eq!(state.window, None);
}

#[test]
fn a_change_that_cannot_be_saved_still_works_and_says_so() {
    let computer = Computer::new();
    let blocked = computer.folder.path().join("file");
    fs::write(&blocked, "").expect("寫入檔案");
    for settings_file in [Some(blocked.join("settings.json")), None] {
        let mut desktop = Desktop::open(
            settings_file,
            vec![],
            purrdr_desktop_testing::Computer::new().services(),
        );
        desktop.apply(Action::ChooseAppearance(AppearanceChoice::Dark));
        assert_eq!(desktop.state().appearance, AppearanceChoice::Dark);
        assert!(!desktop.state().settings_saved);
    }
}

#[test]
fn settings_open_on_the_last_page() {
    let computer = Computer::new();
    let mut desktop = computer.open();
    assert_eq!(desktop.state().settings_page, SettingsPage::General);
    desktop.apply(Action::ShowSettingsPage(SettingsPage::Appearance));
    assert_eq!(
        computer.open().state().settings_page,
        SettingsPage::Appearance
    );
}
