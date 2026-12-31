use purrdr_relay_client::Error;

use crate::Blocked;
use crate::cause::{Cause, Refusal};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FilesTrouble {
    Offline,
    ReadOnly,
    HostTooOld,
    HostBusy,
    NotAllowed,
    TurnedOff,
    AccessDenied,
    Gone,
    NotAFolder,
    NotAFile,
    Exists,
    InvalidName,
    DifferentKind,
    HoldsProtected,
    DiskFull,
    InUse,
    NotText,
    TextTooLarge { size: Option<u64> },
    HostTakesLess { size: Option<u64> },
    TooLarge { size: Option<u64> },
    Changed,
    NotCounted,
    Interrupted,
    ThisComputer,
    IsALink,
    Unsure,
    Failed,
}

impl FilesTrouble {
    pub(crate) fn of_a_new_name(error: Error) -> Self {
        match error {
            Error::InvalidFolder => Self::InvalidName,
            error => error.into(),
        }
    }
}

impl From<Error> for FilesTrouble {
    fn from(error: Error) -> Self {
        match error {
            Error::OutsideAllowedRoots | Error::FolderNotAllowed => Self::NotAllowed,
            Error::FileAccessDenied | Error::FolderUnreadable => Self::AccessDenied,
            Error::FileNotFound | Error::FolderNotFound | Error::InvalidFolder => Self::Gone,
            Error::NotAFolder => Self::NotAFolder,
            Error::NotAFile => Self::NotAFile,
            Error::FileExists => Self::Exists,
            Error::InvalidName => Self::InvalidName,
            Error::DifferentKind => Self::DifferentKind,
            Error::HoldsProtected => Self::HoldsProtected,
            Error::HostDiskFull => Self::DiskFull,
            Error::FileInUse => Self::InUse,
            Error::NotText => Self::NotText,
            Error::TextTooLarge { size } => Self::TextTooLarge { size },
            Error::FileTooLarge { size } => Self::HostTakesLess { size },
            Error::TransferTooLarge { size } => Self::TooLarge { size },
            Error::FileChanged => Self::Changed,
            Error::NotCounted => Self::NotCounted,
            Error::UploadFailed => Self::Interrupted,
            Error::LocalFile => Self::ThisComputer,
            error => Cause::from(error).into(),
        }
    }
}

impl From<Cause> for FilesTrouble {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::Line(_) | Cause::DifferentHost | Cause::NotPaired(_) => Self::Offline,
            Cause::HostTooOld => Self::HostTooOld,
            Cause::HostBusy => Self::HostBusy,
            Cause::Refused(Refusal::ReadOnly) => Self::ReadOnly,
            Cause::OutcomeUnknown => Self::Unsure,
            Cause::Herdr(_) | Cause::Refused(_) | Cause::MessageExpired | Cause::Unknown => {
                Self::Failed
            }
        }
    }
}

impl From<Blocked> for FilesTrouble {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::ReadOnly => Self::ReadOnly,
            Blocked::HostTooOld => Self::HostTooOld,
            Blocked::ChatClosed | Blocked::Herdr | Blocked::Offline => Self::Offline,
            Blocked::NotOffered | Blocked::Source(_) => Self::Failed,
        }
    }
}
