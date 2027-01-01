use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::host_versions::{NeedsUpdate, VersionGap};
use crate::{
    Blocked, ConnectionId, ConnectionKind, ConnectionMethod, Connections, HostIcon,
    HostNotifications, HostSetup, LinkProblem, LinkedHost, MethodTrouble, PresentedHostKey,
    SshTrouble,
};

const LONGEST_NAME: usize = 60;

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

impl HostStatus {
    pub(crate) fn is_trouble(self) -> bool {
        matches!(
            self,
            Self::Troubled(_) | Self::CredentialsUnreadable | Self::CredentialsMissing
        )
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reloading {
    JustBegan,
    TakesLong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotReloaded {
    pub read_at: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reload {
    number: u64,
    is_slow: bool,
}

impl Reload {
    pub fn new(number: u64) -> Self {
        Self {
            number,
            is_slow: false,
        }
    }

    pub fn takes_long(&mut self, number: u64) {
        self.is_slow |= self.number == number;
    }

    pub fn shown(self) -> Reloading {
        if self.is_slow {
            Reloading::TakesLong
        } else {
            Reloading::JustBegan
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostNotes {
    Changed { can_undo: bool },
    Undoing,
    NotUndone { can_undo: bool },
    MayBeUndone { can_undo: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host {
    pub id: HostId,
    pub name: String,
    pub icon: HostIcon,
    pub status: HostStatus,
    pub connections: Connections,
    pub service: Option<HostServiceId>,
    pub troubles: Vec<MethodTrouble>,
    pub notifications: HostNotifications,
    pub is_reached: bool,
    pub read_only: bool,
    pub last_connected: Option<Timestamp>,
    pub reloading: Option<Reloading>,
    pub not_reloaded: Option<NotReloaded>,
    pub tabs_blocked: Option<Blocked>,
    pub workspaces_blocked: Option<Blocked>,
    pub lets_devices_in: bool,
    pub service_is_too_old: bool,
    pub(crate) version_gaps: Vec<VersionGap>,
    pub reads_usage: bool,
    pub(crate) reads_usage_elsewhere: bool,
    pub asks_about_backup: bool,
    pub(crate) backup_declined: bool,
    pub(crate) told_service_news: Vec<String>,
    pub notes: Option<HostNotes>,
    pub(crate) notes_allowed: bool,
    pub(crate) instead: Option<ConnectionId>,
    pub(crate) chats_known: bool,
    pub(crate) other_chats_known: bool,
    pub(crate) herdr_trouble: Option<HostTrouble>,
    pub(crate) has_other_sources: bool,
    pub(crate) knows_other_tools: bool,
}

impl Host {
    pub fn blocks_new_relay(&self) -> Option<Blocked> {
        if !self.is_reached {
            return Some(Blocked::Offline);
        }
        self.read_only.then_some(Blocked::ReadOnly)
    }

    pub fn version_gap(&self, what: NeedsUpdate) -> Option<&VersionGap> {
        self.version_gaps.iter().find(|gap| gap.what == what)
    }

    pub(crate) fn new(id: HostId, name: String, connections: Connections) -> Self {
        Self {
            id,
            name,
            icon: HostIcon::default(),
            status: HostStatus::default(),
            connections,
            service: None,
            troubles: Vec::new(),
            notifications: HostNotifications::default(),
            is_reached: false,
            read_only: false,
            last_connected: None,
            reloading: None,
            not_reloaded: None,
            tabs_blocked: None,
            workspaces_blocked: None,
            lets_devices_in: true,
            service_is_too_old: false,
            version_gaps: Vec::new(),
            reads_usage: true,
            reads_usage_elsewhere: false,
            asks_about_backup: false,
            backup_declined: false,
            told_service_news: Vec::new(),
            notes: None,
            notes_allowed: false,
            instead: None,
            chats_known: false,
            other_chats_known: false,
            herdr_trouble: None,
            has_other_sources: false,
            knows_other_tools: false,
        }
    }

    pub fn herdr_status(&self) -> HostStatus {
        self.herdr_trouble.map_or(self.status, HostStatus::Troubled)
    }

    pub fn has_other_sources(&self) -> bool {
        self.has_other_sources
    }

    pub fn no_tool_works(&self) -> bool {
        let has_others = self.has_other_sources || self.knows_other_tools;
        has_others && self.herdr_trouble.is_some() && self.status.is_trouble()
    }

    pub(crate) fn relays(&self) -> impl Iterator<Item = &str> {
        self.connections.relays()
    }

    pub fn connects_through(&self, relay: &str) -> bool {
        self.is_reached && self.method_in_use().relay.as_deref() == Some(relay)
    }

    pub fn needs_relay(&self, relay: &str) -> bool {
        self.relays().any(|used| used == relay) && self.way_without(relay).is_none()
    }

    pub fn way_without(&self, relay: &str) -> Option<&ConnectionMethod> {
        self.connections.way_around(relay)
    }

    pub fn lost_its_service(&self) -> bool {
        self.status == HostStatus::Troubled(HostTrouble::NotInstalled)
            && self.connections.current().kind == ConnectionKind::Ssh
    }

    pub fn using_instead(&self) -> Option<&ConnectionMethod> {
        self.connections.get(self.instead.as_ref()?)
    }

    pub fn method_in_use(&self) -> &ConnectionMethod {
        self.using_instead()
            .unwrap_or_else(|| self.connections.current())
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
        let mut candidates = self.connections.candidates();
        self.status.is_trouble()
            && self.connections.tries_others()
            && self.instead.is_none()
            && self.connections.candidates().count() > 1
            && candidates.all(|method| {
                let trouble = self.trouble_of(&method.id);
                trouble.is_some_and(|trouble| !trouble.is_old)
            })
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
    JoinByLink(LinkedHost),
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
    SettingUp(HostSetup),
    Saving(AddingWay),
    Added(HostId),
    MethodAdded(HostId),
    AlreadyHere(HostId),
    Failed {
        way: AddingWay,
        failure: PairingFailure,
        left_on_host: bool,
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

pub fn is_host_name(typed: &str) -> bool {
    host_name(typed).is_some()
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
