use std::mem;

use purrdr_relay_client::{Credentials, Stage};
use tokio::sync::oneshot;

use crate::cause::{Cause, LineTrouble, NotPaired};
use crate::connections::SignInKey;
use crate::secrets::SecretStoreFailed;
use crate::services::{Event, Reach, Reporter};
use crate::{
    AddingHost, ConnectionKind, ConnectionMethod, HostId, HostServiceId, PairingFailure,
    PairingLink, ThisComputer, VerificationCode,
};

#[derive(Default)]
pub(crate) struct Adding {
    flow: Flow,
    last: u64,
    this_computer: ThisComputer,
    is_looking: bool,
}

#[derive(Default)]
enum Flow {
    #[default]
    Closed,
    Pasting {
        not_a_link: bool,
    },
    UnderWay(UnderWay),
    Added(HostId),
    MethodAdded(HostId),
    AlreadyHere(HostId),
    Failed(ConnectionKind, PairingFailure),
}

struct UnderWay {
    attempt: Attempt,
    kind: ConnectionKind,
    step: Step,
    _cancels_when_dropped: oneshot::Sender<()>,
}

enum Step {
    Connecting,
    WaitingForApproval(VerificationCode),
    SameHost(HostId, oneshot::Sender<Keeping>),
    Saving,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Attempt(u64);

pub(crate) enum Way {
    Link(PairingLink),
    ThisComputer,
}

pub(crate) struct ToAdd {
    attempt: Attempt,
    way: Way,
    cancelled: oneshot::Receiver<()>,
}

pub(crate) struct Paired {
    attempt: Attempt,
    key: SignInKey,
}

pub(crate) enum Keeping {
    AsNewHost,
    With(HostId),
    InPlaceOf(SignInKey),
}

pub(crate) struct Reached {
    pub service: HostServiceId,
    pub kind: ConnectionKind,
    answer: oneshot::Sender<Keeping>,
}

pub(crate) enum Progress {
    NotALink,
    NotHere(ThisComputer),
    WaitingForApproval(VerificationCode),
    Saving,
    Reached(Reached),
    Saved(SignInKey, ConnectionMethod),
    Replaced(SignInKey),
    Failed(PairingFailure),
    LeftBehind(Option<HostId>),
}

pub(crate) enum Outcome {
    Reached(Attempt, Reached),
    Add(Paired, ConnectionMethod),
    Refresh(Paired),
    TakeBack(Paired),
    LeftBehind(Option<HostId>),
}

struct Teller {
    attempt: Attempt,
    reporter: Reporter,
}

impl Teller {
    fn tell(&self, progress: Progress) {
        self.reporter.report(Event::Adding(self.attempt, progress));
    }
}

impl Way {
    fn kind(&self) -> ConnectionKind {
        match self {
            Self::Link(_) => ConnectionKind::Relay,
            Self::ThisComputer => ConnectionKind::ThisComputer,
        }
    }
}

impl Reached {
    pub fn keep(self, keeping: Keeping) {
        let _ = self.answer.send(keeping);
    }
}

impl Adding {
    pub fn shown(&self) -> Option<AddingHost> {
        Some(match &self.flow {
            Flow::Closed => return None,
            Flow::Pasting { not_a_link } => AddingHost::PasteLink {
                not_a_link: *not_a_link,
            },
            Flow::UnderWay(UnderWay { step, kind, .. }) => match step {
                Step::Connecting => AddingHost::Connecting(*kind),
                Step::WaitingForApproval(code) => AddingHost::WaitingForApproval(code.clone()),
                Step::SameHost(host, _) => AddingHost::SameHost {
                    host: host.clone(),
                    kind: *kind,
                },
                Step::Saving => AddingHost::Saving(*kind),
            },
            Flow::Added(host) => AddingHost::Added(host.clone()),
            Flow::MethodAdded(host) => AddingHost::MethodAdded(host.clone()),
            Flow::AlreadyHere(host) => AddingHost::AlreadyHere(host.clone()),
            Flow::Failed(kind, failure) => AddingHost::Failed {
                kind: *kind,
                failure: *failure,
            },
        })
    }

    pub fn this_computer(&self) -> ThisComputer {
        self.this_computer
    }

    pub fn is_looking(&self) -> bool {
        self.is_looking
    }

    pub fn starts_looking(&mut self) -> bool {
        let starts = matches!(self.flow, Flow::Pasting { .. }) && !self.is_looking;
        self.is_looking |= starts;
        starts
    }

    pub fn found(&mut self, this_computer: ThisComputer) {
        self.this_computer = this_computer;
        self.is_looking = false;
    }

