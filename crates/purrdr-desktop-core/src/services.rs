use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use purrdr_relay_client::{
    Client, CloudflareError, CloudflareToken, Credentials, HostInstallation, SshDestination,
    SshSettings, TrafficMeter,
};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::{Mutex as Turn, OwnedMutexGuard, mpsc};
use tokio::task::spawn_blocking;
use tokio::time::{Instant, sleep};

use crate::absences::ToCount;
use crate::adding::{Attempt, Progress};
use crate::attachments::{AttachmentId, NotAttached};
use crate::background::WorkflowSeen;
use crate::chat_view::Reloads;
use crate::chats::ChatKey;
use crate::cloudflare::{CloudflareDoor, PublicCloudflare};
use crate::connection_test::TestNews;
use crate::connections::SignInKey;
use crate::editing::EditNews;
use crate::file_kind::HostPath;
use crate::github::{GitHub, PublicGitHub};
use crate::host_files::FileProgress;
use crate::host_keys::{HostKeyBook, HostKeys};
use crate::host_setup::SetupStopped;
use crate::hosts::HostId;
use crate::new_devices::NewDeviceWait;
use crate::new_version::{Build, CheckFailure, NewVersion, ToCheck};
use crate::offline::Shelved;
use crate::pages::PageNews;
use crate::relay_access::{RelayChanged, RelayJoined, device_of};
use crate::relay_setup::{ReadyRelay, SetupNews};
use crate::relay_upkeep::RelayTended;
use crate::reminders::ToRemind;
use crate::requests::RequestNews;
use crate::runner::Done;
use crate::secrets::{Asking, SecretStore, SecretStoreFailed, SystemSecretStore};
use crate::tailscale::{AskedToSignIn, SignInsAsked, SigningIn, TailscaleSignInKey};
use crate::terminal_session::TerminalNews;
use crate::this_computer::ThisComputer;
use crate::transfers::{TransferId, TransferNews};
use crate::watch::News;
use crate::{Typed, Viewer};

const UNNAMED_COMPUTER: &str = "Computer";
const WORKERS: usize = 2;
const RELAY_TOKEN: &str = "cloudflare-token:";
const READ_RELAY_AGAIN: Duration = Duration::from_secs(30);
const SSH_HOST_KEYS: &str = "ssh_known_hosts";

pub(crate) type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

pub struct Services {
    pub(crate) handle: Handle,
    pub(crate) reach: Reach,
    pub(crate) clock: Clock,
    pub(crate) build: Build,
    pub(crate) temporary: PathBuf,
    pub(crate) local_folder: Option<PathBuf>,
    pub(crate) sign_ins: Option<SignInsAsked>,
    pub(crate) cloudflare: Arc<dyn CloudflareDoor>,
    github: Arc<dyn GitHub>,
    runtime: Option<Runtime>,
}

