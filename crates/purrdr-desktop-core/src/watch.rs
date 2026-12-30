use std::future::pending;
use std::mem::replace;
use std::pin::pin;
use std::sync::{Arc, Weak};
use std::time::Duration;

use purrdr_relay_client::{
    Chat, Connection, ConnectionStatus, Conversation, ConversationChange, ConversationId,
    Credentials, Error, NewDeviceChange, RequestChange, SshDestination, SshJoin, Workspace,
    WorkspaceUpdates,
};
use tokio::sync::mpsc::{UnboundedReceiver, WeakSender};
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep, sleep_until};

use crate::adding::is_another_host;
use crate::cause::{Cause, HerdrTrouble, LineTrouble};
use crate::connections::SignInKey;
use crate::conversation::Change;
use crate::editing::{Sameness, has_moved};
use crate::requests::Abilities;
use crate::secrets::Asking;
use crate::services::{Event, Reach, Reporter};
use crate::{ConnectionKind, ConnectionMethod, HostId, HostServiceId, HostTrouble, SshTrouble};

const FIRST_RETRY: Duration = Duration::from_secs(5);
const LONGEST_RETRY: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(15);

pub(crate) enum News {
    SignedOut(SignedOut),
    CredentialsRead,
    Reached {
        connection: Weak<Connection>,
        read_only: bool,
        abilities: Abilities,
        service: Option<HostServiceId>,
    },
    Standing(Standing),
    Ended(HostTrouble),
    TakesLong,
    Chats(Vec<Chat>),
    Workspaces(Result<Vec<Workspace>, Cause>),
    ListedAgain,
    Conversation(ConversationId, Result<Change, Cause>),
    Request(RequestChange),
    NewDevices(NewDeviceChange),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SignedOut {
    Missing,
    Unreadable,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    Ready,
    Lost(Option<HostTrouble>),
    Refused(HostTrouble),
}

pub(crate) enum ToRead {
    ListAgain,
    Read(Option<ConversationId>),
    ReadAgain,
    Older,
    WorkspacesAgain,
}

pub(crate) struct ToWatch {
    pub key: SignInKey,
    pub method: ConnectionMethod,
    pub service: Option<HostServiceId>,
    pub generation: u64,
    pub after: Duration,
    pub asking: Asking,
    pub reading: Option<ConversationId>,
    pub asked: UnboundedReceiver<ToRead>,
}

#[derive(Clone)]
pub(crate) struct Finishing(pub WeakSender<()>);

#[derive(Clone)]
pub(crate) struct WayIn {
    pub reach: Reach,
    pub key: SignInKey,
    pub method: ConnectionMethod,
    pub service: Option<HostServiceId>,
    pub finishing: Finishing,
    pub reporter: Reporter,
}

struct Teller {
    host: HostId,
    generation: u64,
    reporter: Reporter,
}

impl Teller {
    fn tell(&self, news: News) {
        let (host, now) = (self.host.clone(), Instant::now());
        self.reporter
            .report(Event::Watched(host, self.generation, now, news));
    }

    async fn while_waiting<T>(&self, tells_at: &mut Instant, work: impl Future<Output = T>) -> T {
        let mut work = pin!(work);
        loop {
            tokio::select! {
                biased;
                done = &mut work => return done,
                () = sleep_until(*tells_at) => {
                    self.tell(News::TakesLong);
                    *tells_at += PATIENCE;
                }
            }
        }
    }
}

impl Reach {
    pub async fn watch(self, to_watch: ToWatch, finishing: Finishing, reporter: Reporter) {
        let ToWatch {
            key,
            method,
            service,
            generation,
            after,
            asking,
            reading: wanted,
            asked,
        } = to_watch;
        let teller = Teller {
            host: key.host.clone(),
            generation,
            reporter,
        };
        sleep(after).await;
        let Some(mut credentials) = self.wait_for_credentials(&key, asking, &teller).await else {
            return teller.tell(News::SignedOut(SignedOut::Missing));
        };
        if method.kind != ConnectionKind::Ssh && has_moved(&method, &credentials) {
            return teller.tell(News::SignedOut(SignedOut::Missing));
        }
        let way = WayIn {
            reach: self,
            key,
            method,
            service,
            finishing,
            reporter: teller.reporter.clone(),
        };
        let mut desk = Desk { asked, wanted };
        let mut tells_at = Instant::now() + PATIENCE;
        let mut wait = FIRST_RETRY;
        loop {
            let connecting = way.connect(&mut credentials);
            let trouble = match teller.while_waiting(&mut tells_at, connecting).await {
                Ok(connection) => {
                    wait = FIRST_RETRY;
                    let connection = Arc::new(connection);
                    teller.tell(News::Reached {
                        connection: Arc::downgrade(&connection),
                        read_only: connection.is_read_only(),
                        abilities: Abilities::of(&connection),
                        service: connection.host_id().map(HostServiceId::new),
                    });
                    let ended = follow(&connection, &mut desk, &teller).await;
                    tells_at = Instant::now() + PATIENCE;
                    ended
                }
                Err(trouble) => trouble,
            };
            teller.tell(News::Ended(trouble));
            if !trouble.may_pass() {
                return;
            }
            teller.while_waiting(&mut tells_at, sleep(wait)).await;
            wait = (wait * 2).min(LONGEST_RETRY);
        }
    }

