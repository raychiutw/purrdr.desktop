use gpui_kit::component::input::MoveEnd;
use gpui_kit::{App, KeyBinding, NoAction, actions};
use purrdr_desktop_core::{Content, Language, State, Text};

use crate::commands::{COMMANDS, Now, System, menu_bar};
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
    cx.bind_keys(key_bindings(System::CURRENT));
}

pub fn key_bindings(system: System) -> Vec<KeyBinding> {
    let commands = COMMANDS
        .iter()
        .flat_map(|command| command.key_bindings(system));
    commands
        .chain(terminal_keys(system))
        .chain([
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
        ])
        .chain(INPUT_METHOD_KEYS.map(|key| {
            KeyBinding::new(key, KeepComposing, Some("(Composer && composing) > Input"))
        }))
        .collect()
}

fn terminal_keys(system: System) -> Vec<KeyBinding> {
    match system {
        System::Mac => vec![
            KeyBinding::new("cmd-c", CopyText, Some(TERMINAL)),
            KeyBinding::new("cmd-v", PasteText, Some(TERMINAL)),
        ],
        System::Windows | System::Linux => vec![
            KeyBinding::new("ctrl-shift-c", CopyText, Some(TERMINAL)),
            KeyBinding::new("ctrl-shift-v", PasteText, Some(TERMINAL)),
            KeyBinding::new("f11", NoAction, Some(TERMINAL)),
        ],
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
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

pub fn show(language: Language, now: &Now, cx: &mut App) {
    if System::CURRENT == System::Mac {
        cx.set_menus(menu_bar(language, now));
    }
}
