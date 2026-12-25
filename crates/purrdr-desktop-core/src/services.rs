use std::io;
use std::sync::Arc;

use purrdr_relay_client::{Client, Credentials, Delivery, Stage, StopReport};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::{mpsc, oneshot};
use tokio::task::spawn_blocking;

use crate::cause::{Cause, LineTrouble, NotPaired};
use crate::hosts::{HostId, PairingFailure, PairingLink, VerificationCode};
use crate::requests::{Answered, RequestNews};
use crate::secrets::{SecretStore, SecretStoreFailed, SystemSecretStore};
use crate::terminal_session::TerminalNews;
use crate::watch::News;
use crate::{ChatKey, OutgoingId};

const UNNAMED_COMPUTER: &str = "Computer";
const WORKERS: usize = 2;

pub struct Services {
    pub(crate) handle: Handle,
    pub(crate) reach: Reach,
    runtime: Option<Runtime>,
}

impl Services {
    pub fn system() -> io::Result<Self> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .enable_all()
            .build()?;
        let device_name = gethostname::gethostname()
            .to_string_lossy()
            .trim_end_matches(".local")
            .to_owned();
        let mut services = Self::new(
            runtime.handle().clone(),
            Client::new(),
            Arc::new(SystemSecretStore),
            &device_name,
        );
        services.runtime = Some(runtime);
        Ok(services)
    }

    pub fn new(
        handle: Handle,
        client: Client,
        secrets: Arc<dyn SecretStore>,
        device_name: &str,
    ) -> Self {
        let device_name = if device_name.is_empty() {
            UNNAMED_COMPUTER
        } else {
            device_name
        };
        Self {
            handle,
            reach: Reach {
                client: Arc::new(client),
                secrets,
                device_name: device_name.into(),
            },
            runtime: None,
        }
    }
}

impl Drop for Services {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

pub struct Update(pub(crate) Event);

pub struct Updates(pub(crate) mpsc::UnboundedReceiver<Update>);

impl Updates {
    pub async fn next(&mut self) -> Option<Update> {
        self.0.recv().await
    }
}

pub(crate) enum Event {
    Pairing(u64, Progress),
    Watched(HostId, u64, News),
    Removed(HostId, Result<StillOnHost, SecretStoreFailed>),
    LeftBehind(Option<HostId>),
    SettingsWritten,
    Terminal(u64, TerminalNews),
    Request(RequestNews),
    Finished(HostId, u64, Errand),
}

pub(crate) enum Errand {
    Sent(ChatKey, OutgoingId, Result<Delivery, Cause>),
    Stopped(ChatKey, Result<StopReport, Cause>),
    Answered(Answered),
}

pub(crate) enum Progress {
    NotALink,
    WaitingForApproval(VerificationCode),
    Saving,
    Saved(HostId),
    Replaced(HostId),
    Failed(PairingFailure),
}

pub(crate) type StillOnHost = bool;

#[derive(Clone)]
pub(crate) struct Reporter(pub(crate) mpsc::UnboundedSender<Update>);

impl Reporter {
    pub fn report(&self, event: Event) {
        let _ = self.0.send(Update(event));
    }
}

#[derive(Clone)]
pub(crate) struct Reach {
    pub client: Arc<Client>,
    secrets: Arc<dyn SecretStore>,
    device_name: Arc<str>,
}

impl Reach {
    pub async fn pair(
        self,
        attempt: u64,
        link: PairingLink,
        known: Vec<HostId>,
        mut cancelled: oneshot::Receiver<()>,
        reporter: Reporter,
    ) {
        let report = |progress| reporter.report(Event::Pairing(attempt, progress));
        let host = HostId::new();
        if self.load(&host).await.is_err() {
            return report(Progress::Failed(PairingFailure::NoSecureStorage));
        }
        let mut pairing = match self.client.pair(link.as_str(), &self.device_name) {
            Ok(pairing) => pairing,
            Err(error) => {
                return report(match Cause::from(error) {
                    Cause::NotPaired(NotPaired::NotALink) => Progress::NotALink,
                    cause => Progress::Failed(cause.into()),
                });
            }
        };
        let credentials = loop {
            let stage = tokio::select! {
                biased;
                _ = &mut cancelled => {
                    if let Some(credentials) = pairing.cancel().await
                        && self.revoke(&credentials).await
                    {
                        reporter.report(Event::LeftBehind(None));
                    }
                    return;
                }
                stage = pairing.next() => stage,
            };
            match stage {
                Some(Ok(Stage::WaitingForApproval { verification_code })) => report(
                    Progress::WaitingForApproval(VerificationCode::new(verification_code)),
                ),
                Some(Ok(Stage::Approved(credentials))) => break credentials,
                Some(Ok(_)) => {}
                Some(Err(error)) => return report(Progress::Failed(Cause::from(error).into())),
                None => return report(Progress::Failed(PairingFailure::Unknown)),
            }
        };
        report(Progress::Saving);
        if let Some((host, old)) = self.already_known(&credentials, known).await {
            return self
                .replace(attempt, host, old, credentials, reporter)
                .await;
        }
        match self.save(&host, &credentials).await {
            Ok(()) => report(Progress::Saved(host)),
            Err(SecretStoreFailed) => {
                let left_on_host = self.revoke(&credentials).await;
                let _ = self.delete(&host).await;
                report(Progress::Failed(PairingFailure::NotSaved { left_on_host }));
            }
        }
    }

