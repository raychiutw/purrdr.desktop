use purrdr_relay_client::{
    Error, HostChange, HostInstall, HostRemoval, HostServicePresence, HostServiceRelease,
    HostSetupError, InstallStage, InstalledHostService, SshDestination, SshHost, SshLook,
};
use tokio::sync::oneshot;

use crate::adding::{Progress, Teller, is_another_host};
use crate::cause::{Cause, LineTrouble};
use crate::connections::SignInKey;
use crate::editing::has_moved;
use crate::secrets::Asking;
use crate::services::Reach;
use crate::{ConnectionMethod, HostServiceId, SshTrouble};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostSetup {
    Offered {
        destination: String,
        changes: Vec<HostChange>,
    },
    UnderWay {
        destination: String,
        step: InstallStep,
        was_cut_off: bool,
    },
    Installed {
        warnings: Vec<String>,
    },
    Stopped(SetupStopped),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InstallStep {
    Checking,
    Installing,
    Confirming,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupStopped {
    pub trouble: SetupTrouble,
    pub detail: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupTrouble {
    NotAllowedHere,
    NotDownloaded,
    NotVerified,
    CannotStartAtLogin,
    Failed,
    NotStarted,
    StillMissing,
    NotThereYet,
    NoLongerWaiting,
    CutOff,
    Unsure,
    AnotherHost,
    HostNotConfirmed,
    NothingInstalled,
    Ssh(SshTrouble),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupNext {
    FollowTheGuide,
    LookAgain,
    TryAgain,
}

pub(crate) struct ToRemoveService {
    pub key: SignInKey,
    pub method: ConnectionMethod,
    pub service: Option<HostServiceId>,
    pub destination: SshDestination,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceRemoval {
    UnderWay,
    Removed { warnings: Vec<String> },
    NotRemoved(SetupStopped),
}

impl InstallStep {
    pub const ALL: [Self; 3] = [Self::Checking, Self::Installing, Self::Confirming];
}

impl HostSetup {
    pub(crate) fn reaches(&mut self, stage: InstallStage) {
        if let Self::UnderWay {
            step, was_cut_off, ..
        } = self
        {
            match stage {
                InstallStage::Checking => *step = InstallStep::Checking,
                InstallStage::Installing => *step = InstallStep::Installing,
                InstallStage::Reconnecting => *was_cut_off = true,
                InstallStage::Confirming => *step = InstallStep::Confirming,
                _ => {}
            }
        }
    }

    pub fn may_go_on(&self) -> bool {
        match self {
            Self::Offered { .. } | Self::Installed { .. } => true,
            Self::UnderWay { .. } => false,
            Self::Stopped(stopped) => stopped.trouble.next() != SetupNext::FollowTheGuide,
        }
    }
}

impl SetupTrouble {
    pub fn next(self) -> SetupNext {
        match self {
            Self::NotAllowedHere => SetupNext::FollowTheGuide,
            Self::NotStarted | Self::NotThereYet | Self::NoLongerWaiting | Self::Unsure => {
                SetupNext::LookAgain
            }
            _ => SetupNext::TryAgain,
        }
    }
}

impl From<SetupTrouble> for SetupStopped {
    fn from(trouble: SetupTrouble) -> Self {
        Self {
            trouble,
            detail: None,
        }
    }
}

impl From<HostSetupError> for SetupStopped {
    fn from(error: HostSetupError) -> Self {
        Self {
            trouble: error.reason.into(),
            detail: error.detail,
        }
    }
}

impl From<Error> for SetupTrouble {
    fn from(error: Error) -> Self {
        match error {
            Error::HostUnsupported => Self::NotAllowedHere,
            Error::InstallNotDownloaded => Self::NotDownloaded,
            Error::InstallNotVerified => Self::NotVerified,
            Error::AutostartFailed => Self::CannotStartAtLogin,
            Error::OutcomeUnknown => Self::Unsure,
            error => match Cause::from(error) {
                Cause::Line(LineTrouble::Ssh(trouble)) => Self::Ssh(trouble),
                _ => Self::Failed,
            },
        }
    }
}

fn not_confirmed(cause: Cause) -> SetupTrouble {
    match cause {
        Cause::Line(LineTrouble::Ssh(trouble)) => SetupTrouble::Ssh(trouble),
        Cause::DifferentHost => SetupTrouble::AnotherHost,
        _ => SetupTrouble::HostNotConfirmed,
    }
}

fn is_ready(service: &InstalledHostService) -> Result<(), SetupStopped> {
    match service.is_running {
        true => Ok(()),
        false => Err(SetupTrouble::NotStarted.into()),
    }
}

impl Reach {
    async fn ask(&self, setup: HostSetup, teller: &Teller) -> bool {
        let (answer, agreed) = oneshot::channel();
        teller.tell(Progress::SettingUp(setup, answer));
        agreed.await.is_ok()
    }

    pub(crate) async fn set_up_over_ssh(
        &self,
        destination: &SshDestination,
        teller: &Teller,
    ) -> Result<bool, Error> {
        let host = match self.client.look_at_ssh_host(destination).await? {
            SshLook::Found(host) if host.service == HostServicePresence::NotInstalled => host,
            _ => return Err(Error::HostNotInstalled),
        };
        if !host.can_be_set_up() {
            let stopped = SetupTrouble::NotAllowedHere.into();
            return Ok(self.ask(HostSetup::Stopped(stopped), teller).await);
        }
        let offered = HostSetup::Offered {
            destination: destination.to_string(),
            changes: host.install_changes(),
        };
        if !self.ask(offered, teller).await {
            return Ok(false);
        }
        let mut last = None;
        loop {
            let result = match last.map(SetupTrouble::next) {
                Some(SetupNext::LookAgain) => self.look_for_the_service(destination).await,
                _ => self.install(&host, destination, teller).await,
            };
            let stopped = match result {
                Ok(warnings) => {
                    let installed = HostSetup::Installed { warnings };
                    return Ok(self.ask(installed, teller).await);
                }
                Err(stopped) => stopped,
            };
            let may_go_on = matches!(
                last,
                Some(
                    SetupTrouble::NoLongerWaiting
                        | SetupTrouble::NotThereYet
                        | SetupTrouble::Unsure
                )
            );
            let stopped = match stopped.trouble {
                SetupTrouble::StillMissing if may_go_on => SetupTrouble::NotThereYet.into(),
                _ => stopped,
            };
            last = Some(stopped.trouble);
            if !self.ask(HostSetup::Stopped(stopped), teller).await {
                return Ok(false);
            }
        }
    }

    async fn look_for_the_service(
        &self,
        destination: &SshDestination,
    ) -> Result<Vec<String>, SetupStopped> {
        let looked = self.client.look_at_ssh_host(destination).await;
        match looked.map_err(|_| SetupTrouble::Unsure)? {
            SshLook::Found(host) => match host.service {
                HostServicePresence::Installed(service) => {
                    is_ready(&service)?;
                    Ok(Vec::new())
                }
                HostServicePresence::NotInstalled => Err(SetupTrouble::StillMissing.into()),
            },
            SshLook::ConfirmHostKey(_) => Err(SetupTrouble::Unsure.into()),
        }
    }

    async fn install(
        &self,
        host: &SshHost,
        destination: &SshDestination,
        teller: &Teller,
    ) -> Result<Vec<String>, SetupStopped> {
        let under_way = HostSetup::UnderWay {
            destination: destination.to_string(),
            step: InstallStep::Checking,
            was_cut_off: false,
        };
        let (stops, stopped) = oneshot::channel();
        teller.tell(Progress::SettingUp(under_way, stops));
        let release = HostServiceRelease::latest_stable();
        let mut was_cut_off = false;
        let reaches = |stage| {
            was_cut_off |= matches!(stage, InstallStage::Reconnecting);
            teller.tell(Progress::InstallReached(stage));
        };
        let installing = self.client.install_host_service(host, &release, reaches);
        let installed = tokio::select! {
            biased;
            _ = stopped => return Err(SetupTrouble::NoLongerWaiting.into()),
            installed = installing => installed,
        };
        let installed = installed.map_err(|error| match SetupStopped::from(error) {
            SetupStopped {
                trouble: SetupTrouble::Ssh(_) | SetupTrouble::Failed,
                ..
            } if was_cut_off => SetupTrouble::CutOff.into(),
            stopped => stopped,
        })?;
        match installed {
            HostInstall::Installed { service, warnings } => {
                is_ready(&service)?;
                Ok(warnings)
            }
            HostInstall::AlreadyInstalled(service) => {
                is_ready(&service)?;
                Ok(Vec::new())
            }
            _ => Err(SetupTrouble::Unsure.into()),
        }
    }

    pub(crate) async fn remove_host_service(
        &self,
        to_remove: ToRemoveService,
    ) -> Result<Vec<String>, SetupStopped> {
        self.leads_to_the_host(&to_remove).await?;
        let looked = self.client.look_at_ssh_host(&to_remove.destination).await;
        let host = match looked.map_err(SetupTrouble::from)? {
            SshLook::Found(host) => host,
            SshLook::ConfirmHostKey(_) => {
                return Err(SetupTrouble::Ssh(SshTrouble::HostKeyUnknown).into());
            }
        };
        match self.client.remove_host_service(&host).await? {
            HostRemoval::Removed { warnings } => Ok(warnings),
            HostRemoval::WasNotInstalled => Err(SetupTrouble::NothingInstalled.into()),
            _ => Err(SetupTrouble::Unsure.into()),
        }
    }

    async fn leads_to_the_host(&self, to_remove: &ToRemoveService) -> Result<(), SetupTrouble> {
        let kept = self.load(&to_remove.key, Asking::IfNeeded).await;
        let credentials = match kept {
            Ok(Some(credentials)) if !has_moved(&to_remove.method, &credentials) => credentials,
            _ => return Err(SetupTrouble::HostNotConfirmed),
        };
        let answered = self
            .who_answers(&credentials)
            .await
            .map_err(not_confirmed)?;
        match is_another_host(to_remove.service.as_ref(), answered.as_ref()) {
            true => Err(SetupTrouble::AnotherHost),
            false => Ok(()),
        }
    }
}