    async fn wait_for_credentials(
        &self,
        key: &SignInKey,
        asking: Asking,
        teller: &Teller,
    ) -> Option<Credentials> {
        let mut wait = FIRST_RETRY;
        let mut credentials = self.load(key, asking).await;
        while credentials.is_err() {
            teller.tell(News::SignedOut(SignedOut::Unreadable));
            sleep(wait).await;
            wait = (wait * 2).min(LONGEST_RETRY);
            credentials = self.load(key, Asking::Never).await;
            if matches!(credentials, Ok(Some(_))) {
                teller.tell(News::CredentialsRead);
            }
        }
        credentials.ok().flatten()
    }
}

impl WayIn {
    pub async fn connect(&self, credentials: &mut Credentials) -> Result<Connection, HostTrouble> {
        self.catch_up(credentials).await;
        if let Some(destination) = self.moves_to(credentials) {
            match self.move_there(destination, credentials.clone()).await {
                Ok(new) => *credentials = new,
                Err(trouble) => {
                    self.catch_up(credentials).await;
                    if has_moved(&self.method, credentials) {
                        return Err(trouble);
                    }
                }
            }
        }
        let connected = self.reach.client.connect(credentials).await;
        connected.map_err(|error| Cause::from(error).into())
    }

    async fn catch_up(&self, credentials: &mut Credentials) {
        if has_moved(&self.method, credentials)
            && let Ok(Some(kept)) = self.reach.load(&self.key, Asking::Never).await
        {
            *credentials = kept;
        }
    }

    fn moves_to(&self, credentials: &Credentials) -> Option<SshDestination> {
        let destination = self.method.ssh_destination();
        destination.filter(|_| has_moved(&self.method, credentials))
    }

    async fn move_there(
        &self,
        destination: SshDestination,
        old: Credentials,
    ) -> Result<Credentials, HostTrouble> {
        let Some(under_way) = self.finishing.0.upgrade() else {
            return Err(HostTrouble::Unknown);
        };
        let way = self.clone();
        let (tell, moved) = oneshot::channel();
        tokio::spawn(async move {
            way.sign_in_there(&destination, old, tell).await;
            drop(under_way);
        });
        moved.await.unwrap_or(Err(HostTrouble::Unknown))
    }

    async fn sign_in_there(
        &self,
        destination: &SshDestination,
        old: Credentials,
        tell: oneshot::Sender<Result<Credentials, HostTrouble>>,
    ) {
        let new = match self.join_there(destination).await {
            Ok(new) => new,
            Err(trouble) => {
                let _ = tell.send(Err(trouble));
                return;
            }
        };
        let moved = self.take_place(&old, &new).await;
        let left_over = if moved.is_ok() { old } else { new.clone() };
        let _ = tell.send(moved.map(|()| new));
        if self.reach.revoke(&left_over).await {
            let host = self.key.host.clone();
            self.reporter.report(Event::LeftBehind(host));
        }
    }

    async fn join_there(&self, destination: &SshDestination) -> Result<Credentials, HostTrouble> {
        let failed = |error: Error| HostTrouble::from(Cause::from(error));
        let (client, device_name) = (&self.reach.client, &self.reach.device_name);
        let joined = client.join_ssh(destination, device_name).await;
        match joined.map_err(failed)? {
            SshJoin::Joined(credentials) => Ok(credentials),
            SshJoin::ConfirmHostKey(_) => Err(SshTrouble::HostKeyUnknown.into()),
        }
    }

