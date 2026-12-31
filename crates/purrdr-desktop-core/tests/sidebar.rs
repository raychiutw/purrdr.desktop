use purrdr_desktop_core::{Action, Columns, Desktop, Panes};
use purrdr_desktop_testing::Computer;
use tempfile::TempDir;

const BOTH: Panes = Panes {
    sidebar: true,
    content: true,
};
const CONTENT: Panes = Panes {
    sidebar: false,
    content: true,
};
const SIDEBAR: Panes = Panes {
    sidebar: true,
    content: false,
};

fn open(folder: &TempDir) -> Desktop {
    Desktop::open(
        Some(folder.path().join("settings.json")),
        vec![],
        Computer::new().services(),
    )
}

#[test]
fn a_wide_window_hides_and_shows_the_sidebar_and_remembers_it() {
    let folder = TempDir::new().expect("暫存資料夾");
    let mut desktop = open(&folder);
    assert_eq!(desktop.state().panes(Columns::Two), BOTH);
    desktop.apply(Action::ToggleSidebar(Columns::Two));
    assert_eq!(desktop.state().panes(Columns::Two), CONTENT);

    desktop.finish_saving();
    let mut reopened = open(&folder);
    assert_eq!(reopened.state().panes(Columns::Two), CONTENT);
    reopened.apply(Action::ToggleSidebar(Columns::Two));
    assert_eq!(reopened.state().panes(Columns::Two), BOTH);
}

#[test]
fn a_narrow_window_shows_one_pane_at_a_time() {
    let folder = TempDir::new().expect("暫存資料夾");
    let mut desktop = open(&folder);
    assert_eq!(desktop.state().panes(Columns::One), CONTENT);
    desktop.apply(Action::ToggleSidebar(Columns::One));
    assert_eq!(desktop.state().panes(Columns::One), SIDEBAR);
    assert_eq!(desktop.state().panes(Columns::Two), BOTH);
    assert_eq!(open(&folder).state().panes(Columns::One), CONTENT);
    desktop.apply(Action::ToggleSidebar(Columns::One));
    assert_eq!(desktop.state().panes(Columns::One), CONTENT);
}

#[test]
fn the_sidebar_width_stays_in_range_and_is_remembered() {
    let folder = TempDir::new().expect("暫存資料夾");
    let mut desktop = open(&folder);
    assert_eq!(desktop.state().sidebar_width, 290.);
    for (dragged, kept) in [(320., 320.), (90., 240.), (900., 400.)] {
        desktop.apply(Action::ResizeSidebar(dragged));
        assert_eq!(desktop.state().sidebar_width, kept);
        desktop.finish_saving();
        assert_eq!(open(&folder).state().sidebar_width, kept);
    }
}

#[test]
fn a_saved_width_out_of_range_is_corrected() {
    let folder = TempDir::new().expect("暫存資料夾");
    std::fs::write(
        folder.path().join("settings.json"),
        r#"{"sidebar_width": 9000}"#,
    )
    .expect("寫入設定檔");
    assert_eq!(open(&folder).state().sidebar_width, 400.);
}
