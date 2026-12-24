use gpui_kit::{App, KeyBinding, Menu, MenuItem, SystemMenuType, actions};
use purrdr_desktop_core::{Language, Text};

actions!(
    purrdr,
    [
        AddHost,
        CloseWindow,
        FullScreen,
        HideOthers,
        HidePurrdr,
        Minimize,
        OpenAbout,
        OpenHosts,
        OpenSettings,
        Quit,
        ShowAll,
        ToggleSidebar,
        Zoom,
    ]
);

#[cfg(target_os = "macos")]
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("shift-cmd-n", AddHost, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("ctrl-cmd-s", ToggleSidebar, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", HidePurrdr, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("ctrl-cmd-f", FullScreen, None),
    ]);
}

#[cfg(not(target_os = "macos"))]
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-shift-n", AddHost, None),
        KeyBinding::new("ctrl-,", OpenSettings, None),
        KeyBinding::new("ctrl-shift-b", ToggleSidebar, None),
        KeyBinding::new("ctrl-shift-w", CloseWindow, None),
        KeyBinding::new("alt-f4", CloseWindow, None),
        KeyBinding::new("f11", FullScreen, None),
        KeyBinding::new("ctrl-shift-q", Quit, None),
    ]);
}

pub enum InFront {
    Main,
    Settings,
    Nothing,
}

pub fn show(language: Language, in_front: InFront, cx: &mut App) {
    let no_window = matches!(in_front, InFront::Nothing);
    let not_main = !matches!(in_front, InFront::Main);
    if !cfg!(target_os = "macos") {
        return;
    }
    let name = |text: Text| text.in_language(language);
    cx.set_menus([
        Menu::new("Purrdr").items([
            MenuItem::action(name(Text::AboutPurrdr), OpenAbout),
            MenuItem::separator(),
            MenuItem::action(name(Text::OpenSettings), OpenSettings),
            MenuItem::separator(),
            MenuItem::os_submenu(name(Text::Services), SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(name(Text::HidePurrdr), HidePurrdr),
            MenuItem::action(name(Text::HideOthers), HideOthers),
            MenuItem::action(name(Text::ShowAll), ShowAll),
            MenuItem::separator(),
            MenuItem::action(name(Text::Quit), Quit),
        ]),
        Menu::new(name(Text::FileMenu)).items([
            MenuItem::action(name(Text::AddHost), AddHost),
            MenuItem::separator(),
            MenuItem::action(name(Text::CloseWindow), CloseWindow).disabled(no_window),
        ]),
        Menu::new(name(Text::ViewMenu)).items([
            MenuItem::action(name(Text::ToggleSidebar), ToggleSidebar).disabled(no_window),
            MenuItem::action(name(Text::FullScreen), FullScreen).disabled(not_main),
        ]),
        Menu::new(name(Text::WindowMenu)).items([
            MenuItem::action(name(Text::Minimize), Minimize).disabled(not_main),
            MenuItem::action(name(Text::Zoom), Zoom).disabled(not_main),
        ]),
    ]);
}
