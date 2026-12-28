use std::mem;

use purrdr_relay_client::{Credentials, Pairing, SshDestination, Stage};
use tokio::sync::oneshot;

use crate::cause::{Cause, LineTrouble, NotPaired};
use crate::connections::{SignInKey, address_of, is_same_address, shown_address};
use crate::secrets::SecretStoreFailed;
use crate::services::{Event, Reach, Reporter};
use crate::{
    AddingHost, AddingWay, ConnectionKind, ConnectionMethod, HostId, HostServiceId, LinkProblem,
    PairingFailure, PairingLink, PresentedHostKey, ThisComputer, Typed, VerificationCode,
};

#[derive(Default)]
pub(crate) struct Adding {
    flow: Flow,
    to: Option<HostId>,
    last: u64,
    this_computer: ThisComputer,
    is_looking: bool,
}

#[derive(Default)]
enum Flow {
    #[default]
    Closed,
    Pasting {
        problem: Option<LinkProblem>,
    },
    EnteringAddress {
        not_an_address: bool,
    },
    EnteringSshDestination {
        not_a_destination: bool,
    },
    UnderWay(UnderWay),
    Added(HostId),
    MethodAdded(HostId),
    AlreadyHere(HostId),
    Failed(AddingWay, PairingFailure),
}

struct UnderWay {
    attempt: Attempt,
    way: AddingWay,
    step: Step,
    _cancels_when_dropped: oneshot::Sender<()>,
}

enum Step {
    Connecting,
    WaitingForApproval(VerificationCode),
    ConfirmingHostKey(PresentedHostKey, oneshot::Sender<()>),
    ConfirmingFingerprint(Presented, oneshot::Sender<()>),
    RelayOffered(PairingFailure, oneshot::Sender<()>),
    SameHost(HostId, ConnectionKind, oneshot::Sender<Keeping>),
    Saving,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Attempt(u64);

pub(crate) enum Way {
    Link(PairingLink),
    Address(String, Typed),
    Ssh(SshDestination),
    ThisComputer,
}

pub(crate) struct Presented {
    address: String,
    fingerprint: String,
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

enum Known {
    SameWay(SignInKey),
    AnotherAddress(HostId),
}

pub(crate) struct Reached {
    pub service: Option<HostServiceId>,
    pub same_key_as: Option<HostId>,
    pub kind: ConnectionKind,
    pub address: Option<String>,
    answer: oneshot::Sender<Keeping>,
}

pub(crate) enum Progress {
    NotHere(ThisComputer),
    ConfirmHostKey(PresentedHostKey, oneshot::Sender<()>),
    ConfirmFingerprint(Presented, oneshot::Sender<()>),
    RelayOffered(PairingFailure, oneshot::Sender<()>),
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

pub(crate) struct Teller {
    attempt: Attempt,
    reporter: Reporter,
}

impl Teller {
    pub fn tell(&self, progress: Progress) {
        self.reporter.report(Event::Adding(self.attempt, progress));
    }
}

impl Way {
    fn shown(&self) -> AddingWay {
        match self {
            Self::Link(_) => AddingWay::Link,
            Self::Address(..) => AddingWay::Address,
            Self::Ssh(_) => AddingWay::Ssh,
            Self::ThisComputer => AddingWay::ThisComputer,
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
            Flow::Pasting { problem } => AddingHost::PasteLink { problem: *problem },
            Flow::EnteringAddress { not_an_address } => AddingHost::EnterAddress {
                not_an_address: *not_an_address,
            },
            Flow::EnteringSshDestination { not_a_destination } => AddingHost::EnterSshDestination {
                not_a_destination: *not_a_destination,
            },
            Flow::UnderWay(UnderWay { step, way, .. }) => match step {
                Step::Connecting => AddingHost::Connecting(*way),
                Step::ConfirmingHostKey(key, _) => AddingHost::ConfirmHostKey(key.clone()),
                Step::ConfirmingFingerprint(presented, _) => AddingHost::ConfirmFingerprint {
                    address: presented.address.clone(),
                    fingerprint: presented.fingerprint.clone(),
                },
                Step::RelayOffered(reason, _) => AddingHost::RelayOffered { reason: *reason },
                Step::WaitingForApproval(code) => AddingHost::WaitingForApproval(code.clone()),
                Step::SameHost(host, kind, _) => AddingHost::SameHost {
                    host: host.clone(),
                    kind: *kind,
                },
                Step::Saving => AddingHost::Saving(*way),
            },
            Flow::Added(host) => AddingHost::Added(host.clone()),
            Flow::MethodAdded(host) => AddingHost::MethodAdded(host.clone()),
            Flow::AlreadyHere(host) => AddingHost::AlreadyHere(host.clone()),
            Flow::Failed(way, failure) => AddingHost::Failed {
                way: *way,
                failure: *failure,
            },
        })
    }

