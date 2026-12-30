use std::fmt;

use purrdr_relay_client::{self as relay, SshDestination};
use purrdr_relay_wire::https_pairing::canonical_address;
use serde::{Deserialize, Serialize};

use crate::ssh::destination_in;
use crate::{HostId, Language, Text};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ConnectionId(String);

impl ConnectionId {
    fn first_of(host: &HostId) -> Self {
        Self(host.as_str().to_owned())
    }

    fn new() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionKind {
    ThisComputer,
    Https,
    Ssh,
    Relay,
}

impl ConnectionKind {
    pub fn name(self, language: Language) -> &'static str {
        match self {
            Self::ThisComputer => Text::ThisComputer.in_language(language),
            Self::Https => "HTTPS",
            Self::Ssh => "SSH",
            Self::Relay => Text::RelayMethod.in_language(language),
        }
    }
}

impl From<relay::ConnectionMethod> for ConnectionKind {
    fn from(method: relay::ConnectionMethod) -> Self {
        match method {
            relay::ConnectionMethod::ThisComputer => Self::ThisComputer,
            relay::ConnectionMethod::Https => Self::Https,
            relay::ConnectionMethod::Ssh => Self::Ssh,
            relay::ConnectionMethod::Relay => Self::Relay,
            _ => unreachable!("連線套件的連線方式都要列在這裡"),
        }
    }
}

const SCHEME: &str = "https://";

pub(crate) fn shown_address(address: &str) -> String {
    let address = address.to_ascii_lowercase();
    let address = address.strip_prefix(SCHEME).unwrap_or(&address);
    let address = address.strip_suffix('/').unwrap_or(address);
    address.strip_suffix(":443").unwrap_or(address).to_owned()
}

pub(crate) fn whole_address(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let address = match typed.contains("://") {
        true => typed.to_owned(),
        false => format!("{SCHEME}{typed}"),
    };
    canonical_address(&address).map(|_| address)
}

pub(crate) fn address_of(credentials: &relay::Credentials) -> Option<String> {
    let over_ssh = credentials.ssh_destination().map(ToString::to_string);
    over_ssh.or_else(|| credentials.address().map(shown_address))
}

pub(crate) fn is_same_address(one: Option<&str>, another: Option<&str>) -> bool {
    let whole = |address: &str| canonical_address(&format!("{SCHEME}{}", shown_address(address)));
    one.map(whole) == another.map(whole)
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionMethod {
    pub id: ConnectionId,
    pub kind: ConnectionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(skip)]
    pub relay: Option<String>,
    #[serde(skip)]
    pub removal: Option<Removal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    UnderWay,
    Failed,
}

impl fmt::Debug for ConnectionMethod {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConnectionMethod")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("address", &self.address)
            .field("removal", &self.removal)
            .finish_non_exhaustive()
    }
}

impl ConnectionMethod {
    pub(crate) fn first_of(host: &HostId, kind: ConnectionKind, address: Option<String>) -> Self {
        Self::called(ConnectionId::first_of(host), kind, address)
    }

    pub(crate) fn another(kind: ConnectionKind, address: Option<String>) -> Self {
        Self::called(ConnectionId::new(), kind, address)
    }

    pub(crate) fn through(self, relay: String) -> Self {
        Self {
            relay: Some(relay),
            ..self
        }
    }

    fn called(id: ConnectionId, kind: ConnectionKind, address: Option<String>) -> Self {
        Self {
            id,
            kind,
            address,
            relay: None,
            removal: None,
        }
    }

    pub(crate) fn ssh_destination(&self) -> Option<SshDestination> {
        let address = self.address.as_deref()?;
        let destination = (self.kind == ConnectionKind::Ssh).then(|| destination_in(address));
        destination.flatten()
    }

    pub fn may_be_edited(&self) -> bool {
        matches!(self.kind, ConnectionKind::Https | ConnectionKind::Ssh)
    }

    pub(crate) fn leads_to(&self, kind: ConnectionKind, address: Option<&str>) -> bool {
        let kept = self.address.as_deref();
        self.kind == kind
            && match kind {
                ConnectionKind::Ssh => kept == address,
                _ => is_same_address(kept, address),
            }
    }

