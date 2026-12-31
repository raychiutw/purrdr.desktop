use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use purrdr_relay_client::{self as relay, Connection, ConversationId};

use crate::recheck::{FileNow, FileThen, recheck};
use crate::{
    Blocked, ChangeKind, ChatKey, Diff, DiffRow, HostId, Language, LineKind, NotSent, OpenDiff,
    OutgoingId, OutgoingStatus, ShownLine, Text, Typed,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CommentId(pub(crate) u64);

#[derive(Clone, PartialEq, Eq)]
pub struct Comment {
    pub id: CommentId,
    pub path: String,
    pub line: ShownLine,
    pub text: Arc<str>,
    pub issue: Option<LineIssue>,
    pub needs_decision: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub enum LineIssue {
    Changed { now: Option<String> },
    FileGone,
    Unreadable,
}

#[derive(Clone, PartialEq, Eq)]
pub struct EditingComment {
    pub id: Option<CommentId>,
    pub path: String,
    pub line: ShownLine,
    pub text: Arc<str>,
    pub at: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewBlocked {
    Chat(Blocked),
    ConversationChanged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewTold {
    Sending,
    NotSent(NotSent),
    Unsure,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Review {
    pub comments: Vec<Comment>,
    pub here: Vec<(CommentId, Option<usize>)>,
    pub editing: Option<EditingComment>,
    pub blocked: Option<ReviewBlocked>,
    pub is_listed: bool,
    pub is_checking: bool,
    pub undecided: usize,
    pub told: Option<ReviewTold>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewAct {
    StartAt(usize),
    Edit(CommentId),
    Write(Typed),
    Save,
    Cancel,
    Delete(CommentId),
    List,
    Close,
    Send,
    SendAsIs,
}

impl From<CommentId> for u64 {
    fn from(id: CommentId) -> Self {
        id.0
    }
}

impl fmt::Debug for Comment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Comment({:?}, {:?})", self.id, self.issue)
    }
}

impl fmt::Debug for LineIssue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Changed { .. } => "Changed",
            Self::FileGone => "FileGone",
            Self::Unreadable => "Unreadable",
        })
    }
}

impl fmt::Debug for EditingComment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "EditingComment({:?}, {:?})", self.id, self.at)
    }
}

impl fmt::Debug for Review {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Review")
            .field("comments", &self.comments)
            .field("editing", &self.editing)
            .field("blocked", &self.blocked)
            .field("undecided", &self.undecided)
            .field("told", &self.told)
            .finish_non_exhaustive()
    }
}

impl Review {
    pub fn files(&self) -> usize {
        let mut paths: Vec<_> = self.comments.iter().map(|it| &*it.path).collect();
        paths.sort_unstable();
        paths.dedup();
        paths.len()
    }

    pub fn count_in(&self, path: &str) -> usize {
        let comments = self.comments.iter();
        comments.filter(|comment| comment.path == path).count()
    }

    pub fn may_write(&self) -> bool {
        !matches!(self.blocked, Some(ReviewBlocked::Chat(Blocked::ReadOnly)))
            && !self.is_being_sent()
    }

    pub fn may_list(&self) -> bool {
        let has_any = !self.comments.is_empty() || self.editing.is_some();
        has_any && !self.is_being_sent()
    }

    fn is_being_sent(&self) -> bool {
        self.told == Some(ReviewTold::Sending)
    }

    pub fn may_send(&self) -> bool {
        self.may_write() && self.blocked.is_none() && !self.is_checking && !self.comments.is_empty()
    }
}

pub(crate) struct ToCheckReview {
    pub chat: ChatKey,
    pub known: relay::Chat,
    turn: u64,
    as_is: bool,
    paths: Vec<String>,
}

pub(crate) struct ReviewChecked {
    pub chat: ChatKey,
    turn: u64,
    as_is: bool,
    files: HashMap<String, FileNow>,
}

impl ToCheckReview {
    pub async fn run(self, connection: &Connection) -> ReviewChecked {
        let mut files = HashMap::new();
        for path in self.paths {
            let read = connection.diff(&self.known, &path).await;
            files.insert(path, read.into());
        }
        ReviewChecked {
            chat: self.chat,
            turn: self.turn,
            as_is: self.as_is,
            files,
        }
    }
}