    pub fn open(&mut self) {
        if matches!(
            self.flow,
            Flow::Closed | Flow::Added(_) | Flow::MethodAdded(_) | Flow::AlreadyHere(_)
        ) {
            self.flow = Flow::Pasting { not_a_link: false };
        }
    }

    pub fn paste_another(&mut self) {
        if matches!(self.flow, Flow::Failed(..)) {
            self.flow = Flow::Pasting { not_a_link: false };
        }
    }

    pub fn start(&mut self, way: Way) -> Option<ToAdd> {
        if !matches!(self.flow, Flow::Pasting { .. } | Flow::Failed(..)) {
            return None;
        }
        self.last += 1;
        let attempt = Attempt(self.last);
        let (cancels, cancelled) = oneshot::channel();
        self.flow = Flow::UnderWay(UnderWay {
            attempt,
            kind: way.kind(),
            step: Step::Connecting,
            _cancels_when_dropped: cancels,
        });
        Some(ToAdd {
            attempt,
            way,
            cancelled,
        })
    }

    pub fn ask(&mut self, attempt: Attempt, host: HostId, reached: Reached) {
        if let Some(under_way) = self.under_way(attempt) {
            under_way.step = Step::SameHost(host, reached.answer);
        }
    }

    pub fn agree(&mut self) {
        if let Flow::UnderWay(UnderWay { step, .. }) = &mut self.flow
            && matches!(step, Step::SameHost(..))
            && let Step::SameHost(host, answer) = mem::replace(step, Step::Saving)
        {
            let _ = answer.send(Keeping::With(host));
        }
    }

    pub fn close(&mut self) -> Option<HostId> {
        match mem::take(&mut self.flow) {
            Flow::Added(host) => Some(host),
            _ => None,
        }
    }

    pub fn forget(&mut self, host: &HostId) {
        if let Flow::Added(shown) | Flow::MethodAdded(shown) | Flow::AlreadyHere(shown) = &self.flow
            && shown == host
        {
            self.flow = Flow::Closed;
        }
    }

    pub fn heard(&mut self, attempt: Attempt, progress: Progress) -> Option<Outcome> {
        let paired = |key| Paired { attempt, key };
        let Some(under_way) = self.under_way(attempt) else {
            return match progress {
                Progress::Saved(key, _) => Some(Outcome::TakeBack(paired(key))),
                Progress::Replaced(key) => Some(Outcome::Refresh(paired(key))),
                Progress::Failed(PairingFailure::NotSaved { left_on_host: true }) => {
                    Some(Outcome::LeftBehind(None))
                }
                Progress::LeftBehind(host) => Some(Outcome::LeftBehind(host)),
                Progress::NotALink
                | Progress::NotHere(_)
                | Progress::WaitingForApproval(_)
                | Progress::Saving
                | Progress::Reached(_)
                | Progress::Failed(_) => None,
            };
        };
        match progress {
            Progress::WaitingForApproval(code) => under_way.step = Step::WaitingForApproval(code),
            Progress::Saving => under_way.step = Step::Saving,
            Progress::NotALink => self.flow = Flow::Pasting { not_a_link: true },
            Progress::NotHere(this_computer) => {
                self.flow = Flow::Pasting { not_a_link: false };
                self.this_computer = this_computer;
            }
            Progress::Failed(failure) => self.flow = Flow::Failed(under_way.kind, failure),
            Progress::Reached(reached) => return Some(Outcome::Reached(attempt, reached)),
            Progress::Saved(key, method) => return Some(Outcome::Add(paired(key), method)),
            Progress::Replaced(key) => return Some(Outcome::Refresh(paired(key))),
            Progress::LeftBehind(host) => return Some(Outcome::LeftBehind(host)),
        }
        None
    }

    pub fn added(&mut self, paired: Paired) {
        self.ends(&paired, Flow::Added(paired.key.host.clone()));
    }

    pub fn method_added(&mut self, paired: Paired) {
        self.ends(&paired, Flow::MethodAdded(paired.key.host.clone()));
    }

    pub fn refreshed(&mut self, paired: Paired) {
        self.ends(&paired, Flow::AlreadyHere(paired.key.host.clone()));
    }

    pub fn host_gone(&mut self, paired: &Paired) {
        if let Some(under_way) = self.under_way(paired.attempt) {
            self.flow = Flow::Failed(under_way.kind, PairingFailure::Unknown);
        }
    }

    fn ends(&mut self, paired: &Paired, flow: Flow) {
        if self.under_way(paired.attempt).is_some() {
            self.flow = flow;
        }
    }

