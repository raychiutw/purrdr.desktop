use std::fmt;
use std::sync::Arc;

use crate::{Blocked, NotSent, ShownLine, Typed};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CommentId(pub(crate) u64);

#[derive(Clone, PartialEq, Eq)]
pub struct Comment {
    pub id: CommentId,
    pub path: String,
    pub line: ShownLine,
    pub text: Arc<str>,
    pub issue: Option<LineIssue>,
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
    DismissTold,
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
            && self.told != Some(ReviewTold::Sending)
    }

    pub fn may_send(&self) -> bool {
        self.may_write() && self.blocked.is_none() && !self.is_checking && !self.comments.is_empty()
    }
}
