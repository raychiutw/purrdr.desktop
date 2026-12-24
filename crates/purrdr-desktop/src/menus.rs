use gpui_kit::{App, KeyBinding, Menu, MenuItem, SystemMenuType, actions};
use purrdr_desktop_core::{Language, Text};

actions!(
    purrdr,
    [
        CloseWindow,
        FullScreen,
        HideOthers,
        HidePurrdr,
        Minimize,
        OpenAbout,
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
        KeyBinding::new("ctrl-,", OpenSettings, None),
        KeyBinding::new("ctrl-shift-b", ToggleSidebar, None),
        KeyBinding::new("ctrl-shift-w", CloseWindow, None),
        KeyBinding::new("ctrl-shift-q", Quit, None),
    ]);
}

pub fn show(language: Language, cx: &mut App) {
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
        Menu::new(name(Text::FileMenu))
            .items([MenuItem::action(name(Text::CloseWindow), CloseWindow)]),
        Menu::new(name(Text::ViewMenu)).items([
            MenuItem::action(name(Text::ToggleSidebar), ToggleSidebar),
            MenuItem::action(name(Text::FullScreen), FullScreen),
        ]),
        Menu::new(name(Text::WindowMenu)).items([
            MenuItem::action(name(Text::Minimize), Minimize),
            MenuItem::action(name(Text::Zoom), Zoom),
        ]),
    ]);
}
