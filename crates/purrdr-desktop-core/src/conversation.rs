use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use purrdr_relay_client::{ConversationChange, ConversationId, Todos};
use serde::{Deserialize, Serialize};

use crate::away::{TimeAway, last_words};
use crate::cause::{Cause, Refusal};
use crate::clean::one_line;
use crate::conversation_search::{ConversationSearch, Hit};
use crate::hosts::Reload;
use crate::message::{Asked, Item, Prepared, StepResult};
use crate::offline::NoOfflineCopy;
use crate::offline_files::{About, Copy, Session};
use crate::{
    AgentLetter, AgentLetters, HostCommand, HostPicture, NotReloaded, Reloading, Row, RowContent,
    RowId, Steps, Todo, ToolStep, ViewAct,
};

pub(crate) const MOST_PAGES_LOOKED_IN: usize = 20;
const PAUSE: SignedDuration = SignedDuration::from_mins(15);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConversationPhase {
    #[default]
    Loading,
    NothingYet,
    Unreadable,
    HostTooOld,
    NotOffered,
    Open,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub row: RowId,
    pub offset: f32,
}

#[derive(Clone, Default, PartialEq)]
pub struct Conversation {
    pub phase: ConversationPhase,
    pub rows: Arc<Vec<Arc<Row>>>,
    pub loading_older: bool,
    pub is_behind: bool,
    pub not_reloaded: Option<NotReloaded>,
    pub place: Option<Place>,
    pub(crate) suggestion: Option<Arc<str>>,
    pub todos: Vec<Todo>,
    has_older: bool,
    id: Option<ConversationId>,
    messages: Arc<Vec<Arc<Prepared>>>,
    unfolded: HashSet<RowId>,
    pages: usize,
    time_away: Option<TimeAway>,
    reload: Option<Reload>,
    read_at: Option<Timestamp>,
    finding: Option<ConversationSearch>,
    pub no_offline_copy: Option<NoOfflineCopy>,
    is_offline: bool,
    copied_from: Option<Option<Session>>,
    copied: usize,
    asked_for_latest: bool,
    caught_up: Option<u64>,
}

pub(crate) enum Change {
    Replaced(Vec<Arc<Prepared>>, bool),
    Newer(Vec<Arc<Prepared>>),
    Older(Vec<Arc<Prepared>>, bool),
}

impl From<ConversationChange> for Change {
    fn from(change: ConversationChange) -> Self {
        let prepared = |messages: Vec<_>| {
            let messages = messages.into_iter();
            messages
                .map(|message| Arc::new(Prepared::new(message)))
                .collect()
        };
        match change {
            ConversationChange::Replaced {
                messages,
                has_older,
            } => Self::Replaced(prepared(messages), has_older),
            ConversationChange::Newer(messages) => Self::Newer(prepared(messages)),
            ConversationChange::Older {
                messages,
                has_older,
            } => Self::Older(prepared(messages), has_older),
        }
    }
}

impl Conversation {
    pub(crate) fn of(id: Option<ConversationId>, place: Option<Place>) -> Self {
        let phase = match id {
            Some(_) => ConversationPhase::Loading,
            None => ConversationPhase::NothingYet,
        };
        Self {
            phase,
            id,
            place,
            ..Self::default()
        }
    }

    pub(crate) fn not_open(why: ConversationPhase, place: Option<Place>) -> Self {
        Self {
            phase: why,
            place,
            ..Self::default()
        }
    }

    pub(crate) fn moved_to(self, id: ConversationId) -> Self {
        Self {
            id: Some(id),
            is_behind: !self.is_offline,
            loading_older: false,
            asked_for_latest: true,
            copied_from: None,
            reload: None,
            ..self
        }
    }

    pub(crate) fn id(&self) -> Option<&ConversationId> {
        self.id.as_ref()
    }

    pub(crate) fn messages(&self) -> &[Arc<Prepared>] {
        &self.messages
    }

    pub(crate) fn runs_on_host_since(&self) -> Option<Option<Timestamp>> {
        let row = self.rows.last()?;
        let RowContent::HostCommand(HostCommand { output: None, .. }) = &row.content else {
            return None;
        };
        let id = row.id.message();
        let message = self.messages.iter().find(|message| message.id == id)?;
        Some(message.at)
    }

