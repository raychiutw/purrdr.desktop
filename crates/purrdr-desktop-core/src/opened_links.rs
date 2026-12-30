use std::fmt;

use purrdr_relay_wire::device_link::parse_device_link;
use reqwest::Url;

use crate::connections::shown_address;
use crate::host_book::Hosts;
use crate::{ChatKey, Host, HostId, PairingLink, Typed};

const SCHEMES: [&str; 2] = ["purrdr", "purrdr-beta"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkNotice {
    NotUnderstood,
    ChatNotFound,
    HostNotAdded,
    PairingLinkExpired,
    AlreadyAddingAnother,
}

#[derive(Clone, PartialEq, Eq)]
pub struct LinkedHost {
    pub addresses: Vec<String>,
    pub code: String,
    pub may_use_relay: bool,
}

pub(crate) enum Destination {
    Pairing(PairingLink),
    Host(String),
    Chat { host: String, tab: String },
}

#[derive(Default)]
pub(crate) struct OpenedLinks {
    notice: Option<LinkNotice>,
    offered: Option<PairingLink>,
    awaited: Option<ChatKey>,
}

impl fmt::Debug for LinkedHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LinkedHost(..)")
    }
}

impl LinkedHost {
    pub(crate) fn of(link: &PairingLink) -> Self {
        let invitation = parse_device_link(link.as_str());
        let invitation = invitation.expect("PairingLink 已檢查過");
        let addresses = invitation.addresses.iter();
        Self {
            addresses: addresses
                .map(|address| shown_address(&address.address))
                .collect(),
            code: invitation.pairing_code,
            may_use_relay: invitation.relay.is_some(),
        }
    }
}

impl Destination {
    pub fn of(link: &Typed) -> Option<Self> {
        let url = Url::parse(link.text().trim()).ok()?;
        if !SCHEMES.contains(&url.scheme()) {
            return None;
        }
        match (url.host_str()?, url.path().trim_end_matches('/')) {
            ("pair", "") => PairingLink::found_in(link.text()).ok().map(Self::Pairing),
            ("settings", path) => {
                let host = path.strip_prefix("/host/")?;
                let is_an_id = !host.is_empty() && !host.contains('/');
                is_an_id.then(|| Self::Host(host.to_owned()))
            }
            ("chat", "") => Some(Self::Chat {
                host: value(&url, "host")?,
                tab: value(&url, "tab")?,
            }),
            _ => None,
        }
    }
}

fn value(url: &Url, name: &str) -> Option<String> {
    let mut values = url.query_pairs().filter(|(key, _)| key == name);
    let (_, value) = values.next()?;
    (!value.is_empty() && values.next().is_none()).then(|| value.into_owned())
}

pub(crate) fn host_called<'a>(id: &str, hosts: &'a [Host]) -> Option<&'a HostId> {
    let is_it = |host: &&Host| {
        let service = host.service.as_ref();
        host.id.as_str().eq_ignore_ascii_case(id)
            || service.is_some_and(|service| service.as_str().eq_ignore_ascii_case(id))
    };
    hosts.iter().find(is_it).map(|host| &host.id)
}

impl OpenedLinks {
    pub fn notice(&self) -> Option<LinkNotice> {
        self.notice
    }

    pub fn tell(&mut self, notice: LinkNotice) {
        self.notice = Some(notice);
        self.offered = None;
        self.awaited = None;
    }

    pub fn offer(&mut self, link: PairingLink) {
        self.tell(LinkNotice::AlreadyAddingAnother);
        self.offered = Some(link);
    }

    pub fn answered(&mut self, notice: LinkNotice) -> Option<PairingLink> {
        self.notice.take_if(|shown| *shown == notice)?;
        self.offered.take()
    }

    pub fn starts_over(&mut self) {
        *self = Self::default();
    }

    pub fn awaits(&mut self, chat: ChatKey) {
        self.awaited = Some(chat);
    }

    pub fn follow(&mut self, selected: Option<&ChatKey>, hosts: &Hosts) {
        let Some(chat) = self.awaited.as_ref() else {
            return;
        };
        if hosts.is_closed(chat) {
            self.tell(LinkNotice::ChatNotFound);
        } else if selected != Some(chat) || hosts.chat(chat).is_some() {
            self.awaited = None;
        }
    }
}
