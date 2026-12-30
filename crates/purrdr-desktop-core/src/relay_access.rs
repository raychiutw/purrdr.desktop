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
    Ready {
        key: SignInKey,
        relay: String,
        is_new: bool,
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
        let (number, host) = (to_join.number, to_join.host.clone());
        let joined = self.get_on_relay(to_join, under_way, &reporter).await;
        if let RelayJoined::Ready { .. } = joined {
            sleep(RELAY_LEARNS_THE_KEY).await;
        }
        reporter.report(Event::RelayJoined(number, host, joined));
    }

    async fn get_on_relay(
        &self,
        to_join: ToJoinRelay,
        _under_way: mpsc::Sender<()>,
        reporter: &Reporter,
    ) -> RelayJoined {
        let ToJoinRelay {
            number,
            host,
            relay,
            connection,
            mut kept,
        } = to_join;
        let credentials = match connection.relay_credentials().await {
            Ok(credentials) => credentials,
            Err(Error::OutcomeUnknown) if !kept.is_empty() => {
                return RelayJoined::Failed(NotOnRelay::OldMayHaveStopped);
            }
            Err(error) => return error.into(),
        };
        drop(connection);
        let answered = credentials.relay_address().unwrap_or_default();
        let answered = answered.trim_end_matches('/').to_owned();
        let is_there = answered == relay;
        let same = kept
            .iter()
            .position(|kept| kept.relay.as_deref() == Some(&answered));
        let old = same.or_else(|| (is_there && !kept.is_empty()).then_some(0));
        if let Some(old) = old {
            let key = SignInKey::of(&host, &kept.swap_remove(old));
            let old = match self.renew(&key, &credentials).await {
                Ok(old) => old,
                Err(why) => return RelayJoined::Failed(why),
            };
            if let Some(old) = old
                && self.revoke(&old, Some(&host)).await
            {
                reporter.report(Event::LeftBehind(host));
            }
            return RelayJoined::Ready {
                key,
                relay: answered,
                is_new: false,
            };
        }
        if !is_there {
            return RelayJoined::OnAnother;
        }
        let method =
            ConnectionMethod::another(ConnectionKind::Relay, None).through(answered.clone());
        let key = SignInKey::of(&host, &method);
        let turn = self.turn(&key).await;
        let is_saved = self.save(&key, &credentials).await.is_ok();
        drop(turn);
        if is_saved {
            let (kept, is_kept) = oneshot::channel();
            let added = RelayJoined::Added(key.clone(), method, kept);
            reporter.report(Event::RelayJoined(number, host, added));
            if is_kept.await.is_ok() {
                return RelayJoined::Ready {
                    key,
                    relay: answered,
                    is_new: true,
                };
            }
        }
        self.clone().forget(key).await;
        RelayJoined::Failed(NotOnRelay::Unsettled)
    }

    async fn renew(
        &self,
        key: &SignInKey,
        new: &Credentials,
    ) -> Result<Option<Credentials>, NotOnRelay> {
        let _turn = self.turn(key).await;
        let old = self.load(key, Asking::IfNeeded).await;
        if self.save(key, new).await.is_err() {
            if let Ok(old) = &old {
                self.put_back(key, old.as_ref()).await;
            }
            return Err(NotOnRelay::OldMayHaveStopped);
        }
        let old = old.ok().flatten();
        Ok(old.filter(|old| device_of(old) != device_of(new)))
    }
}

impl From<Error> for RelayJoined {
    fn from(error: Error) -> Self {
        match error {
            Error::HostTooOld => Self::HostTooOld,
            Error::RelayNotConfigured | Error::HostBusy => Self::NotYet,
            Error::NotThroughRelay => Self::Failed(NotOnRelay::ThroughRelay),
            Error::ReadOnly => Self::Failed(NotOnRelay::ReadOnly),
            _ => Self::Failed(NotOnRelay::Unsettled),
        }
    }
}

pub(crate) fn device_of(credentials: &Credentials) -> Option<String> {
    let kept: serde_json::Value = serde_json::from_str(&credentials.to_secret_string()).ok()?;
    Some(kept.get("device_token")?.as_str()?.to_owned())
}
