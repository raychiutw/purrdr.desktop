use std::time::Duration;

use purrdr_relay_client::{
    AdeState, Connection, Error, HerdrSetup, HerdrSetupFailure, HerdrSetupPhase, HerdrState,
    HerdrUpdateProgress,
};

use crate::herdr_update::HerdrUpdate;
use crate::hosts::{HostStatus, HostTrouble};
use crate::upkeep::{Reading, SettingChange, UpkeepTrouble};

const HERDR: &str = "herdr";
const WHILE_SETTING_UP: Duration = Duration::from_secs(2);
const UNTIL_READY: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HerdrStanding {
    Ready,
    TooOld,
    NotInstalled,
    NotRunning,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HerdrNeed {
    Install,
    Start,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HerdrOnHost {
    pub standing: HerdrStanding,
    pub version: Option<String>,
    pub phase: HerdrSetupPhase,
    pub host_can_set_up: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HerdrUpkeep {
    pub now: Reading<HerdrOnHost>,
    pub asked: Option<SettingChange>,
    pub update: HerdrUpdate,
}

impl From<HerdrState> for HerdrStanding {
    fn from(state: HerdrState) -> Self {
        match state {
            HerdrState::Ready => Self::Ready,
            HerdrState::NotInstalled => Self::NotInstalled,
            HerdrState::NotRunning => Self::NotRunning,
            _ => Self::Unknown,
        }
    }
}

impl From<AdeState> for HerdrStanding {
    fn from(state: AdeState) -> Self {
        match state {
            AdeState::Available => Self::Ready,
            AdeState::UnsupportedVersion => Self::TooOld,
            AdeState::NotInstalled => Self::NotInstalled,
            AdeState::NotRunning => Self::NotRunning,
            _ => Self::Unknown,
        }
    }
}

impl HerdrStanding {
    pub fn need(self) -> Option<HerdrNeed> {
        match self {
            Self::NotInstalled => Some(HerdrNeed::Install),
            Self::NotRunning => Some(HerdrNeed::Start),
            Self::Ready | Self::TooOld | Self::Unknown => None,
        }
    }
}

impl HostStatus {
    pub fn herdr_need(self) -> Option<HerdrNeed> {
        match self {
            Self::Troubled(HostTrouble::HerdrMissing) => Some(HerdrNeed::Install),
            Self::Troubled(HostTrouble::HerdrStopped) => Some(HerdrNeed::Start),
            _ => None,
        }
    }
}

impl HerdrOnHost {
    pub(crate) async fn read(connection: &Connection) -> Result<Self, Error> {
        let (setup, ades) = tokio::join!(connection.herdr_setup(), connection.ades());
        let ades = match ades {
            Err(Error::HostTooOld) => None,
            ades => Some(ades?),
        };
        let herdr = ades.and_then(|ades| ades.into_iter().find(|ade| ade.id.as_str() == HERDR));
        let seen = herdr.as_ref().map(|herdr| HerdrStanding::from(herdr.state));
        let version = herdr.and_then(|herdr| herdr.version);
        match (setup, seen) {
            (Ok(setup), seen) => {
                let standing = match seen == Some(HerdrStanding::TooOld) {
                    true => HerdrStanding::TooOld,
                    false => setup.herdr.into(),
                };
                Ok(Self {
                    standing,
                    version,
                    host_can_set_up: !is_unsupported(standing, &setup.phase),
                    phase: setup.phase,
                })
            }
            (Err(Error::HostTooOld), Some(standing)) => Ok(Self {
                standing,
                version,
                phase: HerdrSetupPhase::Idle,
                host_can_set_up: false,
            }),
            (Err(error), _) => Err(error),
        }
    }

    pub fn is_being_set_up(&self) -> bool {
        matches!(
            self.phase,
            HerdrSetupPhase::Installing | HerdrSetupPhase::Starting
        )
    }

    pub fn failure(&self) -> Option<(HerdrSetupFailure, Option<&str>)> {
        match &self.phase {
            HerdrSetupPhase::Failed { reason, detail } => {
                let is_about_installing = *reason == HerdrSetupFailure::SystemUnsupported;
                let is_past = is_about_installing && self.standing != HerdrStanding::NotInstalled;
                (!is_past).then_some((*reason, detail.as_deref()))
            }
            _ => None,
        }
    }
}

fn is_unsupported(standing: HerdrStanding, phase: &HerdrSetupPhase) -> bool {
    let unsupported = HerdrSetupFailure::SystemUnsupported;
    standing == HerdrStanding::NotInstalled
        && matches!(phase, HerdrSetupPhase::Failed { reason, .. } if *reason == unsupported)
}

impl HerdrUpkeep {
    pub fn is_being_set_up(&self) -> bool {
        let known = self.now.known.as_ref();
        self.asked == Some(SettingChange::UnderWay)
            || known.is_some_and(HerdrOnHost::is_being_set_up)
    }

    pub fn under_way(&self) -> Option<HerdrNeed> {
        let known = self.now.known.as_ref().filter(|_| self.is_being_set_up())?;
        Some(match known.phase {
            HerdrSetupPhase::Starting => HerdrNeed::Start,
            HerdrSetupPhase::Installing => HerdrNeed::Install,
            _ => known.standing.need().unwrap_or(HerdrNeed::Install),
        })
    }

    pub(crate) fn is_ready(&self) -> bool {
        let known = self.now.known.as_ref();
        known.is_some_and(|known| known.standing == HerdrStanding::Ready)
    }

    pub(crate) fn set_up(&mut self) -> bool {
        let may = !self.is_being_set_up() && !self.update.is_under_way();
        if may {
            self.asked = Some(SettingChange::UnderWay);
        }
        may
    }

    pub(crate) fn set_up_answered(&mut self, answer: Result<HerdrSetup, UpkeepTrouble>) {
        self.asked = answer
            .as_ref()
            .err()
            .copied()
            .map(SettingChange::NotChanged);
        if let (Ok(setup), Some(known)) = (answer, &mut self.now.known) {
            known.standing = setup.herdr.into();
            known.host_can_set_up = !is_unsupported(known.standing, &setup.phase);
            known.phase = setup.phase;
        }
        self.now.ask();
    }

    pub(crate) fn read(&mut self, read: Result<HerdrOnHost, UpkeepTrouble>) {
        if !self.now.finish(read) {
            return;
        }
        let was_unsure = self.asked == Some(SettingChange::NotChanged(UpkeepTrouble::Unsure));
        if self.is_ready() || was_unsure {
            self.asked = None;
        }
    }

    pub(crate) fn start_update(&mut self) -> bool {
        !self.is_being_set_up() && self.update.start()
    }

    pub(crate) fn update_answered(&mut self, answer: Result<HerdrUpdateProgress, UpkeepTrouble>) {
        if self.update.answered(answer) {
            self.now.ask();
        }
    }

    pub(crate) fn update_read(&mut self, read: Result<HerdrUpdateProgress, UpkeepTrouble>) {
        if self.update.progress_read(read) {
            self.now.ask();
        }
    }

    pub(crate) fn leave(&mut self) {
        let unsure = SettingChange::NotChanged(UpkeepTrouble::Unsure);
        self.asked
            .take_if(|asked| *asked != SettingChange::UnderWay && *asked != unsure);
        self.update.leave();
    }

    pub(crate) fn looks_again_after(&self, is_open: bool) -> Option<Duration> {
        if !self.now.is_settled() {
            return None;
        }
        if self.is_being_set_up() {
            return Some(WHILE_SETTING_UP);
        }
        (is_open && !self.is_ready()).then_some(UNTIL_READY)
    }
}
