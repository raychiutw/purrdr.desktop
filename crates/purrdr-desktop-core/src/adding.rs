use std::mem;
use std::pin::pin;
use std::time::Duration;

use purrdr_relay_client::{
    Cancelled, Credentials, Error, InstallStage, Pairing, SshDestination, Stage,
};
use tokio::sync::oneshot;
use tokio::time::timeout;

use crate::cause::{Cause, LineTrouble, NotPaired};
use crate::connections::{SignInKey, address_of, is_same_address, shown_address};
use crate::editing::has_moved;
use crate::secrets::{Asking, SecretStoreFailed};
use crate::services::{Event, Reach, Reporter};
use crate::{
    AddingHost, AddingWay, ConnectionKind, ConnectionMethod, HostId, HostServiceId, HostSetup,
    LinkProblem, LinkedHost, PairingFailure, PairingLink, PresentedHostKey, ThisComputer, Typed,
    VerificationCode,
};

const JOINING_ENDS_WITHIN: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(crate) struct Adding {
    flow: Flow,
    to: Option<HostId>,
    last: u64,
    again: Option<(Attempt, SignInKey)>,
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
    JoiningByLink(PairingLink),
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
    Failed(AddingWay, PairingFailure, bool),
}

struct UnderWay {
    attempt: Attempt,
    way: AddingWay,
    step: Step,
    mistaken_for: Option<HostId>,
    opened_link: Option<PairingLink>,
    _cancels_when_dropped: oneshot::Sender<()>,
}

enum Step {
    Connecting,
    WaitingForApproval(VerificationCode),
    ConfirmingHostKey(PresentedHostKey, oneshot::Sender<()>),
    ConfirmingFingerprint(Presented, oneshot::Sender<()>),
    RelayOffered(PairingFailure, oneshot::Sender<()>),
    SameHost(HostId, ConnectionKind, oneshot::Sender<Keeping>),
    SettingUp(HostSetup, oneshot::Sender<()>),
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

pub(crate) struct KnownMethod {
    pub key: SignInKey,
    pub method: ConnectionMethod,
    pub service: Option<HostServiceId>,
}

struct Alike {
    method: KnownMethod,
    is_same_address: bool,
}

pub(crate) struct Reached {
    pub service: Option<HostServiceId>,
    pub same_key_as: Option<HostId>,
    pub mistaken_for: Option<HostId>,
    pub not_signed_in: Vec<SignInKey>,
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
    SettingUp(HostSetup, oneshot::Sender<()>),
    InstallReached(InstallStage),
    Saving,
    Reached(Reached),
    Saved(SignInKey, ConnectionMethod, oneshot::Sender<()>),
    Replaced(SignInKey),
    Failed(PairingFailure),
    FailedInDoubt(PairingFailure),
    LeftBehind(Option<HostId>),
}

pub(crate) enum Outcome {
    Reached(Attempt, Reached),
    Add(Paired, ConnectionMethod, oneshot::Sender<()>),
    Refresh(Paired),
    LinkExpired,
    LeftBehind(Option<HostId>),
}

pub(crate) struct Teller {
    attempt: Attempt,
    reporter: Reporter,
    event: fn(Attempt, Progress) -> Event,
}

impl Attempt {
    pub fn new(number: u64) -> Self {
        Self(number)
    }
}

impl Presented {
    pub fn into_parts(self) -> (String, String) {
        (self.address, self.fingerprint)
    }
}

impl Teller {
    pub fn new(
        attempt: Attempt,
        reporter: Reporter,
        event: fn(Attempt, Progress) -> Event,
    ) -> Self {
        Self {
            attempt,
            reporter,
            event,
        }
    }

