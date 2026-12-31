use std::fmt;
use std::ops::Range;
use std::sync::{Arc, Weak};

use jiff::{SignedDuration, Timestamp};
use purrdr_relay_client::{
    self as relay, Attachment, Connection, ConversationId, Delivery, ForceStopOutcome,
    OtherStopOutcome, OtherStopReport, OutgoingMessage, StopOutcome, StopReport,
};
use serde::{Deserialize, Serialize};

use crate::attachments::{
    Attached, Attaching, AttachmentId, Kept, NotAttached, Tray, UploadTrouble,
};
use crate::cause::{Cause, Refusal};
use crate::counterpart::Counterpart;
use crate::force_quit::{ForceQuit, Forcing, Now};
use crate::message::Prepared;
use crate::offline_files::{LastSaid, Session};
use crate::quote::Quote;
use crate::relay_access::PairingMark;
use crate::slash_menu::SlashMenu;
use crate::unsent::{Left, Sent, Unsent};
use crate::{ChatKey, RunningElsewhere, SourceTrouble};

pub(crate) const LONGEST_IN_LINE: SignedDuration = SignedDuration::from_mins(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutgoingId(u64);

impl From<OutgoingId> for u64 {
    fn from(id: OutgoingId) -> Self {
        id.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutgoingStatus {
    Queued,
    Sending,
    Delivered,
    NotSent(NotSent),
    Unknown,
    CannotTell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotSent {
    WaitedTooLong,
    AgentAsks,
    ConversationChanged,
    MayHaveChanged,
    Refused,
    EarlierNotSent,
    Offline,
    ReadOnly,
    ChatChanged,
    NeedsAnswer,
    HostBusy,
    HostTooOld,
    HerdrTrouble,
    SourceTrouble,
    Unknown,
}

impl From<Cause> for NotSent {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::Line(_) => Self::Offline,
            Cause::Refused(Refusal::ReadOnly) => Self::ReadOnly,
            Cause::Refused(Refusal::ChatChanged) => Self::ChatChanged,
            Cause::Refused(Refusal::NeedsAnswer) => Self::NeedsAnswer,
            Cause::Refused(Refusal::InvalidAnswer | Refusal::NoConversation) => Self::Refused,
            Cause::HostBusy => Self::HostBusy,
            Cause::HostTooOld => Self::HostTooOld,
            Cause::Herdr(_) => Self::HerdrTrouble,
            Cause::Refused(Refusal::SourceUnavailable) => Self::SourceTrouble,
            Cause::DifferentHost
            | Cause::Refused(Refusal::NotOffered | Refusal::NotNow)
            | Cause::NotPaired(_)
            | Cause::OutcomeUnknown
            | Cause::MessageExpired
            | Cause::Unknown => Self::Unknown,
        }
    }
}

impl From<Blocked> for NotSent {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::ChatClosed => Self::ChatChanged,
            Blocked::ReadOnly => Self::ReadOnly,
            Blocked::HostTooOld => Self::HostTooOld,
            Blocked::Herdr => Self::HerdrTrouble,
            Blocked::Offline => Self::Offline,
            Blocked::NotOffered => Self::Unknown,
            Blocked::Source(_) => Self::SourceTrouble,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub id: OutgoingId,
    pub text: Arc<str>,
    pub files: Vec<Attached>,
    pub lost_files: Vec<Arc<str>>,
    pub can_send_again: bool,
    pub status: OutgoingStatus,
}

impl fmt::Debug for Outgoing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Outgoing({:?})", self.status)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    ChatClosed,
    ReadOnly,
    HostTooOld,
    Herdr,
    Offline,
    NotOffered,
    Source(SourceTrouble),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CannotQueue {
    HasAttachments,
    LineIsFull,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stopping {
    #[default]
    Ready,
    Asking,
    Told(StopTold),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopTold {
    Stopped { still_running: u64 },
    StoppedElsewhere(AlsoStopped),
    Requested,
    NothingRunning,
    OnlyBackground,
    NeedsAnswer,
    NotStopped,
    ChatChanged,
    ReadOnly,
    HostTooOld,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlsoStopped {
    NothingElse,
    These {
        stopped: RunningElsewhere,
        more_may_run: bool,
    },
    NoneSeen,
    CannotTell,
}

impl From<Result<StopReport, Cause>> for StopTold {
    fn from(result: Result<StopReport, Cause>) -> Self {
        let report = match result {
            Ok(report) => report,
            Err(cause) => return cause.into(),
        };
        let left = [report.background_agents, report.background_commands];
        match report.outcome {
            StopOutcome::Stopped => Self::Stopped {
                still_running: left.into_iter().flatten().sum(),
            },
            StopOutcome::Requested => Self::Requested,
            StopOutcome::NothingRunning => Self::NothingRunning,
            StopOutcome::OnlyBackground => Self::OnlyBackground,
            StopOutcome::NeedsAnswer => Self::NeedsAnswer,
            StopOutcome::NotStopped | StopOutcome::Unsupported => Self::NotStopped,
        }
    }
}

impl StopTold {
    fn elsewhere(result: Result<OtherStopReport, Cause>, before: Option<RunningElsewhere>) -> Self {
        let report = match result {
            Ok(report) => report,
            Err(cause) => return cause.into(),
        };
        match report.outcome {
            OtherStopOutcome::Stopped => {
                let stopped = report.stopped_background.map(RunningElsewhere::from);
                Self::StoppedElsewhere(AlsoStopped::of(stopped, before))
            }
            OtherStopOutcome::Requested => Self::Requested,
            _ => Self::Unknown,
        }
    }
}

impl AlsoStopped {
    fn of(stopped: Option<RunningElsewhere>, before: Option<RunningElsewhere>) -> Self {
        let had_none = before.is_some_and(|before| before.total() == 0);
        match stopped {
            Some(stopped) if stopped.total() > 0 => Self::These {
                stopped,
                more_may_run: before.is_none_or(|before| !stopped.covers(before)),
            },
            _ if had_none => Self::NothingElse,
            Some(_) => Self::NoneSeen,
            None => Self::CannotTell,
        }
    }
}

impl From<Cause> for StopTold {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::OutcomeUnknown => Self::Unknown,
            Cause::Refused(Refusal::ChatChanged) => Self::ChatChanged,
            Cause::Refused(Refusal::ReadOnly) => Self::ReadOnly,
            Cause::HostTooOld => Self::HostTooOld,
            Cause::Line(_)
            | Cause::DifferentHost
            | Cause::HostBusy
            | Cause::Herdr(_)
            | Cause::Refused(
                Refusal::NeedsAnswer
                | Refusal::InvalidAnswer
                | Refusal::NoConversation
                | Refusal::NotOffered
                | Refusal::NotNow
                | Refusal::SourceUnavailable,
            )
            | Cause::NotPaired(_)
            | Cause::MessageExpired
            | Cause::Unknown => Self::NotStopped,
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Composer {
    pub draft: Arc<str>,
    pub quote: Option<Quote>,
    pub suggestion: Option<Arc<str>>,
    pub outgoing: Vec<Outgoing>,
    pub refused: Option<NotSent>,
    pub blocked: Option<Blocked>,
    pub cannot_queue: Option<CannotQueue>,
    pub stopping: Stopping,
    pub stopping_may_end_more: bool,
    pub force_quit: Option<ForceQuit>,
    pub caret: Option<usize>,
    pub slash_menu: Option<SlashMenu>,
    pub commands: Vec<Range<usize>>,
    pub argument_hint: Option<String>,
    pub runs_on_host: bool,
    pub result_in_terminal: bool,
    pub attaching: Attaching,
}

impl Composer {
    pub fn queues(&self) -> bool {
        self.blocked == Some(Blocked::Offline)
    }

    pub fn can_write(&self) -> bool {
        self.blocked.is_none() || self.queues()
    }

    pub fn can_send(&self, has_words: bool) -> bool {
        let has_files = !self.attaching.items.is_empty();
        let cannot_queue = has_files || self.cannot_queue == Some(CannotQueue::LineIsFull);
        self.can_write()
            && (has_words || has_files)
            && !self.attaching.is_busy()
            && !(self.queues() && cannot_queue)
    }

    pub fn can_attach(&self) -> bool {
        let attaching = &self.attaching;
        self.blocked.is_none()
            && !attaching.is_not_offered
            && !attaching.needs_newer_host
            && !attaching.is_uploading
    }
}

impl fmt::Debug for Composer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Composer")
            .field("outgoing", &self.outgoing)
            .field("refused", &self.refused)
            .field("blocked", &self.blocked)
            .field("stopping", &self.stopping)
            .field("force_quit", &self.force_quit)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct InLine {
    pub since: Timestamp,
    pub counterpart: Counterpart,
    pub last_said: Option<LastSaid>,
    pub to_group: bool,
}

pub(crate) enum Turn {
    Waits,
    Goes,
    Ends(NotSent),
}

impl InLine {
    fn is_overdue(self, now: Timestamp) -> bool {
        now.duration_since(self.since) >= LONGEST_IN_LINE
    }

    pub fn turn(self, now: Timestamp, now_with: Counterpart, to_group: bool) -> Turn {
        if self.is_overdue(now) {
            return Turn::Ends(NotSent::WaitedTooLong);
        }
        if to_group && !self.to_group {
            return Turn::Ends(NotSent::ConversationChanged);
        }
        let why = self.counterpart.why_not(now_with);
        why.map_or(Turn::Goes, Turn::Ends)
    }
}

#[derive(Clone)]
pub(crate) struct Began {
    with: Counterpart,
    by: Weak<Connection>,
}

impl Began {
    pub fn turn(&self, in_line: InLine, now: Counterpart, turn: Turn) -> Turn {
        let is_same_agent = now.agent.is_some() && in_line.counterpart.agent == now.agent;
        match turn {
            Turn::Ends(NotSent::MayHaveChanged) if is_same_agent && self.with == now => Turn::Goes,
            Turn::Goes if self.with.is_another(now) => Turn::Ends(NotSent::MayHaveChanged),
            turn => turn,
        }
    }
}

struct Entry {
    shown: Outgoing,
    in_line: Option<InLine>,
    quoted: Option<(Quote, Arc<str>)>,
    message: Option<OutgoingMessage>,
    went_out: Option<WentOut>,
    sent_at: Option<Timestamp>,
    files: Vec<Kept>,
    meant_for: Option<Counterpart>,
    changes_ahead: usize,
    changes_conversation: bool,
    is_written: bool,
    may_have_arrived: bool,
    was_left: bool,
    is_restored: bool,
}

#[derive(Clone)]
struct WentOut {
    pairing: Option<PairingMark>,
    seen: Seen,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Seen {
    #[default]
    Unknown,
    Nothing,
    Until {
        conversation: Session,
        message: String,
        at: Option<Timestamp>,
    },
}

#[derive(Default)]
pub(crate) struct Outbox {
    draft: Arc<str>,
    quote: Option<Quote>,
    tray: Tray,
    entries: Vec<Entry>,
    seen: Seen,
    under_way: Option<OutgoingId>,
    line_moves: bool,
    goes_on_in: Option<ConversationId>,
    began: Option<Began>,
    met: Counterpart,
    changes_to_come: usize,
    sent_by: Weak<Connection>,
    was_cut_off: bool,
    cannot_queue: Option<CannotQueue>,
    is_open: bool,
    is_working: bool,
    is_elsewhere: bool,
    refused: Option<NotSent>,
    stopping: Stopping,
    ran_before: Option<RunningElsewhere>,
    aimed_at: Option<relay::Chat>,
    forcing: Forcing,
    last_wait: u64,
    last_id: u64,
}

impl Outbox {
    pub fn of(chat: &ChatKey) -> Self {
        Self {
            is_elsewhere: chat.source().is_some(),
            ..Self::default()
        }
    }

    pub fn draft(&self) -> &Arc<str> {
        &self.draft
    }

    pub fn write(&mut self, text: impl Into<Arc<str>>) {
        let text = text.into();
        if text != self.draft {
            self.cannot_queue = None;
        }
        self.draft = text;
    }

    pub fn add_to_draft(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        self.draft = match &*self.draft {
            "" => text.into(),
            draft => format!("{draft}\n\n{text}").into(),
        };
    }

    pub fn quoted(&self) -> Option<&Quote> {
        self.quote.as_ref()
    }

    pub fn quote(&mut self, text: &str) {
        if !self.tray.is_sending()
            && let Some(quote) = Quote::of(text)
        {
            self.quote = Some(quote);
        }
    }

    pub fn remove_quote(&mut self) {
        if !self.tray.is_sending() {
            self.quote = None;
        }
    }

    pub fn tray(&self) -> &Tray {
        &self.tray
    }

    pub fn tray_mut(&mut self) -> &mut Tray {
        &mut self.tray
    }

    pub fn remove_attachment(&mut self, id: AttachmentId) {
        self.tray.remove(id);
        self.has_fewer_files();
    }

    pub fn file_was_read(&mut self, id: AttachmentId, read: Result<Arc<[u8]>, NotAttached>) {
        self.tray.was_read(id, read);
        self.has_fewer_files();
    }

    fn has_fewer_files(&mut self) {
        if self.tray.is_empty() {
            self.cannot_queue = None;
        }
    }

    pub fn send(&mut self, to: Counterpart) {
        if !self.tray.can_send() {
            return;
        }
        if self.tray.is_empty() {
            self.say_to(to, Vec::new());
        } else {
            self.tray.begin(to);
        }
    }

    pub fn queue(&mut self, in_line: InLine, is_full: bool) {
        if !self.may_queue(self.tray.is_empty(), is_full) {
            return;
        }
        let before = self.entries.len();
        self.say(Vec::new());
        for entry in &mut self.entries[before..] {
            entry.wait_in_line(in_line);
        }
    }

    pub fn queue_again(&mut self, id: OutgoingId, in_line: InLine, is_full: bool) {
        let entry = self.entries.iter().find(|entry| entry.shown.id == id);
        if entry.is_some_and(|entry| !entry.can_send_again()) {
            return;
        }
        let has_no_files = entry.is_some_and(|entry| entry.files.is_empty());
        if self.may_queue(has_no_files, is_full)
            && let Some(mut entry) = self.take(id, Entry::has_failed)
        {
            entry.wait_in_line(in_line);
            self.entries.push(entry);
        }
    }

    fn may_queue(&mut self, has_no_files: bool, is_full: bool) -> bool {
        self.cannot_queue = if !has_no_files {
            Some(CannotQueue::HasAttachments)
        } else if is_full {
            Some(CannotQueue::LineIsFull)
        } else {
            None
        };
        self.cannot_queue.is_none()
    }

    pub fn queued(&self) -> usize {
        let queued = self.entries.iter().filter(|entry| entry.is_queued());
        queued.count()
    }

    pub fn line_moves(&mut self, moves: bool) {
        self.line_moves = moves;
        if moves {
            self.cannot_queue = None;
        } else {
            self.goes_on_in = None;
            self.began = None;
            self.changes_to_come = 0;
        }
    }

    pub fn end_overdue(&mut self, now: Timestamp) {
        for entry in &mut self.entries {
            let is_overdue = entry.in_line.is_some_and(|in_line| in_line.is_overdue(now));
            if entry.is_queued() && is_overdue {
                entry.shown.status = OutgoingStatus::NotSent(NotSent::WaitedTooLong);
            }
        }
    }

    pub fn goes_on_in(&self, conversation: Option<&ConversationId>) -> bool {
        conversation.is_some() && self.goes_on_in.as_ref() == conversation
    }

    pub fn went_in(&mut self, conversation: Option<&ConversationId>) {
        self.goes_on_in = conversation.cloned();
    }

    pub fn is_sent_by(
        &mut self,
        connection: &Arc<Connection>,
        now: Counterpart,
        pairing: Option<&PairingMark>,
        at: Timestamp,
    ) {
        self.sent_by = Arc::downgrade(connection);
        let under_way = self.under_way;
        let mut entries = self.entries.iter_mut();
        if let Some(entry) = entries.find(|entry| Some(entry.shown.id) == under_way) {
            entry.sent_at = entry.sent_at.or(Some(at));
            entry.went_out.get_or_insert_with(|| WentOut {
                pairing: pairing.cloned(),
                seen: self.seen.clone(),
            });
        }
        if now.session.is_none() && !self.is_elsewhere {
            self.began = Some(Began {
                with: now,
                by: self.sent_by.clone(),
            });
        }
    }

    pub fn was_sent_by(&self, connection: &Arc<Connection>) -> bool {
        is_same(&self.sent_by, connection)
    }

    pub fn began_on(&self, connection: &Arc<Connection>) -> Option<Began> {
        let began = self.began.as_ref();
        began
            .filter(|began| is_same(&began.by, connection))
            .cloned()
    }

    pub fn sees(&mut self, now: Counterpart) {
        if let Some(began) = &mut self.began {
            began.with.follow(now);
        }
        if self.met.session != now.session {
            self.changes_to_come = self.changes_to_come.saturating_sub(1);
        }
        self.met = now;
        for entry in &mut self.entries {
            entry.sees(now);
        }
    }

    pub fn unsent(&self) -> impl Iterator<Item = Unsent> {
        self.entries.iter().filter_map(Entry::unsent)
    }

    pub fn restore(&mut self, unsent: Unsent) {
        let sent = unsent.sent.and_then(|sent| {
            let message = OutgoingMessage::from_saved_string(&sent.message)?;
            Some((message, sent.pairing, sent.seen))
        });
        let status = match unsent.left {
            Left::InLine => OutgoingStatus::Queued,
            Left::NotSent(why) => OutgoingStatus::NotSent(why),
            Left::UnderWay | Left::Unknown if sent.is_none() => OutgoingStatus::CannotTell,
            Left::UnderWay | Left::Unknown => OutgoingStatus::Unknown,
        };
        if let Some((_, _, seen)) = &sent
            && self.seen == Seen::Unknown
        {
            self.seen = seen.clone();
        }
        self.add(unsent.text, Vec::new(), None);
        if let Some(entry) = self.entries.last_mut() {
            entry.shown.status = status;
            entry.shown.lost_files = unsent.files;
            entry.sent_at = Some(unsent.since);
            entry.is_restored = true;
            entry.in_line = unsent.is_in_line.then_some(InLine {
                since: unsent.since,
                counterpart: unsent.counterpart,
                last_said: unsent.last_said,
                to_group: unsent.to_group,
            });
            if let Some((message, pairing, seen)) = sent {
                entry.message = Some(message);
                entry.may_have_arrived = true;
                entry.went_out = Some(WentOut { pairing, seen });
            }
            let quote = unsent.quote.as_deref().and_then(Quote::of);
            entry.quoted = quote.zip(unsent.said);
        }
        self.was_cut_off |= unsent.left == Left::UnderWay;
    }

    pub fn all_restored(&mut self) {
        if std::mem::take(&mut self.was_cut_off) {
            self.give_up_waiting(NotSent::EarlierNotSent, |_| true);
        }
    }

    pub fn say_once_uploaded(&mut self) {
        if let Some((files, to)) = self.tray.take_if_all_uploaded() {
            self.say_to(to, files);
        }
    }

    fn say_to(&mut self, to: Counterpart, files: Vec<Kept>) {
        let before = self.entries.len();
        self.say(files);
        self.is_meant_for(to, before);
    }

    fn is_meant_for(&mut self, to: Counterpart, from: usize) {
        let changes_ahead = self.changes_to_come;
        for entry in &mut self.entries[from..] {
            entry.meant_for = Some(to);
            entry.changes_ahead = changes_ahead;
        }
    }

    fn say(&mut self, files: Vec<Kept>) {
        let text = self.draft.trim();
        if text.is_empty() && files.is_empty() {
            return;
        }
        let said: Arc<str> = text.into();
        let quoted = self.quote.take().map(|quote| (quote, said.clone()));
        let text = match &quoted {
            Some((quote, said)) => quote.before(said).into(),
            None => said,
        };
        self.add(text, files, None);
        if let Some(entry) = self.entries.last_mut() {
            entry.quoted = quoted;
        }
        self.draft = Arc::default();
        if self.stopping != Stopping::Asking {
            self.stopping = Stopping::Ready;
        }
    }

    pub fn put_in(&mut self, text: Arc<str>, message: OutgoingMessage) {
        self.add(text, Vec::new(), Some(message));
    }

    pub fn put_in_for(&mut self, to: Counterpart, text: Arc<str>) -> OutgoingId {
        let before = self.entries.len();
        let id = self.add(text, Vec::new(), None);
        self.is_meant_for(to, before);
        id
    }

    fn add(
        &mut self,
        text: Arc<str>,
        files: Vec<Kept>,
        message: Option<OutgoingMessage>,
    ) -> OutgoingId {
        self.last_id += 1;
        self.refused = None;
        let id = OutgoingId(self.last_id);
        self.entries.push(Entry {
            shown: Outgoing {
                id,
                text,
                files: files.iter().map(Kept::shown).collect(),
                lost_files: Vec::new(),
                can_send_again: true,
                status: OutgoingStatus::Sending,
            },
            in_line: None,
            quoted: None,
            message,
            went_out: None,
            sent_at: None,
            files,
            meant_for: None,
            changes_ahead: 0,
            changes_conversation: false,
            is_written: false,
            may_have_arrived: false,
            was_left: false,
            is_restored: false,
        });
        id
    }

    pub fn status(&self, id: OutgoingId) -> Option<OutgoingStatus> {
        let mut entries = self.entries.iter();
        let entry = entries.find(|entry| entry.shown.id == id)?;
        Some(entry.shown.status)
    }

    pub fn send_again(&mut self, id: OutgoingId, in_line: Option<InLine>, to: Counterpart) {
        let may = |entry: &Entry| entry.has_failed() && entry.can_send_again();
        if let Some(mut entry) = self.take(id, may) {
            entry.shown.status = OutgoingStatus::Sending;
            entry.in_line = entry.in_line.and(in_line);
            self.entries.push(entry);
            self.is_meant_for(to, self.entries.len() - 1);
        }
    }

    pub fn edit(&mut self, id: OutgoingId) {
        if self.tray.is_sending() {
            return;
        }
        let is_not_sent = |entry: &Entry| {
            matches!(
                entry.shown.status,
                OutgoingStatus::NotSent(_) | OutgoingStatus::CannotTell
            )
        };
        if let Some(entry) = self.take(id, is_not_sent) {
            let text = match entry.quoted {
                Some((quote, said)) if self.quote.is_none() => {
                    self.quote = Some(quote);
                    said
                }
                _ => entry.shown.text,
            };
            self.draft = if self.draft.trim().is_empty() {
                text
            } else {
                format!("{text}\n{}", self.draft).into()
            };
            self.tray.put_back(entry.files);
        }
    }

    pub fn dismiss(&mut self, id: OutgoingId) {
        self.take(id, |entry| entry.has_failed() || entry.is_queued());
    }

    pub fn has_room_in_line(&mut self) {
        self.cannot_queue
            .take_if(|why| *why == CannotQueue::LineIsFull);
    }

    fn take(&mut self, id: OutgoingId, may: impl Fn(&Entry) -> bool) -> Option<Entry> {
        let is_it = |entry: &Entry| entry.shown.id == id && may(entry);
        let place = self.entries.iter().position(is_it)?;
        Some(self.entries.remove(place))
    }

    pub fn may_stop(&self) -> bool {
        self.stopping != Stopping::Asking && !self.forcing.is_under_way()
    }

    pub fn stops(&mut self, chat: relay::Chat, background: Option<RunningElsewhere>) {
        self.ran_before = background;
        self.is_working = chat.status == relay::ChatStatus::Working;
        self.stopping = Stopping::Asking;
        self.forcing.forget();
        self.aimed_at = Some(chat);
    }

    pub fn stopped(&mut self, result: Result<StopReport, Cause>) -> Option<u64> {
        if matches!(&result, Ok(report) if report.outcome == StopOutcome::NotStopped) {
            self.did_not_stop();
            return None;
        }
        self.stopping = Stopping::Told(result.into());
        (self.stopping == Stopping::Told(StopTold::Requested)).then(|| self.wait())
    }

    pub fn stopped_elsewhere(&mut self, result: Result<OtherStopReport, Cause>) -> Option<u64> {
        self.stopping = Stopping::Told(StopTold::elsewhere(result, self.ran_before));
        (self.stopping == Stopping::Told(StopTold::Requested)).then(|| self.wait())
    }

    fn did_not_stop(&mut self) {
        if self.is_elsewhere {
            self.stopping = Stopping::Told(StopTold::NotStopped);
            return;
        }
        self.stopping = Stopping::Ready;
        if let Some(chat) = self.aimed_at.take() {
            self.forcing.offer(chat);
        }
    }

    fn wait(&mut self) -> u64 {
        self.last_wait += 1;
        self.last_wait
    }

    pub fn waited(&mut self, wait: u64, is_connected: bool) -> Option<u64> {
        if wait != self.last_wait {
            return None;
        }
        self.forcing.waited(wait, is_connected);
        if self.stopping != Stopping::Told(StopTold::Requested) {
            return None;
        }
        if is_connected && self.is_working {
            self.did_not_stop();
        }
        (!is_connected).then(|| self.wait())
    }

    pub fn works(&mut self, is_working: bool) {
        let was_working = std::mem::replace(&mut self.is_working, is_working);
        if is_working && !was_working {
            self.forcing.works_again();
            if self.stopping != Stopping::Asking {
                self.stopping = Stopping::Ready;
            }
        }
    }

    pub fn force_quit(&mut self, now: &relay::Chat) -> Option<relay::Chat> {
        self.forcing.ask(now)
    }

    pub fn forced(&mut self, result: Result<ForceStopOutcome, Cause>) -> Option<u64> {
        let wait = self.wait();
        self.forcing.answered(result, wait).then_some(wait)
    }

    pub fn dismiss_force_quit(&mut self) {
        self.forcing.dismiss();
    }

    pub fn follow(&mut self, now: &Now<'_>) {
        if self.forcing.follow(now) {
            self.stopping = Stopping::Told(StopTold::Stopped { still_running: 0 });
        }
    }

    pub fn start_next(
        &mut self,
        now_with: Counterpart,
        is_same_pairing: impl Fn(Option<&PairingMark>) -> bool,
        turn: impl Fn(InLine) -> Turn,
        changes_conversation: impl Fn(&str) -> bool,
        compose: impl FnOnce(&str, &[Attachment]) -> Result<OutgoingMessage, Cause>,
    ) -> Option<(OutgoingId, OutgoingMessage)> {
        if self.under_way.is_some() {
            return None;
        }
        let next = self.next_in_line(turn)?;
        let id = next.shown.id;
        let went_out = next.went_out.as_ref();
        let is_forgotten = next.may_have_arrived
            && !is_same_pairing(went_out.and_then(|sent| sent.pairing.as_ref()));
        let is_unsure = next.may_have_arrived;
        let message = match &next.message {
            Some(_) if is_forgotten => Err(Cause::MessageExpired),
            _ if next.meant_for.is_some_and(|to| to.is_another(now_with)) => {
                Err(Cause::Refused(Refusal::ChatChanged))
            }
            Some(message) => Ok(message.clone()),
            None => {
                let files = next.files.iter().filter_map(Kept::uploaded);
                compose(&next.shown.text, &files.cloned().collect::<Vec<_>>())
            }
        };
        if let Ok(message) = &message {
            next.message = Some(message.clone());
        }
        match message {
            Ok(message) => {
                self.under_way = Some(id);
                self.goes_out(id, changes_conversation);
                Some((id, message))
            }
            Err(cause) if is_unsure && !is_forgotten => {
                next.shown.status = OutgoingStatus::NotSent(cause.into());
                self.give_up_waiting(NotSent::EarlierNotSent, |_| true);
                None
            }
            Err(cause) => {
                self.under_way = Some(id);
                self.finished(id, Err(cause));
                None
            }
        }
    }

    fn goes_out(&mut self, id: OutgoingId, changes_conversation: impl Fn(&str) -> bool) {
        let entry = self.entries.iter_mut().find(|entry| entry.shown.id == id);
        let Some(entry) = entry else {
            return;
        };
        entry.changes_conversation = changes_conversation(&entry.shown.text);
        if entry.changes_conversation {
            self.changes_to_come += 1;
            for behind in &mut self.entries {
                if behind.shown.id != id && behind.shown.status == OutgoingStatus::Sending {
                    behind.changes_ahead += 1;
                }
            }
        }
    }

    fn next_in_line(&mut self, turn: impl Fn(InLine) -> Turn) -> Option<&mut Entry> {
        let mut next = None;
        for entry in &mut self.entries {
            let in_line = match (entry.shown.status, entry.in_line) {
                (OutgoingStatus::Sending, _) => {
                    next = Some(entry.shown.id);
                    break;
                }
                (OutgoingStatus::Queued, Some(in_line)) => in_line,
                _ => continue,
            };
            if !self.line_moves {
                return None;
            }
            match turn(in_line) {
                Turn::Waits => break,
                Turn::Goes => {
                    entry.shown.status = OutgoingStatus::Sending;
                    next = Some(entry.shown.id);
                    break;
                }
                Turn::Ends(why) => entry.ends(why),
            }
        }
        let next = next?;
        self.entries.iter_mut().find(|entry| entry.shown.id == next)
    }

    pub fn finished(&mut self, id: OutgoingId, result: Result<Delivery, Cause>) {
        if self.under_way != Some(id) {
            return;
        }
        self.under_way = None;
        let entry = self.entries.iter_mut().find(|entry| entry.shown.id == id);
        let Some(entry) = entry else {
            return;
        };
        match result {
            Ok(_) => {
                entry.shown.status = OutgoingStatus::Delivered;
                entry.was_left = !self.is_open;
                if !entry.changes_conversation {
                    self.changes_to_come = 0;
                }
                return self.put_away();
            }
            Err(Cause::OutcomeUnknown) => {
                entry.shown.status = OutgoingStatus::Unknown;
                entry.may_have_arrived = true;
            }
            Err(Cause::MessageExpired) => {
                entry.shown.status = OutgoingStatus::CannotTell;
                entry.forget_message(NotSent::Unknown);
                entry.is_written = false;
            }
            Err(Cause::Line(_)) if entry.in_line.is_some() => {
                entry.shown.status = OutgoingStatus::Queued;
                entry.forget_message(NotSent::Offline);
                entry.meant_for = None;
                self.line_moves(false);
                return;
            }
            Err(cause) => return self.not_sent(id, cause.into()),
        }
        self.give_up_waiting(NotSent::EarlierNotSent, |_| true);
    }

    pub fn not_sent(&mut self, id: OutgoingId, why: NotSent) {
        if self.under_way == Some(id) {
            self.under_way = None;
        }
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.shown.id == id) {
            entry.forget_message(why);
            entry.ends(why);
            entry.is_written &= entry.may_have_arrived;
        }
        self.give_up_waiting(NotSent::EarlierNotSent, |_| true);
    }

    fn give_up_waiting(&mut self, why: NotSent, gives_up: impl Fn(&Entry) -> bool) {
        self.began = None;
        self.changes_to_come = 0;
        let waits =
            |entry: &Entry| entry.shown.status == OutgoingStatus::Sending || entry.is_queued();
        for entry in &mut self.entries {
            if waits(entry) && gives_up(entry) {
                entry.ends(why);
            }
        }
        if self.is_elsewhere {
            self.take_back();
        }
    }

    fn take_back(&mut self) {
        let entries = std::mem::take(&mut self.entries);
        let (back, kept): (Vec<_>, _) = entries.into_iter().partition(|entry| {
            entry.in_line.is_none()
                && !entry.may_have_arrived
                && matches!(entry.shown.status, OutgoingStatus::NotSent(_))
        });
        self.entries = kept;
        let Some(OutgoingStatus::NotSent(why)) = back.first().map(|entry| entry.shown.status)
        else {
            return;
        };
        self.refused = Some(why);
        let texts = back.iter().map(|entry| &*entry.shown.text);
        let texts = texts.chain([&*self.draft]).filter(|text| !text.is_empty());
        self.draft = texts.collect::<Vec<_>>().join("\n\n").into();
    }

    pub fn refuse(&mut self, why: NotSent) {
        self.refused = Some(why);
    }

    pub fn give_up(&mut self) {
        if let Some(id) = self.under_way {
            self.finished(id, Err(Cause::OutcomeUnknown));
        }
        self.line_moves(false);
        self.give_up_waiting(NotSent::Offline, |entry| !entry.is_queued());
        self.tray.give_up(UploadTrouble::Disconnected);
        if self.stopping == Stopping::Asking {
            self.stopping = Stopping::Told(StopTold::Unknown);
        }
        self.forcing.give_up();
    }

    pub fn open(&mut self) {
        self.is_open = true;
    }

    pub fn leave(&mut self) {
        self.is_open = false;
        for entry in &mut self.entries {
            entry.was_left |= entry.shown.status == OutgoingStatus::Delivered;
        }
    }

    pub fn moved_to(&mut self, id: &ConversationId) {
        if let Seen::Until { conversation, .. } = &mut self.seen {
            *conversation = Session::of(id);
        }
    }

    pub fn nothing_said_yet(&mut self) {
        self.seen = Seen::Nothing;
    }

    pub fn read(&mut self, conversation: &ConversationId, messages: &[Arc<Prepared>]) {
        match self.seen.new_ones(conversation, messages) {
            Some(new) => {
                let mine = new.filter(|message| message.is_from_user).count();
                for _ in 0..mine {
                    self.claim();
                }
                self.put_away();
                self.entries.retain(|entry| !entry.was_left);
            }
            None => {
                let kept = |entry: &Entry| entry.shown.status != OutgoingStatus::Delivered;
                self.entries.retain(kept);
            }
        }
        self.seen = match messages.last() {
            Some(last) => Seen::Until {
                conversation: Session::of(conversation),
                message: last.id.clone(),
                at: messages.iter().rev().find_map(|message| message.at),
            },
            None => Seen::Nothing,
        };
    }

    fn claim(&mut self) {
        use OutgoingStatus::{Delivered, Unknown};
        let under_way = self.under_way;
        let is_expected = |entry: &Entry| {
            !entry.is_written
                && (entry.shown.status == Delivered || Some(entry.shown.id) == under_way)
        };
        let is_possible = |entry: &Entry| !entry.is_written && entry.shown.status == Unknown;
        let place = self.entries.iter().position(is_expected);
        if let Some(place) = place.or_else(|| self.entries.iter().position(is_possible)) {
            self.entries[place].is_written = true;
        }
    }

    fn put_away(&mut self) {
        self.entries
            .retain(|entry| !entry.is_written || entry.shown.status != OutgoingStatus::Delivered);
    }

    pub fn composer(
        &self,
        blocked: Option<Blocked>,
        cannot_force: Option<Blocked>,
        tab_is_open: bool,
    ) -> Composer {
        let shown = self.entries.iter().filter(|entry| !entry.was_left);
        Composer {
            draft: self.draft.clone(),
            quote: self.quote.clone(),
            outgoing: shown.map(Entry::shown).collect(),
            refused: self.refused,
            blocked,
            cannot_queue: match blocked {
                Some(Blocked::Offline) => self.cannot_queue,
                _ => None,
            },
            stopping: self.stopping,
            stopping_may_end_more: self.is_elsewhere && RunningElsewhere::may_run(self.ran_before),
            force_quit: self.forcing.shown(cannot_force, tab_is_open),
            attaching: self.tray.shown(),
            ..Composer::default()
        }
    }
}

fn is_same(one: &Weak<Connection>, other: &Arc<Connection>) -> bool {
    std::ptr::eq(one.as_ptr(), Arc::as_ptr(other))
}

impl Entry {
    fn shown(&self) -> Outgoing {
        Outgoing {
            can_send_again: self.can_send_again(),
            ..self.shown.clone()
        }
    }

    fn can_send_again(&self) -> bool {
        self.message.is_some() || self.shown.lost_files.is_empty()
    }

    fn is_queued(&self) -> bool {
        self.shown.status == OutgoingStatus::Queued
    }

    fn ends(&mut self, why: NotSent) {
        self.shown.status = match self.may_have_arrived {
            true => OutgoingStatus::Unknown,
            false => OutgoingStatus::NotSent(why),
        };
    }

    fn forget_message(&mut self, why: NotSent) {
        if !self.may_have_arrived || why != NotSent::Offline {
            self.message = None;
            self.went_out = None;
            self.may_have_arrived = false;
        }
    }

    fn sees(&mut self, now: Counterpart) {
        let Some(meant_for) = &mut self.meant_for else {
            return;
        };
        if meant_for.is_another(now) {
            if self.changes_ahead > 0 {
                self.changes_ahead -= 1;
                meant_for.changes_to(now);
            }
        } else {
            if meant_for.session.is_none() && now.session.is_some() {
                self.changes_ahead = self.changes_ahead.saturating_sub(1);
            }
            meant_for.follow(now);
        }
    }

    fn wait_in_line(&mut self, in_line: InLine) {
        self.in_line = Some(in_line);
        self.meant_for = None;
        self.shown.status = OutgoingStatus::Queued;
    }

    fn unsent(&self) -> Option<Unsent> {
        let sent = self.message.as_ref().zip(self.went_out.as_ref());
        let went_out = sent.is_some() || self.shown.status == OutgoingStatus::CannotTell;
        if self.in_line.is_none() && !went_out && !self.is_restored {
            return None;
        }
        let in_line = self.in_line.unwrap_or(InLine {
            since: self.sent_at.unwrap_or_default(),
            counterpart: Counterpart::default(),
            last_said: None,
            to_group: false,
        });
        let left = match self.shown.status {
            OutgoingStatus::Queued => Left::InLine,
            OutgoingStatus::Sending if sent.is_none() => Left::NotSent(NotSent::EarlierNotSent),
            OutgoingStatus::Sending => Left::UnderWay,
            OutgoingStatus::Unknown | OutgoingStatus::CannotTell => Left::Unknown,
            OutgoingStatus::NotSent(why) => Left::NotSent(why),
            OutgoingStatus::Delivered => return None,
        };
        let quoted = self.quoted.as_ref();
        Some(Unsent {
            text: self.shown.text.clone(),
            quote: quoted.map(|(quote, _)| quote.text().into()),
            said: quoted.map(|(_, said)| said.clone()),
            since: in_line.since,
            counterpart: in_line.counterpart,
            last_said: in_line.last_said,
            to_group: in_line.to_group,
            left,
            is_in_line: self.in_line.is_some(),
            files: match self.files.as_slice() {
                [] => self.shown.lost_files.clone(),
                files => files.iter().map(Kept::name).collect(),
            },
            sent: sent.map(|(message, went_out)| Sent {
                message: message.to_saved_string(),
                pairing: went_out.pairing.clone(),
                seen: went_out.seen.clone(),
            }),
        })
    }

    fn has_failed(&self) -> bool {
        matches!(
            self.shown.status,
            OutgoingStatus::NotSent(_) | OutgoingStatus::Unknown | OutgoingStatus::CannotTell
        )
    }
}

impl Seen {
    fn new_ones<'a>(
        &self,
        now: &ConversationId,
        messages: &'a [Arc<Prepared>],
    ) -> Option<impl Iterator<Item = &'a Arc<Prepared>> + use<'a>> {
        let (known, after) = match self {
            Self::Unknown => return None,
            Self::Nothing => (0, None),
            Self::Until { conversation, .. } if *conversation != Session::of(now) => return None,
            Self::Until { message, at, .. } => {
                match messages.iter().rposition(|known| known.id == *message) {
                    Some(place) => (place + 1, None),
                    None => (0, Some(at.unwrap_or(Timestamp::MAX))),
                }
            }
        };
        let is_after = move |message: &&Arc<Prepared>| {
            after.is_none_or(|after| message.at.is_some_and(|at| at > after))
        };
        Some(messages[known..].iter().filter(is_after))
    }
}
