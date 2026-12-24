use gpui_kit::component::input::{Copy, Cut, MoveEnd, Paste, Redo, SelectAll, Undo};
use gpui_kit::{App, KeyBinding, Menu, MenuItem, NoAction, OsAction, SystemMenuType, actions};
use purrdr_desktop_core::{Content, Language, State, Text};

use crate::terminal_view::CONTEXT as TERMINAL;

actions!(
    purrdr,
    [
        AddHost,
        ChatDown,
        ChatUp,
        CloseWindow,
        CopyText,
        FullScreen,
        HideOthers,
        HidePurrdr,
        KeepComposing,
        LatestMessage,
        Minimize,
        NewLine,
        NextChat,
        NextField,
        OpenAbout,
        OpenChat,
        OpenHelp,
        OpenHosts,
        OpenSettings,
        PageDown,
        PageUp,
        PasteText,
        PreviousChat,
        PreviousField,
        Quit,
        ReportProblem,
        SearchChats,
        ShowAll,
        TogglePin,
        ToggleSidebar,
        ToggleTerminal,
        Zoom,
    ]
);

const COMPOSER: &str = "Composer > Input";
const INPUT_METHOD_KEYS: [&str; 16] = [
    "enter",
    "shift-enter",
    "alt-enter",
    "cmd-enter",
    "ctrl-enter",
    "escape",
    "tab",
    "shift-tab",
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pageup",
    "pagedown",
];

pub fn bind_keys(cx: &mut App) {
    bind_system_keys(cx);
    cx.bind_keys([
        KeyBinding::new("ctrl-tab", NextChat, None),
        KeyBinding::new("ctrl-shift-tab", PreviousChat, None),
        KeyBinding::new("up", ChatUp, Some("Chats")),
        KeyBinding::new("down", ChatDown, Some("Chats")),
        KeyBinding::new("up", ChatUp, Some("Chats > Input")),
        KeyBinding::new("down", ChatDown, Some("Chats > Input")),
        KeyBinding::new("pageup", PageUp, None),
        KeyBinding::new("pagedown", PageDown, None),
        KeyBinding::new("end", LatestMessage, None),
        KeyBinding::new("enter", OpenChat, Some("ChatList")),
        KeyBinding::new("tab", NoAction, Some(TERMINAL)),
        KeyBinding::new("shift-tab", NoAction, Some(TERMINAL)),
        KeyBinding::new("shift-f10", NoAction, Some(TERMINAL)),
        KeyBinding::new("ctrl-c", NoAction, Some(TERMINAL)),
        KeyBinding::new("pageup", NoAction, Some(TERMINAL)),
        KeyBinding::new("pagedown", NoAction, Some(TERMINAL)),
        KeyBinding::new("end", NoAction, Some(TERMINAL)),
        KeyBinding::new("alt-enter", NewLine, Some(COMPOSER)),
        KeyBinding::new("end", MoveEnd, Some(COMPOSER)),
        KeyBinding::new("end", LatestMessage, Some("(Composer && empty) > Input")),
        KeyBinding::new("tab", NextField, Some(COMPOSER)),
        KeyBinding::new("shift-tab", PreviousField, Some(COMPOSER)),
    ]);
    cx.bind_keys(
        INPUT_METHOD_KEYS.map(|key| {
            KeyBinding::new(key, KeepComposing, Some("(Composer && composing) > Input"))
        }),
    );
}

#[cfg(target_os = "macos")]
fn bind_system_keys(cx: &mut App) {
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
        KeyBinding::new("cmd-f", SearchChats, None),
        KeyBinding::new("ctrl-cmd-t", ToggleTerminal, None),
        KeyBinding::new("cmd-c", CopyText, Some(TERMINAL)),
        KeyBinding::new("cmd-v", PasteText, Some(TERMINAL)),
    ]);
}

