use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use purrdr_relay_client::test_support::{Incoming, TrafficCounter, Wire};
use purrdr_relay_client::{Error, ThisComputer};
use purrdr_relay_wire::close::UNAUTHORIZED_CLOSE_CODE;
use serde_json::Value;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};

use crate::FakeHost;
use crate::host::Talking;

const HEARTBEAT: Duration = Duration::from_secs(15);
const QUEUE: usize = 64;

#[derive(Clone)]
pub struct HostHere(Arc<Here>);

struct Here {
    records: Mutex<Records>,
    answering: watch::Sender<bool>,
}

struct Records {
    state: ThisComputer,
    host: Option<FakeHost>,
    looks: usize,
    refusal: Option<Error>,
}

impl Default for HostHere {
    fn default() -> Self {
        Self(Arc::new(Here {
            records: Mutex::new(Records {
                state: ThisComputer::NotInstalled,
                host: None,
                looks: 0,
                refusal: None,
            }),
            answering: watch::Sender::new(true),
        }))
    }
}

impl HostHere {
    pub fn runs(&self, host: &FakeHost) {
        let mut records = self.records();
        records.host = Some(host.clone());
        records.state = ThisComputer::Ready;
    }

    pub fn is(&self, state: ThisComputer) {
        self.records().state = state;
    }

    pub fn refuses_to_join(&self, refusal: impl Into<Option<Error>>) {
        self.records().refusal = refusal.into();
    }

    pub fn answers(&self, answering: bool) {
        self.0.answering.send_replace(answering);
    }

    pub fn looks_taken(&self) -> usize {
        self.records().looks
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.0.records.lock().expect("這台電腦")
    }

    async fn is_answering(&self) {
        let mut answering = self.0.answering.subscribe();
        let _ = answering.wait_for(|answering| *answering).await;
    }

    pub(crate) async fn looks(&self) -> ThisComputer {
        self.records().looks += 1;
        self.is_answering().await;
        self.records().state
    }

    pub(crate) async fn joins(&self, device_name: String) -> Result<String, Error> {
        self.is_answering().await;
        let host = self.reached()?;
        match self.records().refusal {
            Some(refusal) => Err(refusal),
            None => Ok(host.joins(device_name)),
        }
    }

    pub(crate) fn opens(
        &self,
        token: String,
        traffic: TrafficCounter,
    ) -> Result<Wire<String>, Error> {
        let host = self.reached()?;
        if host.is_offline() {
            return Err(Error::HostNotRunning);
        }
        Ok(line_to(host, token, traffic))
    }

    fn reached(&self) -> Result<FakeHost, Error> {
        let records = self.records();
        match (records.state, &records.host) {
            (ThisComputer::Ready, Some(host)) => Ok(host.clone()),
            (ThisComputer::NotRunning, _) => Err(Error::HostNotRunning),
            _ => Err(Error::HostNotInstalled),
        }
    }
}

pub(crate) fn line_to(host: FakeHost, token: String, traffic: TrafficCounter) -> Wire<String> {
    host.records().meters.push(traffic);
    let (to_app, incoming) = mpsc::channel(QUEUE);
    let (outgoing, from_app) = mpsc::channel(QUEUE);
    let beat_at = Instant::now() + HEARTBEAT;
    let line = DirectLine {
        to_app,
        from_app,
        beat_at,
    };
    tokio::spawn(async move { host.answers(Talking::Direct(line), &token).await });
    Wire { incoming, outgoing }
}

pub(crate) struct DirectLine {
    to_app: mpsc::Sender<Incoming>,
    from_app: mpsc::Receiver<String>,
    beat_at: Instant,
}

impl DirectLine {
    pub(crate) async fn hears(&mut self) -> Option<String> {
        loop {
            tokio::select! {
                heard = self.from_app.recv() => return heard,
                () = sleep_until(self.beat_at) => {
                    self.beat_at += HEARTBEAT;
                    self.to_app.try_send(Incoming::Ping).ok()?;
                }
            }
        }
    }

    pub(crate) async fn say(&mut self, message: Value) -> Option<()> {
        let message = Incoming::Text(message.to_string());
        self.to_app.send(message).await.ok()
    }

    pub(crate) async fn close(&mut self) -> Option<()> {
        let closed = Incoming::Closed(Some(UNAUTHORIZED_CLOSE_CODE));
        self.to_app.send(closed).await.ok()
    }
}