impl Services {
    pub fn system(folder: Option<&Path>) -> io::Result<Self> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .enable_all()
            .build()?;
        let device_name = gethostname::gethostname()
            .to_string_lossy()
            .trim_end_matches(".local")
            .to_owned();
        let (client, sign_ins) = Self::client(folder, runtime.handle());
        let mut services = Self::new(
            runtime.handle().clone(),
            client,
            Arc::new(SystemSecretStore),
            Arc::new(PublicGitHub),
            &device_name,
        );
        services.sign_ins = sign_ins;
        services.runtime = Some(runtime);
        Ok(services.with_host_keys_in(folder))
    }

    pub fn client(folder: Option<&Path>, handle: &Handle) -> (Client, Option<SignInsAsked>) {
        let Some(folder) = folder else {
            return (Client::new(), None);
        };
        let settings = ssh_settings(folder);
        let (settings, mut sign_ins) = settings.with_tailscale_sign_ins();
        let (ask, asked) = mpsc::unbounded_channel();
        handle.spawn(async move {
            while let Some(sign_in) = sign_ins.next().await {
                if ask.send(sign_in.into()).is_err() {
                    return;
                }
            }
        });
        let client = Client::with_ssh(HostInstallation::in_home(), settings);
        (client, Some(asked))
    }

    pub fn new(
        handle: Handle,
        client: Client,
        secrets: Arc<dyn SecretStore>,
        github: Arc<dyn GitHub>,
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
                client: Arc::new(client.including_other_sources().reading_agent_messages()),
                secrets,
                device_name: device_name.into(),
                turns: Arc::default(),
                last_read: Arc::default(),
                may_share: Arc::default(),
                revoked: Arc::default(),
                leaving: Arc::default(),
                signing_in: SigningIn::default(),
                host_keys: HostKeyBook::default(),
            },
            clock: Arc::new(SystemTime::now),
            build: Build::current(),
            temporary: std::env::temp_dir(),
            local_folder: None,
            sign_ins: None,
            cloudflare: Arc::new(PublicCloudflare),
            github,
            runtime: None,
        }
    }

    pub fn with_clock(mut self, clock: impl Fn() -> SystemTime + Send + Sync + 'static) -> Self {
        self.clock = Arc::new(clock);
        self
    }

    pub fn with_sign_ins(mut self, sign_ins: SignInsAsked) -> Self {
        self.sign_ins = Some(sign_ins);
        self
    }

    pub fn with_cloudflare(mut self, cloudflare: Arc<dyn CloudflareDoor>) -> Self {
        self.cloudflare = cloudflare;
        self
    }

    pub fn with_host_keys(mut self, keys: Arc<dyn HostKeys>) -> Self {
        self.reach.host_keys = HostKeyBook::new(keys);
        self
    }

    pub fn with_host_keys_in(self, folder: Option<&Path>) -> Self {
        match folder {
            Some(folder) => {
                let settings = ssh_settings(folder);
                self.with_host_keys(Arc::new(settings))
            }
            None => self,
        }
    }

    pub fn with_build(mut self, version: &str, installer: &'static str) -> Self {
        self.build = Build::new(version, installer);
        self
    }

    pub fn with_temporary_folder(mut self, folder: PathBuf) -> Self {
        self.temporary = folder;
        self
    }

    pub fn with_local_folder(mut self, folder: Option<PathBuf>) -> Self {
        self.local_folder = folder;
        self
    }

    pub(crate) fn to_check(&self) -> ToCheck {
        ToCheck {
            github: self.github.clone(),
            build: self.build.clone(),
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

impl Update {
    pub fn brings_offline_copy(&self) -> bool {
        matches!(&self.0, Event::Offline(shelved) if shelved.is_copy())
    }
}

impl Updates {
    pub async fn next(&mut self) -> Option<Update> {
        self.0.recv().await
    }
}

pub(crate) enum Event {
    Adding(Attempt, Progress),
    Editing(Attempt, EditNews),
    RelayChanged(RelayChanged),
    Tested(u64, TestNews),
    ThisComputer(ThisComputer),
    Watched(HostId, u64, Instant, News),
    Removed(SignInKey, Result<StillOnHost, SecretStoreFailed>),
    SettingsWritten,
    DayPassed,
    VersionChecked(Result<Option<NewVersion>, CheckFailure>),
    Terminal(u64, TerminalNews),
    Request(RequestNews),
    AbsenceCounted(ToCount),
    WaitCounted(ToRemind),
    Offline(Shelved),
    KeepsOfflineNow,
    WaitedInLine(HostId),
    LogExported(PathBuf, bool),
    CaughtUpWasTold(Viewer, u64),
    MessageIsLate(u64),
    NewChatWaited(u64),
    SettingsWaited(u64),
    CommandsWaited(u64),
    FileWasRead(ChatKey, AttachmentId, Result<Arc<[u8]>, NotAttached>),
    UploadWentOn(ChatKey, u64, u64),
    SecondPassed,
    ToolsWaited(u64),
    LookAgain,
    ReloadTakesLong(Reloads, u64),
    WaitedToStop(ChatKey, u64),
    NotesAreDue,
    NewDeviceWaited(NewDeviceWait),
    AskedToSignIn(AskedToSignIn),
    SignInOver(TailscaleSignInKey),
    UpkeepWaited(HostId, u64),
    HostServiceRemoved(HostId, Result<Vec<String>, SetupStopped>),
    Finished(HostId, u64, Done),
    FileWentOn(HostPath, u64, FileProgress),
    Page(u64, PageNews),
    Workflow(u64, WorkflowSeen),
    LeftBehind(HostId),
    HostKeyStays(String),
    Transfer(TransferId, TransferNews),
    StatusBarIsDue(u64),
    RelaySetup(u64, SetupNews),
    RelayTokenKept(u64, Box<ReadyRelay>, Result<(), SecretStoreFailed>),
    RelayTokenDeleted(String, Result<(), SecretStoreFailed>),
    RelayTokenChecked(String, Result<CloudflareToken, CloudflareError>),
    RelayTokenGone(String),
    RelayLookedAt(String, Option<String>),
    RelayFound(SignInKey, String),
    RelayNotRead(SignInKey),
    RelayTended(u64, String, RelayTended),
    RelaysAreDue,
    Metered(HostId, TrafficMeter),
    TrafficIsDue,
    UsageIsDue,
    WaitedForRelayOnHost(u64),
    RelayJoined(u64, HostId, RelayJoined),
}

pub(crate) type StillOnHost = bool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Removing {
    Connection,
    Host,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sharing {
    Nobody,
    Somebody,
    Unknown,
}

#[derive(Clone)]
pub(crate) struct Reporter(pub(crate) mpsc::UnboundedSender<Update>);

impl Reporter {
    pub fn report(&self, event: Event) {
        let _ = self.0.send(Update(event));
    }
}

fn ssh_settings(folder: &Path) -> SshSettings {
    SshSettings::new(folder.join(SSH_HOST_KEYS))
}

fn relay_token_name(account: &str) -> String {
    format!("{RELAY_TOKEN}{account}")
}

#[derive(Clone)]
pub(crate) struct Reach {
    pub client: Arc<Client>,
    secrets: Arc<dyn SecretStore>,
    pub device_name: Arc<str>,
    turns: Arc<Mutex<HashMap<SignInKey, Arc<Turn<()>>>>>,
    last_read: Arc<Mutex<HashMap<SignInKey, Vec<u8>>>>,
    may_share: Arc<Mutex<Vec<SignInKey>>>,
    revoked: Arc<Mutex<HashSet<String>>>,
    leaving: Arc<Turn<()>>,
    pub signing_in: SigningIn,
    pub host_keys: HostKeyBook,
}

impl Reach {
    pub async fn remove(self, key: SignInKey, what: Removing, reporter: Reporter) {
        let saved_for = self.host_keys.saved_for(&key);
        let (signed_in_at, removed) = self.leave_and_delete(&key, what).await;
        let is_gone = removed.is_ok();
        if is_gone {
            self.host_keys.is_gone(&key);
            self.host_keys
                .leaves(&key, saved_for.into_iter().chain(signed_in_at));
        }
        reporter.report(Event::Removed(key.clone(), removed));
        if is_gone {
            self.forget_host_keys(&reporter).await;
        }
    }

    async fn leave_and_delete(
        &self,
        key: &SignInKey,
        what: Removing,
    ) -> (
        Option<SshDestination>,
        Result<StillOnHost, SecretStoreFailed>,
    ) {
        let _turn = self.turn(key).await;
        let may_share = self.may_share_mut().iter().any(|it| it.host == key.host);
        let _one_at_a_time = match may_share {
            true => Some(self.leaving.lock().await),
            false => None,
        };
        let mut signed_in_at = None;
        let still_on_host = match self.load(key, Asking::IfNeeded).await {
            Ok(Some(kept)) => {
                signed_in_at = kept.ssh_destination().cloned();
                self.leave(key, &kept, what).await
            }
            Ok(None) | Err(SecretStoreFailed) => true,
        };
        let removed = self.delete(key).await.map(|()| still_on_host);
        (signed_in_at, removed)
    }

    async fn leave(&self, key: &SignInKey, kept: &Credentials, what: Removing) -> StillOnHost {
        let device = device_of(kept);
        if device.is_some_and(|device| self.revoked().contains(&device)) {
            return false;
        }
        let sharing = self.sharing(kept, &key.host, Some(key)).await;
        if what == Removing::Connection && sharing != Sharing::Nobody {
            return sharing == Sharing::Unknown;
        }
        if self.client.revoke(kept).await.is_ok() {
            self.revoked().extend(device_of(kept));
            return false;
        }
        sharing != Sharing::Somebody
    }

    pub async fn forget(self, key: SignInKey) {
        let _turn = self.turn(&key).await;
        let _ = self.delete(&key).await;
    }

    fn revoked(&self) -> MutexGuard<'_, HashSet<String>> {
        self.revoked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn may_share(&self, keys: Vec<SignInKey>) {
        *self.may_share_mut() = keys;
    }

    fn may_share_mut(&self) -> MutexGuard<'_, Vec<SignInKey>> {
        self.may_share
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    async fn sharing(&self, kept: &Credentials, host: &HostId, but: Option<&SignInKey>) -> Sharing {
        let keys = self.may_share_mut().clone();
        let others = |key: &SignInKey| key.host == *host && Some(key) != but;
        let device = device_of(kept);
        let mut sharing = Sharing::Nobody;
        for key in keys.into_iter().filter(others) {
            match self.load(&key, Asking::Never).await {
                Ok(Some(other)) if device_of(&other) == device => return Sharing::Somebody,
                Ok(_) => {}
                Err(SecretStoreFailed) => sharing = Sharing::Unknown,
            }
        }
        sharing
    }

    pub async fn turn(&self, key: &SignInKey) -> OwnedMutexGuard<()> {
        let turn = {
            let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
            turns.entry(key.clone()).or_default().clone()
        };
        turn.lock_owned().await
    }

    pub async fn revoke(&self, credentials: &Credentials, host: Option<&HostId>) -> StillOnHost {
        let sharing = match host {
            Some(host) => self.sharing(credentials, host, None).await,
            None => Sharing::Nobody,
        };
        match sharing {
            Sharing::Nobody => self.client.revoke(credentials).await.is_err(),
            Sharing::Somebody => false,
            Sharing::Unknown => true,
        }
    }

    pub async fn save(
        &self,
        key: &SignInKey,
        credentials: &Credentials,
    ) -> Result<(), SecretStoreFailed> {
        let secret = credentials.to_secret_string().into_bytes();
        self.write(key.secret_name(), secret.clone()).await?;
        self.last_read().insert(key.clone(), secret);
        Ok(())
    }

    async fn write(&self, name: String, secret: Vec<u8>) -> Result<(), SecretStoreFailed> {
        self.secrets(name, move |secrets, name| {
            secrets.save(name, &secret)?;
            match secrets.load(name)? {
                Some(saved) if saved == secret => Ok(()),
                _ => Err(SecretStoreFailed),
            }
        })
        .await
    }

    pub async fn keep_relay_token(
        &self,
        account: &str,
        token: &Typed,
    ) -> Result<(), SecretStoreFailed> {
        let secret = token.text().trim().as_bytes().to_vec();
        self.write(relay_token_name(account), secret).await
    }

    pub async fn relay_token(
        &self,
        account: &str,
        asking: Asking,
    ) -> Result<Option<Typed>, SecretStoreFailed> {
        let load = move |secrets: &dyn SecretStore, name: &str| match asking {
            Asking::IfNeeded => secrets.load(name),
            Asking::Never => secrets.load_quietly(name),
        };
        let secret = self.secrets(relay_token_name(account), load).await?;
        Ok(secret
            .and_then(|secret| String::from_utf8(secret).ok())
            .map(Typed::new))
    }

    pub async fn delete_relay_token(&self, account: &str) -> Result<(), SecretStoreFailed> {
        let delete = |secrets: &dyn SecretStore, name: &str| secrets.delete(name);
        self.secrets(relay_token_name(account), delete).await
    }

    pub async fn find_relay(self, key: SignInKey, reporter: Reporter) {
        match self.load(&key, Asking::Never).await {
            Ok(Some(credentials)) => {
                if let Some(relay) = credentials.relay_address() {
                    let relay = relay.trim_end_matches('/').to_owned();
                    reporter.report(Event::RelayFound(key, relay));
                }
            }
            Ok(None) => {}
            Err(SecretStoreFailed) => {
                sleep(READ_RELAY_AGAIN).await;
                reporter.report(Event::RelayNotRead(key));
            }
        }
    }

    pub async fn load(
        &self,
        key: &SignInKey,
        asking: Asking,
    ) -> Result<Option<Credentials>, SecretStoreFailed> {
        let load = move |secrets: &dyn SecretStore, name: &str| match asking {
            Asking::IfNeeded => secrets.load(name),
            Asking::Never => secrets.load_quietly(name),
        };
        let secret = match self.secrets(key.secret_name(), load).await {
            Ok(Some(secret)) => {
                self.last_read().insert(key.clone(), secret.clone());
                Some(secret)
            }
            Ok(None) => {
                self.last_read().remove(key);
                None
            }
            Err(failed) => match (asking, self.last_read().get(key)) {
                (Asking::Never, Some(secret)) => Some(secret.clone()),
                _ => return Err(failed),
            },
        };
        Ok(secret
            .and_then(|secret| String::from_utf8(secret).ok())
            .and_then(|secret| Credentials::from_secret_string(&secret)))
    }

    pub async fn delete(&self, key: &SignInKey) -> Result<(), SecretStoreFailed> {
        self.last_read().remove(key);
        self.secrets(key.secret_name(), |secrets, name| secrets.delete(name))
            .await
    }

    fn last_read(&self) -> MutexGuard<'_, HashMap<SignInKey, Vec<u8>>> {
        self.last_read
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    async fn secrets<T: Send + 'static>(
        &self,
        name: String,
        work: impl FnOnce(&dyn SecretStore, &str) -> Result<T, SecretStoreFailed> + Send + 'static,
    ) -> Result<T, SecretStoreFailed> {
        let secrets = self.secrets.clone();
        spawn_blocking(move || work(&*secrets, &name))
            .await
            .unwrap_or(Err(SecretStoreFailed))
    }
}
