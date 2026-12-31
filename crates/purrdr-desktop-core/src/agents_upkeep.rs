use std::collections::{HashMap, HashSet};

use purrdr_relay_client::{
    ActivationItem, ActivationItemKind, ActivationItemState, AgentActivation, AgentKind,
    Connection, Error,
};

use crate::upkeep::{Reading, SettingChange, UpkeepTrouble};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentsOnHost {
    activations: Vec<AgentActivation>,
    found: Option<HashSet<AgentKind>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentNote {
    Turning { on: bool },
    NotTurned { on: bool, trouble: UpkeepTrouble },
    NotSetUp(ActivationItem),
    Blocked(ActivationItem),
    NeedsRestart,
    OtherDevices(u64),
    Found,
    NotFound,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentOnHost {
    pub kind: AgentKind,
    pub name: String,
    pub is_on: bool,
    pub note: Option<AgentNote>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Turn {
    on: bool,
    change: SettingChange,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentsUpkeep {
    pub now: Reading<AgentsOnHost>,
    turns: HashMap<AgentKind, Turn>,
    to_restart: HashSet<AgentKind>,
}

impl AgentsOnHost {
    pub(crate) async fn read(connection: &Connection) -> Result<Self, Error> {
        let (activations, found) =
            tokio::join!(connection.agent_activations(), connection.agents());
        let found = found.ok();
        Ok(Self {
            activations: activations?,
            found: found.map(|found| found.into_iter().map(|agent| agent.kind).collect()),
        })
    }
}

impl AgentNote {
    pub fn command(&self, agent: &AgentKind) -> Option<String> {
        match self {
            Self::NotSetUp(item) if item.kind == ActivationItemKind::Herdr => {
                Some(format!("herdr integration install {}", agent.as_str()))
            }
            _ => None,
        }
    }

    pub fn is_unsure(&self) -> bool {
        let unsure = UpkeepTrouble::Unsure;
        matches!(self, Self::NotTurned { trouble, .. } if *trouble == unsure)
    }

    pub fn may_be_tried_again(&self) -> Option<bool> {
        match self {
            note if note.is_unsure() => None,
            Self::NotTurned { on, .. } => Some(*on),
            Self::NotSetUp(_) => Some(true),
            _ => None,
        }
    }
}

impl AgentOnHost {
    pub fn waits(&self) -> bool {
        let note = self.note.as_ref();
        note.is_some_and(|note| matches!(note, AgentNote::Turning { .. }) || note.is_unsure())
    }
}

impl AgentsUpkeep {
    pub fn agents(&self) -> Option<Vec<AgentOnHost>> {
        let known = self.now.known.as_ref()?;
        let agents = known.activations.iter().map(|agent| AgentOnHost {
            kind: agent.kind.clone(),
            name: agent.name.clone(),
            is_on: agent.is_enabled,
            note: self.note(agent, known),
        });
        Some(agents.collect())
    }

    fn note(&self, agent: &AgentActivation, known: &AgentsOnHost) -> Option<AgentNote> {
        if let Some(Turn { on, change }) = self.turns.get(&agent.kind) {
            let on = *on;
            return Some(match *change {
                SettingChange::UnderWay => AgentNote::Turning { on },
                SettingChange::NotChanged(trouble) => AgentNote::NotTurned { on, trouble },
            });
        }
        if agent.is_enabled {
            let failed =
                |item: &&ActivationItem| matches!(item.state, ActivationItemState::Failed(_));
            let missing = |item: &&ActivationItem| item.state == ActivationItemState::NotInstalled;
            let blocked =
                |item: &&ActivationItem| matches!(item.state, ActivationItemState::Blocked(_));
            let herdr_first = |item: &&ActivationItem| item.kind != ActivationItemKind::Herdr;
            if let Some(item) = agent.items.iter().filter(failed).min_by_key(herdr_first) {
                return Some(AgentNote::NotSetUp(item.clone()));
            }
            if let Some(item) = agent.items.iter().find(blocked) {
                return Some(AgentNote::Blocked(item.clone()));
            }
            if let Some(item) = agent.items.iter().filter(missing).min_by_key(herdr_first) {
                return Some(AgentNote::NotSetUp(item.clone()));
            }
            if self.to_restart.contains(&agent.kind) {
                return Some(AgentNote::NeedsRestart);
            }
            if agent.other_devices > 0 {
                return Some(AgentNote::OtherDevices(agent.other_devices));
            }
        }
        let is_found = known.found.as_ref()?.contains(&agent.kind);
        Some(match is_found {
            true => AgentNote::Found,
            false => AgentNote::NotFound,
        })
    }

    pub(crate) fn turn(&mut self, kind: &AgentKind, on: bool) -> bool {
        let agents = self.agents().unwrap_or_default();
        let Some(agent) = agents.into_iter().find(|agent| agent.kind == *kind) else {
            return false;
        };
        let again = agent.note.as_ref().and_then(AgentNote::may_be_tried_again);
        let may = !agent.waits() && (agent.is_on != on || again == Some(on));
        if may {
            let change = SettingChange::UnderWay;
            self.turns.insert(kind.clone(), Turn { on, change });
        }
        may
    }

    pub(crate) fn turned(
        &mut self,
        kind: &AgentKind,
        turned: Result<Vec<AgentActivation>, UpkeepTrouble>,
    ) {
        match turned {
            Ok(mut activations) => {
                self.turns.remove(kind);
                keep_restarts(&mut self.to_restart, &activations);
                let known = self.now.known.take();
                if let Some(known) = &known {
                    keep_reasons(&known.activations, &mut activations);
                }
                let found = known.and_then(|known| known.found);
                self.now.replace(AgentsOnHost { activations, found });
            }
            Err(trouble) => {
                if let Some(turn) = self.turns.get_mut(kind) {
                    turn.change = SettingChange::NotChanged(trouble);
                }
            }
        }
    }

    pub(crate) fn read(&mut self, read: Result<AgentsOnHost, UpkeepTrouble>) {
        let read = read.map(|mut read| {
            if let Some(known) = &self.now.known {
                keep_reasons(&known.activations, &mut read.activations);
            }
            read
        });
        if !self.now.finish(read) {
            return;
        }
        let unsure = SettingChange::NotChanged(UpkeepTrouble::Unsure);
        self.turns.retain(|_, turn| turn.change != unsure);
        if let Some(known) = &self.now.known {
            keep_restarts(&mut self.to_restart, &known.activations);
        }
    }

    pub(crate) fn leave(&mut self) {
        self.turns.retain(|_, turn| {
            matches!(
                turn.change,
                SettingChange::UnderWay | SettingChange::NotChanged(UpkeepTrouble::Unsure)
            )
        });
    }
}

fn keep_reasons(before: &[AgentActivation], now: &mut [AgentActivation]) {
    for agent in now.iter_mut().filter(|agent| agent.is_enabled) {
        let before = before.iter().find(|before| before.kind == agent.kind);
        let before = before
            .map(|before| before.items.as_slice())
            .unwrap_or_default();
        for item in &mut agent.items {
            let failed = before.iter().find(|before| {
                let state = &before.state;
                before.kind == item.kind
                    && matches!(
                        state,
                        ActivationItemState::Failed(_) | ActivationItemState::Blocked(_)
                    )
            });
            if item.state == ActivationItemState::NotInstalled
                && let Some(failed) = failed
            {
                *item = failed.clone();
            }
        }
    }
}

fn keep_restarts(to_restart: &mut HashSet<AgentKind>, activations: &[AgentActivation]) {
    for agent in activations {
        if !agent.is_enabled {
            to_restart.remove(&agent.kind);
        } else if agent.needs_restart {
            to_restart.insert(agent.kind.clone());
        }
    }
}
