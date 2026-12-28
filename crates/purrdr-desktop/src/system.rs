use gpui_kit::{App, Decorations, Global, Pixels};

use crate::layout;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Mac,
    Windows,
    Linux,
}

pub struct Habits {
    pub menu_in_window: bool,
    pub title_bar_start: Pixels,
    pub lives_in_tray: bool,
    pub hides_tray_icons: bool,
    pub keeps_maximized: bool,
    pub option_types_symbols: bool,
    pub can_hide_tray_icon: bool,
    close_button: CloseButton,
}

enum CloseButton {
    System,
    Ours,
    OursInOurFrame,
}

const MAC: Habits = Habits {
    menu_in_window: false,
    title_bar_start: layout::TITLE_BAR_START_AFTER_LIGHTS,
    lives_in_tray: false,
    hides_tray_icons: false,
    keeps_maximized: false,
    option_types_symbols: true,
    can_hide_tray_icon: true,
    close_button: CloseButton::System,
};

const WINDOWS: Habits = Habits {
    menu_in_window: true,
    title_bar_start: layout::TITLE_BAR_START,
    lives_in_tray: true,
    hides_tray_icons: true,
    keeps_maximized: true,
    option_types_symbols: false,
    can_hide_tray_icon: false,
    close_button: CloseButton::Ours,
};

const LINUX: Habits = Habits {
    hides_tray_icons: false,
    close_button: CloseButton::OursInOurFrame,
    ..WINDOWS
};

impl System {
    pub const ALL: [Self; 3] = [Self::Mac, Self::Windows, Self::Linux];
    pub const CURRENT: Self = if cfg!(target_os = "macos") {
        Self::Mac
    } else if cfg!(target_os = "windows") {
        Self::Windows
    } else {
        Self::Linux
    };

    pub fn habits(self) -> &'static Habits {
        match self {
            Self::Mac => &MAC,
            Self::Windows => &WINDOWS,
            Self::Linux => &LINUX,
        }
    }
}

impl Habits {
    pub fn draws_close(&self, frame: Decorations) -> bool {
        match self.close_button {
            CloseButton::System => false,
            CloseButton::Ours => true,
            CloseButton::OursInOurFrame => matches!(frame, Decorations::Client { .. }),
        }
    }
}

struct Running(System);

impl Global for Running {}

pub fn run_as(system: System, cx: &mut App) {
    cx.set_global(Running(system));
}

pub fn running(cx: &App) -> System {
    cx.global::<Running>().0
}

pub fn habits(cx: &App) -> &'static Habits {
    running(cx).habits()
}
