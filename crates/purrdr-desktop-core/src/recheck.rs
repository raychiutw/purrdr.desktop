use std::sync::Arc;

use purrdr_relay_client::{Error, FileDiff};

use crate::{ChangeKind, Diff, DiffRow, LineIssue, LineKind, ShownLine};

const NEIGHBOURS: usize = 2;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct FileThen {
    pub was_deleted: bool,
    pub rows: Arc<[DiffRow]>,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum FileNow {
    Here { is_deleted: bool, content: Content },
    Gone,
    NotRead,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Content {
    Rows(Arc<[DiffRow]>),
    Binary,
    LeftOut,
}

impl From<Result<Option<FileDiff>, Error>> for FileNow {
    fn from(read: Result<Option<FileDiff>, Error>) -> Self {
        let file = match read {
            Ok(Some(file)) => file,
            Ok(None) => return Self::Gone,
            Err(_) => return Self::NotRead,
        };
        let is_deleted = ChangeKind::from(file.change) == ChangeKind::Deleted;
        let content = match Diff::of(file.content) {
            Diff::Rows(rows) => Content::Rows(rows),
            Diff::Unchanged => Content::Rows(Arc::default()),
            Diff::Binary => Content::Binary,
            _ => Content::LeftOut,
        };
        Self::Here {
            is_deleted,
            content,
        }
    }
}

struct Candidate<'a> {
    line: &'a ShownLine,
    before: Vec<&'a str>,
    after: Vec<&'a str>,
}

pub(crate) fn recheck(
    line: &ShownLine,
    then: &FileThen,
    now: &FileNow,
) -> Result<(ShownLine, Arc<[DiffRow]>), LineIssue> {
    let content = match now {
        FileNow::Gone => return Err(LineIssue::FileGone),
        FileNow::NotRead => return Err(LineIssue::Unreadable),
        FileNow::Here { is_deleted, .. } if *is_deleted && !then.was_deleted => {
            return Err(LineIssue::FileGone);
        }
        FileNow::Here { content, .. } => content,
    };
    let rows = match content {
        Content::Rows(rows) => rows,
        Content::Binary => return Err(LineIssue::Changed { now: None }),
        Content::LeftOut => return Err(LineIssue::Unreadable),
    };
    if *rows == then.rows {
        return Ok((line.clone(), rows.clone()));
    }
    match same_line(line, &then.rows, rows) {
        Some(found) => Ok((found.clone(), rows.clone())),
        None => Err(LineIssue::Changed {
            now: in_its_place(line, rows),
        }),
    }
}

fn same_line<'a>(line: &ShownLine, then: &[DiffRow], now: &'a [DiffRow]) -> Option<&'a ShownLine> {
    let olds = candidates(line, then);
    let original = olds.iter().find(|old| old.line == line)?;
    let mut around = original.before.iter().chain(&original.after);
    if !around.any(|text| text.contains(char::is_alphanumeric)) {
        return None;
    }
    let news = candidates(line, now);
    let mut in_place = news.iter().filter(|new| new.line.number() == line.number());
    if let Some(same) = in_place.find(|new| original.has_the_surroundings_of(new)) {
        return Some(same.line);
    }
    let ([_], [only]) = (&*olds, &*news) else {
        return None;
    };
    original.has_the_surroundings_of(only).then_some(only.line)
}

impl Candidate<'_> {
    fn has_the_surroundings_of(&self, new: &Candidate<'_>) -> bool {
        let before = match &*self.before {
            [] => new.before.is_empty(),
            before => new.before.ends_with(before),
        };
        let after = match &*self.after {
            [] => new.after.is_empty(),
            after => new.after.starts_with(after),
        };
        before && after
    }
}

fn candidates<'a>(like: &ShownLine, rows: &'a [DiffRow]) -> Vec<Candidate<'a>> {
    let sections = rows.split(|row| matches!(row, DiffRow::Section { .. }));
    let candidates = sections.flat_map(|section| {
        let side: Vec<_> = lines(section)
            .filter(|line| is_on_the_side_of(like, line))
            .collect();
        let texts: Vec<_> = side.iter().map(|line| &*line.text).collect();
        let alike = side.into_iter().enumerate();
        let alike = alike.filter(|(_, line)| line.kind == like.kind && line.text == like.text);
        let found = alike.map(|(index, line)| Candidate {
            line,
            before: texts[index.saturating_sub(NEIGHBOURS)..index].to_vec(),
            after: texts[index + 1..texts.len().min(index + 1 + NEIGHBOURS)].to_vec(),
        });
        found.collect::<Vec<_>>()
    });
    candidates.collect()
}

fn in_its_place(line: &ShownLine, rows: &[DiffRow]) -> Option<String> {
    let mut side = lines(rows).filter(|now| is_on_the_side_of(line, now));
    let now = side.find(|now| match line.kind {
        LineKind::Deleted => now.before == line.before,
        LineKind::Same | LineKind::Added => now.after == line.after,
    });
    now.map(|now| now.text.clone())
}

fn is_on_the_side_of(like: &ShownLine, line: &ShownLine) -> bool {
    match like.kind {
        LineKind::Deleted => line.before.is_some(),
        LineKind::Same | LineKind::Added => line.after.is_some(),
    }
}

fn lines(rows: &[DiffRow]) -> impl Iterator<Item = &ShownLine> {
    rows.iter().filter_map(|row| match row {
        DiffRow::Line(line) => Some(line),
        DiffRow::Section { .. } => None,
    })
}
