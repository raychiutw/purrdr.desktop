use crate::support;

use std::fs;

use purrdr_desktop_core::{
    Action, AppearanceChoice, Area, ChatKey, Columns, Desktop, HostId, HostStatus, Language,
    LanguageChoice, Place, SettingsPage, SettingsTrouble, Step, TerminalSize, Typed, ViewAct,
    Viewer, WindowPlacement,
};
use purrdr_desktop_testing::FakeMessage;
use support::Running;
use support::writing::{opened, talking, two_chats};

fn writes(running: &mut Running, change: impl FnOnce(&mut Running)) -> bool {
    running.wait(1);
    fs::remove_file(running.computer.settings_file()).ok();
    change(running);
    running.wait(1);
    running.computer.settings_file().exists()
}

fn placement() -> WindowPlacement {
    WindowPlacement {
        display: None,
        area: Area::new(12., 34., 900., 700.),
        maximized: false,
    }
}

fn first_row(running: &Running) -> Option<Place> {
    let row = running.state().conversation().rows.first().expect("一列");
    Some(Place {
        row: row.id.clone(),
        offset: 4.,
    })
}

fn host(running: &Running) -> HostId {
    running.state().hosts[0].id.clone()
}

type Asked = fn(&Running, ChatKey) -> Action;

#[test]
fn an_action_that_changes_no_setting_writes_nothing() {
    let mut running = talking();
    running.apply(Action::PlaceWindow(placement()));
    running.apply(Action::ShowSidebar(Columns::Two));
    let chat = opened(&running);
    let actions: [Asked; 17] = [
        |_, _| Action::ChooseAppearance(AppearanceChoice::System),
        |_, _| Action::ChooseLanguage(LanguageChoice::System),
        |_, _| Action::PlaceWindow(placement()),
        |running, _| Action::ResizeSidebar(running.state().sidebar_width),
        |_, _| Action::ShowSettingsPage(SettingsPage::General),
        |_, _| Action::ShowSidebar(Columns::Two),
        |_, _| Action::ToggleSidebar(Columns::One),
        |running, _| Action::RenameHost(host(running), " Studio  Mac ".into()),
        |running, _| Action::RenameHost(host(running), "\t".into()),
        |_, chat| Action::OpenChat(chat),
        |_, chat| Action::InView(Viewer::Main, ViewAct::LeaveAt(chat, None)),
        |_, _| Action::OpenSelectedChat,
        |_, _| Action::SearchChats(Typed::new("refund")),
        |_, chat| Action::Write(chat, Typed::new("Hello")),
        |_, _| {
            Action::InView(
                Viewer::Main,
                ViewAct::FitTerminal(TerminalSize {
                    columns: 80,
                    rows: 24,
                }),
            )
        },
        |_, _| Action::AddHost,
        |_, _| Action::CancelAddingHost,
    ];
    for asked in actions {
        let action = asked(&running, chat.clone());
        let told = format!("{action:?}");
        assert!(
            !writes(&mut running, |running| running.apply(action)),
            "{told}"
        );
    }
}

#[test]
fn an_action_that_changes_a_setting_is_always_written() {
    let mut running = talking();
    let actions: [Asked; 15] = [
        |_, _| Action::ChooseAppearance(AppearanceChoice::Dark),
        |_, _| Action::ChooseLanguage(LanguageChoice::Fixed(Language::English)),
        |_, _| Action::PlaceWindow(placement()),
        |_, _| Action::ResizeSidebar(333.),
        |_, _| Action::ShowSettingsPage(SettingsPage::Appearance),
        |_, _| Action::ToggleSidebar(Columns::Two),
        |_, _| Action::ShowSidebar(Columns::Two),
        |running, _| Action::RenameHost(host(running), "Office PC".into()),
        |_, chat| Action::TogglePin(chat),
        |_, chat| Action::TogglePin(chat),
        |_, chat| Action::ToggleMute(chat),
        |_, chat| Action::ToggleMute(chat),
        |running, chat| Action::InView(Viewer::Main, ViewAct::LeaveAt(chat, first_row(running))),
        |_, _| Action::StepChat(Step::Next),
        |_, _| Action::MoveSelection(Step::Previous),
    ];
    for asked in actions {
        let action = asked(&running, opened(&running));
        let told = format!("{action:?}");
        assert!(
            writes(&mut running, |running| running.apply(action)),
            "{told}"
        );
    }
}

