use std::io;
use std::sync::Arc;

use purrdr_relay_client::{Client, Credentials, Delivery, StopReport};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::mpsc;
use tokio::task::spawn_blocking;

use crate::adding::{Attempt, Progress};
use crate::cause::Cause;
use crate::hosts::HostId;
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
    Pairing(Attempt, Progress),
    Watched(HostId, u64, News),
    Removed(HostId, Result<StillOnHost, SecretStoreFailed>),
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
    pub device_name: Arc<str>,
}

impl Reach {
    pub async fn remove(self, host: HostId, reporter: Reporter) {
        let still_on_host = self.revoke_saved(&host).await;
        let removed = self.delete(&host).await.map(|()| still_on_host);
        reporter.report(Event::Removed(host, removed));
    }

    pub async fn revoke_saved(&self, host: &HostId) -> StillOnHost {
        match self.load(host).await {
            Ok(Some(credentials)) => self.revoke(&credentials).await,
            Ok(None) | Err(SecretStoreFailed) => true,
        }
    }

    pub async fn revoke(&self, credentials: &Credentials) -> StillOnHost {
        self.client.revoke(credentials).await.is_err()
    }

    pub async fn save(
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

    pub async fn delete(&self, host: &HostId) -> Result<(), SecretStoreFailed> {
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
