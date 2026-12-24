use std::sync::{Arc, Weak};
use std::time::Duration;

use purrdr_relay_client::{Chat, Connection, ConnectionStatus, Error};
use tokio::task::AbortHandle;
use tokio::time::sleep;

use crate::secrets::SecretStoreFailed;
use crate::services::{Event, Reach, Reporter};
use crate::{HostId, HostStatus, HostTrouble};

const FIRST_RETRY: Duration = Duration::from_secs(5);
const LONGEST_RETRY: Duration = Duration::from_secs(60);

pub(crate) enum News {
    Status(HostStatus),
    Chats(Vec<Chat>),
    Reached {
        connection: Weak<Connection>,
        read_only: bool,
    },
    LineLost(bool),
}

pub(crate) struct Watching {
    pub generation: u64,
    pub task: AbortHandle,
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
    pub async fn watch(self, host: HostId, generation: u64, reporter: Reporter) {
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
        let mut wait = FIRST_RETRY;
        loop {
            let error = match self.client.connect(&credentials).await {
                Ok(connection) => {
                    wait = FIRST_RETRY;
                    let connection = Arc::new(connection);
                    teller.tell(News::Reached {
                        connection: Arc::downgrade(&connection),
                        read_only: connection.is_read_only(),
                    });
                    follow(&connection, &mut teller).await
                }
                Err(error) => error,
            };
            let trouble = HostTrouble::from(error);
            teller.status(HostStatus::Troubled(trouble));
            if !trouble.may_pass() {
                return;
            }
            sleep(wait).await;
            wait = (wait * 2).min(LONGEST_RETRY);
        }
    }
}

async fn follow(connection: &Connection, teller: &mut Teller) -> Error {
    let mut statuses = connection.status();
    let mut chats = connection.watch_chats();
    let mut lost = None;
    let mut unlisted = None;
    let mut listed = false;
    let mut listing = true;
    let mut told_lost = false;
    loop {
        tokio::select! {
            status = statuses.next() => match status {
                Some(ConnectionStatus::Connected) => lost = None,
                Some(ConnectionStatus::Reconnecting(error)) => lost = Some(error),
                Some(ConnectionStatus::Ended(error)) => return error,
                None => return Error::ConnectionFailed,
            },
            update = chats.next(), if listing => match update {
                Some(Ok(update)) => {
                    listed = true;
                    unlisted = None;
                    teller.tell(News::Chats(update));
                }
                Some(Err(error)) if is_about_the_line(error) => {}
                Some(Err(error)) => unlisted = Some(error),
                None => listing = false,
            },
        }
        if told_lost != lost.is_some() {
            told_lost = lost.is_some();
            teller.tell(News::LineLost(told_lost));
        }
        match lost.or(unlisted) {
            Some(Error::ConnectionFailed) => teller.status(HostStatus::Reconnecting),
            Some(error) => teller.status(HostStatus::Troubled(error.into())),
            None if listed => teller.status(HostStatus::Connected),
            None => {}
        }
    }
}

fn is_about_the_line(error: Error) -> bool {
    matches!(
        error,
        Error::ConnectionFailed
            | Error::HostOffline
            | Error::RelayUnreachable
            | Error::RelayBusy
            | Error::DeviceLimit
            | Error::DeviceRevoked
            | Error::AccessRefused
    )
}

impl HostTrouble {
    fn may_pass(self) -> bool {
        !matches!(self, Self::Removed | Self::TooOld | Self::DifferentHost)
    }
}

impl From<Error> for HostTrouble {
    fn from(error: Error) -> Self {
        match error {
            Error::HostOffline => Self::Offline,
            Error::RelayUnreachable => Self::RelayUnreachable,
            Error::RelayBusy => Self::RelayBusy,
            Error::DeviceLimit => Self::TooManyDevices,
            Error::HostBusy => Self::Busy,
            Error::DeviceRevoked | Error::AccessRefused => Self::Removed,
            Error::HostTooOld | Error::VersionUnsupported | Error::HostUpdateRequired => {
                Self::TooOld
            }
            Error::HostMismatch => Self::DifferentHost,
            Error::HerdrMissing => Self::HerdrMissing,
            Error::HerdrStopped => Self::HerdrStopped,
            Error::HerdrFailed => Self::HerdrFailed,
            _ => Self::Unknown,
        }
    }
}
