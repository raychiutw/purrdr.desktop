use gpui_kit::component::input::{MoveEnd, SelectAll};
use gpui_kit::{Action, App, KeyBinding, NoAction, actions};
use purrdr_desktop_core::Step;

use crate::changes_view::CONTEXT as CHANGED_FILES;
use crate::chat_panel_view::{EDGE as PANEL_EDGE, OVER as PANEL_OVER};
use crate::commands::{
    BiggerTerminalText, COMMANDS, CopyFilePath, DefaultTerminalText, DeleteFiles, DownloadFiles,
    GoBack, GoForward, GoUp, OpenFile, OpenFirstFiles, QuickLookSelected, RenameFile, SaveText,
    SaveTextAs, SearchFiles, SmallerTerminalText,
};
use crate::connections_page::ROW;
use crate::diff_view::CONTEXT as DIFF;
use crate::file_card::{BUTTONS as FILE_BUTTONS, CONTEXT as FILE};
use crate::files_window::{CONTEXT as FILES, WINDOW as FILES_WINDOW};
use crate::find_bar::CONTEXT as FIND;
use crate::folder_view::CONTEXT as FOLDERS;
use crate::layout_view::{CONTEXT as LAYOUT, PAGE as LAYOUT_PAGE};
use crate::new_device_view::CONTEXT as DEVICE_CODE;
use crate::page_view::CONTEXT as PAGE;
use crate::picture_viewer::CONTEXT as PICTURE;
use crate::session_view::CONTEXT as SESSIONS;
use crate::system::{System, running};
use crate::terminal_view::CONTEXT as TERMINAL;
use crate::text_editor_view::CONTEXT as EDITOR;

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
        FindAfter,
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
        LookWithKey,
        LeavePage,
        LineDown,
        LineUp,
        MoveDown,
        MoveUp,
        NarrowPanel,
        NarrowestPanel,
        NewLine,
        NextField,
        NextPicture,
        OpenChat,
        OpenPane,
        OpenWithKey,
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
        RenameWithKey,
        PreviousPicture,
        QuickLookFile,
        ResumeSession,
        SessionDown,
        SessionUp,
        WidenPanel,
        WidestPanel,
        ZoomPictureIn,
        ZoomPictureOut,
        ShowFile,
    ]
);

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = purrdr, no_json)]
pub struct MoveInFiles {
    pub step: Step,
    pub extends: bool,
    pub to_edge: bool,
}

const COMPOSER: &str = "Composer > Input";
const FIND_FIELD: &str = "FindBar > Input";
const COMPOSING: &str = "((Composer || FindBar) && composing) > Input";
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
        .chain(files_keys(system))
        .chain(moves_in_files())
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
            KeyBinding::new("enter", FindAfter, Some(FIND_FIELD)),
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
            KeyBinding::new("left", WidenPanel, Some(PANEL_EDGE)),
            KeyBinding::new("right", NarrowPanel, Some(PANEL_EDGE)),
            KeyBinding::new("home", NarrowestPanel, Some(PANEL_EDGE)),
            KeyBinding::new("end", WidestPanel, Some(PANEL_EDGE)),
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
        .chain(INPUT_METHOD_KEYS.map(|key| KeyBinding::new(key, KeepComposing, Some(COMPOSING))))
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

fn moves_in_files() -> impl Iterator<Item = KeyBinding> {
    let keys = [
        ("up", "shift-up", Step::Previous, false),
        ("down", "shift-down", Step::Next, false),
        ("home", "shift-home", Step::Previous, true),
        ("end", "shift-end", Step::Next, true),
    ];
    keys.into_iter()
        .flat_map(|(plain, with_shift, step, to_edge)| {
            [(plain, false), (with_shift, true)].map(|(key, extends)| {
                let moves = MoveInFiles {
                    step,
                    extends,
                    to_edge,
                };
                KeyBinding::new(key, moves, Some(FILES))
            })
        })
}