    pub fn to(&self) -> Option<&HostId> {
        self.to.as_ref()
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

    pub fn open(&mut self, to: Option<HostId>) {
        if !matches!(self.flow, Flow::UnderWay(_)) {
            self.to = to;
        }
        if matches!(
            self.flow,
            Flow::Closed | Flow::Added(_) | Flow::MethodAdded(_) | Flow::AlreadyHere(_)
        ) {
            self.flow = Flow::Pasting { problem: None };
        }
    }

    pub fn paste_another(&mut self) {
        if matches!(
            self.flow,
            Flow::Failed(..) | Flow::EnteringAddress { .. } | Flow::EnteringSshDestination { .. }
        ) {
            self.flow = Flow::Pasting { problem: None };
        }
    }

    pub fn enter_address(&mut self) {
        self.show_address_form(false);
    }

    pub fn not_an_address(&mut self) {
        self.show_address_form(true);
    }

    fn show_address_form(&mut self, not_an_address: bool) {
        if self.may_start() {
            self.flow = Flow::EnteringAddress { not_an_address };
        }
    }

    pub fn confirm_fingerprint(&mut self) {
        if let Flow::UnderWay(UnderWay { step, .. }) = &mut self.flow
            && matches!(step, Step::ConfirmingFingerprint(..))
            && let Step::ConfirmingFingerprint(_, answer) = mem::replace(step, Step::Connecting)
        {
            let _ = answer.send(());
        }
    }

    pub fn enter_ssh_destination(&mut self) {
        self.show_ssh_form(false);
    }

    pub fn not_a_destination(&mut self) {
        self.show_ssh_form(true);
    }

    fn show_ssh_form(&mut self, not_a_destination: bool) {
        if self.may_start() {
            self.flow = Flow::EnteringSshDestination { not_a_destination };
        }
    }

    pub fn confirm_host_key(&mut self) {
        if let Flow::UnderWay(UnderWay { step, .. }) = &mut self.flow
            && matches!(step, Step::ConfirmingHostKey(..))
            && let Step::ConfirmingHostKey(_, answer) = mem::replace(step, Step::Connecting)
        {
            let _ = answer.send(());
        }
    }

    pub fn cannot_use(&mut self, problem: LinkProblem) {
        if self.may_start() {
            let problem = Some(problem);
            self.flow = Flow::Pasting { problem };
        }
    }

    fn may_start(&self) -> bool {
        matches!(
            self.flow,
            Flow::Pasting { .. }
                | Flow::EnteringAddress { .. }
                | Flow::EnteringSshDestination { .. }
                | Flow::Failed(..)
        )
    }

    pub fn start(&mut self, way: Way) -> Option<ToAdd> {
        if !self.may_start() {
            return None;
        }
        self.last += 1;
        let attempt = Attempt(self.last);
        let (cancels, cancelled) = oneshot::channel();
        self.flow = Flow::UnderWay(UnderWay {
            attempt,
            way: way.shown(),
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
            under_way.step = Step::SameHost(host, reached.kind, reached.answer);
        }
    }

    pub fn use_relay(&mut self) {
        if let Flow::UnderWay(UnderWay { step, .. }) = &mut self.flow
            && matches!(step, Step::RelayOffered(..))
            && let Step::RelayOffered(_, answer) = mem::replace(step, Step::Connecting)
        {
            let _ = answer.send(());
        }
    }

    pub fn agree(&mut self) {
        if let Flow::UnderWay(UnderWay { step, .. }) = &mut self.flow
            && matches!(step, Step::SameHost(..))
            && let Step::SameHost(host, _, answer) = mem::replace(step, Step::Saving)
        {
            let _ = answer.send(Keeping::With(host));
        }
    }

    pub fn close(&mut self) -> Option<HostId> {
        self.to = None;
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
        if self.to.as_ref() == Some(host) || matches!(self.flow, Flow::Closed) {
            self.to = None;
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
                Progress::NotHere(_)
                | Progress::ConfirmHostKey(..)
                | Progress::ConfirmFingerprint(..)
                | Progress::RelayOffered(..)
                | Progress::WaitingForApproval(_)
                | Progress::Saving
                | Progress::Reached(_)
                | Progress::Failed(_) => None,
            };
        };
        match progress {
            Progress::WaitingForApproval(code) => under_way.step = Step::WaitingForApproval(code),
            Progress::Saving => under_way.step = Step::Saving,
            Progress::ConfirmFingerprint(presented, answer) => {
                under_way.step = Step::ConfirmingFingerprint(presented, answer);
            }
            Progress::ConfirmHostKey(key, answer) => {
                under_way.step = Step::ConfirmingHostKey(key, answer);
            }
            Progress::RelayOffered(reason, answer) => {
                under_way.step = Step::RelayOffered(reason, answer);
            }
            Progress::NotHere(this_computer) => {
                self.flow = Flow::Pasting { problem: None };
                self.this_computer = this_computer;
            }
            Progress::Failed(failure) => {
                let failure = failure.told_for(under_way.way);
                self.flow = Flow::Failed(under_way.way, failure);
            }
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
            self.flow = Flow::Failed(under_way.way, PairingFailure::Unknown);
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
        let unused = HostId::new();
        let any = ConnectionMethod::first_of(&unused, ConnectionKind::Relay, None);
        let unused = SignInKey::of(&unused, &any);
        if self.load(&unused).await.is_err() {
            return teller.tell(Progress::Failed(PairingFailure::NoSecureStorage));
        }
        let credentials = match way {
            Way::Link(link) => self.pair(&link, &mut cancelled, &teller).await,
            Way::Address(address, code) => {
                self.pair_at(&address, &code, &mut cancelled, &teller).await
            }
            Way::Ssh(destination) => {
                self.join_over_ssh(&destination, &mut cancelled, &teller)
                    .await
            }
            Way::ThisComputer => self.join_this_computer(&mut cancelled, &teller).await,
        };
        if let Some(credentials) = credentials {
            teller.tell(Progress::Saving);
            self.keep(credentials, known, cancelled, &teller).await;
        }
    }

    async fn pair(
        &self,
        link: &PairingLink,
        cancelled: &mut oneshot::Receiver<()>,
        teller: &Teller,
    ) -> Option<Credentials> {
        let pairing = self.client.pair(link.as_str(), &self.device_name);
        self.follow_pairing(pairing, None, cancelled, teller).await
    }

    async fn pair_at(
        &self,
        address: &str,
        code: &Typed,
        cancelled: &mut oneshot::Receiver<()>,
        teller: &Teller,
    ) -> Option<Credentials> {
        let code = code.text().trim();
        let pairing = self.client.pair_at(address, code, &self.device_name);
        self.follow_pairing(pairing, Some(address), cancelled, teller)
            .await
    }

    async fn follow_pairing(
        &self,
        pairing: Result<Pairing, purrdr_relay_client::Error>,
        address: Option<&str>,
        cancelled: &mut oneshot::Receiver<()>,
        teller: &Teller,
    ) -> Option<Credentials> {
        let mut pairing = match pairing {
            Ok(pairing) => pairing,
            Err(error) => {
                teller.tell(Progress::Failed(Cause::from(error).into()));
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
                Some(Ok(Stage::ConfirmFingerprint { fingerprint })) => {
                    let (answer, agreed) = oneshot::channel();
                    let presented = Presented {
                        address: address.map(shown_address).unwrap_or_default(),
                        fingerprint,
                    };
                    teller.tell(Progress::ConfirmFingerprint(presented, answer));
                    if agreed.await.is_ok() {
                        pairing.proceed();
                    }
                    continue;
                }
                Some(Ok(Stage::RelayOffered { reason })) => {
                    let (answer, agreed) = oneshot::channel();
                    teller.tell(Progress::RelayOffered(Cause::from(reason).into(), answer));
                    if agreed.await.is_ok() {
                        pairing.proceed();
                    }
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
            .map_err(|error| teller.tell(not_added(ConnectionKind::ThisComputer, error.into())))
            .ok()
    }

    async fn keep(
        &self,
        credentials: Credentials,
        known: Vec<SignInKey>,
        cancelled: oneshot::Receiver<()>,
        teller: &Teller,
    ) {
        let kind = ConnectionKind::from(credentials.method());
        let address = address_of(&credentials);
        let is_first = known.is_empty();
        let same_key_as = match self.already_known(&credentials, known).await {
            Some(Known::SameWay(key)) => return self.replace(key, credentials, teller).await,
            Some(Known::AnotherAddress(host)) => Some(host),
            None => None,
        };
        let is_here = kind == ConnectionKind::ThisComputer;
        let service = if !is_here && is_first {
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
                Err(_) if !is_here => None,
                Err(error) => {
                    teller.tell(not_added(kind, error.into()));
                    return self.let_go(credentials, None, teller).await;
                }
            }
        };
        let keeping = if service.is_none() && same_key_as.is_none() {
            Keeping::AsNewHost
        } else {
            let (answer, answered) = oneshot::channel();
            teller.tell(Progress::Reached(Reached {
                service,
                same_key_as,
                kind,
                address: address.clone(),
                answer,
            }));
            match answered.await {
                Ok(keeping) => keeping,
                Err(_) => return self.let_go(credentials, None, teller).await,
            }
        };
        let mut old = None;
        let (key, saved) = match keeping {
            Keeping::AsNewHost => {
                let host = HostId::new();
                let method = ConnectionMethod::first_of(&host, kind, address);
                let key = SignInKey::of(&host, &method);
                (key.clone(), Progress::Saved(key, method))
            }
            Keeping::With(host) => {
                let method = ConnectionMethod::another(kind, address);
                let key = SignInKey::of(&host, &method);
                (key.clone(), Progress::Saved(key, method))
            }
            Keeping::InPlaceOf(key) => {
                old = self.load(&key).await.ok().flatten();
                (key.clone(), Progress::Replaced(key))
            }
        };
        let turn = self.turn(&key).await;
        match self.save(&key, &credentials).await {
            Ok(()) => teller.tell(saved),
            Err(SecretStoreFailed) => {
                let left_on_host = self.revoke(&credentials).await;
                let _ = self.delete(&key).await;
                teller.tell(Progress::Failed(PairingFailure::NotSaved { left_on_host }));
                return;
            }
        }
        drop(turn);
        if let Some(old) = old {
            self.let_go(old, Some(key.host), teller).await;
        }
    }

    async fn already_known(
        &self,
        credentials: &Credentials,
        known: Vec<SignInKey>,
    ) -> Option<Known> {
        let mut found = None;
        for key in known {
            if let Ok(Some(saved)) = self.load(&key).await
                && saved.is_same_host(credentials)
            {
                if is_same_address(saved.address(), credentials.address()) {
                    return Some(Known::SameWay(key));
                }
                found = found.or(Some(Known::AnotherAddress(key.host)));
            }
        }
        found
    }

    async fn replace(&self, key: SignInKey, new: Credentials, teller: &Teller) {
        if let Err(error) = self.client.connect(&new).await {
            let kind = ConnectionKind::from(new.method());
            teller.tell(not_added(kind, error.into()));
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

fn not_added(kind: ConnectionKind, cause: Cause) -> Progress {
    match cause {
        cause if kind != ConnectionKind::ThisComputer => Progress::Failed(cause.into()),
        Cause::Line(LineTrouble::NotInstalled) => Progress::NotHere(ThisComputer::NotInstalled),
        Cause::Line(LineTrouble::NotRunning) => Progress::NotHere(ThisComputer::NotRunning),
        cause => Progress::Failed(cause.into()),
    }
}

impl PairingFailure {
    fn told_for(self, way: AddingWay) -> Self {
        match (way, self) {
            (AddingWay::Address, Self::LinkNotAccepted) => Self::CodeNotAccepted,
            (AddingWay::Link, Self::CodeNotAccepted) => Self::LinkNotAccepted,
            _ => self,
        }
    }
}

impl From<Cause> for PairingFailure {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::NotPaired(NotPaired::LinkNotAccepted) => Self::LinkNotAccepted,
            Cause::NotPaired(NotPaired::CodeNotAccepted) => Self::CodeNotAccepted,
            Cause::NotPaired(NotPaired::Denied) => Self::Denied,
            Cause::NotPaired(NotPaired::NoApprover) => Self::NoApprover,
            Cause::NotPaired(NotPaired::AddressNotListed) => Self::AddressNotListed,
            Cause::DifferentHost => Self::DifferentHost,
            Cause::HostTooOld => Self::HostTooOld,
            Cause::Line(LineTrouble::HostOffline) => Self::HostOffline,
            Cause::Line(LineTrouble::HostUnreachable) => Self::HostUnreachable,
            Cause::Line(LineTrouble::HostNotTrusted) => Self::HostNotTrusted,
            Cause::Line(LineTrouble::NotRunning) => Self::HostNotRunning,
            Cause::Line(LineTrouble::NotInstalled) => Self::HostNotInstalled,
            Cause::Line(LineTrouble::Ssh(trouble)) => Self::Ssh(trouble),
            Cause::Line(LineTrouble::RelayUnreachable) => Self::RelayUnreachable,
            Cause::Line(LineTrouble::RelayBusy) => Self::RelayBusy,
            Cause::Line(LineTrouble::TooManyDevices) => Self::TooManyDevices,
            Cause::HostBusy => Self::HostBusy,
            Cause::Line(LineTrouble::Lost | LineTrouble::Removed)
            | Cause::Herdr(_)
            | Cause::Refused(_)
            | Cause::NotPaired(NotPaired::NotALink)
            | Cause::OutcomeUnknown
            | Cause::Unknown => Self::Unknown,
        }
    }
}