    async fn take_place(&self, old: &Credentials, new: &Credentials) -> Result<(), HostTrouble> {
        let answered = self.reach.who_answers(new).await?;
        let known = (Some(old), self.service.as_ref());
        match Sameness::of(known, (new, answered.as_ref())) {
            Sameness::Same => {}
            Sameness::Another | Sameness::Unknown => return Err(HostTrouble::IdentityChanged),
        }
        let _turn = self.reach.turn(&self.key).await;
        let kept = self.reach.load(&self.key, Asking::Never).await;
        let is_kept =
            matches!(kept, Ok(Some(kept)) if kept.to_secret_string() == old.to_secret_string());
        if !is_kept {
            return Err(HostTrouble::Unknown);
        }
        if self.reach.save(&self.key, new).await.is_err() {
            self.reach.put_back(&self.key, Some(old)).await;
            return Err(HostTrouble::Unknown);
        }
        Ok(())
    }
}

impl From<SshTrouble> for HostTrouble {
    fn from(trouble: SshTrouble) -> Self {
        Self::Ssh(trouble)
    }
}

struct Desk {
    asked: UnboundedReceiver<ToRead>,
    wanted: Option<ConversationId>,
}

struct Reading {
    id: ConversationId,
    conversation: Conversation,
}

impl Reading {
    fn start(connection: &Connection, wanted: Option<&ConversationId>) -> Option<Self> {
        wanted.map(|id| Self {
            id: id.clone(),
            conversation: connection.conversation(id),
        })
    }
}

async fn next(
    reading: &mut Option<Reading>,
) -> (ConversationId, Option<Result<ConversationChange, Cause>>) {
    match reading {
        Some(reading) => {
            let change = reading.conversation.next().await;
            (
                reading.id.clone(),
                change.map(|change| change.map_err(Cause::from)),
            )
        }
        None => pending().await,
    }
}

async fn next_workspaces(
    workspaces: &mut Option<WorkspaceUpdates>,
) -> Option<Result<Vec<Workspace>, Cause>> {
    match workspaces {
        Some(updates) => Some(updates.next().await?.map_err(Cause::from)),
        None => pending().await,
    }
}

async fn follow(connection: &Connection, desk: &mut Desk, teller: &Teller) -> HostTrouble {
    while let Ok(asked) = desk.asked.try_recv() {
        if let ToRead::Read(wanted) = asked {
            desk.wanted = wanted;
        }
    }
    let mut reading = Reading::start(connection, desk.wanted.as_ref());
    let service = connection.host_id().map(HostServiceId::new);
    let mut statuses = connection.status();
    let mut chats = connection.watch_chats();
    let mut requests = connection.requests();
    let mut workspaces = Some(connection.watch_workspaces());
    let mut asks = true;
    let mut new_devices = connection.new_devices();
    let mut hears_new_devices = true;
    let mut lost = None;
    let mut unlisted = None;
    let mut listed = false;
    let mut listing = true;
    let mut lists_again = false;
    let mut told = None;
    let mut tells_at = None;
    loop {
        let mut listed_again = false;
        tokio::select! {
            () = passed(tells_at) => {
                teller.tell(News::TakesLong);
                tells_at = Some(Instant::now() + PATIENCE);
            }
            status = statuses.next() => match status {
                Some(ConnectionStatus::Connected) => {
                    let answered = connection.host_id().map(HostServiceId::new);
                    if is_another_host(service.as_ref(), answered.as_ref()) {
                        return HostTrouble::IdentityChanged;
                    }
                    lost = None;
                    tells_at = None;
                    workspaces.get_or_insert_with(|| connection.watch_workspaces());
                }
                Some(ConnectionStatus::Reconnecting(error)) => {
                    lost = Some(Cause::from(error));
                    workspaces = None;
                    tells_at = tells_at.or_else(|| Some(Instant::now() + PATIENCE));
                }
                Some(ConnectionStatus::Ended(error)) => return Cause::from(error).into(),
                None => return Cause::Line(LineTrouble::Lost).into(),
            },
            update = chats.next(), if listing => match update.map(|update| update.map_err(Cause::from)) {
                Some(Ok(update)) => {
                    listed = true;
                    listed_again = true;
                    unlisted = None;
                    teller.tell(News::Chats(update));
                }
                Some(Err(Cause::Line(_))) => {}
                Some(Err(cause)) => {
                    listed_again = true;
                    unlisted = Some(cause);
                }
                None => listing = false,
            },
            update = next_workspaces(&mut workspaces) => {
                if matches!(update, None | Some(Err(Cause::HostTooOld))) {
                    workspaces = None;
                }
                if let Some(update) = update {
                    teller.tell(News::Workspaces(update));
                }
            }
            change = requests.next(), if asks => match change {
                Some(Ok(change)) => teller.tell(News::Request(change)),
                Some(Err(error)) => asks = may_ask_again(error.into()),
                None => asks = false,
            },
            change = new_devices.next(), if hears_new_devices => match change {
                Some(Ok(change)) => teller.tell(News::NewDevices(change)),
                Some(Err(error)) => hears_new_devices = may_ask_again(error.into()),
                None => hears_new_devices = false,
            },
            Some(asked) = desk.asked.recv() => match asked {
                ToRead::ListAgain => {
                    chats = connection.watch_chats();
                    workspaces = Some(connection.watch_workspaces());
                    listing = true;
                    lists_again = true;
                }
                ToRead::Read(wanted) => {
                    if wanted != desk.wanted {
                        reading = Reading::start(connection, wanted.as_ref());
                        desk.wanted = wanted;
                    }
                }
                ToRead::WorkspacesAgain => workspaces = Some(connection.watch_workspaces()),
                ToRead::ReadAgain => reading = Reading::start(connection, desk.wanted.as_ref()),
                ToRead::Older => {
                    if let Some(reading) = &reading {
                        reading.conversation.load_older();
                    }
                }
            },
            (id, change) = next(&mut reading) => match change {
                Some(Err(Cause::Line(_))) => {}
                Some(change) => teller.tell(News::Conversation(id, change.map(Change::from))),
                None => reading = None,
            },
        }
        let standing = match (lost, unlisted) {
            (Some(Cause::Line(LineTrouble::Lost)), _) => Standing::Lost(None),
            (Some(cause), _) => Standing::Lost(Some(cause.into())),
            (None, Some(cause)) => Standing::Refused(cause.into()),
            (None, None) if listed => Standing::Ready,
            (None, None) => continue,
        };
        if told.replace(standing) != Some(standing) {
            teller.tell(News::Standing(standing));
        }
        if listed_again && replace(&mut lists_again, false) {
            teller.tell(News::ListedAgain);
        }
    }
}

async fn passed(moment: Option<Instant>) {
    match moment {
        Some(moment) => sleep_until(moment).await,
        None => pending().await,
    }
}

fn may_ask_again(cause: Cause) -> bool {
    match cause {
        Cause::HostTooOld => false,
        Cause::Line(_)
        | Cause::DifferentHost
        | Cause::HostBusy
        | Cause::Herdr(_)
        | Cause::Refused(_)
        | Cause::NotPaired(_)
        | Cause::OutcomeUnknown
        | Cause::Unknown => true,
    }
}

impl HostTrouble {
    fn may_pass(self) -> bool {
        match self {
            Self::Removed | Self::TooOld | Self::DifferentHost | Self::IdentityChanged => false,
            Self::Ssh(trouble) => {
                matches!(trouble, SshTrouble::Unreachable | SshTrouble::NotInstalled)
            }
            _ => true,
        }
    }
}

impl From<Cause> for HostTrouble {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::Line(LineTrouble::HostOffline) => Self::Offline,
            Cause::Line(LineTrouble::HostUnreachable) => Self::Unreachable,
            Cause::Line(LineTrouble::HostNotTrusted) => Self::NotTrusted,
            Cause::Line(LineTrouble::RelayUnreachable) => Self::RelayUnreachable,
            Cause::Line(LineTrouble::RelayBusy) => Self::RelayBusy,
            Cause::Line(LineTrouble::TooManyDevices) => Self::TooManyDevices,
            Cause::Line(LineTrouble::Removed) => Self::Removed,
            Cause::Line(LineTrouble::NotInstalled) => Self::NotInstalled,
            Cause::Line(LineTrouble::NotRunning) => Self::NotRunning,
            Cause::Line(LineTrouble::Ssh(trouble)) => Self::Ssh(trouble),
            Cause::HostTooOld => Self::TooOld,
            Cause::DifferentHost => Self::DifferentHost,
            Cause::HostBusy => Self::Busy,
            Cause::Herdr(HerdrTrouble::Missing) => Self::HerdrMissing,
            Cause::Herdr(HerdrTrouble::Stopped) => Self::HerdrStopped,
            Cause::Herdr(HerdrTrouble::Failed) => Self::HerdrFailed,
            Cause::Line(LineTrouble::Lost)
            | Cause::Refused(_)
            | Cause::NotPaired(_)
            | Cause::OutcomeUnknown
            | Cause::Unknown => Self::Unknown,
        }
    }
}
