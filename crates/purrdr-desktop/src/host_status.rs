use purrdr_desktop_core::{ConnectionKind, Host, HostStatus, HostTrouble, Text};

use crate::add_ssh;
use crate::parts::Words;

pub struct Told {
    pub hint: Option<Text>,
    pub help: Text,
    pub troubled: bool,
    pub can_retry: bool,
}

pub fn told(host: &Host) -> Told {
    let told = told_about(host.status);
    if !host.connections.has_others() {
        return told;
    }
    Told {
        help: about_method(host.status),
        ..told
    }
}

pub fn about_method(status: HostStatus) -> Text {
    match status {
        HostStatus::Troubled(HostTrouble::DifferentHost | HostTrouble::IdentityChanged) => {
            Text::MethodLeadsElsewhere
        }
        HostStatus::Troubled(HostTrouble::Removed) | HostStatus::CredentialsMissing => {
            Text::MethodNotSignedIn
        }
        status => told_about(status).help,
    }
}

pub fn told_about(status: HostStatus) -> Told {
    let fine = |help| Told {
        hint: None,
        help,
        troubled: false,
        can_retry: false,
    };
    let troubled = |hint, help, can_retry| Told {
        hint: Some(hint),
        help,
        troubled: true,
        can_retry,
    };
    match status {
        HostStatus::Connecting => fine(Text::Connecting),
        HostStatus::Connected => fine(Text::Connected),
        HostStatus::Removing => fine(Text::RemovingHost),
        HostStatus::Reconnecting => Told {
            hint: Some(Text::NameReconnecting),
            ..fine(Text::Reconnecting)
        },
        HostStatus::NotRemoved => Told {
            troubled: true,
            ..fine(Text::HostNotRemoved)
        },
        HostStatus::CredentialsUnreadable => {
            troubled(Text::NameNotSignedIn, Text::CredentialsUnreadable, true)
        }
        HostStatus::CredentialsMissing => {
            troubled(Text::NameNotSignedIn, Text::CredentialsMissing, false)
        }
        HostStatus::Troubled(trouble) => {
            let (hint, help) = explain(trouble);
            troubled(hint, help, true)
        }
    }
}

pub fn help(host: &Host) -> Text {
    let used = host.using_instead();
    let used = used.unwrap_or_else(|| host.connections.current());
    match (host.status, used.kind) {
        (HostStatus::Connected, ConnectionKind::Relay) => Text::ConnectedThroughRelay,
        (HostStatus::Connected, ConnectionKind::Https) => Text::ConnectedOverHttps,
        (HostStatus::Connected, ConnectionKind::Ssh) => Text::ConnectedOverSsh,
        (HostStatus::Connected, ConnectionKind::ThisComputer) => Text::ConnectedHere,
        _ => told(host).help,
    }
}

pub fn method(kind: ConnectionKind, words: &Words) -> &'static str {
    match kind {
        ConnectionKind::ThisComputer => words.get(Text::ThisComputer),
        ConnectionKind::Https => "HTTPS",
        ConnectionKind::Ssh => "SSH",
        ConnectionKind::Relay => words.get(Text::RelayMethod),
    }
}

fn explain(trouble: HostTrouble) -> (Text, Text) {
    use HostTrouble::*;
    match trouble {
        Offline => (Text::NameOffline, Text::OfflineHelp),
        Unreachable => (Text::NameUnreachable, Text::UnreachableHelp),
        NotTrusted => (Text::NameUnreachable, Text::NotTrustedHelp),
        RelayUnreachable => (Text::NameUnreachable, Text::RelayUnreachableHelp),
        RelayBusy => (Text::NameUnreachable, Text::RelayBusyHelp),
        TooManyDevices => (Text::NameUnreachable, Text::TooManyDevicesHelp),
        Busy => (Text::NameUnreachable, Text::HostBusyHelp),
        NotInstalled => (Text::NameUnreachable, Text::NotInstalledHelp),
        NotRunning => (Text::NameUnreachable, Text::NotRunningHelp),
        Ssh(trouble) => add_ssh::help(trouble),
        Removed => (Text::NameNotSignedIn, Text::RemovedHelp),
        TooOld => (Text::NameNeedsUpdate, Text::TooOldHelp),
        DifferentHost => (Text::NameUnreachable, Text::DifferentHostHelp),
        IdentityChanged => (Text::NameUnreachable, Text::IdentityChangedHelp),
        HerdrMissing => (Text::NameNeedsHerdr, Text::HerdrMissingHelp),
        HerdrStopped => (Text::NameHerdrStopped, Text::HerdrStoppedHelp),
        HerdrFailed => (Text::NameHerdrFailed, Text::HerdrFailedHelp),
        Unknown => (Text::NameUnreachable, Text::UnknownTroubleHelp),
    }
}