    pub fn position(&self, id: &RowId) -> Option<usize> {
        self.rows.iter().position(|row| match &row.content {
            RowContent::Steps(steps) => steps.all.iter().any(|step| step.is(id)),
            RowContent::AgentLetters(letters) => letters.all.iter().any(|letter| letter.id == *id),
            _ => row.id == *id,
        })
    }

    pub(crate) fn step(&self, id: &RowId) -> Option<&ToolStep> {
        match &self.rows[self.position(id)?].content {
            RowContent::Steps(steps) => steps.all.iter().find(|step| step.is(id)),
            _ => None,
        }
    }

    pub fn message(&self, row: &RowId) -> Option<&str> {
        let id = row.message();
        let message = self.messages.iter().find(|message| message.id == id)?;
        Some(&message.said)
    }

    pub fn starts_message(&self, row: usize) -> bool {
        let is_said = |row: &Row| {
            use RowContent::{OutsidePicture, User};
            row.content.is_said() || matches!(row.content, User(_) | OutsidePicture(_))
        };
        let message = self.rows[row].id.message();
        let earlier = self.rows[..row].iter().rev();
        is_said(&self.rows[row])
            && !earlier
                .take_while(|row| row.id.message() == message)
                .any(|row| is_said(row))
    }

    pub fn pictures_beside(&self, row: &RowId) -> Vec<&HostPicture> {
        let message = row.message();
        let rows = self.rows.iter();
        let rows = rows.filter(|row| row.id.message() == message);
        let pictures = rows.flat_map(|row| match &row.content {
            RowContent::Pictures(pictures) => pictures.as_slice(),
            RowContent::User(said) => &said.pictures,
            _ => &[],
        });
        pictures.collect()
    }

    pub fn finding(&self) -> Option<&ConversationSearch> {
        self.finding.as_ref()
    }

    pub(crate) fn find(&mut self, act: ViewAct) -> bool {
        if act == ViewAct::Find {
            self.finding.get_or_insert_default();
        }
        let Some(finding) = &mut self.finding else {
            return false;
        };
        let before = (finding.current().cloned(), finding.steps());
        match act {
            ViewAct::FindText(text) => finding.look_for(text),
            ViewAct::FindNext => finding.step(true),
            ViewAct::FindPrevious => finding.step(false),
            ViewAct::StopFinding => finding.stop(true),
            ViewAct::GoOnFinding => finding.stop(false),
            ViewAct::LeaveFinding => self.finding = None,
            _ => {}
        }
        self.lay_out_once();
        self.show_moved_hit(&before);
        self.finds_further_back()
    }

    fn finds_further_back(&mut self) -> bool {
        self.finding
            .as_ref()
            .is_some_and(ConversationSearch::wants_older)
            && self.wants_older()
    }

    fn show_hit(&mut self) -> bool {
        let Some(hit) = self
            .finding
            .as_ref()
            .and_then(ConversationSearch::current)
            .cloned()
        else {
            return false;
        };
        let mut is_changed = false;
        if self.position(&hit.row).is_none()
            && let Some(time_away) = &mut self.time_away
        {
            is_changed = std::mem::take(&mut time_away.is_folded);
        }
        let is_folded = self.rows.iter().any(|row| match &row.content {
            RowContent::Steps(steps) => {
                !steps.unfolded && steps.all.iter().any(|step| step.is(&hit.row))
            }
            RowContent::AgentLetters(letters) => {
                !letters.unfolded && letters.all.iter().any(|letter| letter.id == hit.row)
            }
            _ => false,
        });
        if is_folded {
            self.unfolded.insert(hit.row);
        }
        is_changed || is_folded
    }

    pub(crate) fn toggle_steps(&mut self, id: &RowId) {
        let Some(row) = self.position(id) else {
            return;
        };
        let (ids, unfolded): (Vec<_>, _) = match &self.rows[row].content {
            RowContent::Steps(steps) => {
                let ids = steps.all.iter().map(|step| step.asked.id.clone());
                (ids.collect(), steps.unfolded)
            }
            RowContent::AgentLetters(letters) => {
                let ids = letters.all.iter().map(|letter| letter.id.clone());
                (ids.collect(), letters.unfolded)
            }
            _ => return,
        };
        if unfolded {
            self.unfolded.retain(|id| !ids.contains(id));
        } else {
            self.unfolded.extend(ids.into_iter().next());
        }
        self.lay_out();
    }

    pub(crate) fn was_away(&mut self, from: Timestamp, until: Timestamp) -> bool {
        let Some(time_away) = TimeAway::new(from, until) else {
            return false;
        };
        self.time_away = Some(time_away);
        self.lay_out();
        self.looks_further_back()
    }