    pub fn tell(&self, progress: Progress) {
        self.reporter.report((self.event)(self.attempt, progress));
    }
}

impl ToAdd {
    pub fn over_ssh(&self) -> Option<SshDestination> {
        match &self.way {
            Way::Ssh(destination) => Some(destination.clone()),
            Way::Link(_) | Way::Address(..) | Way::ThisComputer => None,
        }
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
            Flow::JoiningByLink(link) => AddingHost::JoinByLink(LinkedHost::of(link)),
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
                Step::SettingUp(setup, _) => AddingHost::SettingUp(setup.clone()),
                Step::Saving => AddingHost::Saving(*way),
            },
            Flow::Added(host) => AddingHost::Added(host.clone()),
            Flow::MethodAdded(host) => AddingHost::MethodAdded(host.clone()),
            Flow::AlreadyHere(host) => AddingHost::AlreadyHere(host.clone()),
            Flow::Failed(way, failure, left_on_host) => AddingHost::Failed {
                way: *way,
                failure: *failure,
                left_on_host: *left_on_host,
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

    pub fn is_joining(&self, link: &PairingLink) -> bool {
        match &self.flow {
            Flow::JoiningByLink(shown) => shown == link,
            Flow::UnderWay(under_way) => under_way.opened_link.as_ref() == Some(link),
            _ => false,
        }
    }

    pub fn is_replaced_by_a_link(&self) -> bool {
        matches!(
            self.flow,
            Flow::JoiningByLink(_)
                | Flow::EnteringAddress { .. }
                | Flow::EnteringSshDestination { .. }
                | Flow::UnderWay(_)
        )
    }

    pub fn show_link(&mut self, link: PairingLink) {
        if matches!(self.flow, Flow::UnderWay(_)) {
            self.to = None;
        }
        self.flow = Flow::JoiningByLink(link);
    }

    pub fn join_by_link(&mut self) -> Option<ToAdd> {
        let Flow::JoiningByLink(link) = &self.flow else {
            return None;
        };
        let link = link.clone();
        let to_add = self.start(Way::Link(link.clone()));
        if let Flow::UnderWay(under_way) = &mut self.flow {
            under_way.opened_link = Some(link);
        }
        to_add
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
        self.agree_to(|step| matches!(step, Step::ConfirmingFingerprint(..)));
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
        self.agree_to(|step| matches!(step, Step::ConfirmingHostKey(..)));
    }

    pub fn go_on_setting_up(&mut self) {
        self.agree_to(|step| matches!(step, Step::SettingUp(setup, _) if setup.may_go_on()));
    }

    pub fn stop_waiting_for_install(&mut self) {
        self.agree_to(|step| matches!(step, Step::SettingUp(HostSetup::UnderWay { .. }, _)));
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
                | Flow::JoiningByLink(_)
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
        let attempt = Attempt::new(self.last);
        let (cancels, cancelled) = oneshot::channel();
        self.flow = Flow::UnderWay(UnderWay {
            attempt,
            way: way.shown(),
            step: Step::Connecting,
            mistaken_for: None,
            opened_link: None,
            _cancels_when_dropped: cancels,
        });
        Some(ToAdd {
            attempt,
            way,
            cancelled,
        })
    }

    pub fn start_again(&mut self, way: Way, key: SignInKey) -> Option<ToAdd> {
        self.open(Some(key.host.clone()));
        let to_add = self.start(way)?;
        self.again = Some((to_add.attempt, key));
        Some(to_add)
    }

    pub fn key_to_replace(&self, attempt: Attempt) -> Option<&SignInKey> {
        let (again, key) = self.again.as_ref()?;
        (*again == attempt).then_some(key)
    }

    pub fn ask(&mut self, attempt: Attempt, host: HostId, reached: Reached) {
        if let Some(under_way) = self.under_way(attempt) {
            under_way.step = Step::SameHost(host, reached.kind, reached.answer);
        }
    }

    pub fn joins_as_new(&mut self, attempt: Attempt, reached: Reached) {
        if let Some(under_way) = self.under_way(attempt) {
            under_way.mistaken_for.clone_from(&reached.mistaken_for);
            reached.keep(Keeping::AsNewHost);
        }
    }

    pub fn use_relay(&mut self) {
        self.agree_to(|step| matches!(step, Step::RelayOffered(..)));
    }

    fn agree_to(&mut self, asked: impl FnOnce(&Step) -> bool) {
        if let Flow::UnderWay(UnderWay { step, .. }) = &mut self.flow
            && asked(step)
            && let Step::ConfirmingFingerprint(_, answer)
            | Step::ConfirmingHostKey(_, answer)
            | Step::RelayOffered(_, answer)
            | Step::SettingUp(_, answer) = mem::replace(step, Step::Connecting)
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
                Progress::Replaced(key) => Some(Outcome::Refresh(paired(key))),
                Progress::Failed(PairingFailure::NotSaved { left_on_host: true })
                | Progress::FailedInDoubt(_) => Some(Outcome::LeftBehind(None)),
                Progress::LeftBehind(host) => Some(Outcome::LeftBehind(host)),
                Progress::NotHere(_)
                | Progress::ConfirmHostKey(..)
                | Progress::ConfirmFingerprint(..)
                | Progress::RelayOffered(..)
                | Progress::WaitingForApproval(_)
                | Progress::SettingUp(..)
                | Progress::InstallReached(_)
                | Progress::Saving
                | Progress::Reached(_)
                | Progress::Saved(..)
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
            Progress::SettingUp(setup, answer) => {
                under_way.step = Step::SettingUp(setup, answer);
            }
            Progress::InstallReached(stage) => {
                if let Step::SettingUp(setup, _) = &mut under_way.step {
                    setup.reaches(stage);
                }
            }
            Progress::NotHere(this_computer) => {
                self.flow = Flow::Pasting { problem: None };
                self.this_computer = this_computer;
            }
            Progress::Failed(failure) => {
                let failure = failure.told_for(under_way.way);
                if failure == PairingFailure::LinkNotAccepted && under_way.opened_link.is_some() {
                    self.flow = Flow::Pasting { problem: None };
                    return Some(Outcome::LinkExpired);
                }
                let left_on_host = failure.left_on_host();
                self.flow = Flow::Failed(under_way.way, failure, left_on_host);
            }
            Progress::FailedInDoubt(failure) => {
                let failure = failure.told_for(under_way.way);
                self.flow = Flow::Failed(under_way.way, failure, true);
            }
            Progress::Reached(reached) => return Some(Outcome::Reached(attempt, reached)),
            Progress::Saved(key, method, kept) => {
                return Some(Outcome::Add(paired(key), method, kept));
            }
            Progress::Replaced(key) => return Some(Outcome::Refresh(paired(key))),
            Progress::LeftBehind(host) => return Some(Outcome::LeftBehind(host)),
        }
        None
    }