struct Kept {
    id: CommentId,
    path: String,
    line: ShownLine,
    text: Arc<str>,
    file: FileThen,
    issue: Option<LineIssue>,
    found: Option<FileNow>,
    is_decided: bool,
}

struct Editing {
    id: Option<CommentId>,
    path: String,
    line: ShownLine,
    before: Arc<str>,
    text: Arc<str>,
    file: FileThen,
}

struct Sent {
    outgoing: OutgoingId,
    comments: Vec<(CommentId, Arc<str>)>,
    status: OutgoingStatus,
}

#[derive(Default)]
pub(crate) struct DraftReview {
    conversation: Option<ConversationId>,
    comments: Vec<Kept>,
    editing: Option<Editing>,
    order: Vec<String>,
    is_listed: bool,
    is_checking: bool,
    turn: u64,
    sent: Option<Sent>,
    last_id: u64,
}

#[derive(Default)]
pub(crate) struct Reviews(HashMap<ChatKey, DraftReview>);

impl Kept {
    fn needs_decision(&self) -> bool {
        self.issue.is_some() && !self.is_decided
    }

    fn is_out_of_place(&self) -> bool {
        matches!(
            self.issue,
            Some(LineIssue::Changed { .. } | LineIssue::FileGone)
        )
    }

    fn met(&mut self, now: &FileNow) {
        match recheck(&self.line, &self.file, now) {
            Ok((line, rows)) => {
                self.line = line;
                self.file.rows = rows;
                self.issue = None;
                self.found = None;
                self.is_decided = false;
            }
            Err(LineIssue::Unreadable) if self.is_out_of_place() => {}
            Err(issue) => {
                self.is_decided &= self.found.as_ref() == Some(now);
                self.issue = Some(issue);
                self.found = Some(now.clone());
            }
        }
    }

    fn told(&self, language: Language) -> String {
        let place = match self.line.number() {
            Some(line) if self.issue.is_some() => Text::OriginallyLine
                .in_language(language)
                .replace("{line}", &line.to_string())
                .replace("{path}", &self.path),
            Some(line) => format!("{}:{line}", self.path),
            None => self.path.clone(),
        };
        let mark = match self.line.kind {
            LineKind::Same => ' ',
            LineKind::Added => '+',
            LineKind::Deleted => '-',
        };
        format!("{place}\n> {mark}{}\n{}", self.line.text, self.text)
    }
}

impl DraftReview {
    pub fn start_at(&mut self, open: &OpenDiff, row: usize) {
        let Diff::Rows(rows) = &open.diff else {
            return;
        };
        let Some(DiffRow::Line(line)) = rows.get(row) else {
            return;
        };
        self.save();
        let mut comments = self.comments.iter();
        let is_here = |kept: &&Kept| {
            kept.path == open.file.path && kept.line == *line && !kept.is_out_of_place()
        };
        if let Some(id) = comments.find(is_here).map(|kept| kept.id) {
            return self.edit(id);
        }
        self.is_checking = false;
        self.editing = Some(Editing {
            id: None,
            path: open.file.path.clone(),
            line: line.clone(),
            before: Arc::default(),
            text: Arc::default(),
            file: FileThen {
                was_deleted: open.file.kind == ChangeKind::Deleted,
                rows: rows.clone(),
            },
        });
    }

    pub fn edit(&mut self, id: CommentId) {
        if self.editing.as_ref().and_then(|editing| editing.id) == Some(id) {
            return;
        }
        self.save();
        self.is_checking = false;
        if let Some(kept) = self.comments.iter().find(|kept| kept.id == id) {
            self.editing = Some(Editing {
                id: Some(id),
                path: kept.path.clone(),
                line: kept.line.clone(),
                before: kept.text.clone(),
                text: kept.text.clone(),
                file: kept.file.clone(),
            });
        }
    }

    pub fn write(&mut self, text: String) {
        if let Some(editing) = &mut self.editing {
            editing.text = text.into();
        }
    }

