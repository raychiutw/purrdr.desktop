use gpui_kit::App;
use purrdr_desktop_core::{State, Text};

use crate::app;
use crate::system::{System, running};

pub struct WhereItStarts {
    pub in_menu_bar: Text,
    pub in_dock: Text,
    pub in_tray: Text,
    pub with_window: Text,
}

pub fn login_item_note(state: &State, starts: WhereItStarts, cx: &App) -> Text {
    let starts = match running(cx) {
        System::Mac if state.menu_bar_icon_hidden => starts.in_dock,
        System::Mac => starts.in_menu_bar,
        System::Windows | System::Linux if app::quits_when_closed(cx) => starts.with_window,
        System::Windows | System::Linux => starts.in_tray,
    };
    state.login_item.trouble().unwrap_or(starts)
}
