use gpui_kit::{App, Decorations, Global, Pixels};

use purrdr_desktop_core::{Language, Text};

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
    pub has_dock_number: bool,
    pub uses_system_panels: bool,
    pub has_hosts_button: bool,
    pub mac_look: bool,
    pub about_window: bool,
    pub title_bar_height: Pixels,
    pub card_radius: Pixels,
    pub composer_radius: Pixels,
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
    has_dock_number: true,
    uses_system_panels: true,
    has_hosts_button: false,
    mac_look: true,
    about_window: true,
    title_bar_height: layout::MAC_TITLE_BAR_HEIGHT,
    card_radius: layout::MAC_CARD_RADIUS,
    composer_radius: layout::MAC_COMPOSER_RADIUS,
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
    has_dock_number: false,
    uses_system_panels: false,
    has_hosts_button: true,
    mac_look: false,
    about_window: false,
    title_bar_height: layout::TITLE_BAR_HEIGHT,
    card_radius: layout::CARD_RADIUS,
    composer_radius: layout::COMPOSER_RADIUS,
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

    pub fn writes(self, text: Text, language: Language) -> String {
        let written = text.in_language(language);
        match (self, language) {
            (Self::Mac, Language::TraditionalChinese) => written.replace('…', "⋯"),
            (Self::Windows | Self::Linux, Language::TraditionalChinese) => {
                written.replace("拷貝", "複製")
            }
            (_, Language::English) => written.to_owned(),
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