    pub(crate) fn toggle_away(&mut self) {
        if let Some(time_away) = &mut self.time_away {
            time_away.is_folded = !time_away.is_folded;
            self.lay_out();
        }
    }

    pub(crate) fn leave_at(&mut self, place: Option<Place>) {
        self.place = place.map(|place| {
            let mut rows = self.rows.iter().skip_while(|row| row.id != place.row);
            let is_away = |row: &&Arc<Row>| matches!(row.content, RowContent::Away(_));
            let next = rows.next().filter(is_away).and_then(|_| rows.next());
            next.map_or(place, |next| Place {
                row: next.id.clone(),
                offset: 0.,
            })
        });
    }

    pub(crate) fn take_time_away(&mut self) -> Option<TimeAway> {
        self.time_away.take()
    }

    pub(crate) fn with_time_away(self, time_away: Option<TimeAway>) -> Self {
        Self { time_away, ..self }
    }

    fn looks_further_back(&mut self) -> bool {
        let time_away = self.time_away.as_ref();
        !self.messages.is_empty()
            && time_away.is_some_and(|time_away| time_away.wants_older(&self.messages))
            && self.wants_older()
    }

    pub fn can_load_older(&self) -> bool {
        self.has_older && !self.loading_older && !self.is_offline
    }

    pub fn is_offline(&self) -> bool {
        self.is_offline
    }

    pub fn lacks_earlier(&self) -> bool {
        self.is_offline && self.has_older && !self.rows.is_empty()
    }

    pub fn read_at(&self) -> Option<Timestamp> {
        self.read_at
    }

    pub fn has_caught_up(&self) -> bool {
        self.caught_up.is_some()
    }

    pub(crate) fn has_nothing_from(&self, is_listed: bool, is_answering: bool) -> bool {
        match self.phase {
            ConversationPhase::Open => false,
            ConversationPhase::Loading => self.messages.is_empty() || !is_answering,
            ConversationPhase::NothingYet => !is_listed,
            _ => true,
        }
    }

    pub(crate) fn goes_offline(&mut self) {
        self.is_offline |= self.phase == ConversationPhase::Open && !self.rows.is_empty();
        self.asked_for_latest = false;
        self.loading_older &= !self.is_offline;
        self.caught_up = None;
    }

    pub(crate) fn was_closed(&mut self) {
        self.is_offline = false;
    }

    pub(crate) fn asks_for_latest(&mut self) -> bool {
        let asks = self.is_offline && self.id.is_some() && !self.asked_for_latest;
        self.asked_for_latest |= asks;
        asks
    }

    pub(crate) fn show_copy(&mut self, copy: &Copy) {
        let is_being_read = self.phase == ConversationPhase::Loading && self.id.is_some();
        self.asked_for_latest = is_being_read && self.messages.is_empty();
        self.phase = ConversationPhase::Open;
        self.messages = Arc::new(copy.messages.clone());
        self.has_older = copy.about.has_older;
        self.loading_older = false;
        self.read_at = copy.about.read_at;
        self.copied_from = Some(copy.about.session);
        self.copied = copy.messages.len();
        self.no_offline_copy = None;
        self.is_offline = true;
        self.lay_out();
        let place = self.place.take();
        self.place = place.filter(|place| self.position(&place.row).is_some());
    }

    pub(crate) fn takes(&self, change: &Change) -> bool {
        let is_only_a_copy = self.copied > 0 && self.copied == self.messages.len();
        !is_only_a_copy || matches!(change, Change::Replaced(..))
    }

    pub(crate) fn is_copy(&self) -> bool {
        self.copied_from.is_some()
    }

    pub(crate) fn continues_as(&mut self, id: &ConversationId) -> bool {
        let is_same = self.copied_from == Some(Some(Session::of(id)));
        if is_same {
            self.asked_for_latest |= self.id.as_ref() != Some(id);
            self.id = Some(id.clone());
            self.copied_from = None;
        }
        is_same
    }

    pub(crate) fn told_caught_up(&mut self, ticket: u64) {
        self.caught_up.take_if(|told| *told == ticket);
    }

    pub(crate) fn catches_up(&mut self, ticket: u64) {
        self.caught_up = Some(ticket);
    }

