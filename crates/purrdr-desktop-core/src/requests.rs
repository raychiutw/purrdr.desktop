use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;

use purrdr_relay_client as relay;
use relay::{AnswerOutcome, Capability, ChatId, CloseReason, Connection, RequestId};

use crate::cause::{Cause, HerdrTrouble, Refusal};
use crate::request_card::{
    Asked, Draft, Hindrance, LookElsewhere, Note, Problem, RequestAct, RequestCard, RequestKey,
    RequestNotice, is_too_long,
};
use crate::{Blocked, HostId, Viewer};

const LOOK_FIRST: Duration = Duration::from_millis(700);
const PASSING: Duration = Duration::from_secs(10);
const CATCHING_UP: Duration = Duration::from_secs(5);
const REMEMBERED: usize = 256;

pub(crate) enum RequestNews {
    Looked(u64),
    Passed(u64),
    StillBlocked(u64),
    CaughtUp(u64),
}

pub(crate) struct Answered {
    key: RequestKey,
    place: ChatPlace,
    id: RequestId,
    result: Result<AnswerOutcome, Cause>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct ChatPlace {
    pub host: HostId,
    pub chat: ChatId,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Abilities {
    pub requests: bool,
    explains: bool,
    reads_screens: bool,
    pub changes_tabs: bool,
    pub switches_settings: bool,
    pub switches_settings_elsewhere: bool,
    pub switches_while_working: bool,
    pub has_ultracode: bool,
    pub takes_files: bool,
    pub changes_workspaces: bool,
    pub force_quits: bool,
    pub notes: bool,
    pub changes: bool,
    pub stops: bool,
    pub stops_one: bool,
    pub workflows: bool,
    pub outputs: bool,
    pub running_output: bool,
    pub reads_codex_shell: bool,
    pub stops_workflow: bool,
    pub note_actions: bool,
    pub lets_devices_in: bool,
    pub tells_updates: bool,
    pub reads_usage: bool,
    pub reads_usage_elsewhere: bool,
}

impl Abilities {
    pub fn of(connection: &Connection) -> Self {
        Self {
            requests: connection.supports(Capability::Approvals),
            explains: connection.supports(Capability::DenyReason),
            reads_screens: connection.supports(Capability::ScreenRequests),
            changes_tabs: connection.supports(Capability::RenameTab)
                && connection.supports(Capability::CloseTab)
                && connection.supports(Capability::Workspaces),
            switches_settings: connection.supports(Capability::SwitchControls),
            switches_settings_elsewhere: connection.supports(Capability::OtherControls),
            switches_while_working: connection.supports(Capability::SwitchWhileWorking),
            takes_files: connection.supports(Capability::Attachments),
            has_ultracode: connection.supports(Capability::Ultracode),
            changes_workspaces: connection.supports(Capability::ChangeWorkspaces)
                && connection.supports(Capability::Workspaces),
            force_quits: connection.supports(Capability::ForceStop),
            notes: connection.supports(Capability::Notes),
            changes: connection.supports(Capability::Changes),
            stops: connection.supports(Capability::Stop),
            stops_one: connection.supports(Capability::StopOne),
            workflows: connection.supports(Capability::Workflows),
            outputs: connection.supports(Capability::ToolOutput),
            running_output: connection.supports(Capability::RunningOutput),
            reads_codex_shell: connection.supports(Capability::RunningOutput),
            stops_workflow: connection.supports(Capability::StopWorkflow),
            note_actions: connection.supports(Capability::NoteActions),
            lets_devices_in: connection.supports(Capability::NewDevices),
            tells_updates: connection.supports(Capability::HostServiceUpdates),
            reads_usage: connection.supports(Capability::Usage),
            reads_usage_elsewhere: connection.supports(Capability::OtherUsage),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum Need {
    Request(RequestId),
    Unexplained,
}

pub(crate) struct Waits {
    pub place: ChatPlace,
    pub need: Need,
    pub is_current: bool,
    pub is_up_to_date: bool,
    pub follows_answer: bool,
}

enum Phase {
    Open,
    Sending { closed: bool },
    Unknown,
}

struct Pending {
    key: RequestKey,
    replaced: Option<(RequestKey, Asked)>,
    allowing: bool,
    place: ChatPlace,
    request: relay::AgentRequest,
    asked: Asked,
    draft: Draft,
    phase: Phase,
    hindrance: Option<Hindrance>,
    problem: Option<Problem>,
}

struct Told {
    number: u64,
    place: ChatPlace,
    id: RequestId,
    notice: RequestNotice,
    was_allowing: bool,
}

struct Waiting {
    number: u64,
    after_answer: bool,
    is_told: bool,
}

impl Waiting {
    fn follows_answer(&self) -> bool {
        self.after_answer && !self.is_told
    }
}

struct Looking {
    number: u64,
    key: RequestKey,
    in_front: bool,
    settled: bool,
}

#[derive(Default)]
pub(crate) struct Requests {
    last: u64,
    pending: Vec<Pending>,
    answered: VecDeque<(HostId, RequestId)>,
    notices: Vec<Told>,
    blocked: HashMap<ChatPlace, Waiting>,
    needs_you: HashSet<ChatPlace>,
    behind: HashMap<HostId, Option<u64>>,
    looking: HashMap<Viewer, Looking>,
    timers: Vec<(Duration, RequestNews)>,
}

pub(crate) enum Answer {
    Decision(relay::Decision),
    Reply(relay::Reply),
}

pub(crate) struct ToAnswer {
    key: RequestKey,
    place: ChatPlace,
    id: RequestId,
    answer: Answer,
}

impl ToAnswer {
    pub fn host(&self) -> &HostId {
        &self.place.host
    }

    pub async fn send(self, connection: &Connection) -> Answered {
        let result = match self.answer {
            Answer::Decision(decision) => connection.answer_approval(&self.id, decision).await,
            Answer::Reply(reply) => connection.answer_question(&self.id, reply).await,
        }
        .map_err(Cause::from);
        Answered {
            key: self.key,
            place: self.place,
            id: self.id,
            result,
        }
    }
}

impl Requests {
    pub fn timers(&mut self) -> Vec<(Duration, RequestNews)> {
        std::mem::take(&mut self.timers)
    }

    pub fn forget(&mut self, host: &HostId) {
        self.pending.retain(|pending| pending.place.host != *host);
        self.notices.retain(|told| told.place.host != *host);
        self.blocked.retain(|place, _| place.host != *host);
        self.needs_you.retain(|place| place.host != *host);
        self.answered.retain(|(of, _)| of != host);
        self.behind.remove(host);
    }

    pub fn follow_line(&mut self, host: &HostId, is_connected: bool) {
        if !is_connected {
            self.behind.insert(host.clone(), None);
        } else if self.needs_you.iter().all(|place| place.host != *host) {
            self.behind.remove(host);
        } else if let Some(catching_up @ None) = self.behind.get_mut(host) {
            self.last += 1;
            *catching_up = Some(self.last);
            self.timers
                .push((CATCHING_UP, RequestNews::CaughtUp(self.last)));
        }
    }

    pub fn give_up(&mut self, host: &HostId) {
        let sending = self.pending.iter().filter(|pending| {
            pending.place.host == *host && matches!(pending.phase, Phase::Sending { .. })
        });
        let sending: Vec<_> = sending
            .map(|pending| Answered {
                key: pending.key,
                place: pending.place.clone(),
                id: pending.request.id.clone(),
                result: Err(Cause::OutcomeUnknown),
            })
            .collect();
        for answered in sending {
            self.answered(answered);
        }
    }

    pub fn change(&mut self, host: &HostId, abilities: Abilities, change: relay::RequestChange) {
        match change {
            relay::RequestChange::All(requests) => {
                let kept: Vec<_> = requests.iter().map(|request| request.id.clone()).collect();
                let gone = self.pending.iter().filter(|pending| {
                    pending.place.host == *host && !kept.contains(&pending.request.id)
                });
                let gone: Vec<_> = gone.map(|pending| pending.request.id.clone()).collect();
                for id in gone {
                    self.close(host, &id, CloseReason::Gone);
                }
                for request in requests {
                    self.open(host, abilities, request);
                }
            }
            relay::RequestChange::Opened(request) => self.open(host, abilities, request),
            relay::RequestChange::Closed { id, reason } => self.close(host, &id, reason),
        }
    }

    fn open(&mut self, host: &HostId, abilities: Abilities, request: relay::AgentRequest) {
        let answered = &self.answered;
        if answered
            .iter()
            .any(|(of, id)| of == host && *id == request.id)
        {
            return;
        }
        let place = ChatPlace {
            host: host.clone(),
            chat: request.chat.clone(),
        };
        let asked = Asked::read(&request.content, abilities.explains);
        self.blocked.remove(&place);
        let was_allowing = self
            .notices
            .iter()
            .any(|told| told.place == place && told.was_allowing);
        self.notices
            .retain(|told| told.place != place || told.id != request.id && !told.notice.passes());
        let mut known = self.pending.iter_mut();
        let known = known.find(|known| known.place.host == *host && known.request.id == request.id);
        if let Some(known) = known {
            if known.request == request {
                if matches!(known.phase, Phase::Unknown) {
                    known.phase = Phase::Open;
                    known.problem = Some(Problem::MaybeNotReceived);
                }
                if let Some(Hindrance::Changed | Hindrance::HostTooOld) = known.hindrance {
                    known.hindrance = None;
                }
                known.asked = asked;
                return;
            }
            self.last += 1;
            let was_allowing = known.changed_while_allowing();
            let replaced = (known.key, known.asked.clone());
            *known = Pending::new(RequestKey(self.last), place, request, asked);
            known.replaced = Some(replaced);
            if was_allowing {
                known.tell_not_allowed();
            }
            return;
        }
        self.last += 1;
        let key = RequestKey(self.last);
        let mut pending = Pending::new(key, place, request, asked);
        if was_allowing {
            pending.tell_not_allowed();
        }
        self.pending.push(pending);
    }

    fn close(&mut self, host: &HostId, id: &RequestId, reason: CloseReason) {
        let mut pending = self.pending.iter();
        let place =
            pending.position(|pending| pending.place.host == *host && pending.request.id == *id);
        let Some(place) = place else {
            return;
        };
        if let Phase::Sending { closed } = &mut self.pending[place].phase {
            *closed = true;
            return;
        }
        let pending = self.remove(place);
        let notice = match reason {
            _ if matches!(pending.phase, Phase::Unknown) => return,
            CloseReason::AnsweredInTerminal => return,
            CloseReason::Answered => RequestNotice::AnsweredElsewhere,
            CloseReason::Gone => RequestNotice::Gone,
            CloseReason::TimedOut => RequestNotice::TooLate,
            CloseReason::Unconfirmed => RequestNotice::Unconfirmed,
        };
        let was_allowing = pending.changed_while_allowing();
        self.tell(pending.place, id.clone(), notice, was_allowing);
    }

    fn remove(&mut self, index: usize) -> Pending {
        let pending = self.pending.remove(index);
        if !self.is_waiting(&pending.place) {
            self.block(pending.place.clone(), true);
        }
        pending
    }

    fn block(&mut self, place: ChatPlace, after_answer: bool) {
        self.last += 1;
        let blocked = Waiting {
            number: self.last,
            after_answer,
            is_told: false,
        };
        self.blocked.insert(place, blocked);
        self.timers
            .push((CATCHING_UP, RequestNews::StillBlocked(self.last)));
    }

    fn tell(&mut self, place: ChatPlace, id: RequestId, notice: RequestNotice, was_allowing: bool) {
        self.last += 1;
        self.notices.retain(|told| told.place != place);
        self.notices.push(Told {
            number: self.last,
            place,
            id,
            notice,
            was_allowing,
        });
        if notice.passes() {
            self.timers.push((PASSING, RequestNews::Passed(self.last)));
        }
    }

    pub fn dismiss(&mut self, place: &ChatPlace) {
        self.notices.retain(|told| told.place != *place);
    }

    pub fn is_from(&self, place: &ChatPlace, key: RequestKey) -> bool {
        let mut waiting = self.pending.iter();
        let pending = waiting.find(|pending| pending.key == key || pending.has_replaced(key));
        pending.is_some_and(|pending| pending.place == *place)
    }

    pub fn act(&mut self, key: RequestKey, act: RequestAct) -> Option<ToAnswer> {
        let mut looking = self.looking.values();
        let looked = looking.any(|looking| looking.key == key && looking.settled);
        let mut waiting = self.pending.iter_mut();
        let pending = waiting.find(|pending| pending.key == key || pending.has_replaced(key))?;
        if pending.key != key {
            let before = pending.replaced.as_ref().map(|(_, before)| before);
            if matches!(act, RequestAct::Answer(verdict) if before.is_some_and(|it| it.allows(verdict)))
            {
                pending.tell_not_allowed();
            }
            return None;
        }
        if !matches!(pending.phase, Phase::Open) {
            return None;
        }
        let verdict = match &act {
            RequestAct::Answer(verdict) => Some(*verdict),
            _ => pending.draft.note.as_ref().map(|note| note.verdict),
        };
        let allowing = verdict.is_some_and(|verdict| pending.asked.allows(verdict));
        let answer = match act {
            RequestAct::Answer(verdict) => Answer::Decision(pending.asked.decision(verdict, None)?),
            RequestAct::SendNote => {
                let note = pending.draft.note.as_ref()?;
                Answer::Decision(pending.asked.decision(note.verdict, Some(&note.text))?)
            }
            RequestAct::SendAnswers => {
                Answer::Reply(relay::Reply::Answer(pending.asked.replies(&pending.draft)?))
            }
            RequestAct::Discuss => match &pending.asked {
                Asked::Questions(asked) if asked.can_discuss => {
                    Answer::Reply(relay::Reply::Discuss { note: None })
                }
                _ => return None,
            },
            writing => {
                pending.write(writing);
                return None;
            }
        };
        if !looked || pending.hindrance.is_some() || pending.asked.is_only_in_terminal() {
            return None;
        }
        pending.phase = Phase::Sending { closed: false };
        pending.allowing = allowing;
        pending.problem = None;
        Some(ToAnswer {
            key,
            place: pending.place.clone(),
            id: pending.request.id.clone(),
            answer,
        })
    }

    pub fn texts_to_send(&self, key: RequestKey, act: &RequestAct) -> Vec<String> {
        let mut waiting = self.pending.iter();
        let Some(pending) = waiting.find(|pending| pending.key == key) else {
            return Vec::new();
        };
        if !matches!(pending.phase, Phase::Open) {
            return Vec::new();
        }
        let draft = &pending.draft;
        match act {
            RequestAct::SendNote => {
                let note = draft.note.iter().filter(|note| !is_too_long(&note.text));
                note.map(|note| note.text.clone()).collect()
            }
            RequestAct::SendAnswers if pending.asked.replies(draft).is_some() => {
                let answers = draft.answers.iter();
                answers.map(|answer| answer.text.clone()).collect()
            }
            _ => Vec::new(),
        }
    }

    pub fn heard(&mut self, news: RequestNews) {
        match news {
            RequestNews::Looked(number) => {
                let mut looking = self.looking.values_mut();
                if let Some(looking) = looking.find(|looking| looking.number == number) {
                    looking.settled = true;
                }
            }
            RequestNews::Passed(number) => self.notices.retain(|told| told.number != number),
            RequestNews::CaughtUp(number) => {
                self.behind
                    .retain(|_, catching_up| *catching_up != Some(number));
            }
            RequestNews::StillBlocked(number) => {
                let needs_you = &self.needs_you;
                self.blocked.retain(|place, blocked| {
                    if blocked.number != number {
                        return true;
                    }
                    blocked.is_told = needs_you.contains(place);
                    blocked.is_told
                });
            }
        }
    }

    pub fn answered(&mut self, answered: Answered) {
        let Answered {
            key,
            place,
            id,
            result,
        } = answered;
        let index = self.pending.iter().position(|pending| pending.key == key);
        let closed = index.is_none_or(|index| {
            matches!(self.pending[index].phase, Phase::Sending { closed: true })
        });
        let was_allowing = index.is_some_and(|index| self.pending[index].allowing);
        let notice = match result {
            Ok(AnswerOutcome::Delivered) => None,
            Ok(AnswerOutcome::TextNotDelivered) => Some(RequestNotice::TextNotDelivered),
            Ok(AnswerOutcome::AnsweredElsewhere) => Some(RequestNotice::AnsweredElsewhere),
            Ok(AnswerOutcome::Gone) => Some(RequestNotice::Gone),
            Ok(AnswerOutcome::Accepted) => Some(RequestNotice::HandedOver),
            Ok(AnswerOutcome::TimedOut | AnswerOutcome::Unconfirmed) => {
                Some(RequestNotice::Unconfirmed)
            }
            Ok(AnswerOutcome::ScreenChanged) if closed => Some(RequestNotice::ScreenChanged),
            Ok(AnswerOutcome::OnlyInTerminal) if closed => Some(RequestNotice::Gone),
            Ok(AnswerOutcome::ScreenChanged) => {
                return self.reopen(index, Some(Hindrance::Changed), None);
            }
            Ok(AnswerOutcome::OnlyInTerminal) => {
                return self.reopen(index, Some(Hindrance::OnlyInTerminal), None);
            }
            Err(Cause::OutcomeUnknown | Cause::HostBusy | Cause::Herdr(HerdrTrouble::Failed)) => {
                if let (Some(index), false) = (index, closed) {
                    self.pending[index].phase = Phase::Unknown;
                    self.block(place.clone(), true);
                    return self.tell(place, id, RequestNotice::Unconfirmed, false);
                }
                Some(RequestNotice::Unconfirmed)
            }
            Err(_) if closed => Some(RequestNotice::Gone),
            Err(Cause::Refused(Refusal::ReadOnly)) => {
                return self.reopen(index, Some(Hindrance::ReadOnly), None);
            }
            Err(Cause::HostTooOld) => {
                return self.reopen(index, Some(Hindrance::HostTooOld), None);
            }
            Err(Cause::Refused(Refusal::InvalidAnswer)) => {
                return self.reopen(index, None, Some(Problem::NotAccepted));
            }
            Err(
                Cause::Line(_)
                | Cause::DifferentHost
                | Cause::Herdr(HerdrTrouble::Missing | HerdrTrouble::Stopped)
                | Cause::Refused(
                    Refusal::ChatChanged
                    | Refusal::NeedsAnswer
                    | Refusal::NoConversation
                    | Refusal::NotOffered
                    | Refusal::NotNow
                    | Refusal::SourceUnavailable,
                )
                | Cause::NotPaired(_)
                | Cause::MessageExpired
                | Cause::Unknown,
            ) => return self.reopen(index, None, Some(Problem::NotSent)),
        };
        if let Some(index) = index {
            self.answered.push_back((place.host.clone(), id.clone()));
            if self.answered.len() > REMEMBERED {
                self.answered.pop_front();
            }
            self.remove(index);
        }
        if let Some(notice) = notice {
            let is_changed = matches!(notice, RequestNotice::ScreenChanged | RequestNotice::Gone);
            let was_allowing = is_changed && was_allowing;
            if was_allowing {
                let mut newer = self.pending.iter_mut().rev();
                let newer = newer.find(|pending| pending.place == place && pending.key.0 > key.0);
                if let Some(newer) = newer {
                    newer.tell_not_allowed();
                }
            }
            self.tell(place, id, notice, was_allowing);
        }
    }

    fn reopen(
        &mut self,
        index: Option<usize>,
        hindrance: Option<Hindrance>,
        problem: Option<Problem>,
    ) {
        if let Some(index) = index {
            let pending = &mut self.pending[index];
            pending.phase = Phase::Open;
            pending.hindrance = hindrance;
            pending.problem = problem;
        }
    }

    pub fn follow(&mut self, host: &HostId, chats: &[relay::Chat]) {
        self.needs_you.retain(|place| place.host != *host);
        for chat in chats {
            let place = ChatPlace {
                host: host.clone(),
                chat: chat.id.clone(),
            };
            if chat.status != relay::ChatStatus::NeedsYou {
                self.blocked.remove(&place);
                continue;
            }
            self.needs_you.insert(place.clone());
            if !self.is_waiting(&place) && !self.blocked.contains_key(&place) {
                self.block(place, false);
            }
        }
    }

    pub fn status(&self, host: &HostId, chat: &relay::Chat) -> relay::ChatStatus {
        let place = ChatPlace {
            host: host.clone(),
            chat: chat.id.clone(),
        };
        if self.is_waiting(&place) {
            return relay::ChatStatus::NeedsYou;
        }
        let blocked = self.blocked.get(&place);
        match chat.status {
            relay::ChatStatus::NeedsYou if blocked.is_some_and(Waiting::follows_answer) => {
                relay::ChatStatus::Working
            }
            status => status,
        }
    }

    pub fn waits(&self) -> impl Iterator<Item = Waits> {
        let explained = self.pending.iter().map(|pending| Waits {
            place: pending.place.clone(),
            need: Need::Request(pending.request.id.clone()),
            is_current: pending.is_waiting(),
            is_up_to_date: true,
            follows_answer: false,
        });
        let is_explained =
            |place: &ChatPlace| self.pending.iter().any(|pending| pending.place == *place);
        let unexplained = self.needs_you.iter();
        let unexplained = unexplained.filter(move |place| !is_explained(place));
        explained.chain(unexplained.map(|place| {
            let blocked = self.blocked.get(place);
            Waits {
                place: place.clone(),
                need: Need::Unexplained,
                is_current: blocked.is_some_and(|blocked| blocked.is_told),
                is_up_to_date: !self.behind.contains_key(&place.host),
                follows_answer: blocked.is_some_and(Waiting::follows_answer),
            }
        }))
    }

    fn is_waiting(&self, place: &ChatPlace) -> bool {
        self.on(place).next().is_some()
    }

    fn on<'a>(&'a self, place: &'a ChatPlace) -> impl Iterator<Item = &'a Pending> {
        let pending = self.pending.iter();
        pending.filter(move |pending| pending.place == *place && pending.is_waiting())
    }

    pub fn stop_looking(&mut self, viewer: &Viewer) {
        self.looking.remove(viewer);
    }

    pub fn look(&mut self, viewer: &Viewer, place: Option<&ChatPlace>, in_front: bool) {
        let key = place.and_then(|place| self.on(place).next().map(|pending| pending.key));
        let Some(key) = key else {
            return self.stop_looking(viewer);
        };
        let looking = self.looking.get(viewer);
        if looking.is_some_and(|looking| looking.key == key && looking.in_front == in_front) {
            return;
        }
        self.last += 1;
        let looking = Looking {
            number: self.last,
            key,
            in_front,
            settled: false,
        };
        self.looking.insert(viewer.clone(), looking);
        self.timers
            .push((LOOK_FIRST, RequestNews::Looked(self.last)));
    }

    pub fn card(
        &self,
        viewer: &Viewer,
        place: &ChatPlace,
        blocked: Option<Blocked>,
    ) -> Option<RequestCard> {
        let mut waiting = self.on(place);
        let first = waiting.next()?;
        let looking = self.looking.get(viewer);
        Some(RequestCard {
            key: first.key,
            asked: first.asked.clone(),
            draft: first.draft.clone(),
            more: waiting.count(),
            hindrance: match blocked {
                Some(Blocked::ReadOnly) => Some(Hindrance::ReadOnly),
                _ if first.asked.is_only_in_terminal() => Some(Hindrance::OnlyInTerminal),
                Some(blocked) if matches!(first.phase, Phase::Open) => Some(blocked.into()),
                _ => first.hindrance,
            },
            problem: first.problem,
            sending: matches!(first.phase, Phase::Sending { .. }),
            settled: looking.is_some_and(|looking| looking.key == first.key && looking.settled),
        })
    }

    pub fn notices(&self, place: &ChatPlace) -> Vec<RequestNotice> {
        let told = self.notices.iter().filter(|told| told.place == *place);
        told.map(|told| told.notice).collect()
    }

    pub fn look_elsewhere(&self, place: &ChatPlace, abilities: Abilities) -> Option<LookElsewhere> {
        let blocked = self.blocked.get(place)?;
        if !self.needs_you.contains(place) {
            return None;
        }
        if !abilities.requests && !blocked.after_answer {
            return Some(LookElsewhere::UpdateHost);
        }
        blocked.is_told.then_some(match abilities.reads_screens {
            true => LookElsewhere::Terminal,
            false => LookElsewhere::UpdateHost,
        })
    }
}

impl From<Blocked> for Hindrance {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::ReadOnly => Self::ReadOnly,
            Blocked::HostTooOld => Self::HostTooOld,
            Blocked::Herdr => Self::Herdr,
            Blocked::Offline | Blocked::ChatClosed | Blocked::NotOffered => Self::Offline,
            Blocked::Source(trouble) => Self::Source(trouble),
        }
    }
}

impl Pending {
    fn new(key: RequestKey, place: ChatPlace, request: relay::AgentRequest, asked: Asked) -> Self {
        Self {
            key,
            replaced: None,
            allowing: false,
            place,
            request,
            draft: asked.draft(),
            asked,
            phase: Phase::Open,
            hindrance: None,
            problem: None,
        }
    }

    fn has_replaced(&self, key: RequestKey) -> bool {
        matches!(self.replaced, Some((before, _)) if before == key)
    }

    fn changed_while_allowing(&self) -> bool {
        self.allowing && self.hindrance == Some(Hindrance::Changed)
    }

    fn tell_not_allowed(&mut self) {
        if self.asked.withholds() {
            self.problem = Some(Problem::ChangedBeforeAllowing);
        }
    }

    fn is_waiting(&self) -> bool {
        !matches!(self.phase, Phase::Unknown)
    }

    fn write(&mut self, writing: RequestAct) {
        let draft = &mut self.draft;
        match (writing, &self.asked) {
            (RequestAct::StartNote(verdict), asked) if asked.takes_note(verdict) => {
                let text = draft.note.take().map(|note| note.text).unwrap_or_default();
                draft.note = Some(Note { verdict, text });
            }
            (RequestAct::DropNote, _) => draft.note = None,
            (RequestAct::WriteNote(text), _) => {
                if let Some(note) = &mut draft.note {
                    note.text = text.into_text();
                }
            }
            (RequestAct::ShowQuestion(question), Asked::Questions(asked))
                if question < asked.questions.len() =>
            {
                draft.question = question;
            }
            (RequestAct::Pick { question, option }, Asked::Questions(asked)) => {
                if let Some((asked, answer)) = asked
                    .questions
                    .get(question)
                    .zip(draft.answers.get_mut(question))
                {
                    asked.pick(option, answer);
                }
            }
            (RequestAct::Write { question, text }, Asked::Questions(asked)) => {
                if let Some((asked, answer)) = asked
                    .questions
                    .get(question)
                    .zip(draft.answers.get_mut(question))
                {
                    asked.write(text.into_text(), answer);
                }
            }
            _ => {}
        }
    }
}