    pub fn save(&mut self) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        self.is_checking = false;
        let text: Arc<str> = editing.text.trim().into();
        let mut comments = self.comments.iter();
        let place = comments.position(|kept| Some(kept.id) == editing.id);
        match place {
            Some(place) if text.is_empty() => {
                self.comments.remove(place);
            }
            Some(place) if self.comments[place].text == text => {}
            Some(place) => {
                let kept = &mut self.comments[place];
                kept.text = text;
                kept.is_decided = kept.issue.is_some() && kept.issue != Some(LineIssue::Unreadable);
            }
            None if text.is_empty() || text == editing.before => {}
            None => {
                self.last_id += 1;
                self.comments.push(Kept {
                    id: CommentId(self.last_id),
                    path: editing.path,
                    line: editing.line,
                    text,
                    file: editing.file,
                    issue: None,
                    found: None,
                    is_decided: false,
                });
            }
        }
    }

    pub fn cancel(&mut self) {
        self.editing = None;
    }

    pub fn delete(&mut self, id: CommentId) {
        self.is_checking = false;
        self.comments.retain(|kept| kept.id != id);
        if self.editing.as_ref().and_then(|editing| editing.id) == Some(id) {
            self.editing = None;
        }
    }

    pub fn list(&mut self) {
        self.save();
        self.is_listed = !self.is_being_sent();
    }

    pub fn close(&mut self) {
        self.save();
        self.is_listed = false;
        self.is_checking = false;
    }

    pub fn check(
        &mut self,
        chat: &ChatKey,
        known: &relay::Chat,
        as_is: bool,
    ) -> Option<ToCheckReview> {
        self.save();
        if self.is_checking || self.comments.is_empty() || self.is_being_sent() {
            return None;
        }
        self.is_checking = true;
        self.turn += 1;
        let mut paths: Vec<_> = self.comments.iter().map(|kept| kept.path.clone()).collect();
        paths.sort_unstable();
        paths.dedup();
        Some(ToCheckReview {
            chat: chat.clone(),
            known: known.clone(),
            turn: self.turn,
            as_is,
            paths,
        })
    }

    fn checked(&mut self, checked: &ReviewChecked) -> bool {
        if !self.is_checking || self.turn != checked.turn {
            return false;
        }
        self.is_checking = false;
        for kept in &mut self.comments {
            kept.is_decided = match &kept.issue {
                Some(LineIssue::Unreadable) => checked.as_is,
                Some(_) => checked.as_is || kept.is_decided,
                None => false,
            };
            if let Some(now) = checked.files.get(&kept.path) {
                kept.met(now);
            }
        }
        self.undecided() == 0
    }

    pub fn undecided(&self) -> usize {
        let comments = self.comments.iter();
        comments.filter(|kept| kept.needs_decision()).count()
    }

    fn is_being_sent(&self) -> bool {
        let status = self.sent.as_ref().map(|sent| sent.status);
        matches!(
            status,
            Some(OutgoingStatus::Queued | OutgoingStatus::Sending)
        )
    }

    pub fn message(&self, language: Language) -> Option<String> {
        if self.is_checking || self.comments.is_empty() || self.is_being_sent() {
            return None;
        }
        let comments = self.in_order().into_iter();
        let told: Vec<_> = comments.map(|kept| kept.told(language)).collect();
        Some(told.join("\n\n"))
    }

    pub fn earlier(&self) -> Option<OutgoingId> {
        self.sent.as_ref().map(|sent| sent.outgoing)
    }

    pub fn is_sent_as(&mut self, outgoing: OutgoingId) {
        let comments = self.comments.iter();
        self.sent = Some(Sent {
            outgoing,
            comments: comments.map(|kept| (kept.id, kept.text.clone())).collect(),
            status: OutgoingStatus::Sending,
        });
        self.is_listed = false;
    }

    fn in_order(&self) -> Vec<&Kept> {
        let mut comments: Vec<_> = self.comments.iter().collect();
        comments.sort_by_key(|kept| {
            let file = self.order.iter().position(|path| *path == kept.path);
            let is_it = |row: &DiffRow| matches!(row, DiffRow::Line(line) if *line == kept.line);
            let row = kept.file.rows.iter().position(is_it);
            (file.unwrap_or(usize::MAX), &kept.path, row)
        });
        comments
    }

    pub fn follow(
        &mut self,
        conversation: Option<&ConversationId>,
        is_connected: bool,
        status: impl FnOnce(OutgoingId) -> Option<OutgoingStatus>,
    ) {
        if let Some(sent) = &mut self.sent {
            match status(sent.outgoing) {
                Some(status) if status != OutgoingStatus::Delivered => sent.status = status,
                _ => {
                    let arrived = std::mem::take(&mut sent.comments);
                    self.sent = None;
                    self.comments
                        .retain(|kept| !arrived.contains(&(kept.id, kept.text.clone())));
                }
            }
        }
        if self.comments.is_empty() {
            self.is_listed = false;
            self.is_checking = false;
        }
        if self.comments.is_empty() && self.editing.is_none() {
            self.conversation = None;
        } else if self.conversation.is_none() {
            self.conversation = conversation.cloned();
        }
        self.is_checking &= is_connected;
    }

    fn is_for_another(&self, conversation: Option<&ConversationId>) -> bool {
        self.conversation
            .as_ref()
            .zip(conversation)
            .is_some_and(|(mine, now)| mine != now)
    }

    pub fn blocked(
        &self,
        chat: Option<Blocked>,
        conversation: Option<&ConversationId>,
    ) -> Option<ReviewBlocked> {
        let is_for_another = self.is_for_another(conversation);
        let changed = is_for_another.then_some(ReviewBlocked::ConversationChanged);
        chat.map(ReviewBlocked::Chat).or(changed)
    }

    pub fn shown(&self, blocked: Option<ReviewBlocked>, open: Option<&OpenDiff>) -> Review {
        let row = |path: &str, line: &ShownLine| {
            let rows = open.filter(|open| open.file.path == path)?.diff.rows();
            let is_it = |row: &DiffRow| matches!(row, DiffRow::Line(shown) if shown == line);
            rows.iter().position(is_it)
        };
        let comments = self.in_order();
        let here = comments.iter().copied();
        let here = here.filter(|kept| open.is_some_and(|open| open.file.path == kept.path));
        let here = here.map(|kept| {
            let row = row(&kept.path, &kept.line);
            (kept.id, row.filter(|_| !kept.is_out_of_place()))
        });
        Review {
            here: here.collect(),
            comments: comments
                .iter()
                .map(|kept| Comment {
                    id: kept.id,
                    path: kept.path.clone(),
                    line: kept.line.clone(),
                    text: kept.text.clone(),
                    issue: kept.issue.clone(),
                    needs_decision: kept.needs_decision(),
                })
                .collect(),
            editing: self.editing.as_ref().map(|editing| EditingComment {
                id: editing.id,
                path: editing.path.clone(),
                line: editing.line.clone(),
                text: editing.text.clone(),
                at: row(&editing.path, &editing.line),
            }),
            blocked,
            is_listed: self.is_listed,
            is_checking: self.is_checking,
            undecided: self.undecided(),
            told: self.sent.as_ref().and_then(|sent| match sent.status {
                OutgoingStatus::Queued | OutgoingStatus::Sending => Some(ReviewTold::Sending),
                OutgoingStatus::NotSent(why) => Some(ReviewTold::NotSent(why)),
                OutgoingStatus::Unknown | OutgoingStatus::CannotTell => Some(ReviewTold::Unsure),
                OutgoingStatus::Delivered => None,
            }),
        }
    }
}

impl Reviews {
    pub fn of(&mut self, chat: &ChatKey) -> &mut DraftReview {
        self.0.entry(chat.clone()).or_default()
    }

    pub fn known(&self, chat: &ChatKey) -> Option<&DraftReview> {
        self.0.get(chat)
    }

    pub fn each(&mut self) -> impl Iterator<Item = (&ChatKey, &mut DraftReview)> {
        self.0.iter_mut()
    }

    pub fn forget(&mut self, host: &HostId) {
        self.0.retain(|chat, _| chat.host() != host);
    }

    pub fn files_are(&mut self, chat: &ChatKey, paths: impl Iterator<Item = String>) {
        if let Some(draft) = self.0.get_mut(chat) {
            draft.order = paths.collect();
        }
    }

    pub fn checked(&mut self, checked: &ReviewChecked) -> bool {
        let draft = self.0.get_mut(&checked.chat);
        draft.is_some_and(|draft| draft.checked(checked))
    }

    pub fn taken_back(&mut self, chat: &ChatKey, outgoing: OutgoingId) {
        if let Some(draft) = self.0.get_mut(chat) {
            draft.sent.take_if(|sent| sent.outgoing == outgoing);
        }
    }
}
