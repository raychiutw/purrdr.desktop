use std::mem;

use purrdr_relay_client::{Credentials, Stage};
use tokio::sync::oneshot;

use crate::cause::{Cause, LineTrouble, NotPaired};
use crate::connections::SignInKey;
use crate::secrets::SecretStoreFailed;
use crate::services::{Event, Reach, Reporter};
use crate::{AddingHost, HostId, PairingFailure, PairingLink, VerificationCode};

#[derive(Default)]
pub(crate) struct Adding {
    flow: Flow,
    last: u64,
}

#[derive(Default)]
enum Flow {
    #[default]
    Closed,
    Pasting {
        not_a_link: bool,
    },
    Pairing(UnderWay),
    Added(HostId),
    AlreadyHere(HostId),
    Failed(PairingFailure),
}

struct UnderWay {
    attempt: Attempt,
    step: Step,
    _cancels_when_dropped: oneshot::Sender<()>,
}

enum Step {
    Connecting,
    WaitingForApproval(VerificationCode),
    Saving,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Attempt(u64);

pub(crate) struct ToPair {
    attempt: Attempt,
    link: PairingLink,
    cancelled: oneshot::Receiver<()>,
}

pub(crate) struct Paired {
    attempt: Attempt,
    key: SignInKey,
}

pub(crate) enum Progress {
    NotALink,
    WaitingForApproval(VerificationCode),
    Saving,
    Saved(SignInKey),
    Replaced(SignInKey),
    Failed(PairingFailure),
    LeftBehind(Option<HostId>),
}

pub(crate) enum Outcome {
    Add(Paired),
    Refresh(Paired),
    TakeBack(Paired),
    LeftBehind(Option<HostId>),
}

impl Adding {
    pub fn shown(&self) -> Option<AddingHost> {
        Some(match &self.flow {
            Flow::Closed => return None,
            Flow::Pasting { not_a_link } => AddingHost::PasteLink {
                not_a_link: *not_a_link,
            },
            Flow::Pairing(under_way) => match &under_way.step {
                Step::Connecting => AddingHost::Connecting,
                Step::WaitingForApproval(code) => AddingHost::WaitingForApproval(code.clone()),
                Step::Saving => AddingHost::Saving,
            },
            Flow::Added(host) => AddingHost::Added(host.clone()),
            Flow::AlreadyHere(host) => AddingHost::AlreadyHere(host.clone()),
            Flow::Failed(failure) => AddingHost::Failed(*failure),
        })
    }

    pub fn open(&mut self) {
        if matches!(
            self.flow,
            Flow::Closed | Flow::Added(_) | Flow::AlreadyHere(_)
        ) {
            self.flow = Flow::Pasting { not_a_link: false };
        }
    }

    pub fn paste_another(&mut self) {
        if matches!(self.flow, Flow::Failed(_)) {
            self.flow = Flow::Pasting { not_a_link: false };
        }
    }

    pub fn pair(&mut self, link: PairingLink) -> Option<ToPair> {
        if !matches!(self.flow, Flow::Pasting { .. }) {
            return None;
        }
        self.last += 1;
        let attempt = Attempt(self.last);
        let (cancels, cancelled) = oneshot::channel();
        self.flow = Flow::Pairing(UnderWay {
            attempt,
            step: Step::Connecting,
            _cancels_when_dropped: cancels,
        });
        Some(ToPair {
            attempt,
            link,
            cancelled,
        })
    }

    pub fn close(&mut self) -> Option<HostId> {
        match mem::take(&mut self.flow) {
            Flow::Added(host) => Some(host),
            _ => None,
        }
    }

    pub fn forget(&mut self, host: &HostId) {
        if let Flow::Added(shown) | Flow::AlreadyHere(shown) = &self.flow
            && shown == host
        {
            self.flow = Flow::Closed;
        }
    }

    pub fn heard(&mut self, attempt: Attempt, progress: Progress) -> Option<Outcome> {
        let paired = |key| Paired { attempt, key };
        let Some(under_way) = self.under_way(attempt) else {
            return match progress {
                Progress::Saved(key) => Some(Outcome::TakeBack(paired(key))),
                Progress::Replaced(key) => Some(Outcome::Refresh(paired(key))),
                Progress::Failed(PairingFailure::NotSaved { left_on_host: true }) => {
                    Some(Outcome::LeftBehind(None))
                }
                Progress::LeftBehind(host) => Some(Outcome::LeftBehind(host)),
                Progress::NotALink
                | Progress::WaitingForApproval(_)
                | Progress::Saving
                | Progress::Failed(_) => None,
            };
        };
        match progress {
            Progress::WaitingForApproval(code) => under_way.step = Step::WaitingForApproval(code),
            Progress::Saving => under_way.step = Step::Saving,
            Progress::NotALink => self.flow = Flow::Pasting { not_a_link: true },
            Progress::Failed(failure) => self.flow = Flow::Failed(failure),
            Progress::Saved(key) => return Some(Outcome::Add(paired(key))),
            Progress::Replaced(key) => return Some(Outcome::Refresh(paired(key))),
            Progress::LeftBehind(host) => return Some(Outcome::LeftBehind(host)),
        }
        None
    }

