use std::future::pending;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use purrdr_desktop_core::{AskedToSignIn, HostKeyForgotten, HostKeys, Typed};
use purrdr_relay_client::test_support::{
    HostTask, SshPlace, SshReach, TaskOutput, TrafficCounter, Wire,
};
use purrdr_relay_client::{Error, SshDestination, SshHostKey};
use tokio::sync::{mpsc, watch};

use crate::FakeHost;
use crate::direct::line_to;
use crate::service_setup::ServiceSetup;

const ALGORITHM: &str = "ssh-ed25519";

pub const SIGN_IN_PAGE: &str = "https://login.tailscale.com/a/1a2b3c4d5e6f";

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
    signed_in_to_tailscale: watch::Sender<Result<(), Error>>,
    setup: ServiceSetup,
}

struct Records {
    routes: Vec<(String, FakeHost)>,
    key: HostKey,
    presented: u8,
    trusted: Vec<(String, String)>,
    cannot_forget: Option<Error>,
    is_slow_to_forget: bool,
    refusal: Option<Error>,
    signed_in: usize,
    silent: Vec<String>,
    asks_for_tailscale: bool,
    asker: Option<mpsc::UnboundedSender<AskedToSignIn>>,
}

impl Default for HostsOverSsh {
    fn default() -> Self {
        Self(Arc::new(Ssh {
            records: Mutex::new(Records {
                routes: Vec::new(),
                key: HostKey::Recorded,
                presented: b'A',
                trusted: Vec::new(),
                cannot_forget: None,
                is_slow_to_forget: false,
                refusal: None,
                signed_in: 0,
                silent: Vec::new(),
                asks_for_tailscale: false,
                asker: None,
            }),
            answering: watch::Sender::new(true),
            signed_in_to_tailscale: watch::Sender::new(Ok(())),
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

    fn may_sign_in(&self, destination: &SshDestination) -> Result<(), Error> {
        if let Some(refusal) = self.refusal {
            return Err(refusal);
        }
        match self.key {
            HostKey::Recorded => Ok(()),
            HostKey::New => {
                let name = recorded_as(destination);
                let mut trusted = self.trusted.iter();
                match trusted.find(|(trusted, _)| *trusted == name) {
                    Some((_, fingerprint)) if *fingerprint == self.fingerprint() => Ok(()),
                    Some(_) => Err(Error::SshHostKeyChanged),
                    None => Err(Error::SshHostKeyUnknown),
                }
            }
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
        let records = self.records();
        let trusted = records.trusted.iter();
        trusted
            .map(|(_, fingerprint)| fingerprint.clone())
            .collect()
    }

    pub fn remembers(&self) -> Vec<String> {
        let records = self.records();
        records
            .trusted
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn cannot_forget(&self, trouble: impl Into<Option<Error>>) {
        self.records().cannot_forget = trouble.into();
    }

    pub fn is_slow_to_forget(&self) {
        self.records().is_slow_to_forget = true;
    }

    pub fn refuses(&self, refusal: impl Into<Option<Error>>) {
        self.records().refusal = refusal.into();
    }

    pub fn never_answers_at(&self, destination: &str) {
        self.records().silent.push(destination.to_owned());
    }

    pub fn asks_to_sign_in_to_tailscale(&self) {
        self.records().asks_for_tailscale = true;
    }

    pub fn tailscale_sign_in_ends(&self, result: Result<(), Error>) {
        self.records().asks_for_tailscale = result.is_err();
        let _ = self.0.signed_in_to_tailscale.send_replace(result);
    }

    pub(crate) fn tells_of_sign_ins(&self, asker: mpsc::UnboundedSender<AskedToSignIn>) {
        self.records().asker = Some(asker);
    }

    async fn passes_tailscale(&self, destination: &SshDestination) -> Result<(), Error> {
        let mut signed_in = self.0.signed_in_to_tailscale.subscribe();
        let (waits, mut over) = watch::channel(());
        {
            let records = self.records();
            if !records.asks_for_tailscale {
                return Ok(());
            }
            let asker = records.asker.as_ref();
            let asker = asker.ok_or(Error::TailscaleSignInRequired)?;
            let over = async move {
                let _ = over.changed().await;
            };
            let page = Typed::new(SIGN_IN_PAGE);
            let asked = AskedToSignIn::new(destination.to_string(), page, over);
            let sent = asker.send(asked);
            sent.map_err(|_| Error::TailscaleSignInRequired)?;
        }
        tokio::select! {
            () = waits.closed() => Err(Error::TailscaleSignInRequired),
            _ = signed_in.changed() => *signed_in.borrow(),
        }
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

    pub(crate) async fn reach(&self, destination: SshDestination) -> Result<SshReach, Error> {
        self.records().host_at(&destination)?;
        self.passes_tailscale(&destination).await?;
        let mut records = self.records();
        match records.may_sign_in(&destination) {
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
        let trusted = (recorded_as(key.destination()), key.fingerprint().to_owned());
        records.trusted.push(trusted);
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

    pub(crate) async fn opens(
        &self,
        place: &SshPlace,
        token: String,
        traffic: TrafficCounter,
    ) -> Result<Wire<String>, Error> {
        self.passes_tailscale(place.destination()).await?;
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
        Ok(line_to(host, token, traffic))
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
        records.may_sign_in(place.destination())?;
        records.host_at(place.destination())
    }
}

impl HostKeys for HostsOverSsh {
    fn forget(
        &self,
        destination: SshDestination,
        still_used: Vec<SshDestination>,
    ) -> HostKeyForgotten {
        let ssh = self.clone();
        Box::pin(async move {
            if ssh.records().is_slow_to_forget {
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            let mut records = ssh.records();
            if let Some(trouble) = records.cannot_forget {
                return Err(trouble);
            }
            let name = recorded_as(&destination);
            if still_used.iter().all(|used| recorded_as(used) != name) {
                records.trusted.retain(|(trusted, _)| *trusted != name);
            }
            Ok(())
        })
    }
}

fn recorded_as(destination: &SshDestination) -> String {
    let destination = destination.to_string();
    let host = destination.split_once('@').map(|(_, host)| host);
    host.unwrap_or(&destination).to_ascii_lowercase()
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
