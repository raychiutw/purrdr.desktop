use std::future::pending;
use std::sync::{Arc, Weak};
use std::time::Duration;

use purrdr_relay_client::{
    Chat, Connection, ConnectionStatus, Conversation, ConversationChange, ConversationId,
    RequestChange,
};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::sleep;

use crate::cause::{Cause, HerdrTrouble, LineTrouble};
use crate::connections::SignInKey;
use crate::conversation::Change;
use crate::requests::Abilities;
use crate::secrets::SecretStoreFailed;
use crate::services::{Event, Reach, Reporter};
use crate::{HostId, HostServiceId, HostTrouble, SshTrouble};

const FIRST_RETRY: Duration = Duration::from_secs(5);
const LONGEST_RETRY: Duration = Duration::from_secs(60);

pub(crate) enum News {
    SignedOut(SignedOut),
    Reached {
        connection: Weak<Connection>,
        read_only: bool,
        abilities: Abilities,
        service: Option<HostServiceId>,
    },
    Standing(Standing),
    Ended(HostTrouble),
    Chats(Vec<Chat>),
    Conversation(ConversationId, Result<Change, Cause>),
    Request(RequestChange),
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
    Read(Option<ConversationId>),
    ReadAgain,
    Older,
}

pub(crate) struct ToWatch {
    pub key: SignInKey,
    pub generation: u64,
    pub reading: Option<ConversationId>,
    pub asked: UnboundedReceiver<ToRead>,
}

struct Teller {
    host: HostId,
    generation: u64,
    reporter: Reporter,
}

impl Teller {
    fn tell(&self, news: News) {
        self.reporter
            .report(Event::Watched(self.host.clone(), self.generation, news));
    }
}

impl Reach {
    pub async fn watch(self, to_watch: ToWatch, reporter: Reporter) {
        let ToWatch {
            key,
            generation,
            reading: wanted,
            asked,
        } = to_watch;
        let teller = Teller {
            host: key.host.clone(),
            generation,
            reporter,
        };
        let credentials = match self.load(&key).await {
            Ok(Some(credentials)) => credentials,
            Ok(None) => return teller.tell(News::SignedOut(SignedOut::Missing)),
            Err(SecretStoreFailed) => {
                return teller.tell(News::SignedOut(SignedOut::Unreadable));
            }
        };
        let mut desk = Desk { asked, wanted };
        let mut told = None;
        let mut wait = FIRST_RETRY;
        loop {
            let cause = match self.client.connect(&credentials).await {
                Ok(connection) => {
                    wait = FIRST_RETRY;
                    told = None;
                    let connection = Arc::new(connection);
                    teller.tell(News::Reached {
                        connection: Arc::downgrade(&connection),
                        read_only: connection.is_read_only(),
                        abilities: Abilities::of(&connection),
                        service: connection.host_id().map(HostServiceId::new),
                    });
                    follow(&connection, &mut desk, &teller).await
                }
                Err(error) => error.into(),
            };
            let trouble = HostTrouble::from(cause);
            if told.replace(trouble) != Some(trouble) {
                teller.tell(News::Ended(trouble));
            }
            if !trouble.may_pass() {
                return;
            }
            sleep(wait).await;
            wait = (wait * 2).min(LONGEST_RETRY);
        }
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

async fn follow(connection: &Connection, desk: &mut Desk, teller: &Teller) -> Cause {
    while let Ok(asked) = desk.asked.try_recv() {
        if let ToRead::Read(wanted) = asked {
            desk.wanted = wanted;
        }
    }
    let mut reading = Reading::start(connection, desk.wanted.as_ref());
    let mut statuses = connection.status();
    let mut chats = connection.watch_chats();
    let mut requests = connection.requests();
    let mut asks = true;
    let mut lost = None;
    let mut unlisted = None;
    let mut listed = false;
    let mut listing = true;
    let mut told = None;
    loop {
        tokio::select! {
            status = statuses.next() => match status {
                Some(ConnectionStatus::Connected) => lost = None,
                Some(ConnectionStatus::Reconnecting(error)) => lost = Some(Cause::from(error)),
                Some(ConnectionStatus::Ended(error)) => return error.into(),
                None => return Cause::Line(LineTrouble::Lost),
            },
            update = chats.next(), if listing => match update.map(|update| update.map_err(Cause::from)) {
                Some(Ok(update)) => {
                    listed = true;
                    unlisted = None;
                    teller.tell(News::Chats(update));
                }
                Some(Err(Cause::Line(_))) => {}
                Some(Err(cause)) => unlisted = Some(cause),
                None => listing = false,
            },
            change = requests.next(), if asks => match change {
                Some(Ok(change)) => teller.tell(News::Request(change)),
                Some(Err(error)) => asks = may_ask_again(error.into()),
                None => asks = false,
            },
            Some(asked) = desk.asked.recv() => match asked {
                ToRead::Read(wanted) => {
                    if wanted != desk.wanted {
                        reading = Reading::start(connection, wanted.as_ref());
                        desk.wanted = wanted;
                    }
                }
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
            Self::Removed | Self::TooOld | Self::DifferentHost => false,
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
