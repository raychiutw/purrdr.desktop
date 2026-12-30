use std::fmt;
use std::pin::{Pin, pin};
use std::time::Duration;

use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::watch;
use tokio::time::sleep;

use crate::runner::{Hold, Work};
use crate::services::{Event, Reporter};
use crate::{Host, HostId, HostStatus, HostTrouble, SshTrouble, Typed};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TailscaleSignInKey(u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TailscaleSignIn {
    pub key: TailscaleSignInKey,
    pub host: Option<String>,
    pub destination: String,
    page: Typed,
    pub is_opened: bool,
}

pub struct AskedToSignIn {
    destination: String,
    page: Typed,
    over: Over,
}

pub type SignInsAsked = UnboundedReceiver<AskedToSignIn>;

#[derive(Clone)]
pub(crate) struct SigningIn(watch::Sender<usize>);

struct Counted(SigningIn);

pub(crate) type Over = Pin<Box<dyn Future<Output = ()> + Send>>;

#[derive(Default)]
pub(crate) struct TailscaleSignIns {
    last: u64,
    waiting: Vec<Waiting>,
    timed_out: Vec<HostId>,
    unfinished: Option<HostId>,
}

struct Waiting {
    shown: TailscaleSignIn,
    host: Option<HostId>,
    _hold: Hold,
}

impl TailscaleSignIn {
    pub fn page(&self) -> &str {
        self.page.text()
    }
}

impl AskedToSignIn {
    pub fn new(
        destination: String,
        page: Typed,
        over: impl Future<Output = ()> + Send + 'static,
    ) -> Self {
        Self {
            destination,
            page,
            over: Box::pin(over),
        }
    }
}

impl From<purrdr_relay_client::TailscaleSignIn> for AskedToSignIn {
    fn from(asked: purrdr_relay_client::TailscaleSignIn) -> Self {
        let destination = asked.destination().to_string();
        let page = Typed::new(asked.url());
        Self::new(destination, page, async move { asked.over().await })
    }
}

impl fmt::Debug for AskedToSignIn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AskedToSignIn(..)")
    }
}

impl Default for SigningIn {
    fn default() -> Self {
        Self(watch::Sender::new(0))
    }
}

impl SigningIn {
    fn count(&self) -> Counted {
        self.0.send_modify(|waiting| *waiting += 1);
        Counted(self.clone())
    }

    pub async fn within<T>(&self, longest: Duration, work: impl Future<Output = T>) -> Option<T> {
        let mut work = pin!(work);
        tokio::select! {
            biased;
            done = &mut work => Some(done),
            () = self.passes(longest) => None,
        }
    }

    async fn passes(&self, longest: Duration) {
        let mut waiting = self.0.subscribe();
        loop {
            let _ = waiting.wait_for(|waiting| *waiting == 0).await;
            tokio::select! {
                () = sleep(longest) => return,
                _ = waiting.wait_for(|waiting| *waiting > 0) => {}
            }
        }
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.0.send_modify(|waiting| *waiting -= 1);
    }
}

pub(crate) async fn listen(mut asked: SignInsAsked, signing_in: SigningIn, reporter: Reporter) {
    while let Some(mut asked) = asked.recv().await {
        let (counted, over) = (signing_in.count(), asked.over);
        asked.over = Box::pin(async move {
            let _counted = counted;
            over.await;
        });
        reporter.report(Event::AskedToSignIn(asked));
    }
}

impl TailscaleSignIns {
    pub fn shown(&self) -> Option<TailscaleSignIn> {
        self.waiting.first().map(|waiting| waiting.shown.clone())
    }

    pub fn unfinished(&self) -> Option<HostId> {
        self.unfinished.clone()
    }

    pub fn asked(&mut self, asked: AskedToSignIn, hosts: &[Host]) -> Work {
        self.last += 1;
        let key = TailscaleSignInKey(self.last);
        let hold = Hold::new();
        let held = hold.held();
        let goes_there = |host: &&Host| {
            let mut methods = host.connections.all().iter();
            methods.any(|method| method.address.as_deref() == Some(&*asked.destination))
        };
        let host = hosts.iter().find(goes_there);
        self.waiting.push(Waiting {
            host: host.map(|host| host.id.clone()),
            shown: TailscaleSignIn {
                key,
                host: host.map(|host| host.name.clone()),
                destination: asked.destination,
                page: asked.page,
                is_opened: false,
            },
            _hold: hold,
        });
        Work::WaitForSignIn(key, asked.over, held)
    }

    pub fn opened(&mut self, key: TailscaleSignInKey) {
        let mut waiting = self.waiting.iter_mut();
        if let Some(waiting) = waiting.find(|waiting| waiting.shown.key == key) {
            waiting.shown.is_opened = true;
        }
    }

    pub fn is_signing_in_to(&self, host: &HostId) -> bool {
        let mut waiting = self.waiting.iter();
        waiting.any(|waiting| waiting.host.as_ref() == Some(host))
    }

    pub fn over(&mut self, key: TailscaleSignInKey) {
        self.waiting.retain(|waiting| waiting.shown.key != key);
    }

    pub fn dismiss(&mut self) {
        self.unfinished = None;
    }

    pub fn follow(&mut self, hosts: &[Host]) {
        let took_too_long = HostTrouble::Ssh(SshTrouble::TailscaleSignInTimedOut);
        let took_too_long = HostStatus::Troubled(took_too_long);
        let timed_out = hosts.iter().filter(|host| host.status == took_too_long);
        let timed_out: Vec<_> = timed_out.map(|host| host.id.clone()).collect();
        let is_new = |host: &&HostId| !self.timed_out.contains(host);
        if let Some(host) = timed_out.iter().find(is_new) {
            self.unfinished = Some(host.clone());
        }
        self.unfinished.take_if(|host| !timed_out.contains(host));
        self.timed_out = timed_out;
    }
}
