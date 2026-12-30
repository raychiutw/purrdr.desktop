use std::time::Duration;

use purrdr_relay_client::{Ade, AdeState, Connection, Error, HostOs, SourceId};

use crate::elsewhere::HERDR_NAME;
use crate::herdr_upkeep::{HerdrOnHost, HerdrStanding};
use crate::upkeep::{HostPart, Reading, UpkeepTrouble};

const ON_ITS_PAGE: Duration = Duration::from_secs(5);
const IN_THE_LIST: Duration = Duration::from_secs(15);
const MAKE_A_LINK: &str = "pair --mobile --address 127.0.0.1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStanding {
    Ready,
    NotRunning,
    NeedsPairingAgain,
    TooOld,
    NotPaired,
    NotInstalled,
    Unknown,
}

impl From<AdeState> for ToolStanding {
    fn from(state: AdeState) -> Self {
        match state {
            AdeState::Available => Self::Ready,
            AdeState::NotRunning => Self::NotRunning,
            AdeState::ReconnectRequired => Self::NeedsPairingAgain,
            AdeState::UnsupportedVersion => Self::TooOld,
            AdeState::NotPaired => Self::NotPaired,
            AdeState::NotInstalled => Self::NotInstalled,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolOnHost {
    pub id: SourceId,
    pub name: String,
    pub standing: ToolStanding,
    pub version: Option<String>,
    state: AdeState,
    host_os: Option<HostOs>,
}

impl ToolOnHost {
    pub(crate) fn new(ade: Ade, host_os: Option<HostOs>) -> Self {
        Self {
            id: ade.id,
            name: ade.name,
            standing: ade.state.into(),
            version: ade.version,
            state: ade.state,
            host_os,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairingCommands {
    pub make_a_link: LinkCommand,
    pub hand_over: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkCommand {
    ForThisHost(String),
    BySystem {
        on_mac_and_windows: String,
        on_linux: String,
    },
}

impl ToolOnHost {
    pub fn pairing_commands(&self) -> PairingCommands {
        let id = self.id.as_str();
        let on_mac_and_windows = format!("{id} {MAKE_A_LINK}");
        let on_linux = format!("{id}-ide {MAKE_A_LINK}");
        PairingCommands {
            make_a_link: match self.host_os {
                Some(HostOs::MacOs | HostOs::Windows) => {
                    LinkCommand::ForThisHost(on_mac_and_windows)
                }
                Some(HostOs::Linux) => LinkCommand::ForThisHost(on_linux),
                _ => LinkCommand::BySystem {
                    on_mac_and_windows,
                    on_linux,
                },
            },
            hand_over: format!("purrdr {id} connect"),
        }
    }

    pub fn is_herdr(&self) -> bool {
        self.id.as_str() == HERDR_NAME
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolsUpkeep {
    pub now: Reading<Vec<ToolOnHost>>,
    pub is_checking: bool,
    pairs_again: Option<SourceId>,
}

pub(crate) async fn read(connection: &Connection) -> Result<Vec<ToolOnHost>, Error> {
    let ades = connection.ades().await?;
    let host_os = connection.host_os();
    let tools = ades.into_iter().map(|ade| ToolOnHost::new(ade, host_os));
    Ok(tools.collect())
}

impl ToolsUpkeep {
    pub fn tools(&self) -> Option<&[ToolOnHost]> {
        self.now.known.as_deref()
    }

    pub fn tool(&self, id: &SourceId) -> Option<&ToolOnHost> {
        self.tools()?.iter().find(|tool| tool.id == *id)
    }

    pub fn none_is_set_up(&self) -> bool {
        self.tools().is_some_and(|tools| {
            tools.iter().any(|tool| !tool.is_herdr())
                && tools.iter().all(|tool| {
                    matches!(
                        tool.standing,
                        ToolStanding::NotInstalled | ToolStanding::NotPaired
                    )
                })
        })
    }

    pub fn shows_pairing(&self, tool: &ToolOnHost) -> bool {
        match tool.standing {
            ToolStanding::NotPaired => true,
            ToolStanding::Ready | ToolStanding::NeedsPairingAgain => {
                self.pairs_again.as_ref() == Some(&tool.id)
            }
            _ => false,
        }
    }

    pub(crate) fn show_pairing(&mut self, id: SourceId, shows: bool) {
        self.pairs_again = shows.then_some(id);
    }

    pub(crate) fn leave(&mut self) {
        self.pairs_again = None;
    }

    pub(crate) fn ask(&mut self) {
        self.now.ask();
        self.is_checking = true;
    }

    pub(crate) fn read(&mut self, read: Result<Vec<ToolOnHost>, UpkeepTrouble>) {
        let paired = |tools: &Self| {
            let tool = tools.tool(tools.pairs_again.as_ref()?)?;
            Some(tool.standing)
        };
        let before = paired(self);
        self.now.finish(read);
        self.is_checking &= !self.now.is_settled();
        if paired(self) != before {
            self.pairs_again = None;
        }
    }

    pub(crate) fn tells_otherwise(&self, known: &HerdrOnHost) -> bool {
        let mut tools = self.tools().into_iter().flatten();
        tools.find(|tool| tool.is_herdr()).is_some_and(|herdr| {
            HerdrStanding::from(herdr.state) != known.standing || herdr.version != known.version
        })
    }

    pub(crate) fn looks_again_after(&self, part: Option<&HostPart>) -> Option<Duration> {
        if !self.now.is_settled() || self.now.trouble == Some(UpkeepTrouble::HostTooOld) {
            return None;
        }
        match part {
            None => Some(IN_THE_LIST),
            Some(HostPart::Tool(_)) => Some(ON_ITS_PAGE),
            Some(_) => None,
        }
    }
}
