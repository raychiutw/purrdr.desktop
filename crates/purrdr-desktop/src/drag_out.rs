use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Stateful};
use purrdr_desktop_core::{FileItem, FilesWindow};

#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
pub fn from_row(
    row: Stateful<Div>,
    item: &FileItem,
    shown: &FilesWindow,
    cx: &App,
) -> Stateful<Div> {
    if crate::system::running(cx) == crate::system::System::Mac && shown.is_reached {
        mac::from_row(row, item, shown)
    } else {
        row
    }
}

#[cfg(not(target_os = "macos"))]
pub fn from_row(row: Stateful<Div>, _: &FileItem, _: &FilesWindow, _: &App) -> Stateful<Div> {
    row
}
