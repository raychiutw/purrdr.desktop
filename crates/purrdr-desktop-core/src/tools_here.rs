use std::time::Duration;

use purrdr_relay_client::{
    AdeCreation, AdeSetup, CannotCreateReason, Connection, CreatableKind, Error, HostOs, SourceId,
    SourceState,
};

use crate::host_book::Hosts;
use crate::{HostId, HostTrouble, ToolOnHost, ToolStanding};

const WHILE_NOTHING_WORKS: Duration = Duration::from_secs(5);
const AFTER_A_FAILURE: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolHere {
    pub tool: ToolOnHost,
    pub creates: Vec<CreatableKind>,
    pub cannot_create: Vec<(CreatableKind, CannotCreateReason)>,
    pub setup: AdeSetup,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FirstStep<'a> {
    Start,
    SetUp(Vec<&'a ToolHere>),
    Choose(Vec<&'a ToolHere>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolsHere(Vec<ToolHere>);

impl ToolHere {
    fn new(known: AdeCreation, host_os: Option<HostOs>) -> Self {
        let refused = known.cannot_create.into_iter();
        Self {
            tool: ToolOnHost::new(known.ade, host_os),
            creates: known.creates,
            cannot_create: refused.map(|it| (it.kind, it.reason)).collect(),
            setup: known.setup,
        }
    }
}

impl ToolsHere {
    pub fn all(&self) -> &[ToolHere] {
        &self.0
    }

    pub(crate) fn has_others(&self) -> bool {
        self.0.iter().any(|known| !known.tool.is_herdr())
    }

    pub(crate) fn has_others_installed(&self) -> bool {
        let mut others = self.0.iter().filter(|known| !known.tool.is_herdr());
        others.any(|known| {
            !matches!(
                known.tool.standing,
                ToolStanding::NotInstalled | ToolStanding::Unknown
            )
        })
    }

    pub(crate) fn other_to_offer(&self) -> Option<(SourceId, String)> {
        let is_empty = matches!(self.first_step(), FirstStep::Choose(_));
        if !is_empty && !self.has_others_installed() {
            return None;
        }
        let mut others = self.0.iter().map(|known| &known.tool);
        let other = others.find(|tool| !tool.is_herdr())?;
        Some((other.id.clone(), other.name.clone()))
    }

    pub fn tool(&self, id: &SourceId) -> Option<&ToolHere> {
        self.0.iter().find(|known| known.tool.id == *id)
    }

    pub fn first_step(&self) -> FirstStep<'_> {
        let standing = |wanted: fn(ToolStanding) -> bool| {
            let tools = self.0.iter();
            let tools = tools.filter(move |known| wanted(known.tool.standing));
            tools.collect::<Vec<_>>()
        };
        if !standing(|it| it == ToolStanding::Ready).is_empty() {
            return FirstStep::Start;
        }
        let to_set_up = standing(|it| {
            matches!(
                it,
                ToolStanding::NotRunning
                    | ToolStanding::NeedsPairingAgain
                    | ToolStanding::NotPaired
                    | ToolStanding::TooOld
            )
        });
        if !to_set_up.is_empty() {
            return FirstStep::SetUp(to_set_up);
        }
        let to_choose = standing(|it| it == ToolStanding::NotInstalled);
        if to_choose.is_empty() || to_choose.len() < self.0.len() {
            return FirstStep::Start;
        }
        FirstStep::Choose(to_choose)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Signs {
    pub batch: u64,
    pub herdr: Option<HostTrouble>,
    pub sources: Vec<(SourceId, SourceState)>,
}

pub(crate) struct ToLookAtTools {
    host: HostId,
    ticket: u64,
}

pub(crate) struct ToolsSeen {
    host: HostId,
    ticket: u64,
    tools: Result<ToolsHere, Error>,
}

impl ToLookAtTools {
    pub async fn run(self, connection: &Connection) -> ToolsSeen {
        let host_os = connection.host_os();
        let read = |tools: Vec<_>| {
            let tools = tools.into_iter();
            ToolsHere(tools.map(|known| ToolHere::new(known, host_os)).collect())
        };
        ToolsSeen {
            tools: connection.creations().await.map(read),
            host: self.host,
            ticket: self.ticket,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Wanted,
    UnderWay(u64),
    Done(Option<Wait>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Wait {
    time: Duration,
    ticket: Option<u64>,
}

struct Kept {
    host: HostId,
    signs: Signs,
    known: Option<ToolsHere>,
    look: Look,
}

#[derive(Default)]
pub(crate) struct HostTools {
    kept: Vec<Kept>,
    last_ticket: u64,
}

impl HostTools {
    pub fn follow(&mut self, hosts: &Hosts) {
        self.kept.retain(|kept| hosts.has(&kept.host));
        for host in hosts.shown() {
            let Some(signs) = hosts.signs(&host.id) else {
                continue;
            };
            match self.kept.iter_mut().find(|kept| kept.host == host.id) {
                Some(kept) if kept.signs == signs => {}
                Some(kept) => {
                    kept.signs = signs;
                    kept.look = Look::Wanted;
                }
                None => self.kept.push(Kept {
                    host: host.id,
                    signs,
                    known: None,
                    look: Look::Wanted,
                }),
            }
        }
    }

    pub fn look_again(&mut self, host: &HostId) {
        let mut kept = self.kept.iter_mut();
        if let Some(kept) = kept.find(|kept| kept.host == *host)
            && matches!(kept.look, Look::Done(_))
        {
            kept.look = Look::Wanted;
        }
    }

    pub fn due(&mut self) -> Vec<(HostId, ToLookAtTools)> {
        let wanted = self.kept.iter_mut();
        let wanted = wanted.filter(|kept| kept.look == Look::Wanted);
        let last_ticket = &mut self.last_ticket;
        let due = wanted.map(|kept| {
            *last_ticket += 1;
            let ticket = *last_ticket;
            kept.look = Look::UnderWay(ticket);
            let host = kept.host.clone();
            (host.clone(), ToLookAtTools { host, ticket })
        });
        due.collect()
    }

    pub fn seen(&mut self, seen: ToolsSeen) {
        let mut kept = self.kept.iter_mut();
        let kept =
            kept.find(|kept| kept.host == seen.host && kept.look == Look::UnderWay(seen.ticket));
        let Some(kept) = kept else { return };
        let time = match seen.tools {
            Ok(tools) => {
                let works = tools.first_step() == FirstStep::Start;
                kept.known = Some(tools);
                (!works).then_some(WHILE_NOTHING_WORKS)
            }
            Err(Error::HostTooOld) => {
                kept.known = None;
                None
            }
            Err(_) => Some(AFTER_A_FAILURE),
        };
        kept.look = Look::Done(time.map(|time| Wait { time, ticket: None }));
    }

    pub fn tools(&self, host: &HostId) -> Option<&ToolsHere> {
        let mut kept = self.kept.iter();
        kept.find(|kept| kept.host == *host)?.known.as_ref()
    }

    pub fn cannot_tell(&self, host: &HostId) -> bool {
        let mut kept = self.kept.iter();
        kept.any(|kept| kept.host == *host && kept.known.is_none() && kept.look == Look::Done(None))
    }

    pub fn take_waits(&mut self) -> Vec<(u64, Duration)> {
        let last_ticket = &mut self.last_ticket;
        let waits = self.kept.iter_mut().filter_map(|kept| {
            let Look::Done(Some(wait)) = &mut kept.look else {
                return None;
            };
            if wait.ticket.is_some() {
                return None;
            }
            *last_ticket += 1;
            wait.ticket = Some(*last_ticket);
            Some((*last_ticket, wait.time))
        });
        waits.collect()
    }

    pub fn waited(&mut self, ticket: u64) {
        let over = |kept: &&mut Kept| matches!(kept.look, Look::Done(Some(wait)) if wait.ticket == Some(ticket));
        if let Some(kept) = self.kept.iter_mut().find(over) {
            kept.look = Look::Wanted;
        }
    }

    pub fn shown(&self) -> Vec<(HostId, ToolsHere)> {
        let known = self.kept.iter();
        let known = known.filter_map(|kept| Some((kept.host.clone(), kept.known.clone()?)));
        known.collect()
    }
}
