use crate::support;

use purrdr_desktop_core::{
    Action, Columns, Content, PANEL_WIDTHS, PanelPlace, PanelSection, ViewAct, Viewer,
};
use support::Running;
use support::writing::{open, talking};

const WIDE: f32 = 1180.;

fn place(running: &Running, width: f32) -> Option<PanelPlace> {
    running.state().panel(width)
}

#[test]
fn the_panel_starts_closed_and_is_remembered() {
    let mut running = talking();
    assert_eq!(place(&running, WIDE), None);
    running.apply(Action::ToggleChatPanel);
    assert_eq!(place(&running, WIDE), Some(PanelPlace::Beside));

    running.desktop.finish_saving();
    let reopened = running.computer.open("en-US");
    assert!(reopened.state().panel_is_open());

    running.apply(Action::ToggleChatPanel);
    assert_eq!(place(&running, WIDE), None);
    running.desktop.finish_saving();
    assert!(!running.computer.open("en-US").state().panel_is_open());
}

#[test]
fn the_panel_width_stays_in_range_and_is_remembered() {
    let mut running = talking();
    assert_eq!(running.state().panel_width, 300.);
    for (dragged, kept) in [(340., 340.), (90., 260.), (900., 440.)] {
        running.apply(Action::ResizeChatPanel(dragged));
        assert_eq!(running.state().panel_width, kept);
        running.desktop.finish_saving();
        let reopened = running.computer.open("en-US");
        assert_eq!(reopened.state().panel_width, kept);
    }
    assert_eq!(PANEL_WIDTHS, 260. ..=440.);
}

#[test]
fn a_saved_panel_width_out_of_range_is_corrected() {
    let computer = purrdr_desktop_testing::Computer::new();
    let file = computer.settings_file();
    std::fs::create_dir_all(file.parent().expect("上層資料夾")).expect("建立資料夾");
    std::fs::write(file, r#"{"panel_width": 9000}"#).expect("寫入設定檔");
    let desktop = computer.open("en-US");
    assert_eq!(desktop.state().panel_width, 440.);
    assert!(!desktop.state().panel_is_open());
}

#[test]
fn the_panel_covers_the_conversation_when_three_columns_do_not_fit() {
    let mut running = talking();
    running.apply(Action::ToggleChatPanel);
    assert_eq!(place(&running, 1010.), Some(PanelPlace::Beside));
    assert_eq!(place(&running, 1009.), Some(PanelPlace::Over));
    assert_eq!(place(&running, 900.), Some(PanelPlace::Over));

    running.apply(Action::ToggleSidebar(Columns::Two));
    assert_eq!(place(&running, 900.), Some(PanelPlace::Beside));
    assert_eq!(place(&running, 720.), Some(PanelPlace::Beside));
    assert_eq!(place(&running, 719.), Some(PanelPlace::Over));
}

#[test]
fn a_narrow_window_shows_the_panel_only_over_a_chat() {
    let mut running = talking();
    running.apply(Action::ToggleChatPanel);
    assert_eq!(place(&running, 560.), Some(PanelPlace::Over));
    running.apply(Action::ToggleSidebar(Columns::One));
    assert_eq!(place(&running, 560.), None);
    assert!(running.state().panel_is_open());
}

#[test]
fn closing_the_panel_twice_keeps_it_closed() {
    let mut running = talking();
    running.apply(Action::ToggleChatPanel);
    running.apply(Action::HideChatPanel);
    running.apply(Action::HideChatPanel);
    assert!(!running.state().panel_is_open());
}

#[test]
fn only_a_chat_or_a_terminal_has_a_panel() {
    let mut running = talking();
    running.apply(Action::ToggleChatPanel);
    assert!(running.state().has_panel());
    running.apply(Action::NewChat);
    assert!(matches!(running.state().content(), Content::NewChat(_)));
    assert!(!running.state().has_panel());
    assert_eq!(place(&running, WIDE), None);
    open(&mut running, "Refund retries");
    assert_eq!(place(&running, WIDE), Some(PanelPlace::Beside));
}

#[test]
fn a_terminal_leaves_out_what_belongs_to_the_conversation() {
    let mut running = talking();
    assert_eq!(
        running.state().panel_sections(),
        [
            PanelSection::Usage,
            PanelSection::Todos,
            PanelSection::Agents,
            PanelSection::Changes,
        ]
    );
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    assert_eq!(running.state().panel_sections(), [PanelSection::Changes]);
}

#[test]
fn a_panel_put_away_in_a_narrow_window_comes_back_beside_the_chat() {
    let mut running = talking();
    running.apply(Action::ToggleChatPanel);
    running.apply(Action::PutChatPanelAway);
    assert_eq!(place(&running, 900.), None);
    assert!(!running.state().panel_is_open());
    assert_eq!(place(&running, WIDE), Some(PanelPlace::Beside));

    running.apply(Action::BringChatPanelBack);
    assert!(running.state().panel_is_open());
    assert_eq!(place(&running, 900.), Some(PanelPlace::Over));

    running.apply(Action::PutChatPanelAway);
    running.apply(Action::ToggleChatPanel);
    assert_eq!(place(&running, 900.), Some(PanelPlace::Over));
    running.apply(Action::PutChatPanelAway);
    running.desktop.finish_saving();
    assert!(running.computer.open("en-US").state().panel_is_open());
}

#[test]
fn a_panel_closed_by_the_person_does_not_come_back() {
    let mut running = talking();
    running.apply(Action::ToggleChatPanel);
    running.apply(Action::HideChatPanel);
    running.apply(Action::BringChatPanelBack);
    assert_eq!(place(&running, WIDE), None);
    running.apply(Action::PutChatPanelAway);
    running.apply(Action::BringChatPanelBack);
    assert_eq!(place(&running, WIDE), None);
}
