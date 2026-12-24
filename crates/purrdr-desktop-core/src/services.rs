use std::io;
use std::sync::Arc;

use purrdr_relay_client::{Client, Credentials, Error, Stage};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::{mpsc, oneshot};
use tokio::task::spawn_blocking;

use crate::hosts::{HostId, HostStatus, PairingFailure, PairingLink, VerificationCode};
use crate::secrets::{SecretStore, SecretStoreFailed, SystemSecretStore};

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
    Checked(HostId, HostStatus),
    Removed(HostId, Result<StillOnHost, SecretStoreFailed>),
    LeftBehind,
}

pub(crate) enum Progress {
    NotALink,
    WaitingForApproval(VerificationCode),
    Saving,
    Saved(HostId),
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
    client: Arc<Client>,
    secrets: Arc<dyn SecretStore>,
    device_name: Arc<str>,
}

impl Reach {
    pub async fn check(self, host: HostId, reporter: Reporter) {
        let status = match self.load(&host).await {
            Ok(Some(_)) => HostStatus::Ready,
            Ok(None) => HostStatus::CredentialsMissing,
            Err(SecretStoreFailed) => HostStatus::CredentialsUnreadable,
        };
        reporter.report(Event::Checked(host, status));
    }

    pub async fn pair(
        self,
        attempt: u64,
        link: PairingLink,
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
            Err(Error::InvalidLink) => return report(Progress::NotALink),
            Err(error) => return report(Progress::Failed(failure(error))),
        };
        let credentials = loop {
            let stage = tokio::select! {
                biased;
                _ = &mut cancelled => {
                    if let Some(credentials) = pairing.cancel().await
                        && self.revoke(&credentials).await
                    {
                        reporter.report(Event::LeftBehind);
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
                Some(Err(error)) => return report(Progress::Failed(failure(error))),
                None => return report(Progress::Failed(PairingFailure::Unknown)),
            }
        };
        report(Progress::Saving);
        match self.save(&host, &credentials).await {
            Ok(()) => report(Progress::Saved(host)),
            Err(SecretStoreFailed) => {
                let left_on_host = self.revoke(&credentials).await;
                let _ = self.delete(&host).await;
                report(Progress::Failed(PairingFailure::NotSaved { left_on_host }));
            }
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
            reporter.report(Event::LeftBehind);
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

    async fn load(&self, host: &HostId) -> Result<Option<Credentials>, SecretStoreFailed> {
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

fn failure(error: Error) -> PairingFailure {
    match error {
        Error::LinkExpired | Error::LinkRefused => PairingFailure::LinkNotAccepted,
        Error::Denied => PairingFailure::Denied,
        Error::NoApprover => PairingFailure::NoApprover,
        Error::HostMismatch => PairingFailure::DifferentHost,
        Error::HostUpdateRequired | Error::HostTooOld | Error::VersionUnsupported => {
            PairingFailure::HostTooOld
        }
        Error::HostOffline => PairingFailure::HostOffline,
        Error::RelayUnreachable => PairingFailure::RelayUnreachable,
        Error::RelayBusy => PairingFailure::RelayBusy,
        Error::DeviceLimit => PairingFailure::TooManyDevices,
        Error::HostBusy => PairingFailure::HostBusy,
        _ => PairingFailure::Unknown,
    }
}