fn files_keys(system: System) -> Vec<KeyBinding> {
    match system {
        System::Mac => vec![
            KeyBinding::new("shift-cmd-o", OpenFirstFiles, None),
            KeyBinding::new("enter", RenameWithKey, Some(FILES)),
            KeyBinding::new("space", LookWithKey, Some(FILES)),
            KeyBinding::new("cmd-down", OpenWithKey, Some(FILES)),
            KeyBinding::new("cmd-up", GoUp, Some(FILES)),
            KeyBinding::new("cmd-backspace", DeleteFiles, Some(FILES)),
            KeyBinding::new("cmd-a", SelectAll, Some(FILES)),
            KeyBinding::new("cmd-o", OpenFile, Some(FILES_WINDOW)),
            KeyBinding::new("cmd-y", QuickLookSelected, Some(FILES_WINDOW)),
            KeyBinding::new("cmd-[", GoBack, Some(FILES_WINDOW)),
            KeyBinding::new("cmd-]", GoForward, Some(FILES_WINDOW)),
            KeyBinding::new("alt-cmd-s", DownloadFiles, Some(FILES_WINDOW)),
            KeyBinding::new("alt-cmd-c", CopyFilePath, Some(FILES_WINDOW)),
            KeyBinding::new("cmd-f", SearchFiles, Some(FILES_WINDOW)),
            KeyBinding::new("cmd-s", SaveText, Some(EDITOR)),
            KeyBinding::new("shift-cmd-s", SaveTextAs, Some(EDITOR)),
            KeyBinding::new("cmd-=", BiggerTerminalText, Some(TERMINAL)),
            KeyBinding::new("cmd-+", BiggerTerminalText, Some(TERMINAL)),
            KeyBinding::new("cmd--", SmallerTerminalText, Some(TERMINAL)),
            KeyBinding::new("cmd-0", DefaultTerminalText, Some(TERMINAL)),
        ],
        System::Windows | System::Linux => vec![
            KeyBinding::new("ctrl-shift-o", OpenFirstFiles, None),
            KeyBinding::new("enter", OpenFile, Some(FILES)),
            KeyBinding::new("space", QuickLookSelected, Some(FILES)),
            KeyBinding::new("delete", DeleteFiles, Some(FILES)),
            KeyBinding::new("f2", RenameFile, Some(FILES)),
            KeyBinding::new("ctrl-a", SelectAll, Some(FILES)),
            KeyBinding::new("ctrl-shift-c", CopyFilePath, Some(FILES)),
            KeyBinding::new("alt-left", GoBack, Some(FILES_WINDOW)),
            KeyBinding::new("alt-right", GoForward, Some(FILES_WINDOW)),
            KeyBinding::new("alt-up", GoUp, Some(FILES_WINDOW)),
            KeyBinding::new("ctrl-s", DownloadFiles, Some(FILES_WINDOW)),
            KeyBinding::new("ctrl-f", SearchFiles, Some(FILES_WINDOW)),
            KeyBinding::new("ctrl-s", SaveText, Some(EDITOR)),
            KeyBinding::new("ctrl-shift-s", SaveTextAs, Some(EDITOR)),
            KeyBinding::new("ctrl-shift-=", BiggerTerminalText, Some(TERMINAL)),
            KeyBinding::new("ctrl-shift-+", BiggerTerminalText, Some(TERMINAL)),
            KeyBinding::new("ctrl-+", BiggerTerminalText, Some(TERMINAL)),
            KeyBinding::new("ctrl-shift--", SmallerTerminalText, Some(TERMINAL)),
            KeyBinding::new("ctrl-shift-_", SmallerTerminalText, Some(TERMINAL)),
            KeyBinding::new("ctrl-_", SmallerTerminalText, Some(TERMINAL)),
            KeyBinding::new("ctrl-shift-0", DefaultTerminalText, Some(TERMINAL)),
            KeyBinding::new("ctrl-shift-)", DefaultTerminalText, Some(TERMINAL)),
            KeyBinding::new("ctrl-)", DefaultTerminalText, Some(TERMINAL)),
        ],
    }
}
