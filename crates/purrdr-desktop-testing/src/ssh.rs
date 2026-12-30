use std::future::pending;
use std::sync::{Arc, Mutex, MutexGuard};

use purrdr_relay_client::test_support::{HostTask, SshPlace, SshReach, TaskOutput, Wire};
use purrdr_relay_client::{Error, SshDestination, SshHostKey};
use tokio::sync::{mpsc, watch};

use crate::FakeHost;
use crate::direct::line_to;
use crate::service_setup::ServiceSetup;

const ALGORITHM: &str = "ssh-ed25519";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostKey {
    Recorded,
    New,
    Changed,
}

#[derive(Clone)]
pub struct HostsOverSsh(Arc<Ssh>);

struct Ssh {
    records: Mutex<Records>,
    answering: watch::Sender<bool>,
    setup: ServiceSetup,
}

struct Records {
    routes: Vec<(String, FakeHost)>,
    key: HostKey,
    presented: u8,
    trusted: Vec<String>,
    refusal: Option<Error>,
    signed_in: usize,
    silent: Vec<String>,
}

impl Default for HostsOverSsh {
    fn default() -> Self {
        Self(Arc::new(Ssh {
            records: Mutex::new(Records {
                routes: Vec::new(),
                key: HostKey::Recorded,
                presented: b'A',
                trusted: Vec::new(),
                refusal: None,
                signed_in: 0,
                silent: Vec::new(),
            }),
            answering: watch::Sender::new(true),
            setup: ServiceSetup::default(),
        }))
    }
}

impl Records {
    fn fingerprint(&self) -> String {
        format!(
            "SHA256:{}",
            char::from(self.presented).to_string().repeat(43)
        )
    }

    fn may_sign_in(&self) -> Result<(), Error> {
        if let Some(refusal) = self.refusal {
            return Err(refusal);
        }
        match self.key {
            HostKey::Recorded => Ok(()),
            HostKey::New if self.trusted.contains(&self.fingerprint()) => Ok(()),
            HostKey::New => Err(Error::SshHostKeyUnknown),
            HostKey::Changed => Err(Error::SshHostKeyChanged),
        }
    }

    fn is_silent_at(&self, destination: &SshDestination) -> bool {
        self.silent.contains(&destination.to_string())
    }

    fn host_at(&self, destination: &SshDestination) -> Result<FakeHost, Error> {
        let destination = destination.to_string();
        let mut routes = self.routes.iter();
        let route = routes.find(|(known, _)| *known == destination);
        route
            .map(|(_, host)| host.clone())
            .ok_or(Error::SshUnreachable)
    }
}

impl HostsOverSsh {
    pub fn leads_to(&self, destination: &str, host: &FakeHost) {
        let route = (destination.to_owned(), host.clone());
        let mut records = self.records();
        records.routes.retain(|(known, _)| *known != route.0);
        records.routes.push(route);
    }

    pub fn host_key_is(&self, key: HostKey) {
        self.records().key = key;
    }

    pub fn presents_another_key(&self) {
        self.records().presented += 1;
    }

    pub fn fingerprint(&self) -> String {
        self.records().fingerprint()
    }

    pub fn trusted(&self) -> Vec<String> {
        self.records().trusted.clone()
    }

    pub fn refuses(&self, refusal: impl Into<Option<Error>>) {
        self.records().refusal = refusal.into();
    }

    pub fn never_answers_at(&self, destination: &str) {
        self.records().silent.push(destination.to_owned());
    }

    pub fn answers(&self, answering: bool) {
        self.0.answering.send_replace(answering);
    }

    pub fn setup(&self) -> &ServiceSetup {
        &self.0.setup
    }

    pub fn times_signed_in(&self) -> usize {
        self.records().signed_in
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.0.records.lock().expect("SSH")
    }

    pub(crate) fn reach(&self, destination: SshDestination) -> Result<SshReach, Error> {
        let mut records = self.records();
        records.host_at(&destination)?;
        match records.may_sign_in() {
            Ok(()) => {
                records.signed_in += 1;
                Ok(SshReach::Ready(SshPlace::new(destination)))
            }
            Err(Error::SshHostKeyUnknown) => {
                let fingerprint = records.fingerprint();
                let key = SshHostKey::new(destination, ALGORITHM, fingerprint);
                Ok(SshReach::Confirm(key))
            }
            Err(error) => Err(error),
        }
    }

    pub(crate) fn trust(&self, key: &SshHostKey) -> Result<(), Error> {
        let mut records = self.records();
        if key.fingerprint() != records.fingerprint() {
            return Err(Error::SshHostKeyChanged);
        }
        records.trusted.push(key.fingerprint().to_owned());
        Ok(())
    }

    pub(crate) async fn joins(
        &self,
        place: &SshPlace,
        device_name: String,
    ) -> Result<String, Error> {
        let host = self.signs_in(place)?;
        if !self.setup().is_installed() {
            return Err(Error::HostNotInstalled);
        }
        let token = host.joins(device_name);
        let mut answering = self.0.answering.subscribe();
        let _ = answering.wait_for(|answering| *answering).await;
        Ok(token)
    }

    pub(crate) fn opens(&self, place: &SshPlace, token: String) -> Result<Wire<String>, Error> {
        let host = self.signs_in(place)?;
        if !self.setup().is_installed() {
            return Err(Error::HostNotInstalled);
        }
        if host.is_offline() {
            return Err(Error::SshUnreachable);
        }
        if self.records().is_silent_at(place.destination()) {
            return Ok(silent_line());
        }
        Ok(line_to(host, token))
    }

    pub(crate) async fn runs(&self, place: &SshPlace, task: HostTask) -> Result<TaskOutput, Error> {
        let host = self.signs_in(place)?;
        self.setup().runs(&task, &host).await
    }

    pub(crate) fn is_running(&self, place: &SshPlace) -> Result<bool, Error> {
        self.signs_in(place)?;
        Ok(self.setup().is_running())
    }

    fn signs_in(&self, place: &SshPlace) -> Result<FakeHost, Error> {
        let records = self.records();
        records.may_sign_in()?;
        records.host_at(place.destination())
    }
}

fn silent_line() -> Wire<String> {
    let (to_app, incoming) = mpsc::channel(1);
    let (outgoing, from_app) = mpsc::channel(1);
    tokio::spawn(async move {
        let _open = (to_app, from_app);
        pending::<()>().await;
    });
    Wire { incoming, outgoing }
}
