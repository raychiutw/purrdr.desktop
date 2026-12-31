use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::{App, IntoElement, ParentElement as _, Role, Styled as _};
use purrdr_desktop_core::{
    Action, FileChange, FileItem, FileKind, FilesAct, FilesTrouble, HostId, Text, told_file_size,
};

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

pub fn why(trouble: FilesTrouble, words: &Words) -> String {
    let (text, size) = match trouble {
        FilesTrouble::TextTooLarge { size: Some(size) }
        | FilesTrouble::HostTakesLess { size: Some(size) } => (Text::FileHostTakesLessThan, size),
        FilesTrouble::TooLarge { size: Some(size) } => (Text::FileTooLargeAt, size),
        trouble => return words.get(briefly(trouble)).to_owned(),
    };
    words.get(text).replace("{size}", &told_file_size(size))
}

fn briefly(trouble: FilesTrouble) -> Text {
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
        FilesTrouble::TextTooLarge { .. } | FilesTrouble::HostTakesLess { .. } => {
            Text::FileHostTakesLess
        }
        FilesTrouble::TooLarge { .. } => Text::FileTooLarge,
        FilesTrouble::Changed => Text::FileChangedMeanwhile,
        FilesTrouble::NotCounted => Text::FileNotCounted,
        FilesTrouble::Interrupted => Text::FileInterrupted,
        FilesTrouble::ThisComputer => Text::FileOnThisComputer,
        FilesTrouble::IsALink => Text::FileIsALink,
        FilesTrouble::Unsure => Text::FileUnsure,
        FilesTrouble::Failed => Text::FileFailed,
    }
}

pub fn done(change: FileChange) -> Text {
    match change {
        FileChange::CreateFolder => Text::DoneCreating,
        FileChange::Rename => Text::DoneRenaming,
        FileChange::Move => Text::DoneMoving,
        FileChange::Copy => Text::DoneCopying,
        FileChange::Delete => Text::DoneDeleting,
        FileChange::Upload => Text::DoneUploading,
        FileChange::Download => Text::DoneDownloading,
    }
}

pub fn icon(name: &str, is_folder: bool) -> Icon {
    if is_folder {
        return Icon::new(IconName::Folder);
    }
    match FileKind::of(name) {
        FileKind::WebPage => Icon::new(MoreIcons::Globe),
        FileKind::Video => Icon::new(MoreIcons::FilePlay),
        FileKind::Picture | FileKind::UndrawablePicture => Icon::new(MoreIcons::FileImage),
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