    async fn already_known(
        &self,
        credentials: &Credentials,
        known: Vec<HostId>,
    ) -> Option<(HostId, Credentials)> {
        for host in known {
            if let Ok(Some(saved)) = self.load(&host).await
                && saved.is_same_host(credentials)
            {
                return Some((host, saved));
            }
        }
        None
    }

    async fn replace(
        self,
        attempt: u64,
        host: HostId,
        old: Credentials,
        new: Credentials,
        reporter: Reporter,
    ) {
        let report = |progress| reporter.report(Event::Pairing(attempt, progress));
        let unused = if let Err(error) = self.client.connect(&new).await {
            report(Progress::Failed(Cause::from(error).into()));
            new
        } else if self.save(&host, &new).await.is_err() {
            let _ = self.save(&host, &old).await;
            let left_on_host = self.revoke(&new).await;
            return report(Progress::Failed(PairingFailure::NotSaved { left_on_host }));
        } else {
            report(Progress::Replaced(host.clone()));
            old
        };
        if self.revoke(&unused).await {
            reporter.report(Event::LeftBehind(Some(host)));
        }
    }

    pub async fn undo(self, attempt: u64, host: HostId, reporter: Reporter) {
        let left_on_host = self.revoke_saved(&host).await;
        let _ = self.delete(&host).await;
        reporter.report(Event::Pairing(
            attempt,
            Progress::Failed(PairingFailure::NotSaved { left_on_host }),
        ));
    }

    pub async fn discard(self, host: HostId, reporter: Reporter) {
        let left_on_host = self.revoke_saved(&host).await;
        let _ = self.delete(&host).await;
        if left_on_host {
            reporter.report(Event::LeftBehind(None));
        }
    }

    pub async fn remove(self, host: HostId, reporter: Reporter) {
        let still_on_host = self.revoke_saved(&host).await;
        let removed = self.delete(&host).await.map(|()| still_on_host);
        reporter.report(Event::Removed(host, removed));
    }

    async fn revoke_saved(&self, host: &HostId) -> StillOnHost {
        match self.load(host).await {
            Ok(Some(credentials)) => self.revoke(&credentials).await,
            Ok(None) | Err(SecretStoreFailed) => true,
        }
    }

    async fn revoke(&self, credentials: &Credentials) -> StillOnHost {
        self.client.revoke(credentials).await.is_err()
    }

    async fn save(
        &self,
        host: &HostId,
        credentials: &Credentials,
    ) -> Result<(), SecretStoreFailed> {
        let secret = credentials.to_secret_string().into_bytes();
        self.secrets(host, move |secrets, name| {
            secrets.save(name, &secret)?;
            match secrets.load(name)? {
                Some(saved) if saved == secret => Ok(()),
                _ => Err(SecretStoreFailed),
            }
        })
        .await
    }

    pub async fn load(&self, host: &HostId) -> Result<Option<Credentials>, SecretStoreFailed> {
        let secret = self
            .secrets(host, |secrets, name| secrets.load(name))
            .await?;
        Ok(secret
            .and_then(|secret| String::from_utf8(secret).ok())
            .and_then(|secret| Credentials::from_secret_string(&secret)))
    }

    async fn delete(&self, host: &HostId) -> Result<(), SecretStoreFailed> {
        self.secrets(host, |secrets, name| secrets.delete(name))
            .await
    }

    async fn secrets<T: Send + 'static>(
        &self,
        host: &HostId,
        work: impl FnOnce(&dyn SecretStore, &str) -> Result<T, SecretStoreFailed> + Send + 'static,
    ) -> Result<T, SecretStoreFailed> {
        let secrets = self.secrets.clone();
        let name = host.as_str().to_owned();
        spawn_blocking(move || work(&*secrets, &name))
            .await
            .unwrap_or(Err(SecretStoreFailed))
    }
}

impl From<Cause> for PairingFailure {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::NotPaired(NotPaired::LinkNotAccepted) => Self::LinkNotAccepted,
            Cause::NotPaired(NotPaired::Denied) => Self::Denied,
            Cause::NotPaired(NotPaired::NoApprover) => Self::NoApprover,
            Cause::DifferentHost => Self::DifferentHost,
            Cause::HostTooOld => Self::HostTooOld,
            Cause::Line(LineTrouble::HostOffline) => Self::HostOffline,
            Cause::Line(LineTrouble::RelayUnreachable) => Self::RelayUnreachable,
            Cause::Line(LineTrouble::RelayBusy) => Self::RelayBusy,
            Cause::Line(LineTrouble::TooManyDevices) => Self::TooManyDevices,
            Cause::HostBusy => Self::HostBusy,
            Cause::Line(LineTrouble::Lost | LineTrouble::Removed)
            | Cause::Herdr(_)
            | Cause::Refused(_)
            | Cause::NotPaired(NotPaired::NotALink)
            | Cause::OutcomeUnknown
            | Cause::Unknown => Self::Unknown,
        }
    }
}