    fn under_way(&mut self, attempt: Attempt) -> Option<&mut UnderWay> {
        match &mut self.flow {
            Flow::UnderWay(under_way) if under_way.attempt == attempt => Some(under_way),
            _ => None,
        }
    }
}

impl Paired {
    pub fn key(&self) -> &SignInKey {
        &self.key
    }
}

impl Reach {
    pub async fn add(self, to_add: ToAdd, known: Vec<SignInKey>, reporter: Reporter) {
        let ToAdd {
            attempt,
            way,
            mut cancelled,
        } = to_add;
        let teller = Teller { attempt, reporter };
        let kind = way.kind();
        let unused = HostId::new();
        let unused = SignInKey::of(&unused, &ConnectionMethod::first_of(&unused, kind, None));
        if self.load(&unused).await.is_err() {
            return teller.tell(Progress::Failed(PairingFailure::NoSecureStorage));
        }
        let credentials = match way {
            Way::Link(link) => self.pair(&link, &mut cancelled, &teller).await,
            Way::ThisComputer => self.join_this_computer(&mut cancelled, &teller).await,
        };
        if let Some(credentials) = credentials {
            teller.tell(Progress::Saving);
            self.keep(kind, credentials, known, cancelled, &teller)
                .await;
        }
    }

    async fn pair(
        &self,
        link: &PairingLink,
        cancelled: &mut oneshot::Receiver<()>,
        teller: &Teller,
    ) -> Option<Credentials> {
        let mut pairing = match self.client.pair(link.as_str(), &self.device_name) {
            Ok(pairing) => pairing,
            Err(error) => {
                teller.tell(match Cause::from(error) {
                    Cause::NotPaired(NotPaired::NotALink) => Progress::NotALink,
                    cause => Progress::Failed(cause.into()),
                });
                return None;
            }
        };
        loop {
            let stage = tokio::select! {
                biased;
                _ = &mut *cancelled => {
                    if let Some(credentials) = pairing.cancel().await {
                        self.let_go(credentials, None, teller).await;
                    }
                    return None;
                }
                stage = pairing.next() => stage,
            };
            let failure = match stage {
                Some(Ok(Stage::WaitingForApproval { verification_code })) => {
                    let code = VerificationCode::new(verification_code);
                    teller.tell(Progress::WaitingForApproval(code));
                    continue;
                }
                Some(Ok(Stage::Approved(credentials))) => return Some(credentials),
                Some(Ok(_)) => continue,
                Some(Err(error)) => Cause::from(error).into(),
                None => PairingFailure::Unknown,
            };
            teller.tell(Progress::Failed(failure));
            return None;
        }
    }

    async fn join_this_computer(
        &self,
        cancelled: &mut oneshot::Receiver<()>,
        teller: &Teller,
    ) -> Option<Credentials> {
        let joined = tokio::select! {
            biased;
            _ = cancelled => return None,
            joined = self.client.join_this_computer(&self.device_name) => joined,
        };
        joined
            .map_err(|error| teller.tell(not_added(error.into())))
            .ok()
    }

    async fn keep(
        &self,
        kind: ConnectionKind,
        credentials: Credentials,
        known: Vec<SignInKey>,
        cancelled: oneshot::Receiver<()>,
        teller: &Teller,
    ) {
        let is_first = known.is_empty();
        if let Some(key) = self.already_known(&credentials, known).await {
            return self.replace(key, credentials, teller).await;
        }
        let service = if kind == ConnectionKind::Relay && is_first {
            None
        } else {
            let reached = tokio::select! {
                biased;
                _ = cancelled => return self.let_go(credentials, None, teller).await,
                reached = self.client.connect(&credentials) => reached,
            };
            match reached {
                Ok(connection) => {
                    let service = connection.host_id().map(HostServiceId::new);
                    connection.close().await;
                    service
                }
                Err(_) if kind == ConnectionKind::Relay => None,
                Err(error) => {
                    teller.tell(not_added(error.into()));
                    return self.let_go(credentials, None, teller).await;
                }
            }
        };
        let keeping = match service {
            None => Keeping::AsNewHost,
            Some(service) => {
                let (answer, answered) = oneshot::channel();
                teller.tell(Progress::Reached(Reached {
                    service,
                    kind,
                    answer,
                }));
                match answered.await {
                    Ok(keeping) => keeping,
                    Err(_) => return self.let_go(credentials, None, teller).await,
                }
            }
        };
        let (key, saved) = match keeping {
            Keeping::AsNewHost => {
                let host = HostId::new();
                let method = ConnectionMethod::first_of(&host, kind, None);
                let key = SignInKey::of(&host, &method);
                (key.clone(), Progress::Saved(key, method))
            }
            Keeping::With(host) => {
                let method = ConnectionMethod::another(kind, None);
                let key = SignInKey::of(&host, &method);
                (key.clone(), Progress::Saved(key, method))
            }
            Keeping::InPlaceOf(key) => (key.clone(), Progress::Replaced(key)),
        };
        let turn = self.turn(&key).await;
        match self.save(&key, &credentials).await {
            Ok(()) => teller.tell(saved),
            Err(SecretStoreFailed) => {
                let left_on_host = self.revoke(&credentials).await;
                let _ = self.delete(&key).await;
                teller.tell(Progress::Failed(PairingFailure::NotSaved { left_on_host }));
            }
        }
        drop(turn);
    }

