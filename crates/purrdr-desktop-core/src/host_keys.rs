use std::collections::HashSet;
use std::mem;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use purrdr_relay_client::{Error, SshDestination, SshSettings};
use tokio::sync::Mutex as Turn;

use crate::connections::SignInKey;
use crate::secrets::{Asking, SecretStoreFailed};
use crate::services::{Event, Reach, Reporter};

pub type HostKeyForgotten = Pin<Box<dyn Future<Output = Result<(), Error>> + Send>>;

pub trait HostKeys: Send + Sync {
    fn forget(
        &self,
        destination: SshDestination,
        still_used: Vec<SshDestination>,
    ) -> HostKeyForgotten;
}

impl HostKeys for SshSettings {
    fn forget(
        &self,
        destination: SshDestination,
        still_used: Vec<SshDestination>,
    ) -> HostKeyForgotten {
        let settings = self.clone();
        Box::pin(async move { settings.forget_host_key(&destination, &still_used).await })
    }
}

pub(crate) type SshInUse = Vec<(SignInKey, SshDestination)>;

#[derive(Clone, Default)]
pub(crate) struct HostKeyBook {
    keys: Option<Arc<dyn HostKeys>>,
    records: Arc<Mutex<Records>>,
    forgetting: Arc<Turn<()>>,
}

#[derive(Default)]
struct Records {
    saved: SshInUse,
    gone: HashSet<SignInKey>,
    signing_in: Vec<Weak<Vec<SshDestination>>>,
    left: SshInUse,
}

pub(crate) struct SigningInAt {
    _places: Arc<Vec<SshDestination>>,
}

impl HostKeyBook {
    pub fn new(keys: Arc<dyn HostKeys>) -> Self {
        Self {
            keys: Some(keys),
            ..Self::default()
        }
    }

    pub fn saves(&self, saved: SshInUse) {
        let mut records = self.records();
        records
            .gone
            .retain(|gone| saved.iter().any(|(key, _)| key == gone));
        records.saved = saved;
    }

    pub fn saved_for(&self, key: &SignInKey) -> Option<SshDestination> {
        let records = self.records();
        let mut saved = records.saved.iter();
        let saved = saved.find(|(saved, _)| saved == key);
        saved.map(|(_, destination)| destination.clone())
    }

    pub fn is_gone(&self, key: &SignInKey) {
        self.records().gone.insert(key.clone());
    }

    pub fn signs_in_at(&self, places: impl IntoIterator<Item = SshDestination>) -> SigningInAt {
        let places = Arc::new(Vec::from_iter(places));
        let mut records = self.records();
        records.signing_in.retain(|kept| kept.strong_count() > 0);
        records.signing_in.push(Arc::downgrade(&places));
        SigningInAt { _places: places }
    }

    pub fn leaves(&self, key: &SignInKey, places: impl IntoIterator<Item = SshDestination>) {
        let mut records = self.records();
        for place in places {
            let left = (key.clone(), place);
            if !records.left.contains(&left) {
                records.left.push(left);
            }
        }
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.records.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Records {
    fn still_saved(&self) -> SshInUse {
        let saved = self.saved.iter();
        let saved = saved.filter(|(key, _)| !self.gone.contains(key));
        saved.cloned().collect()
    }

    fn signing_in(&self) -> Vec<SshDestination> {
        let places = self.signing_in.iter().filter_map(Weak::upgrade);
        places.flat_map(|places| places.to_vec()).collect()
    }
}

impl Reach {
    pub(crate) async fn forget_host_keys(&self, reporter: &Reporter) {
        let Some(keys) = &self.host_keys.keys else {
            return;
        };
        let _one_at_a_time = self.host_keys.forgetting.lock().await;
        let left = mem::take(&mut self.host_keys.records().left);
        if left.is_empty() {
            return;
        }
        let saved = self.host_keys.records().still_saved();
        let mut signed_in = Vec::new();
        let mut unreadable = Vec::new();
        for (key, _) in &saved {
            match self.load(key, Asking::Never).await {
                Ok(kept) => signed_in.extend(kept.and_then(|kept| kept.ssh_destination().cloned())),
                Err(SecretStoreFailed) => unreadable.push(key.clone()),
            }
        }
        let (signing_in, saved) = {
            let records = self.host_keys.records();
            (records.signing_in(), records.still_saved())
        };
        let may_be_left_later = !signing_in.is_empty();
        let saved = saved.into_iter().map(|(_, destination)| destination);
        let mut used: Vec<SshDestination> = Vec::new();
        for destination in saved.chain(signed_in).chain(signing_in) {
            if !used.contains(&destination) {
                used.push(destination);
            }
        }
        for (key, destination) in left {
            if unreadable.contains(&key) {
                self.host_keys.leaves(&key, [destination]);
                continue;
            }
            let forgotten = match used.contains(&destination) {
                true => Ok(()),
                false => keys.forget(destination.clone(), used.clone()).await,
            };
            if forgotten.is_err() {
                reporter.report(Event::HostKeyStays(destination.to_string()));
            } else if may_be_left_later {
                self.host_keys.leaves(&key, [destination]);
            }
        }
    }
}
