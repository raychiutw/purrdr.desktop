use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::ConnectionKind;
use crate::ssh::parts_of;

const TAILSCALE_IPV6: [u16; 3] = [0xfd7a, 0x115c, 0xa1e0];
const NEARBY_NAMES: [&str; 6] = [
    ".local",
    ".lan",
    ".home",
    ".home.arpa",
    ".internal",
    ".corp",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConnectionReach {
    SameNetwork,
    Tailscale,
    Anywhere,
}

impl ConnectionReach {
    pub fn of(kind: ConnectionKind, address: &str) -> Option<Self> {
        let host = match kind {
            ConnectionKind::Https => host_of_address(address),
            ConnectionKind::Ssh => parts_of(address).1,
            ConnectionKind::ThisComputer | ConnectionKind::Relay => return None,
        };
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        match host.parse() {
            Ok(IpAddr::V4(ip)) => Some(Self::of_ipv4(ip)),
            Ok(IpAddr::V6(ip)) => Self::of_ipv6(ip),
            Err(_) => Self::of_name(&host),
        }
    }

    fn of_ipv4(ip: Ipv4Addr) -> Self {
        match ip.octets() {
            [100, 64..=127, ..] => Self::Tailscale,
            _ if ip.is_private() || ip.is_loopback() || ip.is_link_local() => Self::SameNetwork,
            _ => Self::Anywhere,
        }
    }

    fn of_ipv6(ip: Ipv6Addr) -> Option<Self> {
        if ip.segments().starts_with(&TAILSCALE_IPV6) {
            return Some(Self::Tailscale);
        }
        let is_nearby = ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local();
        is_nearby.then_some(Self::SameNetwork)
    }

    fn of_name(name: &str) -> Option<Self> {
        let ends_with = |ending: &&str| name.ends_with(*ending);
        if name == "localhost" || NEARBY_NAMES.iter().any(ends_with) {
            return Some(Self::SameNetwork);
        }
        if name.ends_with(".ts.net") {
            return Some(Self::Tailscale);
        }
        let (_, last) = name.rsplit_once('.')?;
        let is_domain = last.chars().any(|letter| !letter.is_ascii_digit());
        is_domain.then_some(Self::Anywhere)
    }
}

fn host_of_address(address: &str) -> &str {
    if let Some((host, _)) = address
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
    {
        return host;
    }
    address.split([':', '/']).next().unwrap_or(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_an_address_can_be_used_is_told_by_its_shape() {
        use ConnectionReach::*;
        for (address, expected) in [
            ("studio-mac.local:47821", Some(SameNetwork)),
            ("192.168.1.8:47821", Some(SameNetwork)),
            ("10.0.0.2", Some(SameNetwork)),
            ("172.31.0.1", Some(SameNetwork)),
            ("172.32.0.1", Some(Anywhere)),
            ("169.254.1.1", Some(SameNetwork)),
            ("[::1]:47821", Some(SameNetwork)),
            ("[fe80::1]", Some(SameNetwork)),
            ("[fd7a:115c:a1e0::1]:443", Some(Tailscale)),
            ("[2001:db8::1]", None),
            ("100.64.0.1:47821", Some(Tailscale)),
            ("100.128.0.1", Some(Anywhere)),
            ("Studio.Example.ts.net.", Some(Tailscale)),
            ("studio.example", Some(Anywhere)),
            ("studio", None),
        ] {
            let reach = ConnectionReach::of(ConnectionKind::Https, address);
            assert_eq!(reach, expected, "{address}");
        }
    }

    #[test]
    fn the_account_and_port_of_a_destination_do_not_matter() {
        for (destination, expected) in [
            ("me@studio.lan -p 2222", Some(ConnectionReach::SameNetwork)),
            (
                "me@corp.example@100.100.1.2",
                Some(ConnectionReach::Tailscale),
            ),
            ("me@fe80::1 -p 22", Some(ConnectionReach::SameNetwork)),
            ("studio", None),
        ] {
            let reach = ConnectionReach::of(ConnectionKind::Ssh, destination);
            assert_eq!(reach, expected, "{destination}");
        }
    }
}