    pub fn added(&mut self, paired: Paired) {
        if let Some(under_way) = self.under_way(paired.attempt) {
            let mistaken_for = under_way.mistaken_for.take();
            self.to = self.to.take().or(mistaken_for);
        }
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
            self.flow = Flow::Failed(under_way.way, PairingFailure::Unknown, false);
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

    pub fn attempt(&self) -> Attempt {
        self.attempt
    }
}

impl Reach {
    pub async fn add(self, to_add: ToAdd, known: Vec<KnownMethod>, reporter: Reporter) {
        let ToAdd {
            attempt,
            way,
            mut cancelled,
        } = to_add;
        let teller = Teller::new(attempt, reporter, Event::Adding);
        let unused = HostId::new();
        let any = ConnectionMethod::first_of(&unused, ConnectionKind::Relay, None);
        let unused = SignInKey::of(&unused, &any);
        if self.load(&unused, Asking::IfNeeded).await.is_err() {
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

    pub async fn pair_at(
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
        pairing: Result<Pairing, Error>,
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
        let mut may_have_sent = false;
        loop {
            let stage = tokio::select! {
                biased;
                _ = &mut *cancelled => {
                    match pairing.cancel().await {
                        Cancelled::Withdrawn => {}
                        Cancelled::Approved(credentials) => {
                            self.let_go(credentials, None, teller).await;
                        }
                        Cancelled::MayRemain => teller.tell(Progress::LeftBehind(None)),
                    }
                    return None;
                }
                stage = pairing.next() => stage,
            };
            let failure = match stage {
                Some(Ok(Stage::WaitingForApproval { verification_code })) => {
                    let code = VerificationCode::new(verification_code);
                    teller.tell(Progress::WaitingForApproval(code));
                    may_have_sent = true;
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
                        may_have_sent = true;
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
            let failure = if may_have_sent {
                failure.after_sending()
            } else {
                failure
            };
            let may_remain = match pairing.cancel().await {
                Cancelled::Withdrawn => false,
                Cancelled::Approved(credentials) => self.revoke(&credentials, None).await,
                Cancelled::MayRemain => true,
            };
            teller.tell(if may_remain {
                Progress::FailedInDoubt(failure)
            } else {
                Progress::Failed(failure)
            });
            return None;
        }
    }

    async fn join_this_computer(
        &self,
        cancelled: &mut oneshot::Receiver<()>,
        teller: &Teller,
    ) -> Option<Credentials> {
        let joining = self.client.join_this_computer(&self.device_name);
        self.unless_cancelled(async { joining.await.map(Some) }, cancelled, teller)
            .await?
            .map_err(|error| teller.tell(not_added(ConnectionKind::ThisComputer, error.into())))
            .ok()
            .flatten()
    }

    pub async fn unless_cancelled(
        &self,
        joining: impl Future<Output = Result<Option<Credentials>, Error>>,
        cancelled: &mut oneshot::Receiver<()>,
        teller: &Teller,
    ) -> Option<Result<Option<Credentials>, Error>> {
        let mut joining = pin!(joining);
        tokio::select! {
            biased;
            _ = cancelled => {}
            joined = &mut joining => return Some(joined),
        }
        if let Ok(Ok(Some(credentials))) = timeout(JOINING_ENDS_WITHIN, joining).await {
            self.let_go(credentials, None, teller).await;
        }
        None
    }

    async fn keep(
        &self,
        credentials: Credentials,
        known: Vec<KnownMethod>,
        mut cancelled: oneshot::Receiver<()>,
        teller: &Teller,
    ) {
        let kind = ConnectionKind::from(credentials.method());
        let address = address_of(&credentials);
        let is_first = known.is_empty();
        let (alike, not_signed_in) = self.already_known(&credentials, known).await;
        let must_connect = kind == ConnectionKind::ThisComputer
            || alike.as_ref().is_some_and(|a| a.is_same_address);
        let service = if !must_connect && is_first {
            None
        } else {
            let reached = tokio::select! {
                biased;
                _ = &mut cancelled => return self.let_go(credentials, None, teller).await,
                reached = self.client.connect(&credentials) => reached,
            };
            match reached {
                Ok(connection) => {
                    let service = connection.host_id().map(HostServiceId::new);
                    connection.close().await;
                    service
                }
                Err(_) if !must_connect => None,
                Err(error) => {
                    teller.tell(not_added(kind, error.into()));
                    let host = alike.map(|alike| alike.method.key.host);
                    return self.let_go(credentials, host, teller).await;
                }
            }
        };
        let (same_key_as, mistaken_for) = match alike {
            None => (None, None),
            Some(Alike { method, .. })
                if is_another_host(method.service.as_ref(), service.as_ref()) =>
            {
                (None, Some(method.key.host))
            }
            Some(alike) if alike.is_same_address => {
                return self.swap(alike.method.key, credentials, true, teller).await;
            }
            Some(alike) => (Some(alike.method.key.host), None),
        };
        let keeping = if service.is_none() && same_key_as.is_none() {
            Keeping::AsNewHost
        } else {
            let (answer, answered) = oneshot::channel();
            teller.tell(Progress::Reached(Reached {
                service,
                same_key_as,
                mistaken_for,
                not_signed_in,
                kind,
                address: address.clone(),
                answer,
            }));
            match answered.await {
                Ok(keeping) => keeping,
                Err(_) => return self.let_go(credentials, None, teller).await,
            }
        };
        let (key, method) = match keeping {
            Keeping::AsNewHost => {
                let host = HostId::new();
                let method = ConnectionMethod::first_of(&host, kind, address);
                (SignInKey::of(&host, &method), method)
            }
            Keeping::With(host) => {
                let method = ConnectionMethod::another(kind, address);
                (SignInKey::of(&host, &method), method)
            }
            Keeping::InPlaceOf(key) => return self.swap(key, credentials, false, teller).await,
        };
        let turn = self.turn(&key).await;
        if self.save(&key, &credentials).await.is_err() {
            let _ = self.delete(&key).await;
            drop(turn);
            return self.not_saved(credentials, teller).await;
        }
        drop(turn);
        let (kept, is_kept) = oneshot::channel();
        teller.tell(Progress::Saved(key.clone(), method, kept));
        let is_kept = tokio::select! {
            biased;
            answer = is_kept => answer.is_ok(),
            _ = cancelled => false,
        };
        if !is_kept {
            let _ = self.delete(&key).await;
            self.not_saved(credentials, teller).await;
        }
    }

    async fn already_known(
        &self,
        credentials: &Credentials,
        known: Vec<KnownMethod>,
    ) -> (Option<Alike>, Vec<SignInKey>) {
        let mut found = None;
        let mut not_signed_in = Vec::new();
        for method in known {
            let Ok(Some(saved)) = self.load(&method.key, Asking::IfNeeded).await else {
                not_signed_in.push(method.key);
                continue;
            };
            if saved.is_same_host(credentials) {
                let is_same_address = match has_moved(&method.method, &saved) {
                    true => {
                        let address = address_of(credentials);
                        let kind = credentials.method().into();
                        method.method.leads_to(kind, address.as_deref())
                    }
                    false => is_same_address(saved.address(), credentials.address()),
                };
                let alike = Alike {
                    method,
                    is_same_address,
                };
                if is_same_address {
                    return (Some(alike), not_signed_in);
                }
                found = found.or(Some(alike));
            }
        }
        (found, not_signed_in)
    }

    async fn swap(&self, key: SignInKey, new: Credentials, was_there: bool, teller: &Teller) {
        let turn = self.turn(&key).await;
        let old = self.load(&key, Asking::IfNeeded).await;
        if was_there && matches!(old, Ok(None)) {
            drop(turn);
            teller.tell(Progress::Failed(PairingFailure::Unknown));
            return self.let_go(new, None, teller).await;
        }
        if self.save(&key, &new).await.is_err() {
            if let Ok(old) = &old {
                self.put_back(&key, old.as_ref()).await;
            }
            drop(turn);
            return self.not_saved(new, teller).await;
        }
        teller.tell(Progress::Replaced(key.clone()));
        drop(turn);
        match old {
            Ok(Some(old)) => {
                let left = old.ssh_destination().cloned();
                let _signing_out = self.host_keys.signs_in_at(left.clone());
                self.host_keys.leaves(&key, left);
                self.let_go(old, Some(key.host), teller).await;
            }
            Ok(None) | Err(SecretStoreFailed) => {
                teller.tell(Progress::LeftBehind(Some(key.host)));
            }
        }
    }

    pub async fn put_back(&self, key: &SignInKey, old: Option<&Credentials>) {
        let _ = match old {
            Some(old) => self.save(key, old).await,
            None => self.delete(key).await,
        };
    }

    pub async fn not_saved(&self, new: Credentials, teller: &Teller) {
        let left_on_host = self.revoke(&new, None).await;
        teller.tell(Progress::Failed(PairingFailure::NotSaved { left_on_host }));
    }

    pub async fn let_go(&self, unused: Credentials, host: Option<HostId>, teller: &Teller) {
        if self.revoke(&unused, host.as_ref()).await {
            teller.tell(Progress::LeftBehind(host));
        }
    }
}

pub(crate) fn is_another_host(
    known: Option<&HostServiceId>,
    answered: Option<&HostServiceId>,
) -> bool {
    matches!((known, answered), (Some(known), Some(answered)) if known != answered)
}

fn not_added(kind: ConnectionKind, cause: Cause) -> Progress {
    match cause {
        cause if kind != ConnectionKind::ThisComputer => {
            Progress::Failed(PairingFailure::from(cause).after_sending())
        }
        Cause::Line(LineTrouble::NotInstalled) => Progress::NotHere(ThisComputer::NotInstalled),
        Cause::Line(LineTrouble::NotRunning) => Progress::NotHere(ThisComputer::NotRunning),
        cause => Progress::Failed(cause.into()),
    }
}

impl PairingFailure {
    pub(crate) fn after_sending(self) -> Self {
        match self {
            Self::DifferentHost | Self::HostNotTrusted => Self::StoppedHalfway,
            _ => self,
        }
    }

    pub(crate) fn left_on_host(self) -> bool {
        matches!(self, Self::NotSaved { left_on_host: true })
    }

    pub(crate) fn told_for(self, way: AddingWay) -> Self {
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
            | Cause::MessageExpired
            | Cause::Unknown => Self::Unknown,
        }
    }
}