    pub(crate) fn to_keep(&self, mut about: About) -> Option<(About, Arc<Vec<Arc<Prepared>>>)> {
        let is_from_host = self.phase == ConversationPhase::Open && self.copied_from.is_none();
        (is_from_host && !self.messages.is_empty()).then(|| {
            about.read_at = self.read_at;
            about.has_older = self.has_older;
            (about, self.messages.clone())
        })
    }

    pub(crate) fn wants_older(&mut self) -> bool {
        let wants = self.can_load_older();
        self.loading_older |= wants;
        wants
    }

    pub fn reloading(&self) -> Option<Reloading> {
        self.reload.map(Reload::shown)
    }

    pub(crate) fn begin_reload(&mut self, number: u64) -> bool {
        let begins = self.id.is_some() && self.reload.is_none();
        if begins {
            self.reload = Some(Reload::new(number));
        }
        begins
    }

    pub(crate) fn reload_takes_long(&mut self, number: u64) {
        if let Some(reload) = &mut self.reload {
            reload.takes_long(number);
        }
    }

    pub(crate) fn stop_reload(&mut self) {
        self.reload = None;
    }

    pub(crate) fn lists(&mut self, todos: Todos) {
        let listed = match todos {
            Todos::Listed(todos) => todos,
            Todos::NotProvided | Todos::NoneYet => Vec::new(),
        };
        let cleaned = listed.into_iter().map(|mut todo| {
            todo.text = one_line(&todo.text);
            todo
        });
        self.todos = cleaned.filter(|todo| !todo.text.is_empty()).collect();
    }

    pub(crate) fn was_read(&mut self, at: Option<Timestamp>) {
        self.read_at = at.or(self.read_at);
    }

    pub(crate) fn failed(&mut self, cause: Cause) {
        let was_reloading = self.reload.take().is_some();
        if was_reloading && self.phase == ConversationPhase::Open {
            self.not_reloaded = Some(NotReloaded {
                read_at: self.read_at,
            });
            return;
        }
        if !self.messages.is_empty() {
            self.is_behind = true;
            return;
        }
        self.phase = match cause {
            Cause::HostTooOld => ConversationPhase::HostTooOld,
            Cause::Refused(Refusal::NoConversation) => ConversationPhase::NothingYet,
            Cause::Line(_)
            | Cause::DifferentHost
            | Cause::HostBusy
            | Cause::Herdr(_)
            | Cause::Refused(
                Refusal::ReadOnly
                | Refusal::ChatChanged
                | Refusal::NeedsAnswer
                | Refusal::InvalidAnswer
                | Refusal::NotOffered
                | Refusal::NotNow
                | Refusal::SourceUnavailable,
            )
            | Cause::NotPaired(_)
            | Cause::OutcomeUnknown
            | Cause::Unknown => ConversationPhase::Unreadable,
        };
    }

    pub(crate) fn change(&mut self, change: Change) -> bool {
        self.is_behind = false;
        self.is_offline = false;
        self.copied_from = None;
        self.no_offline_copy = None;
        self.not_reloaded = None;
        if matches!(change, Change::Replaced(..)) {
            self.reload = None;
        }
        self.pages += 1;
        let asks = !matches!(change, Change::Newer(_));
        let was_copied = self.copied > 0;
        let messages = Arc::make_mut(&mut self.messages);
        let known: HashMap<_, _> = messages
            .iter()
            .map(|message| &message.id)
            .zip(0..)
            .collect();
        match change {
            Change::Replaced(new, has_older) => {
                let kept = new.first().and_then(|first| known.get(&first.id).copied());
                if was_copied || kept.is_none_or(|kept| kept == 0) {
                    self.has_older = has_older;
                }
                messages.truncate(kept.unwrap_or(0));
                if was_copied {
                    if !has_older {
                        messages.clear();
                    }
                    self.copied = messages.len();
                    if kept.is_none() && self.place.is_some() {
                        self.phase = ConversationPhase::Loading;
                    }
                }
                self.loading_older = self.copied > 0;
                messages.extend(new);
            }
            Change::Newer(new) => {
                let places: Vec<_> = new.iter().map(|new| known.get(&new.id).copied()).collect();
                for (new, place) in new.into_iter().zip(places) {
                    match place {
                        Some(place) => messages[place] = new,
                        None => messages.push(new),
                    }
                }
            }
            Change::Older(mut older, has_older) => {
                let copied = self.copied;
                let place = |older: &Arc<Prepared>| known.get(&older.id).copied();
                older.retain(|older| place(older).is_none_or(|place| place < copied));
                self.copied = match older.first() {
                    _ if !has_older => 0,
                    Some(first) => place(first).unwrap_or(0),
                    None => copied,
                };
                self.has_older = has_older;
                self.loading_older = has_older && (older.is_empty() || self.copied > 0);
                if let Some(time_away) = &mut self.time_away {
                    time_away.pages += 1;
                }
                messages.splice(self.copied..copied, older);
            }
        }
        self.lay_out();
        self.show_when_found();
        if was_copied && self.copied == 0 && self.phase == ConversationPhase::Open {
            let place = self.place.take();
            self.place = place.filter(|place| self.position(&place.row).is_some());
        }
        let asks = asks && self.loading_older;
        let looks = self.looks_further_back();
        self.finds_further_back() || looks || asks
    }