    async fn already_known(
        &self,
        credentials: &Credentials,
        known: Vec<SignInKey>,
    ) -> Option<SignInKey> {
        for key in known {
            if let Ok(Some(saved)) = self.load(&key).await
                && saved.is_same_host(credentials)
            {
                return Some(key);
            }
        }
        None
    }

    async fn replace(&self, key: SignInKey, new: Credentials, teller: &Teller) {
        if let Err(error) = self.client.connect(&new).await {
            teller.tell(not_added(error.into()));
            return self.let_go(new, Some(key.host), teller).await;
        }
        let turn = self.turn(&key).await;
        let old = match self.load(&key).await {
            Ok(Some(old)) => old,
            Ok(None) => {
                drop(turn);
                teller.tell(Progress::Failed(PairingFailure::Unknown));
                return self.let_go(new, None, teller).await;
            }
            Err(SecretStoreFailed) => {
                drop(turn);
                return self.not_saved(new, teller).await;
            }
        };
        if self.save(&key, &new).await.is_err() {
            let _ = self.save(&key, &old).await;
            drop(turn);
            return self.not_saved(new, teller).await;
        }
        teller.tell(Progress::Replaced(key.clone()));
        drop(turn);
        self.let_go(old, Some(key.host), teller).await;
    }

    async fn not_saved(&self, new: Credentials, teller: &Teller) {
        let left_on_host = self.revoke(&new).await;
        teller.tell(Progress::Failed(PairingFailure::NotSaved { left_on_host }));
    }

    async fn let_go(&self, unused: Credentials, host: Option<HostId>, teller: &Teller) {
        if self.revoke(&unused).await {
            teller.tell(Progress::LeftBehind(host));
        }
    }

    pub async fn take_back(self, paired: Paired, reporter: Reporter) {
        let left_on_host = self.revoke_saved(&paired.key).await;
        let _ = self.delete(&paired.key).await;
        let not_saved = Progress::Failed(PairingFailure::NotSaved { left_on_host });
        reporter.report(Event::Adding(paired.attempt, not_saved));
    }
}

fn not_added(cause: Cause) -> Progress {
    match cause {
        Cause::Line(LineTrouble::NotInstalled) => Progress::NotHere(ThisComputer::NotInstalled),
        Cause::Line(LineTrouble::NotRunning) => Progress::NotHere(ThisComputer::NotRunning),
        cause => Progress::Failed(cause.into()),
    }
}

impl From<Cause> for PairingFailure {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::NotPaired(NotPaired::LinkNotAccepted) => Self::LinkNotAccepted,
            Cause::NotPaired(NotPaired::Denied) => Self::Denied,
            Cause::NotPaired(NotPaired::NoApprover) => Self::NoApprover,
            Cause::DifferentHost => Self::DifferentHost,
            Cause::HostTooOld => Self::HostTooOld,
            Cause::Line(LineTrouble::HostOffline) => Self::HostOffline,
            Cause::Line(LineTrouble::RelayUnreachable) => Self::RelayUnreachable,
            Cause::Line(LineTrouble::RelayBusy) => Self::RelayBusy,
            Cause::Line(LineTrouble::TooManyDevices) => Self::TooManyDevices,
            Cause::HostBusy => Self::HostBusy,
            Cause::Line(
                LineTrouble::Lost
                | LineTrouble::Removed
                | LineTrouble::NotInstalled
                | LineTrouble::NotRunning,
            )
            | Cause::Herdr(_)
            | Cause::Refused(_)
            | Cause::NotPaired(NotPaired::NotALink)
            | Cause::OutcomeUnknown
            | Cause::Unknown => Self::Unknown,
        }
    }
}
