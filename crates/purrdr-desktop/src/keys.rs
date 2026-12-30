use gpui_kit::component::input::MoveEnd;
use gpui_kit::{App, KeyBinding, NoAction, actions};

use crate::changes_view::CONTEXT as CHANGED_FILES;
use crate::chat_panel_view::OVER as PANEL_OVER;
use crate::commands::COMMANDS;
use crate::connections_page::ROW;
use crate::diff_view::CONTEXT as DIFF;
use crate::file_card::{BUTTONS as FILE_BUTTONS, CONTEXT as FILE};
use crate::find_bar::CONTEXT as FIND;
use crate::folder_view::CONTEXT as FOLDERS;
use crate::layout_view::{CONTEXT as LAYOUT, PAGE as LAYOUT_PAGE};
use crate::new_device_view::CONTEXT as DEVICE_CODE;
use crate::page_view::CONTEXT as PAGE;
use crate::picture_viewer::CONTEXT as PICTURE;
use crate::session_view::CONTEXT as SESSIONS;
use crate::system::{System, running};
use crate::terminal_view::CONTEXT as TERMINAL;

actions!(
    purrdr,
    [
        CancelComment,
        ChatDown,
        ChatUp,
        CloseFinding,
        CloseViewer,
        CopyText,
        EnterFolder,
        FindBefore,
        FitPicture,
        FileDown,
        FileUp,
        FolderDown,
        FolderUp,
        HidePanel,
        KeepComposing,
        LatestMessage,
        LeaveFolder,
        LeaveLayout,
        LeavePage,
        LineDown,
        LineUp,
        MoveDown,
        MoveUp,
        NewLine,
        NextField,
        NextPicture,
        OpenChat,
        OpenPane,
        PageDown,
        PageUp,
        PaneAbove,
        PaneBelow,
        PaneToLeft,
        PaneToRight,
        PasteText,
        PictureDown,
        PictureUp,
        PreviousField,
        PreviousPicture,
        QuickLookFile,
        ResumeSession,
        SessionDown,
        SessionUp,
        ZoomPictureIn,
        ZoomPictureOut,
        ShowFile,
    ]
);

const COMPOSER: &str = "Composer > Input";
const COMMENT_FIELD: &str = "ReviewComment > Input";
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
        .chain(system_keys(system))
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
            KeyBinding::new("up", FolderUp, Some(FOLDERS)),
            KeyBinding::new("down", FolderDown, Some(FOLDERS)),
            KeyBinding::new("right", EnterFolder, Some(FOLDERS)),
            KeyBinding::new("left", LeaveFolder, Some(FOLDERS)),
            KeyBinding::new("up", SessionUp, Some(SESSIONS)),
            KeyBinding::new("down", SessionDown, Some(SESSIONS)),
            KeyBinding::new("enter", ResumeSession, Some(SESSIONS)),
            KeyBinding::new("left", PaneToLeft, Some(LAYOUT)),
            KeyBinding::new("right", PaneToRight, Some(LAYOUT)),
            KeyBinding::new("up", PaneAbove, Some(LAYOUT)),
            KeyBinding::new("down", PaneBelow, Some(LAYOUT)),
            KeyBinding::new("enter", OpenPane, Some(LAYOUT)),
            KeyBinding::new("space", OpenPane, Some(LAYOUT)),
            KeyBinding::new("escape", LeaveLayout, Some(LAYOUT_PAGE)),
            KeyBinding::new("space", QuickLookFile, Some(FILE)),
            KeyBinding::new("space", NoAction, Some(FILE_BUTTONS)),
            KeyBinding::new("escape", CloseFinding, Some(FIND)),
            KeyBinding::new("shift-enter", FindBefore, Some(FIND)),
            KeyBinding::new("escape", CloseViewer, Some(PICTURE)),
            KeyBinding::new("left", PreviousPicture, Some(PICTURE)),
            KeyBinding::new("right", NextPicture, Some(PICTURE)),
            KeyBinding::new("up", PictureUp, Some(PICTURE)),
            KeyBinding::new("down", PictureDown, Some(PICTURE)),
            KeyBinding::new("+", ZoomPictureIn, Some(PICTURE)),
            KeyBinding::new("=", ZoomPictureIn, Some(PICTURE)),
            KeyBinding::new("-", ZoomPictureOut, Some(PICTURE)),
            KeyBinding::new("0", FitPicture, Some(PICTURE)),
            KeyBinding::new("escape", HidePanel, Some(PANEL_OVER)),
            KeyBinding::new("up", FileUp, Some(CHANGED_FILES)),
            KeyBinding::new("down", FileDown, Some(CHANGED_FILES)),
            KeyBinding::new("enter", ShowFile, Some(CHANGED_FILES)),
            KeyBinding::new("space", ShowFile, Some(CHANGED_FILES)),
            KeyBinding::new("up", LineUp, Some(DIFF)),
            KeyBinding::new("down", LineDown, Some(DIFF)),
            KeyBinding::new("escape", LeavePage, Some(DIFF)),
            KeyBinding::new("escape", LeavePage, Some(PAGE)),
            KeyBinding::new("escape", CancelComment, Some(COMMENT_FIELD)),
            KeyBinding::new(
                "escape",
                KeepComposing,
                Some("(ReviewComment && composing) > Input"),
            ),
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

fn system_keys(system: System) -> Vec<KeyBinding> {
    match system {
        System::Mac => vec![
            KeyBinding::new("cmd-c", CopyText, Some(TERMINAL)),
            KeyBinding::new("cmd-v", PasteText, Some(TERMINAL)),
            KeyBinding::new("cmd-v", PasteText, Some(DEVICE_CODE)),
            KeyBinding::new("ctrl-alt-down", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl-alt-up", NoAction, Some(TERMINAL)),
            KeyBinding::new("cmd-down", EnterFolder, Some(FOLDERS)),
            KeyBinding::new("cmd-up", LeaveFolder, Some(FOLDERS)),
        ],
        System::Windows | System::Linux => vec![
            KeyBinding::new("ctrl-shift-c", CopyText, Some(TERMINAL)),
            KeyBinding::new("ctrl-shift-v", PasteText, Some(TERMINAL)),
            KeyBinding::new("ctrl-v", PasteText, Some(DEVICE_CODE)),
            KeyBinding::new("f11", NoAction, Some(TERMINAL)),
            KeyBinding::new("f5", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl-r", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl-n", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl-f", NoAction, Some(TERMINAL)),
            KeyBinding::new("f3", NoAction, Some(TERMINAL)),
            KeyBinding::new("shift-f3", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl-+", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl-=", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl--", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl-0", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl-pagedown", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl-pageup", NoAction, Some(TERMINAL)),
            KeyBinding::new("f7", NoAction, Some(TERMINAL)),
            KeyBinding::new("shift-f7", NoAction, Some(TERMINAL)),
            KeyBinding::new("ctrl-down", EnterFolder, Some(FOLDERS)),
            KeyBinding::new("ctrl-up", LeaveFolder, Some(FOLDERS)),
        ],
    }
}