    fn show_when_found(&mut self) {
        if self.phase == ConversationPhase::Open {
            return;
        }
        let is_missing = |place: &Place| self.position(&place.row).is_none();
        if self.place.as_ref().is_some_and(is_missing) {
            if self.has_older && self.pages < MOST_PAGES_LOOKED_IN {
                self.loading_older = true;
                return;
            }
            self.place = None;
        }
        self.phase = ConversationPhase::Open;
    }

    fn lay_out(&mut self) {
        let before = self.looked_at();
        self.lay_out_once();
        self.show_moved_hit(&before);
    }

    pub fn looked_at(&self) -> (Option<Hit>, usize) {
        let finding = self.finding.as_ref();
        finding.map_or((None, 0), |finding| {
            (finding.current().cloned(), finding.steps())
        })
    }

    fn show_moved_hit(&mut self, before: &(Option<Hit>, usize)) {
        if self.looked_at() != *before {
            while self.show_hit() {
                self.lay_out_once();
            }
        }
    }

    fn lay_out_once(&mut self) {
        let mut layout = Layout::new(&self.unfolded, quiet_turns(&self.messages));
        let time_away = self.time_away.as_ref();
        let told = time_away.and_then(|time_away| time_away.told(&self.messages, self.has_older));
        let mut last_heard = (!self.has_older).then_some(Timestamp::MIN);
        for (nth, message) in self.messages.iter().enumerate() {
            if let Some(told) = told.as_ref().filter(|told| told.first == nth) {
                layout.row(Arc::new(Row {
                    id: RowId::away(&message.id),
                    content: RowContent::Away(told.away),
                }));
                layout.folds_from = layout.rows.len();
            }
            let is_reply = told.as_ref().is_some_and(|told| told.reply == nth);
            let words = is_reply.then(|| last_words(&message.items));
            let adds = |item: &Item| matches!(item, Item::Row(_) | Item::Step(_) | Item::Letter(_));
            if let Some(at) = message.at {
                let paused = last_heard.is_some_and(|last| at.duration_since(last) >= PAUSE);
                if paused && message.items.iter().any(adds) {
                    layout.row(Arc::new(Row {
                        id: RowId::time(&message.id),
                        content: RowContent::Time(at),
                    }));
                }
                last_heard = Some(at);
            }
            for (item, nth) in message.items.iter().zip(0..) {
                if words == Some(nth) {
                    layout.end_group();
                    layout.folds_to = layout.rows.len();
                }
                layout.add(item);
            }
        }
        layout.end_group();
        let folds = told.is_some_and(|told| told.away.is_folded());
        let folded = layout.folds_from..layout.folds_to.max(layout.folds_from);
        let mut rows = layout.rows;
        if let Some(finding) = &mut self.finding {
            let reached = self.messages.iter().find_map(|message| message.at);
            finding.look_through(&rows, self.has_older, reached);
        }
        if folds {
            rows.drain(folded);
        }
        self.rows = Arc::new(rows);
    }
}

fn quiet_turns(messages: &[Arc<Prepared>]) -> HashSet<&RowId> {
    let mut shown = HashSet::new();
    let (mut quiet, mut has_worked) = (Vec::new(), false);
    for item in messages.iter().flat_map(|message| &message.items) {
        if item.starts_turn() {
            shown.extend(quiet.drain(..).filter(|_| !has_worked));
            has_worked = false;
        }
        has_worked |= item.is_work();
        if let Item::Quiet(id) = item {
            quiet.push(id);
        }
    }
    shown.extend(quiet.into_iter().filter(|_| !has_worked));
    shown
}

