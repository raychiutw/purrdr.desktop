use crate::support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use purrdr_desktop_core::{
    Action, AppearanceChoice, Area, ChatSort, Content, Desktop, Language, LanguageChoice,
    NotificationKind, SettingsPage, SettingsTrouble, Typed, WindowPlacement,
};
use support::Running;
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

    fn contents(&self) -> Vec<u8> {
        fs::read(self.settings_file()).expect("設定檔")
    }

    fn kept(&self) -> Vec<Vec<u8>> {
        let folder = self.settings_file();
        let folder = folder.parent().expect("上層資料夾");
        let files = fs::read_dir(folder).expect("設定資料夾");
        let files = files.map(|file| file.expect("檔案").path());
        files
            .filter(|file| file.is_file() && *file != self.settings_file())
            .map(|file| fs::read(file).expect("留下的檔案"))
            .collect()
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

    desktop.finish_saving();
    let before = desktop.state().clone();
    drop(desktop);
    let mut reopened = computer.open();
    reopened.apply(Action::SearchChats(Typed::new("")));
    assert_eq!(*reopened.state(), before);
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
        desktop.finish_saving();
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
        desktop.finish_saving();
        assert!(!desktop.state().settings_saved);
    }
}

#[test]
fn settings_open_on_the_last_page() {
    let computer = Computer::new();
    let mut desktop = computer.open();
    assert_eq!(desktop.state().settings_page, SettingsPage::General);
    desktop.apply(Action::ShowSettingsPage(SettingsPage::Appearance));
    desktop.finish_saving();
    assert_eq!(
        computer.open().state().settings_page,
        SettingsPage::Appearance
    );
}

#[test]
fn a_damaged_file_is_kept_aside_before_it_is_written_over() {
    let damaged = br#"{"language": "en", "hosts": [{"id": "a", "na"#;
    let computer = Computer::with_settings(damaged);
    let mut desktop = computer.open();
    let trouble = desktop.state().settings_trouble.clone();
    let Some(SettingsTrouble::Damaged { kept_as }) = trouble else {
        panic!("應該說明設定檔壞了:{trouble:?}");
    };
    desktop.apply(Action::ChooseAppearance(AppearanceChoice::Dark));
    desktop.finish_saving();
    assert_ne!(computer.contents(), damaged);
    let kept = computer.settings_file().with_file_name(kept_as);
    assert_eq!(fs::read(kept).expect("留下的檔案"), damaged);
    desktop.apply(Action::DismissSettingsTrouble);
    assert_eq!(desktop.state().settings_trouble, None);
    assert_eq!(computer.open().state().settings_trouble, None);
}

#[test]
fn an_entry_that_cannot_be_read_is_kept_aside_and_the_rest_is_used() {
    for damaged in [
        r#"{"appearance": "dark", "hosts": [{"id": 3}]}"#,
        r#"{"appearance": "dark", "pinned_chats": [7]}"#,
        r#"{"appearance": "dark", "muted_chats": [7]}"#,
        r#"{"appearance": "dark", "language": "xx"}"#,
        r#"{"appearance": "dark", "chat_sort": "xx"}"#,
    ] {
        let computer = Computer::with_settings(damaged);
        let mut desktop = computer.open();
        assert_eq!(desktop.state().appearance, AppearanceChoice::Dark);
        assert!(matches!(
            desktop.state().settings_trouble,
            Some(SettingsTrouble::Damaged { .. })
        ));
        desktop.apply(Action::ChooseAppearance(AppearanceChoice::Light));
        desktop.finish_saving();
        assert_eq!(computer.kept(), [damaged.as_bytes()]);
    }
}

