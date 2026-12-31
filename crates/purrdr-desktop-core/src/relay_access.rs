use std::sync::Arc;
use std::time::Duration;

use purrdr_relay_client::{Connection, Credentials, Error, HostRelayState};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio::sync::{mpsc, oneshot};
use tokio::time::sleep;

use crate::adding::Attempt;
use crate::connections::{ConnectionKind, ConnectionMethod, SignInKey};
use crate::editing::EditNews;
use crate::secrets::{Asking, SecretStoreFailed};
use crate::services::{Event, Reach, Reporter};
use crate::{HostId, NotOnRelay, PairingFailure, WhyNotChanged};

const RELAY_LEARNS_THE_KEY: Duration = Duration::from_secs(5);

pub(crate) struct ToJoinRelay {
    pub number: u64,
    pub host: HostId,
    pub relay: String,
    pub connection: Arc<Connection>,
    pub kept: Vec<ConnectionMethod>,
}

pub(crate) struct ToChangeRelay {
    pub key: SignInKey,
    pub relay: String,
    pub connection: Arc<Connection>,
    pub kept: Vec<ConnectionMethod>,
    pub attempt: Attempt,
    pub cancelled: oneshot::Receiver<()>,
}

pub(crate) struct RelayChanged {
    pub attempt: Attempt,
    pub key: SignInKey,
    pub relay: String,
    pub outcome: Result<(SignInKey, String), WhyNotChanged>,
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
        let answered = relay_given(&credentials);
        let is_there = answered == relay;
        if let Some(old) = led_there(&kept, &answered) {
            let key = SignInKey::of(&host, &kept.swap_remove(old));
            if let Err(why) = self.replace(&key, &credentials, reporter).await {
                return RelayJoined::Failed(why);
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

    pub async fn change_relay(
        self,
        to_change: ToChangeRelay,
        under_way: mpsc::Sender<()>,
        reporter: Reporter,
    ) {
        let attempt = to_change.attempt;
        let (key, relay) = (to_change.key.clone(), to_change.relay.clone());
        let outcome = self.move_to_relay(to_change, &reporter).await;
        drop(under_way);
        if outcome.is_ok() {
            sleep(RELAY_LEARNS_THE_KEY).await;
        }
        reporter.report(Event::RelayChanged(RelayChanged {
            attempt,
            key,
            relay,
            outcome,
        }));
    }

    async fn move_to_relay(
        &self,
        to_change: ToChangeRelay,
        reporter: &Reporter,
    ) -> Result<(SignInKey, String), WhyNotChanged> {
        let ToChangeRelay {
            key,
            relay,
            connection,
            kept,
            attempt,
            cancelled,
        } = to_change;
        let offline = WhyNotChanged::Failed(PairingFailure::HostOffline);
        let on_host = tokio::select! {
            biased;
            _ = cancelled => return Err(offline),
            on_host = connection.relay() => on_host,
        };
        match on_host {
            Ok(on_host) if on_host.state == HostRelayState::Connected => {}
            Ok(_) => return Err(WhyNotChanged::NotOnThatRelay),
            Err(Error::HostTooOld) => {
                return Err(WhyNotChanged::Failed(PairingFailure::HostTooOld));
            }
            Err(_) => return Err(offline),
        }
        let (go_on, may_go_on) = oneshot::channel();
        reporter.report(Event::Editing(attempt, EditNews::PastCancelling(go_on)));
        may_go_on.await.map_err(|_| offline)?;
        let credentials = connection.relay_credentials().await;
        let credentials =
            credentials.map_err(|error| RelayJoined::not_given(&error, true).why_not_changed())?;
        drop(connection);
        let answered = relay_given(&credentials);
        let led_there = led_there(&kept, &answered).filter(|_| answered != relay);
        let key = match led_there {
            Some(led_there) => SignInKey::of(&key.host, &kept[led_there]),
            None => key,
        };
        let replaced = self.replace(&key, &credentials, reporter).await;
        replaced.map_err(WhyNotChanged::RelayNotReady)?;
        Ok((key, answered))
    }

    async fn replace(
        &self,
        key: &SignInKey,
        new: &Credentials,
        reporter: &Reporter,
    ) -> Result<(), NotOnRelay> {
        let may_remain = match self.renew(key, new).await? {
            Ok(Some(old)) => self.revoke(&old, Some(&key.host)).await,
            Ok(None) => false,
            Err(SecretStoreFailed) => true,
        };
        if may_remain {
            reporter.report(Event::LeftBehind(key.host.clone()));
        }
        Ok(())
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

    fn why_not_changed(self) -> WhyNotChanged {
        match self {
            Self::HostTooOld => WhyNotChanged::Failed(PairingFailure::HostTooOld),
            Self::Failed(why) => WhyNotChanged::RelayNotReady(why),
            Self::Added(..) | Self::Ready { .. } | Self::OnAnother | Self::NotYet => {
                WhyNotChanged::NotOnThatRelay
            }
        }
    }
}

fn relay_given(credentials: &Credentials) -> String {
    let relay = credentials.relay_address().unwrap_or_default();
    relay.trim_end_matches('/').to_owned()
}

fn led_there(kept: &[ConnectionMethod], relay: &str) -> Option<usize> {
    let mut ways = kept.iter();
    let same = ways.position(|kept| kept.relay.as_deref() == Some(relay));
    let unread = || kept.iter().position(|kept| kept.relay.is_none());
    same.or_else(unread)
        .or_else(|| (!kept.is_empty()).then_some(0))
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