#[test]
fn what_a_host_tells_writes_nothing_unless_it_changes_a_setting() {
    let mut running = talking();
    assert!(!writes(&mut running, |running| {
        running
            .computer
            .host
            .shows(two_chats().map(|chat| chat.status("working")));
        running.settle();
    }));
    assert!(!writes(&mut running, |running| {
        running.computer.host.goes_offline();
        running.finish_retries();
        assert_ne!(running.status(), HostStatus::Connected);
    }));
}

#[test]
fn a_place_the_host_no_longer_has_is_forgotten_on_disk_too() {
    let mut running = talking();
    let place = first_row(&running);
    let chat = opened(&running);
    running.apply(Action::InView(Viewer::Main, ViewAct::LeaveAt(chat, place)));
    let host = &running.computer.host;
    host.rewrites("t1", [FakeMessage::user("u9", "Something else")]);
    let running = running.reopen();
    assert_eq!(running.state().conversation().place, None);
    let written: serde_json::Value = serde_json::from_str(&running.settings()).expect("設定檔");
    assert!(written["place"].is_null());
}

#[test]
fn a_failed_write_is_tried_again_with_the_next_action() {
    let mut running = Running::new();
    let file = running.computer.settings_file();
    fs::create_dir_all(&file).expect("擋住設定檔");
    running.apply(Action::ResizeSidebar(333.));
    running.wait(1);
    assert!(!running.state().settings_saved);

    fs::remove_dir(&file).expect("放開設定檔");
    running.wait(1);
    assert!(!file.exists());
    running.apply(Action::SearchChats(Typed::new("refund")));
    running.wait(1);
    assert!(running.state().settings_saved);
    let written = fs::read_to_string(file).expect("設定檔");
    assert!(written.contains("333"));
}

#[test]
fn added_and_removed_hosts_are_written_right_away() {
    let mut running = Running::new();
    let written = |running: &Running| {
        let file = fs::read(running.computer.settings_file()).expect("設定檔");
        let written: serde_json::Value = serde_json::from_slice(&file).expect("設定");
        written["hosts"].as_array().expect("主機").len()
    };
    running.pair();
    running.computer.host.approve();
    running.settle();
    assert_eq!(written(&running), 1);
    running.remove_first();
    assert_eq!(written(&running), 0);
}

#[test]
fn a_damaged_file_is_told_until_it_is_dismissed() {
    let computer = purrdr_desktop_testing::Computer::new();
    let file = computer.settings_file();
    fs::create_dir_all(file.parent().expect("上層資料夾")).expect("建立資料夾");
    fs::write(&file, "{").expect("寫入設定檔");
    let is_told = |desktop: &Desktop| {
        let trouble = &desktop.state().settings_trouble;
        matches!(trouble, Some(SettingsTrouble::Damaged { .. }))
    };
    assert!(is_told(&computer.open("en-US")));
    let mut desktop = computer.open("en-US");
    assert!(is_told(&desktop));
    desktop.apply(Action::DismissSettingsTrouble);
    drop(desktop);
    assert!(!is_told(&computer.open("en-US")));
}

#[test]
fn a_damaged_file_is_only_written_over_by_what_the_user_changes() {
    let mut running = talking();
    let place = first_row(&running);
    let chat = opened(&running);
    running.apply(Action::InView(Viewer::Main, ViewAct::LeaveAt(chat, place)));
    let mut damaged: serde_json::Value = serde_json::from_str(&running.settings()).expect("設定檔");
    damaged["language"] = "xx".into();
    let damaged = damaged.to_string();
    let file = running.computer.settings_file();
    fs::write(&file, &damaged).expect("弄壞設定檔");
    let host = &running.computer.host;
    host.rewrites("t1", [FakeMessage::user("u9", "Something else")]);

    let mut running = running.reopen();
    assert_eq!(running.state().conversation().place, None);
    running.wait(1);
    running.apply(Action::SearchChats(Typed::new("refund")));
    let mut running = running.reopen();
    assert!(matches!(
        running.state().settings_trouble,
        Some(SettingsTrouble::Damaged { .. })
    ));
    assert_eq!(fs::read_to_string(&file).expect("設定檔"), damaged);

    running.apply(Action::ResizeSidebar(333.));
    let written = running.settings();
    assert!(written.contains("333") && written.contains("Studio Mac"));
}
