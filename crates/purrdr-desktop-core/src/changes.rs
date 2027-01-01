use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use purrdr_relay_client::{
    self as relay, Connection, DiffContent as Content, DiffLine, Error, FileChange, FileDiff,
};

use crate::cause::Cause;
use crate::clean::clean;
use crate::{ChatKey, ChatStatus, HostId, Step};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Untracked,
    Modified,
    Deleted,
    Renamed { from: String },
    Unrecognized,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineCount {
    pub added: usize,
    pub deleted: usize,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: String,
    pub kind: ChangeKind,
    pub lines: Option<LineCount>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangesTrouble {
    HostTooOld,
    NotGit,
    FolderUnknown,
    MovedFolder,
    ChatChanged,
    LineLost,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub branch: Option<String>,
    pub files: Vec<ChangedFile>,
    pub is_incomplete: bool,
    pub read_at: Option<Timestamp>,
    pub is_reading: bool,
    pub trouble: Option<ChangesTrouble>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Same,
    Added,
    Deleted,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ShownLine {
    pub kind: LineKind,
    pub before: Option<u32>,
    pub after: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffRow {
    Section {
        before: (u32, usize),
        after: (u32, usize),
    },
    Line(ShownLine),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Diff {
    Reading,
    Rows(Arc<[DiffRow]>),
    Unchanged,
    Binary,
    TooLarge {
        lines: Option<LineCount>,
        size: Option<u64>,
    },
    Withheld,
    Unreadable,
    Gone,
    Failed(ChangesTrouble),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenDiff {
    pub file: ChangedFile,
    pub diff: Diff,
    pub read_at: Option<Timestamp>,
    pub trouble: Option<ChangesTrouble>,
    pub has_changed_since: bool,
    pub at: Option<usize>,
    pub has_previous: bool,
    pub has_next: bool,
}

impl fmt::Debug for ChangedFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ChangedFile")
            .field("lines", &self.lines)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for ShownLine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ShownLine")
            .field("kind", &self.kind)
            .field("before", &self.before)
            .field("after", &self.after)
            .finish_non_exhaustive()
    }
}

impl ChangedFile {
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    pub fn folder(&self) -> Option<&str> {
        self.path.rsplit_once('/').map(|(folder, _)| folder)
    }

    pub fn old_name(&self) -> Option<&str> {
        let ChangeKind::Renamed { from } = &self.kind else {
            return None;
        };
        let (folder, name) = match from.rsplit_once('/') {
            Some((folder, name)) => (Some(folder), name),
            None => (None, from.as_str()),
        };
        (folder == self.folder()).then_some(name)
    }
}

impl ShownLine {
    pub fn number(&self) -> Option<u32> {
        self.after.or(self.before)
    }
}

impl From<FileChange> for ChangeKind {
    fn from(change: FileChange) -> Self {
        match change {
            FileChange::Added => Self::Added,
            FileChange::Untracked => Self::Untracked,
            FileChange::Modified => Self::Modified,
            FileChange::Deleted => Self::Deleted,
            FileChange::Renamed { from } => Self::Renamed { from },
            _ => Self::Unrecognized,
        }
    }
}

impl From<Error> for ChangesTrouble {
    fn from(error: Error) -> Self {
        match error {
            Error::NotGitProject => Self::NotGit,
            Error::FolderUnknown => Self::FolderUnknown,
            Error::FolderNotAllowed => Self::MovedFolder,
            Error::ChatChanged => Self::ChatChanged,
            error => match Cause::from(error) {
                Cause::HostTooOld => Self::HostTooOld,
                Cause::Line(_) => Self::LineLost,
                _ => Self::Failed,
            },
        }
    }
}

impl Diff {
    pub(crate) fn of(content: Content) -> Self {
        match content {
            Content::Hunks(hunks) if hunks.iter().all(|hunk| hunk.lines.is_empty()) => {
                Self::Unchanged
            }
            Content::Hunks(hunks) => Self::Rows(hunks.into_iter().flat_map(rows).collect()),
            Content::Binary => Self::Binary,
            Content::TooLarge { lines, size } => Self::TooLarge {
                lines: lines.map(|lines| LineCount {
                    added: usize::try_from(lines.added).unwrap_or(usize::MAX),
                    deleted: usize::try_from(lines.removed).unwrap_or(usize::MAX),
                }),
                size,
            },
            Content::Withheld => Self::Withheld,
            _ => Self::Unreadable,
        }
    }

    pub fn rows(&self) -> &[DiffRow] {
        match self {
            Self::Rows(rows) => rows,
            _ => &[],
        }
    }

    fn count(&self) -> Option<LineCount> {
        if let Self::TooLarge { lines, .. } = self {
            return *lines;
        }
        let counts = |kind| {
            let rows = self.rows().iter();
            rows.filter(|row| matches!(row, DiffRow::Line(line) if line.kind == kind))
                .count()
        };
        matches!(self, Self::Rows(_) | Self::Unchanged).then(|| LineCount {
            added: counts(LineKind::Added),
            deleted: counts(LineKind::Deleted),
        })
    }

    pub fn same_place(&self, was: &Self, row: usize) -> Option<usize> {
        let line = |row: &DiffRow| match row {
            DiffRow::Line(line) => Some(line.clone()),
            DiffRow::Section { .. } => None,
        };
        let was = was.rows().get(row..)?.iter().find_map(line)?;
        let here = self.rows().iter().enumerate();
        let here = here.filter_map(|(index, row)| match row {
            DiffRow::Line(line) if line.kind == was.kind && line.text == was.text => {
                Some((index, line.number()))
            }
            _ => None,
        });
        let moved = |number: Option<u32>| {
            let was = was.number().unwrap_or_default();
            number.unwrap_or_default().abs_diff(was)
        };
        here.min_by_key(|(_, number)| moved(*number))
            .map(|(index, _)| index)
    }

    fn change_starts(&self) -> Vec<usize> {
        let is_change =
            |row: &DiffRow| matches!(row, DiffRow::Line(line) if line.kind != LineKind::Same);
        let rows = self.rows();
        let starts = rows.iter().enumerate().filter(|(index, row)| {
            is_change(row) && !index.checked_sub(1).is_some_and(|it| is_change(&rows[it]))
        });
        starts.map(|(index, _)| index).collect()
    }
}

fn rows(hunk: relay::DiffHunk) -> Vec<DiffRow> {
    let lines: Vec<_> = hunk.lines.into_iter().map(ShownLine::of).collect();
    let side = |number: fn(&ShownLine) -> Option<u32>| {
        let mut numbers = lines.iter().filter_map(number);
        let first = numbers.next();
        (
            first.unwrap_or_default(),
            usize::from(first.is_some()) + numbers.count(),
        )
    };
    let section = DiffRow::Section {
        before: side(|line| line.before),
        after: side(|line| line.after),
    };
    let lines = lines.into_iter().map(DiffRow::Line);
    std::iter::once(section).chain(lines).collect()
}

impl ShownLine {
    fn of(line: DiffLine) -> Self {
        let (kind, before, after, text) = match line {
            DiffLine::Same {
                before,
                after,
                text,
            } => (LineKind::Same, Some(before), Some(after), text),
            DiffLine::Removed { before, text } => (LineKind::Deleted, Some(before), None, text),
            DiffLine::Added { after, text } => (LineKind::Added, None, Some(after), text),
        };
        let text = clean(text.strip_suffix('\r').unwrap_or(&text));
        Self {
            kind,
            before,
            after,
            text: text.replace('\n', " "),
        }
    }
}

pub(crate) struct ToReadChanges {
    known: relay::Chat,
    ticket: Ticket,
    what: What,
}

enum What {
    Everything,
    One(String),
}

#[derive(Clone, PartialEq, Eq)]
struct Ticket {
    chat: ChatKey,
    turn: u64,
}

pub(crate) struct ChangesRead {
    ticket: Ticket,
    news: News,
}

enum News {
    Everything(Result<relay::Changes, Error>, Option<relay::Diffs>),
    One(String, Result<Option<FileDiff>, Error>),
}

impl ToReadChanges {
    pub fn host(&self) -> &HostId {
        self.ticket.chat.host()
    }

    pub async fn run(self, connection: &Connection) -> ChangesRead {
        let known = &self.known;
        let news = match self.what {
            What::Everything => {
                let (changes, diffs) =
                    tokio::join!(connection.changes(known), connection.diffs(known));
                News::Everything(changes, diffs.ok())
            }
            What::One(path) => {
                let read = connection.diff(known, &path).await;
                News::One(path, read)
            }
        };
        ChangesRead {
            ticket: self.ticket,
            news,
        }
    }
}

struct FileRead {
    file: ChangedFile,
    diff: Diff,
    can_read_alone: bool,
}

struct Opened {
    file: ChangedFile,
    diff: Diff,
    read_at: Option<Timestamp>,
    has_changed_since: bool,
    at: Option<usize>,
    becomes_newest: bool,
    trouble: Option<ChangesTrouble>,
}

impl Opened {
    fn kept_at(&self, newest: &Diff) -> Option<usize> {
        let at = self.at?;
        if self.diff == *newest {
            return Some(at);
        }
        newest.same_place(&self.diff, at)
    }

    fn has_content(&self) -> bool {
        !matches!(self.diff, Diff::Reading | Diff::Failed(_))
    }
}

struct Seen {
    chat: ChatKey,
    turn: u64,
    was_busy: bool,
    was_connected: bool,
    is_shown: bool,
    is_due: bool,
    is_reading: bool,
    wants_newest: bool,
    branch: Option<String>,
    files: Vec<FileRead>,
    is_incomplete: bool,
    read_at: Option<Timestamp>,
    trouble: Option<ChangesTrouble>,
    opened: Option<Opened>,
    alone: Option<String>,
}

pub(crate) struct Following<'a> {
    pub chat: &'a ChatKey,
    pub known: Option<&'a relay::Chat>,
    pub status: ChatStatus,
    pub is_shown: bool,
    pub is_able: bool,
    pub is_connected: bool,
}

#[derive(Default)]
pub(crate) struct ChangesBook {
    seen: Option<Seen>,
    turn: u64,
}

impl Seen {
    fn new(chat: ChatKey, turn: u64) -> Self {
        Self {
            chat,
            turn,
            was_busy: false,
            was_connected: false,
            is_shown: false,
            is_due: false,
            is_reading: false,
            wants_newest: true,
            branch: None,
            files: Vec::new(),
            is_incomplete: false,
            read_at: None,
            trouble: None,
            opened: None,
            alone: None,
        }
    }

    fn place(&self) -> Option<usize> {
        let opened = self.opened.as_ref()?;
        let mut files = self.files.iter();
        files.position(|read| read.file.path == opened.file.path)
    }

    fn open(&mut self, index: usize) {
        let Some(read) = self.files.get(index) else {
            return;
        };
        self.alone = read.can_read_alone.then(|| read.file.path.clone());
        self.opened = Some(Opened {
            file: read.file.clone(),
            diff: if read.can_read_alone {
                Diff::Reading
            } else {
                read.diff.clone()
            },
            read_at: self.read_at,
            has_changed_since: false,
            at: read.diff.change_starts().first().copied(),
            becomes_newest: false,
            trouble: None,
        });
    }

    fn reads_newest_alone(&mut self, place: Option<usize>) -> bool {
        let Some(read) = place.map(|index| &self.files[index]) else {
            return false;
        };
        if !read.can_read_alone {
            return false;
        }
        self.alone = Some(read.file.path.clone());
        if let Some(opened) = &mut self.opened {
            opened.file = ChangedFile {
                lines: opened.file.lines,
                ..read.file.clone()
            };
            opened.becomes_newest = true;
        }
        true
    }

    fn gives_up_reading_one(&mut self) {
        self.alone = None;
        if let Some(opened) = &mut self.opened
            && opened.diff == Diff::Reading
        {
            opened.diff = Diff::Failed(ChangesTrouble::LineLost);
        }
    }

    fn meet_newest(&mut self) {
        let Some(opened) = &self.opened else {
            return;
        };
        let path = opened.file.path.clone();
        let has_nothing_to_keep = !opened.has_content();
        let place = self.place();
        if std::mem::take(&mut self.wants_newest) || has_nothing_to_keep {
            if !has_nothing_to_keep && self.reads_newest_alone(place) {
                return;
            }
            match place {
                Some(index) => {
                    let was = self.opened.take();
                    self.open(index);
                    if let Some((opened, was)) = self.opened.as_mut().zip(was) {
                        opened.at = was.kept_at(&opened.diff).or(opened.at);
                    }
                }
                None => {
                    if let Some(opened) = &mut self.opened {
                        opened.diff = Diff::Gone;
                        opened.at = None;
                        opened.has_changed_since = false;
                    }
                }
            }
            return;
        }
        let now = place.map(|index| &self.files[index]);
        let Some(opened) = &mut self.opened else {
            return;
        };
        match now {
            Some(read) if read.can_read_alone => self.alone = Some(path),
            Some(read) => {
                opened.has_changed_since = opened.diff != read.diff;
                if !opened.has_changed_since {
                    opened.read_at = self.read_at;
                }
            }
            None => opened.has_changed_since = opened.diff != Diff::Gone,
        }
    }

    fn read_everything(
        &mut self,
        read: Result<relay::Changes, Error>,
        diffs: Option<relay::Diffs>,
        now: Option<Timestamp>,
    ) {
        let changes = match read {
            Ok(read) => read,
            Err(error) => {
                let trouble = ChangesTrouble::from(error);
                if !matches!(trouble, ChangesTrouble::LineLost | ChangesTrouble::Failed) {
                    self.files.clear();
                    self.branch = None;
                    self.read_at = None;
                }
                self.trouble = Some(trouble);
                return;
            }
        };
        self.trouble = None;
        self.branch = changes.branch;
        let is_truncated = diffs.as_ref().is_none_or(|diffs| diffs.truncated);
        let is_incomplete = diffs.as_ref().is_some_and(|diffs| diffs.is_incomplete);
        let mut diffs = diffs.map(|diffs| diffs.files).unwrap_or_default();
        self.is_incomplete = changes.is_incomplete || is_incomplete;
        self.read_at = now;
        let files = changes.files.into_iter().map(|file| {
            let place = diffs.iter().position(|read| read.path == file.path);
            let content = place.map(|place| diffs.swap_remove(place).content);
            let can_read_alone = content
                .as_ref()
                .is_none_or(|content| is_truncated && matches!(content, Content::TooLarge { .. }));
            let diff = content.map_or(Diff::Reading, Diff::of);
            FileRead {
                file: ChangedFile {
                    path: file.path,
                    kind: file.change.into(),
                    lines: diff.count(),
                },
                diff,
                can_read_alone,
            }
        });
        self.files = files.collect();
        self.meet_newest();
    }

    fn read_one(
        &mut self,
        path: &str,
        read: Result<Option<FileDiff>, Error>,
        now: Option<Timestamp>,
    ) {
        let Some(opened) = self.opened.as_mut().filter(|it| it.file.path == path) else {
            return;
        };
        let diff = match read {
            Ok(Some(read)) => Diff::of(read.content),
            Ok(None) => Diff::Gone,
            Err(error) => Diff::Failed(error.into()),
        };
        let has_content = opened.has_content();
        let becomes_newest = std::mem::take(&mut opened.becomes_newest);
        if has_content && let Diff::Failed(trouble) = diff {
            opened.trouble = Some(trouble);
            return;
        }
        opened.trouble = None;
        if has_content && !becomes_newest {
            opened.has_changed_since = opened.diff != diff;
            if !opened.has_changed_since {
                opened.read_at = now;
            }
            return;
        }
        if opened.diff != diff {
            let first = diff.change_starts().first().copied();
            opened.at = opened.kept_at(&diff).or(first);
        }
        opened.file.lines = diff.count();
        opened.has_changed_since = false;
        opened.diff = diff;
        opened.read_at = now;
        let lines = opened.file.lines;
        let mut files = self.files.iter_mut();
        if let Some(kept) = files.find(|kept| kept.file.path == path) {
            kept.file.lines = lines;
        }
    }
}

impl ChangesBook {
    pub fn follow(&mut self, following: Option<Following<'_>>) -> Vec<ToReadChanges> {
        let Some(following) = following else {
            self.seen = None;
            return Vec::new();
        };
        if self.seen.as_ref().map(|seen| &seen.chat) != Some(following.chat) {
            self.turn += 1;
            self.seen = Some(Seen::new(following.chat.clone(), self.turn));
        }
        let Some(seen) = &mut self.seen else {
            return Vec::new();
        };
        let has_finished = match following.status {
            ChatStatus::Working | ChatStatus::NeedsYou => {
                seen.was_busy = true;
                false
            }
            ChatStatus::Done | ChatStatus::Idle => std::mem::take(&mut seen.was_busy),
            ChatStatus::Unknown => false,
        };
        let is_back = !std::mem::replace(&mut seen.was_connected, following.is_connected)
            && following.is_connected;
        let comes_up =
            !std::mem::replace(&mut seen.is_shown, following.is_shown) && following.is_shown;
        let was_cut_off = is_back && seen.trouble == Some(ChangesTrouble::LineLost);
        seen.is_due |= has_finished || comes_up || is_back;
        if was_cut_off && seen.read_at.is_none() {
            seen.trouble = None;
        }
        if !following.is_connected && seen.is_reading {
            self.turn += 1;
            seen.turn = self.turn;
            seen.is_reading = false;
            seen.is_due = true;
        }
        let was_never_read = seen.read_at.is_none() && seen.trouble.is_none();
        if !following.is_connected && was_never_read {
            seen.trouble = Some(ChangesTrouble::LineLost);
        }
        if !following.is_connected {
            seen.gives_up_reading_one();
        }
        if !following.is_able {
            seen.trouble = Some(ChangesTrouble::HostTooOld);
            seen.is_due = true;
            return Vec::new();
        }
        if seen.trouble == Some(ChangesTrouble::HostTooOld) {
            seen.trouble = None;
        }
        let known = following.known.filter(|_| following.is_connected);
        let Some(known) = known.filter(|_| following.is_shown) else {
            return Vec::new();
        };
        let ticket = Ticket {
            chat: seen.chat.clone(),
            turn: seen.turn,
        };
        let mut reads = Vec::new();
        if seen.is_due && !seen.is_reading {
            seen.is_due = false;
            seen.is_reading = true;
            reads.push(What::Everything);
        }
        reads.extend(seen.alone.take().map(What::One));
        let to_read = reads.into_iter().map(|what| ToReadChanges {
            known: known.clone(),
            ticket: ticket.clone(),
            what,
        });
        to_read.collect()
    }

    pub fn read(&mut self, read: ChangesRead, now: Option<Timestamp>) {
        let Some(seen) = &mut self.seen else { return };
        if (&seen.chat, seen.turn) != (&read.ticket.chat, read.ticket.turn) {
            return;
        }
        match read.news {
            News::Everything(changes, diffs) => {
                seen.is_reading = false;
                seen.read_everything(changes, diffs, now);
            }
            News::One(path, read) => seen.read_one(&path, read, now),
        }
    }

    pub fn reload(&mut self) {
        if let Some(seen) = &mut self.seen {
            seen.is_due |= !seen.is_reading;
            seen.wants_newest = true;
            if !seen.was_connected && seen.read_at.is_some() {
                seen.trouble = Some(ChangesTrouble::LineLost);
            }
        }
    }

    pub fn open(&mut self, path: &str) {
        if let Some(seen) = &mut self.seen
            && let Some(index) = seen.files.iter().position(|read| read.file.path == path)
        {
            seen.wants_newest = false;
            seen.open(index);
        }
    }

    pub fn close(&mut self) {
        if let Some(seen) = &mut self.seen {
            seen.opened = None;
            seen.alone = None;
        }
    }

    pub fn step_file(&mut self, step: Step) {
        if let Some(seen) = &mut self.seen
            && let Some(index) = seen.beside(step)
        {
            seen.open(index);
        }
    }

    pub fn point_at(&mut self, row: usize) {
        if let Some(opened) = self.seen.as_mut().and_then(|seen| seen.opened.as_mut())
            && opened.at.is_some()
            && row < opened.diff.rows().len()
        {
            opened.at = Some(row);
        }
    }

    pub fn step_change(&mut self, step: Step) {
        let Some(opened) = self.seen.as_mut().and_then(|seen| seen.opened.as_mut()) else {
            return;
        };
        let starts = opened.diff.change_starts();
        let at = opened.at;
        let next = match step {
            Step::Next => starts.iter().find(|start| at.is_none_or(|at| **start > at)),
            Step::Previous => starts
                .iter()
                .rev()
                .find(|start| at.is_none_or(|at| **start < at)),
        };
        opened.at = next.copied().or(at);
    }

    pub fn shown(&self) -> Changes {
        let Some(seen) = &self.seen else {
            return Changes::default();
        };
        Changes {
            branch: seen.branch.clone(),
            files: seen.files.iter().map(|read| read.file.clone()).collect(),
            is_incomplete: seen.is_incomplete,
            read_at: seen.read_at,
            is_reading: seen.is_reading,
            trouble: seen.trouble,
        }
    }

    pub fn opened(&self) -> Option<OpenDiff> {
        let seen = self.seen.as_ref()?;
        let opened = seen.opened.as_ref()?;
        Some(OpenDiff {
            file: opened.file.clone(),
            diff: opened.diff.clone(),
            read_at: opened.read_at,
            trouble: opened
                .trouble
                .or(seen.trouble)
                .filter(|_| opened.has_content()),
            has_changed_since: opened.has_changed_since,
            at: opened.at,
            has_previous: seen.beside(Step::Previous).is_some(),
            has_next: seen.beside(Step::Next).is_some(),
        })
    }
}

impl Seen {
    fn beside(&self, step: Step) -> Option<usize> {
        self.opened.as_ref()?;
        match (self.place(), step) {
            (Some(index), Step::Next) => Some(index + 1).filter(|next| *next < self.files.len()),
            (Some(index), Step::Previous) => index.checked_sub(1),
            (None, _) => (!self.files.is_empty()).then_some(0),
        }
    }
}
