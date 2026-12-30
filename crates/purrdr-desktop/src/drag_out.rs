use gpui_kit::App;
use gpui_kit::prelude::*;
use purrdr_desktop_core::{FileItem, FilesWindow};

#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
pub fn from_row<E: StatefulInteractiveElement>(
    row: E,
    item: &FileItem,
    shown: &FilesWindow,
    cx: &App,
) -> E {
    if crate::system::running(cx) == crate::system::System::Mac && shown.is_reached {
        mac::from_row(row, item, shown)
    } else {
        row
    }
}

#[cfg(not(target_os = "macos"))]
pub fn from_row<E: StatefulInteractiveElement>(
    row: E,
    _: &FileItem,
    _: &FilesWindow,
    _: &App,
) -> E {
    row
}
