use std::collections::HashMap;
use std::mem::take;
use std::time::Duration;

use purrdr_relay_client::{
    AgentActivation, AgentKind, Connection, Error, HerdrSetup, HerdrUpdateProgress, HerdrVersions,
    HostServiceStatus, HostServiceUpdate, PairedDevice, SourceId, UpdateChannel,
};

use crate::agents_upkeep::{AgentsOnHost, AgentsUpkeep};
use crate::cause::Cause;
use crate::devices_upkeep::{self, Cleared, DevicesUpkeep};
use crate::herdr_upkeep::{HerdrOnHost, HerdrUpkeep};
use crate::host_book::Hosts;
use crate::runner::DAY;
use crate::service_news::ServiceNews;
use crate::service_upkeep::ServiceUpkeep;
use crate::tools_upkeep::{self, ToolOnHost, ToolsUpkeep};
use crate::{Blocked, HostId, SetupStopped};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostPart {
    HostService,
    Herdr,
    Tool(SourceId),
    Agents,
    Devices,
    Files,
    Shells,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpkeepAct {
    Show(HostPart),
    CheckAgain,
    Update,
    TurnAutoUpdate(bool),
    ChooseChannel(UpdateChannel),
    RemoveService,
    SetUpHerdr,
    UpdateHerdr,
    ShowPairing(SourceId, bool),
    TurnAgent(AgentKind, bool),
    PickDevices(bool),
    PickDevice(PairedDevice, bool),
    ClearDevices(Vec<PairedDevice>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpkeepTrouble {
    Offline,
    ReadOnly,
    HostTooOld,
    HostBusy,
    NotManaged,
    AlreadyUpdating,
    Unsure,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingChange {
    UnderWay,
    NotChanged(UpkeepTrouble),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reading<T> {
    pub known: Option<T>,
    pub trouble: Option<UpkeepTrouble>,
    is_due: bool,
    is_under_way: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostUpkeep {
    pub part: Option<HostPart>,
    pub service: ServiceUpkeep,
    pub herdr: HerdrUpkeep,
    pub tools: ToolsUpkeep,
    pub agents: AgentsUpkeep,
    pub devices: DevicesUpkeep,
}

impl From<Error> for UpkeepTrouble {
    fn from(error: Error) -> Self {
        match error {
            Error::OutcomeUnknown => Self::Unsure,
            Error::ReadOnly => Self::ReadOnly,
            Error::HostNotManaged => Self::NotManaged,
            Error::UpdateInProgress => Self::AlreadyUpdating,
            error => match Cause::from(error) {
                Cause::Line(_) => Self::Offline,
                Cause::HostTooOld => Self::HostTooOld,
                Cause::HostBusy => Self::HostBusy,
                _ => Self::Failed,
            },
        }
    }
}

impl From<Blocked> for UpkeepTrouble {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::ReadOnly => Self::ReadOnly,
            Blocked::HostTooOld => Self::HostTooOld,
            Blocked::ChatClosed
            | Blocked::Herdr
            | Blocked::Offline
            | Blocked::NotOffered
            | Blocked::Source(_) => Self::Offline,
        }
    }
}

impl<T> Default for Reading<T> {
    fn default() -> Self {
        Self {
            known: None,
            trouble: None,
            is_due: false,
            is_under_way: false,
        }
    }
}

impl<T> Reading<T> {
    pub(crate) fn ask(&mut self) {
        self.is_due = true;
    }

    pub(crate) fn ask_unless_under_way(&mut self) {
        self.is_due |= !self.is_under_way;
    }

    pub fn is_settled(&self) -> bool {
        !self.is_due && !self.is_under_way
    }

    pub(crate) fn is_read(&self) -> bool {
        self.is_settled() && self.trouble.is_none() && self.known.is_some()
    }

    fn start(&mut self) -> bool {
        let starts = self.is_due && !self.is_under_way;
        if starts {
            self.is_due = false;
            self.is_under_way = true;
        }
        starts
    }

    pub(crate) fn replace(&mut self, known: T) {
        self.known = Some(known);
        self.trouble = None;
        self.is_due |= self.is_under_way;
    }

    pub(crate) fn finish(&mut self, read: Result<T, UpkeepTrouble>) -> bool {
        self.is_under_way = false;
        if self.is_due {
            return false;
        }
        match read {
            Ok(known) => {
                self.known = Some(known);
                self.trouble = None;
                true
            }
            Err(trouble) => {
                self.trouble = Some(trouble);
                false
            }
        }
    }
}

#[derive(Clone)]
pub(crate) enum Duty {
    ReadService,
    ReadHerdr,
    ReadHerdrVersions,
    ReadHerdrUpdate,
    ReadTools,
    ReadAgents,
    ReadDevices,
    Update,
    TurnAutoUpdate(bool),
    ChooseChannel(UpdateChannel),
    SetUpHerdr,
    UpdateHerdr,
    TurnAgent(AgentKind, bool),
    ClearDevices(Vec<PairedDevice>),
}

pub(crate) enum Tended {
    ServiceRead(Result<HostServiceStatus, UpkeepTrouble>),
    HerdrRead(Result<HerdrOnHost, UpkeepTrouble>),
    HerdrVersionsRead(Result<HerdrVersions, UpkeepTrouble>),
    HerdrUpdateRead(Result<HerdrUpdateProgress, UpkeepTrouble>),
    ToolsRead(Result<Vec<ToolOnHost>, UpkeepTrouble>),
    AgentsRead(Result<AgentsOnHost, UpkeepTrouble>),
    DevicesRead(Result<Vec<PairedDevice>, UpkeepTrouble>),
    Updated(Result<HostServiceUpdate, UpkeepTrouble>),
    AutoUpdateTurned(bool, Result<(), UpkeepTrouble>),
    ChannelChosen(UpdateChannel, Result<(), UpkeepTrouble>),
    HerdrSetUp(Result<HerdrSetup, UpkeepTrouble>),
    HerdrUpdated(Result<HerdrUpdateProgress, UpkeepTrouble>),
    AgentTurned(AgentKind, Result<Vec<AgentActivation>, UpkeepTrouble>),
    DevicesCleared(Cleared),
}

impl Duty {
    pub fn leaves_something(&self) -> bool {
        !matches!(
            self,
            Self::ReadService
                | Self::ReadHerdr
                | Self::ReadHerdrVersions
                | Self::ReadHerdrUpdate
                | Self::ReadTools
                | Self::ReadAgents
                | Self::ReadDevices
        )
    }

    pub async fn run(self, connection: &Connection) -> Tended {
        match self {
            Self::ReadService => {
                let read = connection.host_service().await;
                Tended::ServiceRead(read.map_err(UpkeepTrouble::from))
            }
            Self::ReadHerdr => {
                let read = HerdrOnHost::read(connection).await;
                Tended::HerdrRead(read.map_err(UpkeepTrouble::from))
            }
            Self::ReadHerdrVersions => {
                let read = connection.herdr_versions().await;
                Tended::HerdrVersionsRead(read.map_err(UpkeepTrouble::from))
            }
            Self::ReadHerdrUpdate => {
                let read = connection.herdr_update().await;
                Tended::HerdrUpdateRead(read.map_err(UpkeepTrouble::from))
            }
            Self::ReadTools => {
                let read = tools_upkeep::read(connection).await;
                Tended::ToolsRead(read.map_err(UpkeepTrouble::from))
            }
            Self::ReadAgents => {
                let read = AgentsOnHost::read(connection).await;
                Tended::AgentsRead(read.map_err(UpkeepTrouble::from))
            }
            Self::ReadDevices => {
                let read = devices_upkeep::read(connection).await;
                Tended::DevicesRead(read.map_err(UpkeepTrouble::from))
            }
            Self::Update => {
                let updated = connection.update_host_service().await;
                Tended::Updated(updated.map_err(UpkeepTrouble::from))
            }
            Self::TurnAutoUpdate(is_on) => {
                let turned = connection.set_auto_update(is_on).await;
                Tended::AutoUpdateTurned(is_on, turned.map_err(UpkeepTrouble::from))
            }
            Self::ChooseChannel(channel) => {
                let chosen = connection.set_update_channel(channel).await;
                Tended::ChannelChosen(channel, chosen.map_err(UpkeepTrouble::from))
            }
            Self::SetUpHerdr => {
                let set_up = connection.set_up_herdr().await;
                Tended::HerdrSetUp(set_up.map_err(UpkeepTrouble::from))
            }
            Self::UpdateHerdr => {
                let updated = connection.update_herdr().await;
                Tended::HerdrUpdated(updated.map_err(UpkeepTrouble::from))
            }
            Self::TurnAgent(kind, on) => {
                let turned = match on {
                    true => connection.enable_agent(&kind).await,
                    false => connection.disable_agent(&kind).await,
                };
                Tended::AgentTurned(kind, turned.map_err(UpkeepTrouble::from))
            }
            Self::ClearDevices(devices) => {
                Tended::DevicesCleared(devices_upkeep::clear(connection, devices).await)
            }
        }
    }

    pub fn blocked(self, trouble: UpkeepTrouble) -> Tended {
        match self {
            Self::ReadService => Tended::ServiceRead(Err(trouble)),
            Self::ReadHerdr => Tended::HerdrRead(Err(trouble)),
            Self::ReadHerdrVersions => Tended::HerdrVersionsRead(Err(trouble)),
            Self::ReadHerdrUpdate => Tended::HerdrUpdateRead(Err(trouble)),
            Self::ReadTools => Tended::ToolsRead(Err(trouble)),
            Self::ReadAgents => Tended::AgentsRead(Err(trouble)),
            Self::ReadDevices => Tended::DevicesRead(Err(trouble)),
            Self::Update => Tended::Updated(Err(trouble)),
            Self::TurnAutoUpdate(is_on) => Tended::AutoUpdateTurned(is_on, Err(trouble)),
            Self::ChooseChannel(channel) => Tended::ChannelChosen(channel, Err(trouble)),
            Self::SetUpHerdr => Tended::HerdrSetUp(Err(trouble)),
            Self::UpdateHerdr => Tended::HerdrUpdated(Err(trouble)),
            Self::TurnAgent(kind, _) => Tended::AgentTurned(kind, Err(trouble)),
            Self::ClearDevices(devices) => {
                let devices = devices.into_iter().map(|device| (device, Err(trouble)));
                Tended::DevicesCleared(devices.collect())
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wait {
    LookAtService,
    LookForNewService,
    LookAtHerdr,
    LookAtHerdrUpdate,
    LookAtTools,
    GiveUpOnUpdate(u64),
}

struct Waiting {
    ticket: u64,
    wait: Wait,
    time: Duration,
}

#[derive(Default)]
struct Kept {
    upkeep: HostUpkeep,
    is_reached: bool,
    is_watched: bool,
    waits: Vec<Waiting>,
}

pub(crate) struct ToWait {
    pub host: HostId,
    pub ticket: u64,
    pub time: Duration,
}

#[derive(Default)]
pub(crate) struct Upkeep {
    kept: HashMap<HostId, Kept>,
    shown: Option<HostId>,
    last_ticket: u64,
    to_wait: Vec<ToWait>,
}

impl Upkeep {
    pub fn show(&mut self, host: Option<&HostId>) {
        if self.shown.as_ref() != host
            && let Some(left) = self.shown.take()
            && let Some(left) = self.kept.get_mut(&left)
        {
            left.upkeep.service.leave();
            left.upkeep.herdr.leave();
            left.upkeep.tools.leave();
            left.upkeep.agents.leave();
            left.upkeep.devices.leave();
            left.upkeep.part = None;
        }
        let Some(host) = host else {
            return;
        };
        let is_new = self.shown.replace(host.clone()).is_none();
        let kept = self.kept.entry(host.clone()).or_default();
        kept.upkeep.part = None;
        kept.upkeep.devices.leave();
        kept.upkeep.tools.leave();
        if is_new {
            kept.upkeep.ask();
        }
    }

    pub fn read_again(&mut self, host: &HostId) {
        if let Some(kept) = self.kept.get_mut(host) {
            kept.upkeep.ask_unless_under_way();
        }
    }

    pub fn read_devices_again(&mut self, host: &HostId) {
        if let Some(kept) = self.kept.get_mut(host) {
            kept.upkeep.devices.now.ask();
        }
    }

    pub fn act(&mut self, host: &HostId, act: UpkeepAct) -> Option<Duty> {
        let upkeep = &mut self.kept.get_mut(host)?.upkeep;
        match act {
            UpkeepAct::Show(part) => {
                if part == HostPart::Herdr {
                    upkeep.herdr.update.progress.ask();
                }
                upkeep.part = Some(part);
                None
            }
            UpkeepAct::RemoveService => None,
            UpkeepAct::CheckAgain => {
                upkeep.ask();
                None
            }
            UpkeepAct::Update => upkeep.service.update().then_some(Duty::Update),
            UpkeepAct::TurnAutoUpdate(is_on) => {
                let may = upkeep.service.turn_auto_update();
                may.then_some(Duty::TurnAutoUpdate(is_on))
            }
            UpkeepAct::ChooseChannel(channel) => {
                let may = upkeep.service.choose_channel(channel);
                may.then_some(Duty::ChooseChannel(channel))
            }
            UpkeepAct::SetUpHerdr => upkeep.herdr.set_up().then_some(Duty::SetUpHerdr),
            UpkeepAct::UpdateHerdr => upkeep.herdr.start_update().then_some(Duty::UpdateHerdr),
            UpkeepAct::ShowPairing(tool, shows) => {
                upkeep.tools.show_pairing(tool, shows);
                None
            }
            UpkeepAct::TurnAgent(kind, on) => {
                let may = upkeep.agents.turn(&kind, on);
                may.then_some(Duty::TurnAgent(kind, on))
            }
            UpkeepAct::PickDevices(picks) => {
                upkeep.devices.pick(picks);
                None
            }
            UpkeepAct::PickDevice(device, is_picked) => {
                upkeep.devices.pick_one(&device, is_picked);
                None
            }
            UpkeepAct::ClearDevices(devices) => {
                let devices = upkeep.devices.clear(&devices);
                (!devices.is_empty()).then_some(Duty::ClearDevices(devices))
            }
        }
    }

    pub fn tended(&mut self, host: &HostId, tended: Tended) {
        let Some(Kept { upkeep, .. }) = self.kept.get_mut(host) else {
            return;
        };
        match tended {
            Tended::ServiceRead(read) => upkeep.service.read(read),
            Tended::HerdrRead(read) => upkeep.herdr.read(read),
            Tended::HerdrVersionsRead(read) => upkeep.herdr.update.versions_read(read),
            Tended::HerdrUpdateRead(read) => upkeep.herdr.update_read(read),
            Tended::ToolsRead(read) => {
                upkeep.tools.read(read);
                let herdr = &mut upkeep.herdr;
                let known = herdr.now.known.as_ref();
                let is_old = known.is_some_and(|known| upkeep.tools.tells_otherwise(known));
                if is_old && !herdr.is_being_set_up() {
                    herdr.now.ask();
                }
            }
            Tended::AgentsRead(read) => upkeep.agents.read(read),
            Tended::DevicesRead(read) => upkeep.devices.read(read),
            Tended::Updated(answer) => upkeep.service.update_answered(answer),
            Tended::AutoUpdateTurned(is_on, turned) => {
                upkeep.service.auto_update_turned(is_on, turned);
            }
            Tended::ChannelChosen(channel, chosen) => {
                upkeep.service.channel_chosen(channel, chosen);
            }
            Tended::HerdrSetUp(answer) => upkeep.herdr.set_up_answered(answer),
            Tended::HerdrUpdated(answer) => upkeep.herdr.update_answered(answer),
            Tended::AgentTurned(kind, turned) => upkeep.agents.turned(&kind, turned),
            Tended::DevicesCleared(cleared) => upkeep.devices.cleared(cleared),
        }
    }

    pub fn remove_service(&mut self, host: &HostId) -> bool {
        let kept = self.kept.get_mut(host);
        kept.is_some_and(|kept| kept.upkeep.service.remove())
    }

    pub fn service_removed(&mut self, host: &HostId, removed: Result<Vec<String>, SetupStopped>) {
        if let Some(kept) = self.kept.get_mut(host) {
            kept.upkeep.service.removed(removed);
        }
    }

    pub fn waited(&mut self, host: &HostId, ticket: u64) {
        let Some(kept) = self.kept.get_mut(host) else {
            return;
        };
        let place = kept.waits.iter().position(|kept| kept.ticket == ticket);
        let Some(place) = place else {
            return;
        };
        match kept.waits.remove(place).wait {
            Wait::LookAtService | Wait::LookForNewService => kept.upkeep.service.status.ask(),
            Wait::LookAtHerdr => kept.upkeep.herdr.now.ask(),
            Wait::LookAtHerdrUpdate => kept.upkeep.herdr.update.progress.ask(),
            Wait::LookAtTools => kept.upkeep.tools.now.ask(),
            Wait::GiveUpOnUpdate(attempt) => kept.upkeep.service.give_up(attempt),
        }
    }

    pub fn watch_services(&mut self, wanted: &[HostId]) {
        for (host, kept) in &mut self.kept {
            kept.is_watched &= wanted.contains(host);
        }
        for host in wanted {
            let kept = self.kept.entry(host.clone()).or_default();
            if !kept.is_watched {
                kept.is_watched = true;
                kept.upkeep.service.status.ask();
            }
        }
    }

    pub fn service_news(&self, host: &HostId) -> Option<Vec<ServiceNews>> {
        let kept = self.kept.get(host).filter(|kept| kept.is_reached)?;
        kept.upkeep.service.news().ok()
    }

    pub fn service_has_gone_well(&self, host: &HostId) -> bool {
        let kept = self.kept.get(host).filter(|kept| kept.is_reached);
        kept.is_some_and(|kept| kept.upkeep.service.has_gone_well())
    }

    pub fn shows_service(&self, host: &HostId) -> bool {
        let shown = self.shown.as_ref().filter(|shown| *shown == host);
        let shown = shown.and_then(|shown| self.kept.get(shown));
        shown.is_some_and(|kept| kept.upkeep.part == Some(HostPart::HostService))
    }

    pub fn due(&mut self, hosts: &Hosts) -> Vec<(HostId, Duty)> {
        self.kept.retain(|host, _| hosts.has(host));
        self.shown.take_if(|host| !hosts.has(host));
        let mut due = Vec::new();
        for (host, kept) in &mut self.kept {
            let is_reached = hosts.reached(host).is_some();
            if is_reached != kept.is_reached {
                kept.is_reached = is_reached;
                kept.upkeep.service.line_changed(is_reached);
                if is_reached {
                    kept.upkeep.ask();
                }
            }
            if !is_reached {
                continue;
            }
            let is_shown = self.shown.as_ref() == Some(host);
            let upkeep = &mut kept.upkeep;
            let reads_service = is_shown || kept.is_watched || upkeep.service.is_updating();
            if reads_service && upkeep.service.status.start() {
                due.push((host.clone(), Duty::ReadService));
            }
            if is_shown && upkeep.herdr.now.start() {
                due.push((host.clone(), Duty::ReadHerdr));
            }
            if is_shown && upkeep.part == Some(HostPart::Herdr) {
                let update = &mut upkeep.herdr.update;
                if update.versions.start() {
                    due.push((host.clone(), Duty::ReadHerdrVersions));
                }
                if update.progress.start() {
                    due.push((host.clone(), Duty::ReadHerdrUpdate));
                }
            }
            if is_shown && upkeep.tools.now.start() {
                due.push((host.clone(), Duty::ReadTools));
            }
            if is_shown && upkeep.agents.now.start() {
                due.push((host.clone(), Duty::ReadAgents));
            }
            if is_shown && upkeep.devices.now.start() {
                due.push((host.clone(), Duty::ReadDevices));
            }
        }
        due
    }

    pub fn take_waits(&mut self) -> Vec<ToWait> {
        for (host, kept) in &mut self.kept {
            let is_shown = self.shown.as_ref() == Some(host);
            let looks_daily = kept.is_watched && kept.is_reached;
            let Kept { upkeep, waits, .. } = kept;
            let looks_daily = looks_daily && upkeep.service.status.is_settled();
            let is_open = upkeep.part == Some(HostPart::Herdr);
            let herdr = upkeep.herdr.looks_again_after(is_open);
            let herdr_update = upkeep.herdr.update.looks_again_after();
            let tools = upkeep.tools.looks_again_after(upkeep.part.as_ref());
            let attempt = upkeep.service.attempt();
            let wanted = [
                (Wait::LookAtService, upkeep.service.looks_again_after()),
                (Wait::LookForNewService, looks_daily.then_some(DAY)),
                (Wait::LookAtHerdr, herdr.filter(|_| is_shown)),
                (
                    Wait::LookAtHerdrUpdate,
                    herdr_update.filter(|_| is_shown && is_open),
                ),
                (Wait::LookAtTools, tools.filter(|_| is_shown)),
            ];
            let wanted = wanted
                .into_iter()
                .filter_map(|(wait, time)| Some((wait, time?)));
            let giving_up = attempt.map(|(number, time)| (Wait::GiveUpOnUpdate(number), time));
            let wanted: Vec<_> = wanted.chain(giving_up).collect();
            waits.retain(|kept| wanted.contains(&(kept.wait, kept.time)));
            for (wait, time) in wanted {
                if waits.iter().any(|kept| kept.wait == wait) {
                    continue;
                }
                self.last_ticket += 1;
                let ticket = self.last_ticket;
                waits.push(Waiting { ticket, wait, time });
                self.to_wait.push(ToWait {
                    host: host.clone(),
                    ticket,
                    time,
                });
            }
        }
        take(&mut self.to_wait)
    }

    pub fn shown(&self) -> Option<HostUpkeep> {
        let kept = self.kept.get(self.shown.as_ref()?)?;
        Some(kept.upkeep.clone())
    }

    pub fn found_herdr(&self, host: &HostId) -> bool {
        let kept = self.kept.get(host);
        kept.is_some_and(|kept| kept.upkeep.herdr.is_ready())
    }
}

impl HostUpkeep {
    fn ask(&mut self) {
        self.service.status.ask();
        self.herdr.now.ask();
        self.herdr.update.ask();
        self.tools.ask();
        self.agents.now.ask();
        self.devices.now.ask();
    }

    fn ask_unless_under_way(&mut self) {
        self.service.status.ask_unless_under_way();
        self.herdr.now.ask_unless_under_way();
        self.herdr.update.ask_unless_under_way();
        self.tools.ask_unless_under_way();
        self.agents.now.ask_unless_under_way();
        self.devices.now.ask_unless_under_way();
    }
}
