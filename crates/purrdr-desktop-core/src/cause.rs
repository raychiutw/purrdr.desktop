use purrdr_relay_client::Error;

use crate::SshTrouble;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    Line(LineTrouble),
    HostTooOld,
    DifferentHost,
    HostBusy,
    Herdr(HerdrTrouble),
    Refused(Refusal),
    NotPaired(NotPaired),
    OutcomeUnknown,
    MessageExpired,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineTrouble {
    Lost,
    HostOffline,
    HostUnreachable,
    HostNotTrusted,
    RelayUnreachable,
    RelayBusy,
    TooManyDevices,
    Removed,
    NotInstalled,
    NotRunning,
    Ssh(SshTrouble),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HerdrTrouble {
    Missing,
    Stopped,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    ReadOnly,
    ChatChanged,
    NeedsAnswer,
    InvalidAnswer,
    NoConversation,
    NotOffered,
    NotNow,
    SourceUnavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NotPaired {
    NotALink,
    LinkNotAccepted,
    CodeNotAccepted,
    Denied,
    NoApprover,
    AddressNotListed,
}

impl From<Error> for Cause {
    fn from(error: Error) -> Self {
        match error {
            Error::ConnectionFailed => Self::Line(LineTrouble::Lost),
            Error::HostOffline => Self::Line(LineTrouble::HostOffline),
            Error::RelayUnreachable => Self::Line(LineTrouble::RelayUnreachable),
            Error::RelayBusy => Self::Line(LineTrouble::RelayBusy),
            Error::DeviceLimit => Self::Line(LineTrouble::TooManyDevices),
            Error::DeviceRevoked | Error::AccessRefused => Self::Line(LineTrouble::Removed),
            Error::HostNotInstalled => Self::Line(LineTrouble::NotInstalled),
            Error::HostNotRunning => Self::Line(LineTrouble::NotRunning),
            Error::SshNotInstalled => Self::Line(LineTrouble::Ssh(SshTrouble::NotInstalled)),
            Error::SshUnreachable => Self::Line(LineTrouble::Ssh(SshTrouble::Unreachable)),
            Error::SshPasswordRequired => {
                Self::Line(LineTrouble::Ssh(SshTrouble::PasswordRequired))
            }
            Error::SshKeyRefused => Self::Line(LineTrouble::Ssh(SshTrouble::KeyRefused)),
            Error::SshHostKeyUnknown => Self::Line(LineTrouble::Ssh(SshTrouble::HostKeyUnknown)),
            Error::SshHostKeyChanged => Self::Line(LineTrouble::Ssh(SshTrouble::HostKeyChanged)),
            Error::TailscaleSignInRequired => {
                Self::Line(LineTrouble::Ssh(SshTrouble::TailscaleSignInNeeded))
            }
            Error::TailscaleSignInTimedOut => {
                Self::Line(LineTrouble::Ssh(SshTrouble::TailscaleSignInTimedOut))
            }
            Error::TailscaleOffline => Self::Line(LineTrouble::Ssh(SshTrouble::TailscaleOffline)),
            Error::TailscaleNotAllowed => {
                Self::Line(LineTrouble::Ssh(SshTrouble::TailscaleNotAllowed))
            }
            Error::HostTooOld | Error::VersionUnsupported | Error::HostUpdateRequired => {
                Self::HostTooOld
            }
            Error::HostUnreachable => Self::Line(LineTrouble::HostUnreachable),
            Error::CertificateUntrusted => Self::Line(LineTrouble::HostNotTrusted),
            Error::HostMismatch | Error::CertificateChanged => Self::DifferentHost,
            Error::HostBusy => Self::HostBusy,
            Error::HerdrMissing => Self::Herdr(HerdrTrouble::Missing),
            Error::HerdrStopped => Self::Herdr(HerdrTrouble::Stopped),
            Error::HerdrFailed => Self::Herdr(HerdrTrouble::Failed),
            Error::ReadOnly => Self::Refused(Refusal::ReadOnly),
            Error::ChatChanged => Self::Refused(Refusal::ChatChanged),
            Error::NeedsAnswer => Self::Refused(Refusal::NeedsAnswer),
            Error::InvalidAnswer => Self::Refused(Refusal::InvalidAnswer),
            Error::ConversationUnavailable => Self::Refused(Refusal::NoConversation),
            Error::ActionUnsupported => Self::Refused(Refusal::NotOffered),
            Error::ActionRefused => Self::Refused(Refusal::NotNow),
            Error::SourceUnavailable => Self::Refused(Refusal::SourceUnavailable),
            Error::InvalidLink => Self::NotPaired(NotPaired::NotALink),
            Error::LinkExpired | Error::LinkRefused => Self::NotPaired(NotPaired::LinkNotAccepted),
            Error::PairingCodeRefused => Self::NotPaired(NotPaired::CodeNotAccepted),
            Error::Denied => Self::NotPaired(NotPaired::Denied),
            Error::NoApprover => Self::NotPaired(NotPaired::NoApprover),
            Error::AddressNotPublished => Self::NotPaired(NotPaired::AddressNotListed),
            Error::OutcomeUnknown => Self::OutcomeUnknown,
            Error::MessageExpired => Self::MessageExpired,
            _ => Self::Unknown,
        }
    }
}
