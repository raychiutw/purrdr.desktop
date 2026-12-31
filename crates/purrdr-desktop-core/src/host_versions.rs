use purrdr_relay_client::{Capability, Connection};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeedsUpdate {
    HostService,
    Usage,
    Files,
    Shells,
}

impl NeedsUpdate {
    const ALL: [Self; 4] = [Self::HostService, Self::Usage, Self::Files, Self::Shells];

    fn capability(self) -> Capability {
        match self {
            Self::HostService => Capability::HostServiceUpdates,
            Self::Usage => Capability::Usage,
            Self::Files => Capability::FileManagement,
            Self::Shells => Capability::LoginShells,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionGap {
    pub(crate) what: NeedsUpdate,
    pub needed: String,
    pub now: String,
}

impl VersionGap {
    pub(crate) fn all(connection: &Connection) -> Vec<Self> {
        let gaps = NeedsUpdate::ALL.into_iter().filter_map(|what| {
            let needed = connection.needed_host_service_version(what.capability())?;
            Some(Self {
                what,
                needed: needed.to_string(),
                now: connection.host_service_version(),
            })
        });
        gaps.collect()
    }
}
