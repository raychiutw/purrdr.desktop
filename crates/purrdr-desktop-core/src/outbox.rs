use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use jiff::Timestamp;
use purrdr_relay_client::{
    self as relay, Attachment, ConversationId, Delivery, ForceStopOutcome, OutgoingMessage,
    StopOutcome, StopReport,
};

use crate::attachments::{Attached, Attaching, Kept, Tray, UploadTrouble};
use crate::cause::{Cause, Refusal};
use crate::force_quit::{ForceQuit, Forcing, Now};
use crate::message::Prepared;
use crate::slash_menu::SlashMenu;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutgoingId(u64);

impl From<OutgoingId> for u64 {
    fn from(id: OutgoingId) -> Self {
        id.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutgoingStatus {
    Sending,
    Delivered,
    NotSent(NotSent),
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSent {
    EarlierNotSent,
    Offline,
    ReadOnly,
    ChatChanged,
    NeedsAnswer,
    HostBusy,
    HostTooOld,
    HerdrTrouble,
    Unknown,
}

impl From<Cause> for NotSent {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::Line(_) => Self::Offline,
            Cause::Refused(Refusal::ReadOnly) => Self::ReadOnly,
            Cause::Refused(Refusal::ChatChanged) => Self::ChatChanged,
            Cause::Refused(Refusal::NeedsAnswer) => Self::NeedsAnswer,
            Cause::HostBusy => Self::HostBusy,
            Cause::HostTooOld => Self::HostTooOld,
            Cause::Herdr(_) => Self::HerdrTrouble,
            Cause::DifferentHost
            | Cause::Refused(Refusal::InvalidAnswer | Refusal::NoConversation)
            | Cause::NotPaired(_)
            | Cause::OutcomeUnknown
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
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub id: OutgoingId,
    pub text: Arc<str>,
    pub files: Vec<Attached>,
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
                Refusal::NeedsAnswer | Refusal::InvalidAnswer | Refusal::NoConversation,
            )
            | Cause::NotPaired(_)
            | Cause::Unknown => Self::NotStopped,
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Composer {
    pub draft: Arc<str>,
    pub outgoing: Vec<Outgoing>,
    pub blocked: Option<Blocked>,
    pub stopping: Stopping,
    pub force_quit: Option<ForceQuit>,
    pub caret: Option<usize>,
    pub slash_menu: Option<SlashMenu>,
    pub commands: Vec<Range<usize>>,
    pub argument_hint: Option<String>,
    pub runs_on_host: bool,
    pub attaching: Attaching,
}

impl Composer {
    pub fn can_attach(&self) -> bool {
        let attaching = &self.attaching;
        self.blocked.is_none() && !attaching.needs_newer_host && !attaching.is_uploading
    }
}

impl fmt::Debug for Composer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Composer")
            .field("outgoing", &self.outgoing)
            .field("blocked", &self.blocked)
            .field("stopping", &self.stopping)
            .field("force_quit", &self.force_quit)
            .finish_non_exhaustive()
    }
}

struct Entry {
    shown: Outgoing,
    message: Option<OutgoingMessage>,
    files: Vec<Kept>,
    is_written: bool,
    was_left: bool,
}

#[derive(Default)]
enum Seen {
    #[default]
    Unknown,
    Nothing,
    Until {
        conversation: ConversationId,
        message: String,
        at: Option<Timestamp>,
    },
}

#[derive(Default)]
pub(crate) struct Outbox {
    draft: Arc<str>,
    tray: Tray,
    entries: Vec<Entry>,
    seen: Seen,
    under_way: Option<OutgoingId>,
    is_open: bool,
    is_working: bool,
    stopping: Stopping,
    aimed_at: Option<relay::Chat>,
    forcing: Forcing,
    last_wait: u64,
    last_id: u64,
}

impl Outbox {
    pub fn draft(&self) -> &Arc<str> {
        &self.draft
    }

