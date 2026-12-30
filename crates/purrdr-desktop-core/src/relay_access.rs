use std::sync::Arc;
use std::time::Duration;

use purrdr_relay_client::{Connection, Credentials, Error};
use tokio::sync::{mpsc, oneshot};
use tokio::time::sleep;

use crate::connections::{ConnectionKind, ConnectionMethod, SignInKey};
use crate::secrets::Asking;
use crate::services::{Event, Reach, Reporter};
use crate::{HostId, NotOnRelay};

const RELAY_LEARNS_THE_KEY: Duration = Duration::from_secs(5);

pub(crate) struct ToJoinRelay {
    pub number: u64,
    pub host: HostId,
    pub relay: String,
    pub connection: Arc<Connection>,
    pub kept: Vec<ConnectionMethod>,
}

pub(crate) enum RelayJoined {
    Added(SignInKey, ConnectionMethod, oneshot::Sender<()>),
    Renewed {
        key: SignInKey,
        relay: String,
        leaves_old: bool,
    },
    OnAnother,
    NotYet,
    HostTooOld,
    Failed(NotOnRelay),
}

impl Reach {
    pub async fn join_relay(
        self,
        to_join: ToJoinRelay,
        under_way: mpsc::Sender<()>,
        reporter: Reporter,
    ) {
        let ToJoinRelay {
            number,
            host,
            relay,
            connection,
            kept,
        } = to_join;
        let report = |joined| reporter.report(Event::RelayJoined(number, host.clone(), joined));
        let credentials = match connection.relay_credentials().await {
            Ok(credentials) => credentials,
            Err(error) => return report(RelayJoined::from(error)),
        };
        drop(connection);
        let answered = credentials.relay_address().unwrap_or_default();
        let answered = answered.trim_end_matches('/').to_owned();
        let is_there = answered == relay;
        let mut kept = kept.into_iter();
        let old = kept.find(|kept| is_there || kept.relay.as_deref() == Some(&answered));
        if let Some(old) = old {
            let key = SignInKey::of(&host, &old);
            let Some(leaves_old) = self.renew(&key, &credentials).await else {
                return report(RelayJoined::Failed(NotOnRelay::Unsettled));
            };
            drop(under_way);
            sleep(RELAY_LEARNS_THE_KEY).await;
            return report(RelayJoined::Renewed {
                key,
                relay: answered,
                leaves_old,
            });
        }
        if !is_there {
            return report(RelayJoined::OnAnother);
        }
        let method = ConnectionMethod::another(ConnectionKind::Relay, None).through(answered);
        let key = SignInKey::of(&host, &method);
        let turn = self.turn(&key).await;
        if self.save(&key, &credentials).await.is_err() {
            let _ = self.delete(&key).await;
            return report(RelayJoined::Failed(NotOnRelay::Unsettled));
        }
        drop((turn, under_way));
        let (kept, is_kept) = oneshot::channel();
        report(RelayJoined::Added(key.clone(), method, kept));
        if is_kept.await.is_err() {
            let _ = self.delete(&key).await;
        }
    }

    async fn renew(&self, key: &SignInKey, new: &Credentials) -> Option<bool> {
        let _turn = self.turn(key).await;
        let old = self.load(key, Asking::IfNeeded).await;
        if self.save(key, new).await.is_err() {
            if let Ok(old) = &old {
                self.put_back(key, old.as_ref()).await;
            }
            return None;
        }
        Some(matches!(old, Ok(Some(old)) if device_of(&old) != device_of(new)))
    }
}

impl From<Error> for RelayJoined {
    fn from(error: Error) -> Self {
        match error {
            Error::HostTooOld => Self::HostTooOld,
            Error::RelayNotConfigured | Error::NotThroughRelay | Error::HostBusy => Self::NotYet,
            Error::ReadOnly => Self::Failed(NotOnRelay::ReadOnly),
            _ => Self::Failed(NotOnRelay::Unsettled),
        }
    }
}

pub(crate) fn device_of(credentials: &Credentials) -> Option<String> {
    let kept: serde_json::Value = serde_json::from_str(&credentials.to_secret_string()).ok()?;
    Some(kept.get("device_token")?.as_str()?.to_owned())
}