#[test]
fn every_damaged_file_is_kept_once() {
    let computer = Computer::with_settings("first");
    drop(computer.open());
    drop(computer.open());
    assert_eq!(computer.kept().len(), 1);
    fs::write(computer.settings_file(), "second").expect("寫入設定檔");
    drop(computer.open());
    let mut kept = computer.kept();
    kept.sort();
    assert_eq!(kept, [&b"first"[..], b"second"]);
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_is_never_written_over() {
    use std::os::unix::fs::PermissionsExt as _;
    let mine = r#"{"appearance": "dark"}"#;
    let computer = Computer::with_settings(mine);
    let allow = |mode| {
        let permissions = fs::Permissions::from_mode(mode);
        fs::set_permissions(computer.settings_file(), permissions).expect("權限");
    };
    allow(0o000);
    if fs::read(computer.settings_file()).is_ok() {
        return;
    }
    let mut desktop = computer.open();
    assert_eq!(
        desktop.state().settings_trouble,
        Some(SettingsTrouble::Unreadable)
    );
    desktop.apply(Action::ChooseAppearance(AppearanceChoice::Light));
    desktop.finish_saving();
    assert!(!desktop.state().settings_saved);
    drop(desktop);
    allow(0o600);
    assert_eq!(computer.contents(), mine.as_bytes());
}

#[test]
fn quick_changes_are_written_together_without_waiting_for_the_disk() {
    let computer = purrdr_desktop_testing::Computer::new();
    let mut desktop = computer.open("en-US");
    for width in [250., 260., 270.] {
        desktop.apply(Action::ResizeSidebar(width));
        assert!(!computer.settings_file().exists());
    }
    computer.wait(Duration::from_secs(1));
    let written = fs::read_to_string(computer.settings_file()).expect("設定檔");
    assert!(written.contains("270"));
}

#[test]
fn closing_writes_what_is_still_waiting() {
    let computer = purrdr_desktop_testing::Computer::new();
    let mut desktop = computer.open("en-US");
    desktop.apply(Action::ResizeSidebar(333.));
    assert!(!computer.settings_file().exists());
    drop(desktop);
    assert_eq!(computer.open("en-US").state().sidebar_width, 333.);
}

#[test]
fn a_change_that_could_not_be_written_is_told_and_written_later() {
    let mut running = Running::new();
    let file = running.computer.settings_file();
    fs::create_dir_all(&file).expect("擋住設定檔");
    running.apply(Action::ResizeSidebar(333.));
    assert!(running.state().settings_saved);
    running.wait(1);
    assert!(!running.state().settings_saved);

    fs::remove_dir(file).expect("放開設定檔");
    let running = running.reopen();
    assert_eq!(running.state().sidebar_width, 333.);
}

#[test]
fn settings_kept_before_notifications_existed_are_all_still_there() {
    let computer = Computer::with_settings(
        r#"{"language": "en", "appearance": "dark", "settings_page": "about",
            "hosts": [{"id": "studio", "name": "Studio Mac"}],
            "pinned_chats": [{"host": "studio", "tab": "t1"}],
            "open_chat": {"host": "studio", "tab": "t2"}}"#,
    );
    let mut desktop = computer.open();
    assert_eq!(desktop.state().settings_trouble, None);
    assert!(!desktop.state().notifies);
    assert!(matches!(
        desktop.state().content(),
        Content::AskAboutNotifications
    ));
    let studio = &desktop.state().hosts[0].notifications;
    assert!(studio.is_on());
    assert!(studio.chooses(NotificationKind::NeedsYou));
    assert!(!studio.chooses(NotificationKind::Done));
    assert!(!desktop.state().menu_bar_icon_hidden);
    assert!(!desktop.state().dock_number_hidden);
    assert!(!desktop.state().notifies_silently);
    assert_eq!(desktop.state().chat_sort, ChatSort::NeedsYouFirst);
    assert_eq!(desktop.state().shown_host, None);
    desktop.apply(Action::TurnNotifications(true));
    desktop.finish_saving();
    let desktop = computer.open();
    let state = desktop.state();
    assert!(state.notifies);
    assert_eq!(
        state.language_choice,
        LanguageChoice::Fixed(Language::English)
    );
    assert_eq!(state.hosts[0].name, "Studio Mac");
    let kept = String::from_utf8(computer.contents()).expect("設定檔");
    let kept: serde_json::Value = serde_json::from_str(&kept).expect("設定檔");
    assert_eq!(kept["pinned_chats"][0]["tab"], "t1");
    assert_eq!(kept["open_chat"]["tab"], "t2");
}

#[test]
fn someone_who_already_turned_notifications_on_is_not_asked() {
    let computer = Computer::with_settings(
        r#"{"notifications": true, "hosts": [{"id": "studio", "name": "Studio Mac"}]}"#,
    );
    let desktop = computer.open();
    assert!(!matches!(
        desktop.state().content(),
        Content::AskAboutNotifications
    ));
}

#[test]
fn a_shown_host_that_is_no_longer_known_hides_nothing() {
    let computer = Computer::with_settings(
        r#"{"hosts": [{"id": "studio", "name": "Studio Mac"}],
            "chat_sort": "host", "shown_host": "gone"}"#,
    );
    let desktop = computer.open();
    assert_eq!(desktop.state().settings_trouble, None);
    assert_eq!(desktop.state().chat_sort, ChatSort::Host);
    assert_eq!(desktop.state().shown_host, None);
}

#[cfg(unix)]
#[test]
fn nobody_else_on_this_computer_can_read_the_settings() {
    use std::os::unix::fs::PermissionsExt as _;
    let computer = Computer::with_settings(r#"{"appearance": "dark", "hosts": [7]}"#);
    let file = computer.settings_file();
    let folder = file.parent().expect("上層資料夾").to_owned();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).expect("權限");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).expect("權限");
    let mut desktop = computer.open();
    desktop.apply(Action::ChooseAppearance(AppearanceChoice::Light));
    desktop.finish_saving();
    let mode = |path: &Path| {
        let about = fs::metadata(path).expect("檔案");
        about.permissions().mode() & 0o777
    };
    assert_eq!(mode(&folder), 0o700);
    let files = fs::read_dir(&folder).expect("設定資料夾");
    let files: Vec<_> = files.map(|file| file.expect("檔案").path()).collect();
    assert!(files.len() >= 2, "{files:?}");
    for file in files.iter().filter(|file| file.is_file()) {
        assert_eq!(mode(file), 0o600, "{file:?}");
    }
}