    pub fn added(&mut self, paired: Paired) {
        self.ends(&paired, Flow::Added(paired.key.host.clone()));
    }

    pub fn refreshed(&mut self, paired: Paired) {
        self.ends(&paired, Flow::AlreadyHere(paired.key.host.clone()));
    }

    pub fn host_gone(&mut self, paired: &Paired) {
        self.ends(paired, Flow::Failed(PairingFailure::Unknown));
    }

    fn ends(&mut self, paired: &Paired, flow: Flow) {
        if self.under_way(paired.attempt).is_some() {
            self.flow = flow;
        }
    }

    fn under_way(&mut self, attempt: Attempt) -> Option<&mut UnderWay> {
        match &mut self.flow {
            Flow::Pairing(under_way) if under_way.attempt == attempt => Some(under_way),
            _ => None,
        }
    }
}

impl Paired {
    pub fn host(&self) -> &HostId {
        &self.key.host
    }

    pub fn key(&self) -> &SignInKey {
        &self.key
    }
}

impl Reach {
    pub async fn pair(self, to_pair: ToPair, known: Vec<SignInKey>, reporter: Reporter) {
        let ToPair {
            attempt,
            link,
            mut cancelled,
        } = to_pair;
        let report = |progress| reporter.report(Event::Pairing(attempt, progress));
        let new = SignInKey::first_of(HostId::new());
        if self.load(&new).await.is_err() {
            return report(Progress::Failed(PairingFailure::NoSecureStorage));
        }
        let mut pairing = match self.client.pair(link.as_str(), &self.device_name) {
            Ok(pairing) => pairing,
            Err(error) => {
                return report(match Cause::from(error) {
                    Cause::NotPaired(NotPaired::NotALink) => Progress::NotALink,
                    cause => Progress::Failed(cause.into()),
                });
            }
        };
        let credentials = loop {
            let stage = tokio::select! {
                biased;
                _ = &mut cancelled => {
                    if let Some(credentials) = pairing.cancel().await
                        && self.revoke(&credentials).await
                    {
                        report(Progress::LeftBehind(None));
                    }
                    return;
                }
                stage = pairing.next() => stage,
            };
            match stage {
                Some(Ok(Stage::WaitingForApproval { verification_code })) => report(
                    Progress::WaitingForApproval(VerificationCode::new(verification_code)),
                ),
                Some(Ok(Stage::Approved(credentials))) => break credentials,
                Some(Ok(_)) => {}
                Some(Err(error)) => return report(Progress::Failed(Cause::from(error).into())),
                None => return report(Progress::Failed(PairingFailure::Unknown)),
            }
        };
        report(Progress::Saving);
        if let Some(key) = self.already_known(&credentials, known).await {
            return self.replace(key, credentials, report).await;
        }
        match self.save(&new, &credentials).await {
            Ok(()) => report(Progress::Saved(new)),
            Err(SecretStoreFailed) => {
                let left_on_host = self.revoke(&credentials).await;
                let _ = self.delete(&new).await;
                report(Progress::Failed(PairingFailure::NotSaved { left_on_host }));
            }
        }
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

    async fn replace(&self, key: SignInKey, new: Credentials, report: impl Fn(Progress)) {
        if let Err(error) = self.client.connect(&new).await {
            report(Progress::Failed(Cause::from(error).into()));
            return self.let_go(new, Some(key.host), report).await;
        }
        let turn = self.turn(&key).await;
        let old = match self.load(&key).await {
            Ok(Some(old)) => old,
            Ok(None) => {
                drop(turn);
                report(Progress::Failed(PairingFailure::Unknown));
                return self.let_go(new, None, report).await;
            }
            Err(SecretStoreFailed) => {
                drop(turn);
                return self.not_saved(new, report).await;
            }
        };
        if self.save(&key, &new).await.is_err() {
            let _ = self.save(&key, &old).await;
            drop(turn);
            return self.not_saved(new, report).await;
        }
        report(Progress::Replaced(key.clone()));
        drop(turn);
        self.let_go(old, Some(key.host), report).await;
    }

    async fn not_saved(&self, new: Credentials, report: impl Fn(Progress)) {
        let left_on_host = self.revoke(&new).await;
        report(Progress::Failed(PairingFailure::NotSaved { left_on_host }));
    }

    async fn let_go(&self, unused: Credentials, host: Option<HostId>, report: impl Fn(Progress)) {
        if self.revoke(&unused).await {
            report(Progress::LeftBehind(host));
        }
    }

    pub async fn take_back(self, paired: Paired, reporter: Reporter) {
        let left_on_host = self.revoke_saved(&paired.key).await;
        let _ = self.delete(&paired.key).await;
        let not_saved = Progress::Failed(PairingFailure::NotSaved { left_on_host });
        reporter.report(Event::Pairing(paired.attempt, not_saved));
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
            Cause::Line(LineTrouble::Lost | LineTrouble::Removed)
            | Cause::Herdr(_)
            | Cause::Refused(_)
            | Cause::NotPaired(NotPaired::NotALink)
            | Cause::OutcomeUnknown
            | Cause::Unknown => Self::Unknown,
        }
    }
}
