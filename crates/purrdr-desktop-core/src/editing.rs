use purrdr_relay_client::{Credentials, SshDestination};
use tokio::sync::oneshot;

use crate::adding::{Attempt, Progress, Teller, is_another_host};
use crate::cause::Cause;
use crate::connections::{SignInKey, address_of, shown_address, whole_address};
use crate::secrets::Asking;
use crate::services::{Event, Reach, Reporter};
use crate::ssh::{destination_in, parts_of};
use crate::{
    AddingWay, ConnectionId, ConnectionKind, ConnectionMethod, HostId, HostServiceId, NotOnRelay,
    PairingFailure, PresentedHostKey, SshTrouble, Typed, VerificationCode,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditingConnection {
    pub host: HostId,
    pub method: ConnectionId,
    pub fields: ConnectionFields,
    pub step: EditingStep,
    pub may_save_anyway: bool,
    pub left_on_host: bool,
}

impl EditingConnection {
    pub fn is_past_cancelling(&self) -> bool {
        matches!(self.fields, ConnectionFields::Relay { .. }) && self.step == EditingStep::Saving
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionFields {
    Https {
        address: String,
    },
    Ssh {
        host: String,
        port: String,
        user: String,
    },
    Relay {
        address: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConnectionDraft {
    Https {
        address: Typed,
        code: Typed,
    },
    Ssh {
        host: Typed,
        port: Typed,
        user: Typed,
    },
    Relay {
        address: Typed,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditingStep {
    Filling,
    Testing,
    ConfirmHostKey(PresentedHostKey),
    ConfirmFingerprint {
        address: String,
        fingerprint: String,
    },
    WaitingForApproval(VerificationCode),
    Saving,
    NotChanged(WhyNotChanged),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhyNotChanged {
    NotAnAddress,
    NeedsCode,
    AlreadyUsed,
    AnotherHost,
    CannotTell,
    NotOnThatRelay,
    NowOnAnotherRelay,
    RelayNotReady(NotOnRelay),
    Failed(PairingFailure),
}

#[derive(Default)]
pub(crate) struct Editing {
    open: Option<Open>,
    last: u64,
}

struct Open {
    key: SignInKey,
    fields: ConnectionFields,
    tried: Option<String>,
    step: Step,
    left_on_host: bool,
}

enum Step {
    Filling,
    UnderWay(UnderWay),
    NotChanged(WhyNotChanged),
}

struct UnderWay {
    attempt: Attempt,
    step: EditingStep,
    answer: Option<oneshot::Sender<()>>,
    _cancels_when_dropped: oneshot::Sender<()>,
}

pub(crate) enum NewPlace {
    Https { address: String, code: Typed },
    Ssh(SshDestination),
}

pub(crate) struct ToEdit {
    pub key: SignInKey,
    pub was: ConnectionMethod,
    pub was_removed: bool,
    pub service: Option<HostServiceId>,
    place: NewPlace,
    attempt: Attempt,
    cancelled: oneshot::Receiver<()>,
}

pub(crate) enum EditNews {
    Progress(Progress),
    Unchanged,
    NotChanged(WhyNotChanged),
    PastCancelling(oneshot::Sender<()>),
    Changed(String, oneshot::Sender<()>),
}

pub(crate) enum Edited {
    Changed(SignInKey, String, oneshot::Sender<()>),
    LeftBehind(Option<HostId>),
}

impl ToEdit {
    pub fn over_ssh(&self) -> Option<SshDestination> {
        match &self.place {
            NewPlace::Ssh(destination) => Some(destination.clone()),
            NewPlace::Https { .. } => None,
        }
    }
}

impl ConnectionFields {
    fn of(method: &ConnectionMethod) -> Option<Self> {
        let kept = match method.kind {
            ConnectionKind::Relay => &method.relay,
            _ => &method.address,
        };
        let address = kept.clone().unwrap_or_default();
        match method.kind {
            ConnectionKind::Https => Some(Self::Https { address }),
            ConnectionKind::Ssh => Some(Self::over_ssh(&address)),
            ConnectionKind::Relay => Some(Self::Relay { address }),
            ConnectionKind::ThisComputer => None,
        }
    }

    fn over_ssh(destination: &str) -> Self {
        let (user, host, port) = parts_of(destination);
        Self::Ssh {
            host: host.into(),
            port: port.into(),
            user: user.into(),
        }
    }
}

impl ConnectionDraft {
    pub(crate) fn place(self) -> Option<NewPlace> {
        match self {
            Self::Https { address, code } => {
                let address = whole_address(address.text())?;
                Some(NewPlace::Https { address, code })
            }
            Self::Ssh { host, port, user } => {
                let [host, port, user] = [&host, &port, &user].map(|typed| typed.text().trim());
                if host.contains(['@', ' ']) {
                    return None;
                }
                let mut destination = match user {
                    "" => host.to_owned(),
                    user => format!("{user}@{host}"),
                };
                if !port.is_empty() {
                    let port: u16 = port.parse().ok()?;
                    destination.push_str(&format!(" -p {port}"));
                }
                destination_in(&destination).map(NewPlace::Ssh)
            }
            Self::Relay { .. } => None,
        }
    }
}

impl NewPlace {
    pub fn kind(&self) -> ConnectionKind {
        match self {
            Self::Https { .. } => ConnectionKind::Https,
            Self::Ssh(_) => ConnectionKind::Ssh,
        }
    }

    pub fn shown(&self) -> String {
        match self {
            Self::Https { address, .. } => shown_address(address),
            Self::Ssh(destination) => destination.to_string(),
        }
    }

    fn has_no_code(&self) -> bool {
        matches!(self, Self::Https { code, .. } if code.text().trim().is_empty())
    }

    fn signs_in_again(&self) -> bool {
        matches!(self, Self::Https { .. }) && !self.has_no_code()
    }
}

impl WhyNotChanged {
    fn may_pass(self) -> bool {
        let Self::Failed(failure) = self else {
            return false;
        };
        match failure {
            PairingFailure::HostOffline
            | PairingFailure::HostNotRunning
            | PairingFailure::HostNotInstalled
            | PairingFailure::HostUnreachable
            | PairingFailure::HostBusy
            | PairingFailure::TooManyDevices
            | PairingFailure::Ssh(
                SshTrouble::NotInstalled
                | SshTrouble::Unreachable
                | SshTrouble::PasswordRequired
                | SshTrouble::KeyRefused
                | SshTrouble::TailscaleSignInNeeded
                | SshTrouble::TailscaleSignInTimedOut
                | SshTrouble::TailscaleNotAllowed
                | SshTrouble::TailscaleOffline,
            ) => true,
            PairingFailure::LinkNotAccepted
            | PairingFailure::CodeNotAccepted
            | PairingFailure::Denied
            | PairingFailure::NoApprover
            | PairingFailure::DifferentHost
            | PairingFailure::StoppedHalfway
            | PairingFailure::HostTooOld
            | PairingFailure::HostNotTrusted
            | PairingFailure::AddressNotListed
            | PairingFailure::RelayUnreachable
            | PairingFailure::RelayBusy
            | PairingFailure::Ssh(SshTrouble::HostKeyUnknown | SshTrouble::HostKeyChanged)
            | PairingFailure::NoSecureStorage
            | PairingFailure::NotSaved { .. }
            | PairingFailure::Unknown => false,
        }
    }
}

impl Open {
    fn under_way(&mut self) -> Option<&mut UnderWay> {
        match &mut self.step {
            Step::UnderWay(under_way) => Some(under_way),
            Step::Filling | Step::NotChanged(_) => None,
        }
    }

    fn to_save_anyway(&self) -> Option<&String> {
        match self.step {
            Step::NotChanged(why) if why.may_pass() => self.tried.as_ref(),
            _ => None,
        }
    }
}

impl Editing {
    pub fn shown(&self) -> Option<EditingConnection> {
        let open = self.open.as_ref()?;
        Some(EditingConnection {
            host: open.key.host.clone(),
            method: open.key.connection.clone(),
            fields: open.fields.clone(),
            step: match &open.step {
                Step::Filling => EditingStep::Filling,
                Step::UnderWay(under_way) => under_way.step.clone(),
                Step::NotChanged(why) => EditingStep::NotChanged(*why),
            },
            may_save_anyway: open.to_save_anyway().is_some(),
            left_on_host: open.left_on_host,
        })
    }

    pub fn open(&mut self, host: &HostId, method: &ConnectionMethod) {
        self.open = ConnectionFields::of(method).map(|fields| Open {
            key: SignInKey::of(host, method),
            fields,
            tried: None,
            step: Step::Filling,
            left_on_host: false,
        });
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn cancel(&mut self) {
        if !self.shown().is_some_and(|shown| shown.is_past_cancelling()) {
            self.close();
        }
    }

    pub fn key(&self) -> Option<&SignInKey> {
        self.open.as_ref().map(|open| &open.key)
    }

    pub fn may_start(&self) -> Option<&SignInKey> {
        let open = self.open.as_ref()?;
        (!matches!(open.step, Step::UnderWay(_))).then_some(&open.key)
    }

    pub fn is_not_changed(&mut self, why: WhyNotChanged) {
        if let Some(open) = &mut self.open {
            open.step = Step::NotChanged(why);
            open.left_on_host =
                matches!(why, WhyNotChanged::Failed(failure) if failure.left_on_host());
        }
    }

    pub fn start(
        &mut self,
        was: ConnectionMethod,
        was_removed: bool,
        service: Option<HostServiceId>,
        place: NewPlace,
    ) -> Option<ToEdit> {
        let key = self.key()?.clone();
        let shown = place.shown();
        let tried = (!was.leads_to(place.kind(), Some(&shown))).then_some(shown);
        let (attempt, cancelled) = self.begin(tried)?;
        Some(ToEdit {
            key,
            was,
            was_removed,
            service,
            place,
            attempt,
            cancelled,
        })
    }

    pub fn begin(&mut self, tried: Option<String>) -> Option<(Attempt, oneshot::Receiver<()>)> {
        let open = self.open.as_mut()?;
        self.last += 1;
        let attempt = Attempt::new(self.last);
        let (cancels, cancelled) = oneshot::channel();
        open.tried = tried;
        open.left_on_host = false;
        open.step = Step::UnderWay(UnderWay {
            attempt,
            step: EditingStep::Testing,
            answer: None,
            _cancels_when_dropped: cancels,
        });
        Some((attempt, cancelled))
    }

    pub fn to_save_anyway(&self) -> Option<(SignInKey, String)> {
        let open = self.open.as_ref()?;
        let address = open.to_save_anyway()?;
        Some((open.key.clone(), address.clone()))
    }

    pub fn confirm(&mut self) {
        if let Some(under_way) = self.open.as_mut().and_then(Open::under_way)
            && let Some(answer) = under_way.answer.take()
        {
            under_way.step = EditingStep::Testing;
            let _ = answer.send(());
        }
    }

    pub fn relay_changed(&mut self, attempt: Attempt, outcome: Result<(), WhyNotChanged>) {
        let under_way = self.open.as_mut().and_then(Open::under_way);
        if under_way.is_none_or(|under_way| under_way.attempt != attempt) {
            return;
        }
        match outcome {
            Ok(()) => self.close(),
            Err(why) => self.is_not_changed(why),
        }
    }

    pub fn heard(&mut self, attempt: Attempt, news: EditNews) -> Option<Edited> {
        let open = self.open.as_mut();
        let under_way = open.and_then(Open::under_way);
        let Some(under_way) = under_way.filter(|under_way| under_way.attempt == attempt) else {
            return match news {
                EditNews::Progress(Progress::LeftBehind(host)) => Some(Edited::LeftBehind(host)),
                EditNews::Progress(Progress::Failed(PairingFailure::NotSaved {
                    left_on_host: true,
                }))
                | EditNews::Progress(Progress::FailedInDoubt(_)) => Some(Edited::LeftBehind(None)),
                _ => None,
            };
        };
        match news {
            EditNews::Unchanged => self.close(),
            EditNews::NotChanged(why) => self.is_not_changed(why),
            EditNews::PastCancelling(go_on) => {
                under_way.step = EditingStep::Saving;
                let _ = go_on.send(());
            }
            EditNews::Changed(address, kept) => {
                let key = self.key()?.clone();
                return Some(Edited::Changed(key, address, kept));
            }
            EditNews::Progress(progress) => match progress {
                Progress::Saving => under_way.step = EditingStep::Saving,
                Progress::WaitingForApproval(code) => {
                    under_way.step = EditingStep::WaitingForApproval(code);
                }
                Progress::ConfirmHostKey(key, answer) => {
                    under_way.asks(EditingStep::ConfirmHostKey(key), answer);
                }
                Progress::ConfirmFingerprint(presented, answer) => {
                    let (address, fingerprint) = presented.into_parts();
                    let asked = EditingStep::ConfirmFingerprint {
                        address,
                        fingerprint,
                    };
                    under_way.asks(asked, answer);
                }
                Progress::Failed(failure) | Progress::RelayOffered(failure, _) => {
                    let failure = failure.told_for(AddingWay::Address);
                    self.is_not_changed(WhyNotChanged::Failed(failure));
                }
                Progress::SettingUp(..) => {
                    let missing = PairingFailure::HostNotInstalled;
                    self.is_not_changed(WhyNotChanged::Failed(missing));
                }
                Progress::FailedInDoubt(failure) => {
                    let failure = failure.told_for(AddingWay::Address);
                    self.is_not_changed(WhyNotChanged::Failed(failure));
                    if let Some(open) = &mut self.open {
                        open.left_on_host = true;
                    }
                }
                Progress::LeftBehind(host) => return Some(Edited::LeftBehind(host)),
                Progress::NotHere(_)
                | Progress::InstallReached(_)
                | Progress::Reached(_)
                | Progress::Saved(..)
                | Progress::Replaced(_) => {}
            },
        }
        None
    }
}

impl UnderWay {
    fn asks(&mut self, step: EditingStep, answer: oneshot::Sender<()>) {
        self.step = step;
        self.answer = Some(answer);
    }
}

pub(crate) enum Sameness {
    Same,
    Another,
    Unknown,
}

impl Sameness {
    pub fn of(
        (old, known): (Option<&Credentials>, Option<&HostServiceId>),
        (new, answered): (&Credentials, Option<&HostServiceId>),
    ) -> Self {
        if is_another_host(known, answered) {
            Self::Another
        } else if known.is_some() && known == answered
            || old.is_some_and(|old| old.is_same_host(new))
        {
            Self::Same
        } else {
            Self::Unknown
        }
    }
}

pub(crate) fn has_moved(method: &ConnectionMethod, credentials: &Credentials) -> bool {
    let is_alike = method.kind == credentials.method().into();
    let kept = address_of(credentials);
    is_alike
        && matches!(method.kind, ConnectionKind::Https | ConnectionKind::Ssh)
        && !method.leads_to(method.kind, kept.as_deref())
}

impl Reach {
    pub async fn edit(self, to_edit: ToEdit, reporter: Reporter) {
        let ToEdit {
            key,
            was,
            was_removed,
            service,
            place,
            attempt,
            mut cancelled,
        } = to_edit;
        let report = |news| reporter.report(Event::Editing(attempt, news));
        let teller = Teller::new(attempt, reporter.clone(), |attempt, progress| {
            Event::Editing(attempt, EditNews::Progress(progress))
        });
        let Ok(old) = self.load(&key, Asking::IfNeeded).await else {
            return teller.tell(Progress::Failed(PairingFailure::NoSecureStorage));
        };
        let signs_in = !was_removed && old.as_ref().is_some_and(|old| !has_moved(&was, old));
        let stays = was.leads_to(place.kind(), Some(&place.shown()));
        if stays && signs_in && !place.signs_in_again() {
            return report(EditNews::Unchanged);
        }
        if place.has_no_code() {
            return report(EditNews::NotChanged(WhyNotChanged::NeedsCode));
        }
        let credentials = match &place {
            NewPlace::Https { address, code } => {
                self.pair_at(address, code, &mut cancelled, &teller).await
            }
            NewPlace::Ssh(destination) => {
                self.join_over_ssh(destination, &mut cancelled, &teller)
                    .await
            }
        };
        let Some(new) = credentials else {
            return;
        };
        teller.tell(Progress::Saving);
        let answered = tokio::select! {
            biased;
            _ = &mut cancelled => return self.let_go(new, None, &teller).await,
            answered = self.who_answers(&new) => answered,
        };
        let answered = match answered {
            Ok(answered) => answered,
            Err(cause) => {
                let failure = PairingFailure::from(cause).after_sending();
                teller.tell(Progress::Failed(failure));
                return self.let_go(new, None, &teller).await;
            }
        };
        let why = match Sameness::of((old.as_ref(), service.as_ref()), (&new, answered.as_ref())) {
            Sameness::Same => None,
            Sameness::Another => Some(WhyNotChanged::AnotherHost),
            Sameness::Unknown => Some(WhyNotChanged::CannotTell),
        };
        if let Some(why) = why {
            report(EditNews::NotChanged(why));
            return self.let_go(new, None, &teller).await;
        }
        let turn = self.turn(&key).await;
        let was_there = old.is_some();
        let old = self.load(&key, Asking::IfNeeded).await;
        let is_gone = was_there && matches!(old, Ok(None));
        let Some(old) = old.ok().filter(|_| !is_gone) else {
            drop(turn);
            teller.tell(Progress::Failed(PairingFailure::Unknown));
            return self.let_go(new, None, &teller).await;
        };
        let mut is_kept = self.save(&key, &new).await.is_ok();
        if is_kept {
            let (kept, answer) = oneshot::channel();
            report(EditNews::Changed(place.shown(), kept));
            is_kept = tokio::select! {
                biased;
                answer = answer => answer.is_ok(),
                _ = cancelled => false,
            };
        }
        if !is_kept {
            self.put_back(&key, old.as_ref()).await;
            drop(turn);
            return self.not_saved(new, &teller).await;
        }
        drop(turn);
        let left = old.as_ref().and_then(|old| old.ssh_destination()).cloned();
        let _signing_out = self.host_keys.signs_in_at(left.clone());
        self.host_keys
            .leaves(&key, left.into_iter().chain(was.ssh_destination()));
        if let Some(old) = old {
            self.let_go(old, Some(key.host), &teller).await;
        }
    }

    pub async fn who_answers(
        &self,
        credentials: &Credentials,
    ) -> Result<Option<HostServiceId>, Cause> {
        let connection = self.client.connect(credentials).await?;
        let service = connection.host_id().map(HostServiceId::new);
        connection.close().await;
        Ok(service)
    }
}