struct Layout<'a> {
    unfolded: &'a HashSet<RowId>,
    rows: Vec<Arc<Row>>,
    group: Vec<ToolStep>,
    letters: Vec<Arc<AgentLetter>>,
    quiet: HashSet<&'a RowId>,
    calls: HashMap<&'a str, (usize, usize)>,
    folds_from: usize,
    folds_to: usize,
}

impl<'a> Layout<'a> {
    fn new(unfolded: &'a HashSet<RowId>, quiet: HashSet<&'a RowId>) -> Self {
        Self {
            unfolded,
            rows: Vec::new(),
            group: Vec::new(),
            letters: Vec::new(),
            quiet,
            calls: HashMap::new(),
            folds_from: 0,
            folds_to: 0,
        }
    }

    fn add(&mut self, item: &'a Item) {
        match item {
            Item::Row(row) => self.row(row.clone()),
            Item::Letter(letter) => {
                let last = self.letters.last();
                if last.is_none_or(|last| last.is_sent != letter.is_sent) {
                    self.end_group();
                }
                self.letters.push(letter.clone());
            }
            Item::Quiet(id) if self.quiet.contains(id) => self.row(Arc::new(Row {
                id: id.clone(),
                content: RowContent::Quiet,
            })),
            Item::Quiet(_) => {}
            Item::Step(step) => {
                self.end_letters();
                if let Some(call) = &step.asked.call {
                    let place = (self.rows.len(), self.group.len());
                    self.calls.insert(call, place);
                }
                self.group.push(step.clone());
            }
            Item::Result(call, result) => {
                let place = self.calls.get(call.as_str()).copied();
                self.finish(place, result);
            }
            Item::CommandOutput(result) => {
                if !self.finish_command(result) {
                    self.finish(None, result);
                }
            }
        }
    }

    fn row(&mut self, row: Arc<Row>) {
        self.end_group();
        self.rows.push(row);
    }

    fn finish_command(&mut self, result: &Arc<StepResult>) -> bool {
        let is_beside =
            |row: &&mut Arc<Row>| !matches!(row.content, RowContent::Time(_) | RowContent::Away(_));
        let mut rows = self.rows.iter_mut().rev();
        let Some(row) = rows
            .find(is_beside)
            .filter(|_| self.group.is_empty() && self.letters.is_empty())
        else {
            return false;
        };
        let RowContent::HostCommand(ran) = &row.content else {
            return false;
        };
        if ran.output.is_some() {
            return false;
        }
        let command = ran.command.clone();
        *row = Arc::new(Row {
            id: row.id.clone(),
            content: RowContent::HostCommand(HostCommand {
                command,
                output: Some(result.clone()),
            }),
        });
        true
    }

    fn finish(&mut self, place: Option<(usize, usize)>, result: &Arc<StepResult>) {
        let step = place.and_then(|(row, step)| {
            if row == self.rows.len() {
                return self.group.get_mut(step);
            }
            match &mut Arc::get_mut(&mut self.rows[row])?.content {
                RowContent::Steps(steps) => steps.all.get_mut(step),
                _ => None,
            }
        });
        match step {
            Some(step) => step.result = Some(result.clone()),
            None => {
                self.end_letters();
                self.group.push(ToolStep {
                    asked: Arc::new(Asked::of(result)),
                    result: Some(result.clone()),
                });
            }
        }
    }

    fn end_letters(&mut self) {
        let all = std::mem::take(&mut self.letters);
        let Some(first) = all.first() else {
            return;
        };
        self.rows.push(Arc::new(Row {
            id: first.id.clone(),
            content: RowContent::AgentLetters(AgentLetters {
                unfolded: all.iter().any(|letter| self.unfolded.contains(&letter.id)),
                all,
            }),
        }));
    }

    fn end_group(&mut self) {
        self.end_letters();
        let all = std::mem::take(&mut self.group);
        let Some(first) = all.first() else {
            return;
        };
        let is_unfolded = |step: &ToolStep| self.unfolded.contains(&step.asked.id);
        self.rows.push(Arc::new(Row {
            id: first.asked.id.clone(),
            content: RowContent::Steps(Steps {
                unfolded: all.iter().any(is_unfolded),
                all,
            }),
        }));
    }
}

impl fmt::Debug for Conversation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Conversation")
            .field("phase", &self.phase)
            .field("rows", &self.rows.len())
            .field("loading_older", &self.loading_older)
            .field("is_behind", &self.is_behind)
            .field("not_reloaded", &self.not_reloaded)
            .finish_non_exhaustive()
    }
}