    pub fn write(&mut self, text: impl Into<Arc<str>>) {
        self.draft = text.into();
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

    pub fn tray(&self) -> &Tray {
        &self.tray
    }

    pub fn tray_mut(&mut self) -> &mut Tray {
        &mut self.tray
    }

    pub fn send(&mut self) {
        if !self.tray.can_send() {
            return;
        }
        if self.tray.is_empty() {
            self.say(Vec::new());
        } else {
            self.tray.begin();
        }
    }

    pub fn say_once_uploaded(&mut self) {
        if let Some(files) = self.tray.take_if_all_uploaded() {
            self.say(files);
        }
    }

    fn say(&mut self, files: Vec<Kept>) {
        let text = self.draft.trim();
        if text.is_empty() && files.is_empty() {
            return;
        }
        self.add(text.into(), files, None);
        self.draft = Arc::default();
        if self.stopping != Stopping::Asking {
            self.stopping = Stopping::Ready;
        }
    }

    pub fn put_in(&mut self, text: Arc<str>, message: Option<OutgoingMessage>) {
        self.add(text, Vec::new(), message);
    }

    fn add(&mut self, text: Arc<str>, files: Vec<Kept>, message: Option<OutgoingMessage>) {
        self.last_id += 1;
        self.entries.push(Entry {
            shown: Outgoing {
                id: OutgoingId(self.last_id),
                text,
                files: files.iter().map(Kept::shown).collect(),
                status: OutgoingStatus::Sending,
            },
            message,
            files,
            is_written: false,
            was_left: false,
        });
    }

    pub fn send_again(&mut self, id: OutgoingId) {
        if let Some(mut entry) = self.take(id, Entry::has_failed) {
            entry.shown.status = OutgoingStatus::Sending;
            self.entries.push(entry);
        }
    }

    pub fn edit(&mut self, id: OutgoingId) {
        if self.tray.is_sending() {
            return;
        }
        let is_not_sent = |entry: &Entry| matches!(entry.shown.status, OutgoingStatus::NotSent(_));
        if let Some(entry) = self.take(id, is_not_sent) {
            self.draft = if self.draft.trim().is_empty() {
                entry.shown.text
            } else {
                format!("{}\n{}", entry.shown.text, self.draft).into()
            };
            self.tray.put_back(entry.files);
        }
    }

    pub fn dismiss(&mut self, id: OutgoingId) {
        self.take(id, Entry::has_failed);
    }

    fn take(&mut self, id: OutgoingId, may: impl Fn(&Entry) -> bool) -> Option<Entry> {
        let is_it = |entry: &Entry| entry.shown.id == id && may(entry);
        let place = self.entries.iter().position(is_it)?;
        Some(self.entries.remove(place))
    }

    pub fn may_stop(&self) -> bool {
        self.stopping != Stopping::Asking && !self.forcing.is_under_way()
    }

    pub fn stops(&mut self, chat: relay::Chat) {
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

    fn did_not_stop(&mut self) {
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
        compose: impl FnOnce(&str, &[Attachment]) -> Result<OutgoingMessage, Cause>,
    ) -> Option<(OutgoingId, OutgoingMessage)> {
        if self.under_way.is_some() {
            return None;
        }
        let is_waiting = |entry: &&mut Entry| entry.shown.status == OutgoingStatus::Sending;
        let next = self.entries.iter_mut().find(is_waiting)?;
        let id = next.shown.id;
        let message = match &next.message {
            Some(message) => Ok(message.clone()),
            None => {
                let files = next.files.iter().filter_map(Kept::uploaded);
                compose(&next.shown.text, &files.cloned().collect::<Vec<_>>())
            }
        };
        self.under_way = Some(id);
        match message {
            Ok(message) => {
                next.message = Some(message.clone());
                Some((id, message))
            }
            Err(cause) => {
                self.finished(id, Err(cause));
                None
            }
        }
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
                return self.put_away();
            }
            Err(Cause::OutcomeUnknown) => entry.shown.status = OutgoingStatus::Unknown,
            Err(cause) => return self.not_sent(id, cause.into()),
        }
        self.give_up_waiting(NotSent::EarlierNotSent);
    }

    pub fn not_sent(&mut self, id: OutgoingId, why: NotSent) {
        if self.under_way == Some(id) {
            self.under_way = None;
        }
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.shown.id == id) {
            entry.shown.status = OutgoingStatus::NotSent(why);
            entry.message = None;
            entry.is_written = false;
        }
        self.give_up_waiting(NotSent::EarlierNotSent);
    }

    fn give_up_waiting(&mut self, why: NotSent) {
        for entry in &mut self.entries {
            if entry.shown.status == OutgoingStatus::Sending {
                entry.shown.status = OutgoingStatus::NotSent(why);
            }
        }
    }

    pub fn give_up(&mut self) {
        if let Some(id) = self.under_way {
            self.finished(id, Err(Cause::OutcomeUnknown));
        }
        self.give_up_waiting(NotSent::Offline);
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
                conversation: conversation.clone(),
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
            outgoing: shown.map(|entry| entry.shown.clone()).collect(),
            blocked,
            stopping: self.stopping,
            force_quit: self.forcing.shown(cannot_force, tab_is_open),
            attaching: self.tray.shown(),
            ..Composer::default()
        }
    }
}

impl Entry {
    fn has_failed(&self) -> bool {
        matches!(
            self.shown.status,
            OutgoingStatus::NotSent(_) | OutgoingStatus::Unknown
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
            Self::Until { conversation, .. } if conversation != now => return None,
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
