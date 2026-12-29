use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    Blocked, ConnectionId, ConnectionKind, ConnectionMethod, Connections, HostNotifications,
    LinkProblem, MethodTrouble, PresentedHostKey, SshTrouble,
};

const LONGEST_NAME: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HostId(String);

impl HostId {
    pub(crate) fn new() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }

    pub(crate) fn known(id: &str) -> Self {
        Self(id.to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HostServiceId(String);

impl HostServiceId {
    pub(crate) fn new(id: String) -> Self {
        Self(id)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HostStatus {
    #[default]
    Connecting,
    Connected,
    Reconnecting,
    Troubled(HostTrouble),
    CredentialsUnreadable,
    CredentialsMissing,
    Removing,
    NotRemoved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostTrouble {
    Offline,
    Unreachable,
    NotTrusted,
    RelayUnreachable,
    RelayBusy,
    TooManyDevices,
    Busy,
    NotInstalled,
    NotRunning,
    Ssh(SshTrouble),
    Removed,
    TooOld,
    DifferentHost,
    IdentityChanged,
    HerdrMissing,
    HerdrStopped,
    HerdrFailed,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host {
    pub id: HostId,
    pub name: String,
    pub status: HostStatus,
    pub connections: Connections,
    pub service: Option<HostServiceId>,
    pub troubles: Vec<MethodTrouble>,
    pub notifications: HostNotifications,
    pub tabs_blocked: Option<Blocked>,
    pub(crate) instead: Option<ConnectionId>,
    pub(crate) chats_known: bool,
}

impl Host {
    pub(crate) fn new(id: HostId, name: String, connections: Connections) -> Self {
        Self {
            id,
            name,
            status: HostStatus::default(),
            connections,
            service: None,
            troubles: Vec::new(),
            notifications: HostNotifications::default(),
            tabs_blocked: None,
            instead: None,
            chats_known: false,
        }
    }

    pub fn using_instead(&self) -> Option<&ConnectionMethod> {
        self.connections.get(self.instead.as_ref()?)
    }

    pub fn trouble_of(&self, method: &ConnectionId) -> Option<&MethodTrouble> {
        let mut troubles = self.troubles.iter();
        troubles.find(|trouble| trouble.method == *method)
    }

    pub(crate) fn was_removed_through(&self, method: &ConnectionId) -> bool {
        let is_in_use =
            !self.connections.tries_others() && self.connections.current().id == *method;
        let known = self.trouble_of(method).map(|trouble| trouble.why);
        let why = known.or(is_in_use.then_some(self.status));
        why == Some(HostStatus::Troubled(HostTrouble::Removed))
    }

    pub fn nothing_works(&self) -> bool {
        let is_troubled = matches!(
            self.status,
            HostStatus::Troubled(_)
                | HostStatus::CredentialsMissing
                | HostStatus::CredentialsUnreadable
        );
        let mut candidates = self.connections.candidates();
        is_troubled
            && self.connections.tries_others()
            && self.instead.is_none()
            && self.connections.candidates().count() > 1
            && candidates.all(|method| self.trouble_of(&method.id).is_some())
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct VerificationCode(String);

impl VerificationCode {
    pub(crate) fn new(digits: String) -> Self {
        Self(digits)
    }

    pub fn digits(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for VerificationCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("VerificationCode(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddingWay {
    Link,
    Address,
    Ssh,
    ThisComputer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddingHost {
    PasteLink {
        problem: Option<LinkProblem>,
    },
    EnterAddress {
        not_an_address: bool,
    },
    EnterSshDestination {
        not_a_destination: bool,
    },
    Connecting(AddingWay),
    ConfirmHostKey(PresentedHostKey),
    ConfirmFingerprint {
        address: String,
        fingerprint: String,
    },
    RelayOffered {
        reason: PairingFailure,
    },
    WaitingForApproval(VerificationCode),
    SameHost {
        host: HostId,
        kind: ConnectionKind,
    },
    Saving(AddingWay),
    Added(HostId),
    MethodAdded(HostId),
    AlreadyHere(HostId),
    Failed {
        way: AddingWay,
        failure: PairingFailure,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairingFailure {
    LinkNotAccepted,
    CodeNotAccepted,
    Denied,
    NoApprover,
    DifferentHost,
    StoppedHalfway,
    HostTooOld,
    HostOffline,
    HostNotRunning,
    HostNotInstalled,
    HostUnreachable,
    HostNotTrusted,
    AddressNotListed,
    RelayUnreachable,
    RelayBusy,
    TooManyDevices,
    HostBusy,
    Ssh(SshTrouble),
    NoSecureStorage,
    NotSaved { left_on_host: bool },
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOnHost {
    pub name: Option<String>,
}

pub(crate) fn host_name(name: &str) -> Option<String> {
    let name: String = name
        .split(|character: char| character.is_whitespace() || character.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(LONGEST_NAME)
        .collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_owned())
}
