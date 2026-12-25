use std::future::pending;
use std::sync::{Arc, Weak};
use std::time::Duration;

use purrdr_relay_client::{
    Chat, Connection, ConnectionStatus, Conversation, ConversationChange, ConversationId,
    RequestChange,
};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::AbortHandle;
use tokio::time::sleep;

use crate::cause::{Cause, HerdrTrouble, LineTrouble};
use crate::conversation::Change;
use crate::requests::Abilities;
use crate::secrets::SecretStoreFailed;
use crate::services::{Event, Reach, Reporter};
use crate::{HostId, HostStatus, HostTrouble};

const FIRST_RETRY: Duration = Duration::from_secs(5);
const LONGEST_RETRY: Duration = Duration::from_secs(60);

pub(crate) enum News {
    Status(HostStatus),
    Chats(Vec<Chat>),
    Conversation(ConversationId, Result<Change, Cause>),
    Reached {
        connection: Weak<Connection>,
        read_only: bool,
        abilities: Abilities,
    },
    Request(RequestChange),
    LineLost(bool),
}

pub(crate) enum ToRead {
    Read(Option<ConversationId>),
    ReadAgain,
    Older,
}

pub(crate) struct Watching {
    pub generation: u64,
    pub task: AbortHandle,
    pub asks: UnboundedSender<ToRead>,
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Teller {
    host: HostId,
    generation: u64,
    reporter: Reporter,
    told: Option<HostStatus>,
}

impl Teller {
    fn status(&mut self, status: HostStatus) {
        if self.told != Some(status) {
            self.told = Some(status);
            self.tell(News::Status(status));
        }
    }

    fn tell(&self, news: News) {
        self.reporter
            .report(Event::Watched(self.host.clone(), self.generation, news));
    }
}

impl Reach {
    pub async fn watch(
        self,
        host: HostId,
        generation: u64,
        asked: UnboundedReceiver<ToRead>,
        reporter: Reporter,
    ) {
        let mut teller = Teller {
            host,
            generation,
            reporter,
            told: None,
        };
        let credentials = match self.load(&teller.host).await {
            Ok(Some(credentials)) => credentials,
            Ok(None) => return teller.status(HostStatus::CredentialsMissing),
            Err(SecretStoreFailed) => return teller.status(HostStatus::CredentialsUnreadable),
        };
        let mut desk = Desk {
            asked,
            wanted: None,
        };
        let mut wait = FIRST_RETRY;
        loop {
            let cause = match self.client.connect(&credentials).await {
                Ok(connection) => {
                    wait = FIRST_RETRY;
                    let connection = Arc::new(connection);
                    teller.tell(News::Reached {
                        connection: Arc::downgrade(&connection),
                        read_only: connection.is_read_only(),
                        abilities: Abilities::of(&connection),
                    });
                    follow(&connection, &mut desk, &mut teller).await
                }
                Err(error) => error.into(),
            };
            let trouble = HostTrouble::from(cause);
            teller.status(HostStatus::Troubled(trouble));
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

async fn follow(connection: &Connection, desk: &mut Desk, teller: &mut Teller) -> Cause {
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
    let mut told_lost = false;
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
        if told_lost != lost.is_some() {
            told_lost = lost.is_some();
            teller.tell(News::LineLost(told_lost));
        }
        match lost.or(unlisted) {
            Some(Cause::Line(LineTrouble::Lost)) => teller.status(HostStatus::Reconnecting),
            Some(cause) => teller.status(HostStatus::Troubled(cause.into())),
            None if listed => teller.status(HostStatus::Connected),
            None => {}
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
        !matches!(self, Self::Removed | Self::TooOld | Self::DifferentHost)
    }
}

impl From<Cause> for HostTrouble {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::Line(LineTrouble::HostOffline) => Self::Offline,
            Cause::Line(LineTrouble::RelayUnreachable) => Self::RelayUnreachable,
            Cause::Line(LineTrouble::RelayBusy) => Self::RelayBusy,
            Cause::Line(LineTrouble::TooManyDevices) => Self::TooManyDevices,
            Cause::Line(LineTrouble::Removed) => Self::Removed,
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
