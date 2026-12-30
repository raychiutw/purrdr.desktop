use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::{App, IntoElement, ParentElement as _, Role, Styled as _};
use purrdr_desktop_core::{Action, FileItem, FilesAct, FilesTrouble, HostId, Text};

use crate::app;
use crate::parts::{Words, labelled};
use crate::system::{System, habits, running};

pub fn act(host: &HostId, act: FilesAct, cx: &mut App) {
    app::apply_later(Action::OnFiles(host.clone(), act), cx);
}

pub fn on_this_system(on_mac: Text, off_mac: Text, cx: &App) -> Text {
    if habits(cx).mac_look { on_mac } else { off_mac }
}

pub fn show_in_folder(cx: &App) -> Text {
    match running(cx) {
        System::Mac => Text::ShowInFinder,
        System::Windows => Text::ShowInExplorer,
        System::Linux => Text::ShowInFileManager,
    }
}

pub fn why(trouble: FilesTrouble) -> Text {
    match trouble {
        FilesTrouble::Offline => Text::FileOffline,
        FilesTrouble::ReadOnly => Text::FileReadOnly,
        FilesTrouble::HostTooOld => Text::FileHostOld,
        FilesTrouble::HostBusy => Text::FileHostBusy,
        FilesTrouble::NotAllowed => Text::OutsideAllowedFolders,
        FilesTrouble::TurnedOff => Text::FilesTurnedOff,
        FilesTrouble::AccessDenied => Text::FileNoAccess,
        FilesTrouble::Gone => Text::FileGone,
        FilesTrouble::NotAFolder => Text::FileNotAFolder,
        FilesTrouble::NotAFile => Text::FileNotAFile,
        FilesTrouble::Exists => Text::NameTaken,
        FilesTrouble::InvalidName => Text::BadFileName,
        FilesTrouble::DifferentKind => Text::FileDifferentKind,
        FilesTrouble::HoldsProtected => Text::FileHoldsProtected,
        FilesTrouble::DiskFull => Text::FileDiskFull,
        FilesTrouble::InUse => Text::FileInUse,
        FilesTrouble::NotText => Text::FileNotText,
        FilesTrouble::TextTooLarge | FilesTrouble::HostTakesLess => Text::FileHostTakesLess,
        FilesTrouble::TooLarge => Text::FileTooLarge,
        FilesTrouble::Changed => Text::FileChangedMeanwhile,
        FilesTrouble::NotCounted => Text::FileNotCounted,
        FilesTrouble::Interrupted => Text::FileInterrupted,
        FilesTrouble::ThisComputer => Text::FileOnThisComputer,
        FilesTrouble::IsALink => Text::FileIsALink,
        FilesTrouble::Unsure => Text::FileUnsure,
        FilesTrouble::Failed => Text::FileFailed,
    }
}

pub fn size(bytes: u64) -> String {
    const KB: u64 = 1 << 10;
    const MB: u64 = 1 << 20;
    const GB: u64 = 1 << 30;
    let scaled = |unit: u64, name: &str| {
        let tenths = (u128::from(bytes) * 10 + u128::from(unit) / 2) / u128::from(unit);
        if tenths < 100 && !tenths.is_multiple_of(10) {
            format!("{}.{} {name}", tenths / 10, tenths % 10)
        } else {
            format!("{} {name}", (tenths + 5) / 10)
        }
    };
    match bytes {
        0..MB => format!("{} KB", bytes.div_ceil(KB)),
        MB..GB => scaled(MB, "MB"),
        _ => scaled(GB, "GB"),
    }
}

pub fn icon(name: &str, is_folder: bool) -> Icon {
    if is_folder {
        return Icon::new(IconName::Folder);
    }
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    let extension = extension.unwrap_or_default().to_ascii_lowercase();
    match extension.as_str() {
        "html" | "htm" => Icon::new(MoreIcons::Globe),
        "mov" | "mp4" | "webm" | "mkv" | "avi" => Icon::new(MoreIcons::FilePlay),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "svg" => Icon::new(MoreIcons::FileImage),
        _ => Icon::new(MoreIcons::File),
    }
}

pub fn icon_of(item: &FileItem) -> Icon {
    icon(&item.name, item.is_folder)
}

pub fn said(text: impl Into<String>, role: Role) -> impl IntoElement {
    let text: gpui_kit::SharedString = text.into().into();
    labelled(text.clone(), role, text.clone())
        .min_w_0()
        .child(text)
}

pub fn items(count: usize, words: &Words) -> String {
    match count {
        1 => words.get(Text::OneItem).to_owned(),
        count => words.counted(Text::ManyItems, count),
    }
}
