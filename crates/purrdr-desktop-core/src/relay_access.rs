use std::sync::Arc;
use std::time::Duration;

use purrdr_relay_client::{Connection, Credentials, Error};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio::sync::{mpsc, oneshot};
use tokio::time::sleep;

use crate::connections::{ConnectionKind, ConnectionMethod, SignInKey};
use crate::secrets::{Asking, SecretStoreFailed};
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
            Err(error) => return RelayJoined::not_given(&error, !kept.is_empty()),
        };
        drop(connection);
        let answered = credentials.relay_address().unwrap_or_default();
        let answered = answered.trim_end_matches('/').to_owned();
        let is_there = answered == relay;
        let same = kept
            .iter()
            .position(|kept| kept.relay.as_deref() == Some(&answered));
        let unread = || kept.iter().position(|kept| kept.relay.is_none());
        let old = same
            .or_else(unread)
            .or_else(|| (!kept.is_empty()).then_some(0));
        if let Some(old) = old {
            let key = SignInKey::of(&host, &kept.swap_remove(old));
            let old = match self.renew(&key, &credentials).await {
                Ok(old) => old,
                Err(why) => return RelayJoined::Failed(why),
            };
            let may_remain = match old {
                Ok(Some(old)) => self.revoke(&old, Some(&host)).await,
                Ok(None) => false,
                Err(SecretStoreFailed) => true,
            };
            if may_remain {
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
    ) -> Result<Result<Option<Credentials>, SecretStoreFailed>, NotOnRelay> {
        let _turn = self.turn(key).await;
        let old = self.load(key, Asking::IfNeeded).await;
        if self.save(key, new).await.is_err() {
            if let Ok(old) = &old {
                self.put_back(key, old.as_ref()).await;
            }
            return Err(NotOnRelay::OldMayHaveStopped);
        }
        Ok(old.map(|old| old.filter(|old| device_of(old) != device_of(new))))
    }
}

impl RelayJoined {
    fn not_given(error: &Error, had_relay: bool) -> Self {
        match error {
            Error::HostTooOld => Self::HostTooOld,
            Error::RelayNotConfigured => Self::NotYet,
            Error::NotThroughRelay => Self::Failed(NotOnRelay::ThroughRelay),
            Error::ReadOnly => Self::Failed(NotOnRelay::ReadOnly),
            _ if had_relay => Self::Failed(NotOnRelay::OldMayHaveStopped),
            _ => Self::Failed(NotOnRelay::Unsettled),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct PairingMark(String);

impl PairingMark {
    pub fn of(credentials: &Credentials) -> Option<Self> {
        let digest = Sha256::digest(device_of(credentials)?);
        Some(Self(
            digest.iter().map(|byte| format!("{byte:02x}")).collect(),
        ))
    }
}

pub(crate) fn device_of(credentials: &Credentials) -> Option<String> {
    let kept: serde_json::Value = serde_json::from_str(&credentials.to_secret_string()).ok()?;
    Some(kept.get("device_token")?.as_str()?.to_owned())
}