#[cfg(not(target_os = "macos"))]
fn bind_system_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-shift-n", AddHost, None),
        KeyBinding::new("ctrl-,", OpenSettings, None),
        KeyBinding::new("ctrl-shift-b", ToggleSidebar, None),
        KeyBinding::new("ctrl-shift-w", CloseWindow, None),
        KeyBinding::new("alt-f4", CloseWindow, None),
        KeyBinding::new("f11", FullScreen, None),
        KeyBinding::new("ctrl-shift-f", SearchChats, None),
        KeyBinding::new("ctrl-shift-q", Quit, None),
        KeyBinding::new("ctrl-shift-t", ToggleTerminal, None),
        KeyBinding::new("ctrl-shift-c", CopyText, Some(TERMINAL)),
        KeyBinding::new("ctrl-shift-v", PasteText, Some(TERMINAL)),
        KeyBinding::new("f11", NoAction, Some(TERMINAL)),
    ]);
}

pub enum InFront {
    Main,
    Settings,
    Nothing,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Chats {
    pub any: bool,
    pub selected: bool,
    pub selected_is_pinned: bool,
    pub in_terminal: Option<bool>,
}

impl Chats {
    pub fn of(state: &State) -> Self {
        let selected = state.selected_chat();
        Self {
            any: state.has_chats(),
            selected: selected.is_some(),
            selected_is_pinned: selected.is_some_and(|chat| state.is_pinned(&chat.key)),
            in_terminal: matches!(state.content(), Content::Chat(_))
                .then(|| state.terminal().is_some()),
        }
    }

    pub fn terminal(self) -> Text {
        if self.in_terminal == Some(true) {
            Text::ShowConversation
        } else {
            Text::ShowTerminal
        }
    }

    pub fn pin(self) -> Text {
        if self.selected_is_pinned {
            Text::UnpinChat
        } else {
            Text::PinChat
        }
    }
}

pub fn show(language: Language, chats: Chats, in_front: InFront, can_copy: bool, cx: &mut App) {
    let no_window = matches!(in_front, InFront::Nothing);
    let settings = matches!(in_front, InFront::Settings);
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
        Menu::new(name(Text::EditMenu)).items([
            MenuItem::os_action(name(Text::Undo), Undo, OsAction::Undo),
            MenuItem::os_action(name(Text::Redo), Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action(name(Text::Cut), Cut, OsAction::Cut),
            MenuItem::os_action(name(Text::Copy), Copy, OsAction::Copy).disabled(!can_copy),
            MenuItem::os_action(name(Text::Paste), Paste, OsAction::Paste),
            MenuItem::os_action(name(Text::SelectAll), SelectAll, OsAction::SelectAll),
        ]),
        Menu::new(name(Text::ViewMenu)).items([
            MenuItem::action(name(Text::ToggleSidebar), ToggleSidebar).disabled(no_window),
            MenuItem::action(name(Text::FullScreen), FullScreen).disabled(not_main),
        ]),
        Menu::new(name(Text::ChatMenu)).items([
            MenuItem::action(name(Text::SearchChats), SearchChats).disabled(settings || !chats.any),
            MenuItem::separator(),
            MenuItem::action(name(Text::NextChat), NextChat).disabled(not_main || !chats.any),
            MenuItem::action(name(Text::PreviousChat), PreviousChat)
                .disabled(not_main || !chats.any),
            MenuItem::separator(),
            MenuItem::action(name(chats.terminal()), ToggleTerminal)
                .disabled(not_main || chats.in_terminal.is_none()),
            MenuItem::action(name(chats.pin()), TogglePin).disabled(not_main || !chats.selected),
        ]),
        Menu::new(name(Text::WindowMenu)).items([
            MenuItem::action(name(Text::Minimize), Minimize).disabled(not_main),
            MenuItem::action(name(Text::Zoom), Zoom).disabled(not_main),
        ]),
        Menu::new(name(Text::HelpMenu)).items([
            MenuItem::action(name(Text::PurrdrHelp), OpenHelp),
            MenuItem::action(name(Text::ReportProblem), ReportProblem),
        ]),
    ]);
}