    fn is_leaving(&self) -> bool {
        self.removal == Some(Removal::UnderWay)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Connections {
    #[serde(rename = "connections")]
    methods: Vec<ConnectionMethod>,
    #[serde(rename = "current_connection")]
    current: ConnectionId,
    #[serde(rename = "backup", skip_serializing_if = "is_off")]
    tries_others: bool,
    #[serde(rename = "backup_over_relay", skip_serializing_if = "is_off")]
    tries_relay: bool,
}

fn is_off(choice: &bool) -> bool {
    !choice
}

impl Connections {
    pub(crate) fn only(method: ConnectionMethod) -> Self {
        Self {
            current: method.id.clone(),
            methods: vec![method],
            tries_others: false,
            tries_relay: false,
        }
    }

    pub(crate) fn add(&mut self, method: ConnectionMethod) {
        self.methods.push(method);
    }

    pub(crate) fn restored(
        saved: Vec<ConnectionMethod>,
        current: Option<ConnectionId>,
    ) -> Option<(Self, bool)> {
        let mut is_whole = true;
        let mut methods: Vec<ConnectionMethod> = Vec::new();
        for method in saved {
            if methods.iter().any(|kept| kept.id == method.id) {
                is_whole = false;
            } else {
                methods.push(method);
            }
        }
        let first = methods.first()?.id.clone();
        let current = current.filter(|id| methods.iter().any(|method| method.id == *id));
        is_whole &= current.is_some();
        let current = current.unwrap_or(first);
        let restored = Self {
            methods,
            current,
            tries_others: false,
            tries_relay: false,
        };
        Some((restored, is_whole))
    }

    pub fn over_ssh(&self) -> Option<&ConnectionMethod> {
        let mut methods = self.methods.iter();
        methods.find(|method| method.kind == ConnectionKind::Ssh && !method.is_leaving())
    }

    pub fn has_others(&self) -> bool {
        self.methods.len() > 1
    }

    pub fn has_relay(&self) -> bool {
        let mut methods = self.methods.iter();
        methods.any(|method| method.kind == ConnectionKind::Relay)
    }

    pub fn tries_others(&self) -> bool {
        self.tries_others && self.has_others()
    }

    pub fn tries_relay(&self) -> bool {
        self.tries_relay && self.has_relay()
    }

    pub(crate) fn try_others(&mut self, tries: bool) -> bool {
        std::mem::replace(&mut self.tries_others, tries) != tries
    }

    pub(crate) fn try_relay(&mut self, tries: bool) -> bool {
        std::mem::replace(&mut self.tries_relay, tries) != tries
    }

    pub(crate) fn candidates(&self) -> impl Iterator<Item = &ConnectionMethod> {
        let others = self.methods.iter().filter(|method| {
            method.id != self.current
                && method.removal.is_none()
                && (method.kind != ConnectionKind::Relay || self.tries_relay)
        });
        std::iter::once(self.current()).chain(others)
    }

    pub fn all(&self) -> &[ConnectionMethod] {
        &self.methods
    }

    pub fn current(&self) -> &ConnectionMethod {
        self.get(&self.current).unwrap_or(&self.methods[0])
    }

    pub(crate) fn remove_all(&mut self) -> Vec<ConnectionId> {
        let staying = self
            .methods
            .iter_mut()
            .filter(|method| !method.is_leaving());
        staying
            .map(|method| {
                method.removal = Some(Removal::UnderWay);
                method.id.clone()
            })
            .collect()
    }

    pub(crate) fn remove(&mut self, id: &ConnectionId) -> bool {
        let Some(method) = self.staying(id) else {
            return false;
        };
        method.removal = Some(Removal::UnderWay);
        if self.current == *id
            && let Some(next) = self.next_without(id)
        {
            self.current = next.id.clone();
        }
        true
    }

    pub(crate) fn keep(&mut self, id: &ConnectionId) -> bool {
        let method = self.staying(id);
        let kept = method.map(|method| {
            method.removal = None;
            method.relay = None;
        });
        kept.is_some()
    }

    pub(crate) fn to_save(&self) -> Self {
        let mut saved = self.clone();
        for method in &mut saved.methods {
            method.relay = None;
        }
        saved
    }

    pub(crate) fn leads_through(&mut self, id: &ConnectionId, relay: String) {
        if let Some(method) = self.staying(id) {
            method.relay = Some(relay);
        }
    }

    pub(crate) fn sharing_a_device(&self) -> &[ConnectionMethod] {
        let has_direct = |method: &ConnectionMethod| method.kind != ConnectionKind::Relay;
        match self.has_relay() && self.methods.iter().any(has_direct) {
            true => &self.methods,
            false => &[],
        }
    }

    pub(crate) fn relays(&self) -> impl Iterator<Item = &str> {
        let staying = self.methods.iter().filter(|method| !method.is_leaving());
        staying.filter_map(|method| method.relay.as_deref())
    }

    pub(crate) fn way_around(&self, relay: &str) -> Option<&ConnectionMethod> {
        let mut usable = self.methods.iter().filter(|kept| kept.removal.is_none());
        usable.find(|method| method.relay.as_deref() != Some(relay))
    }

    pub(crate) fn change_address(&mut self, id: &ConnectionId, address: String) -> bool {
        let method = self.staying(id);
        let method = method.map(|method| method.address = Some(address));
        method.is_some()
    }

    pub(crate) fn choose(&mut self, id: &ConnectionId) -> bool {
        let chosen = self.get(id).filter(|method| method.removal.is_none());
        let changes = chosen.is_some() && self.current().id != *id;
        if changes {
            self.current = id.clone();
        }
        changes
    }

    pub(crate) fn put(&mut self, id: &ConnectionId, place: usize) -> bool {
        let Some(from) = self.methods.iter().position(|method| method.id == *id) else {
            return false;
        };
        let place = place.min(self.methods.len() - 1);
        let method = self.methods.remove(from);
        self.methods.insert(place, method);
        place != from
    }

    pub(crate) fn switch_to(&mut self, id: &ConnectionId) {
        if self.get(id).is_some() {
            self.current = id.clone();
        }
    }

    pub fn next_without(&self, id: &ConnectionId) -> Option<&ConnectionMethod> {
        let mut usable = self.methods.iter().filter(|kept| kept.removal.is_none());
        usable.find(|method| method.id != *id)
    }

    pub fn is_last(&self, id: &ConnectionId) -> bool {
        let mut usable = self.methods.iter().filter(|kept| kept.removal.is_none());
        self.get(id).is_some_and(|method| !method.is_leaving())
            && usable.all(|method| method.id == *id)
    }

    fn staying(&mut self, id: &ConnectionId) -> Option<&mut ConnectionMethod> {
        let mut methods = self.methods.iter_mut();
        methods.find(|method| method.id == *id && !method.is_leaving())
    }

    pub(crate) fn is_removing(&self) -> bool {
        self.methods.iter().any(ConnectionMethod::is_leaving)
    }

    pub(crate) fn not_erased(&mut self, id: &ConnectionId) {
        if let Some(method) = self.methods.iter_mut().find(|method| method.id == *id) {
            method.removal = Some(Removal::Failed);
        }
    }

    pub(crate) fn erased(&mut self, id: &ConnectionId) -> Left {
        if self.methods.iter().all(|method| method.id == *id) {
            return Left::Nothing;
        }
        self.methods.retain(|method| method.id != *id);
        self.tries_others &= self.has_others();
        self.tries_relay &= self.has_relay();
        if self.current == *id {
            self.current = self.methods[0].id.clone();
        }
        Left::Others
    }

    pub(crate) fn get(&self, id: &ConnectionId) -> Option<&ConnectionMethod> {
        self.methods.iter().find(|method| method.id == *id)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Left {
    Others,
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct SignInKey {
    pub host: HostId,
    pub connection: ConnectionId,
}

impl SignInKey {
    pub fn of(host: &HostId, method: &ConnectionMethod) -> Self {
        Self {
            host: host.clone(),
            connection: method.id.clone(),
        }
    }

    pub fn secret_name(&self) -> String {
        let (host, connection) = (self.host.as_str(), self.connection.as_str());
        if connection == host {
            host.to_owned()
        } else {
            format!("{host}:{connection}")
        }
    }
}
