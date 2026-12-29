use gpui_kit::component::input::MoveEnd;
use gpui_kit::{App, KeyBinding, NoAction, actions};

use crate::commands::COMMANDS;
use crate::connections_page::ROW;
use crate::system::{System, running};
use crate::terminal_view::CONTEXT as TERMINAL;

actions!(
    purrdr,
    [
        ChatDown,
        ChatUp,
        CopyText,
        KeepComposing,
        LatestMessage,
        MoveDown,
        MoveUp,
        NewLine,
        NextField,
        OpenChat,
        PageDown,
        PageUp,
        PasteText,
        PreviousField,
    ]
);

const COMPOSER: &str = "Composer > Input";
const FIRST_MESSAGE: &str = "NewChat > Input";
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
    cx.bind_keys(key_bindings(running(cx)));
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
            KeyBinding::new("alt-up", MoveUp, Some(ROW)),
            KeyBinding::new("alt-down", MoveDown, Some(ROW)),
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
            KeyBinding::new("tab", NextField, Some(FIRST_MESSAGE)),
            KeyBinding::new("shift-tab", PreviousField, Some(FIRST_MESSAGE)),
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
            KeyBinding::new("ctrl-n", NoAction, Some(TERMINAL)),
        ],
    }
}
