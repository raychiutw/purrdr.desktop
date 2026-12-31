use jiff::Timestamp;
use purrdr_relay_client::{Connection, FileEntry, FolderContents, MoreFolderContents};

use crate::FilesTrouble;

#[derive(Clone, PartialEq, Eq)]
pub struct FileItem {
    pub name: String,
    pub path: String,
    pub is_folder: bool,
    pub is_link: bool,
    pub size: Option<u64>,
    pub modified_at: Option<Timestamp>,
}

impl From<FileEntry> for FileItem {
    fn from(entry: FileEntry) -> Self {
        let modified_at = entry.modified_at;
        Self {
            name: entry.name,
            path: entry.path,
            is_folder: entry.is_folder,
            is_link: entry.is_link,
            size: entry.size,
            modified_at: modified_at.and_then(|at| Timestamp::from_millisecond(at).ok()),
        }
    }
}

pub(crate) enum ToReadFolder {
    First(String),
    More(MoreFolderContents),
}

pub(crate) type FolderPage = Result<FolderContents, FilesTrouble>;

impl ToReadFolder {
    pub async fn run(self, connection: &Connection) -> FolderPage {
        let read = match self {
            Self::First(path) => connection.folder_contents(&path).await,
            Self::More(more) => connection.more_folder_contents(&more).await,
        };
        read.map_err(FilesTrouble::from)
    }
}

pub(crate) struct FolderReading {
    path: String,
    gathered: Vec<FileItem>,
    next: Option<MoreFolderContents>,
    at_least: usize,
    ticket: Option<u64>,
}

pub(crate) enum FolderRead {
    GoesOn,
    Done(Vec<FileItem>, Option<MoreFolderContents>),
    Failed(FilesTrouble),
}

impl FolderReading {
    pub fn new(path: &str, at_least: usize) -> Self {
        Self {
            path: path.to_owned(),
            gathered: Vec::new(),
            next: None,
            at_least,
            ticket: None,
        }
    }

    pub fn whole(path: &str) -> Self {
        Self::new(path, usize::MAX)
    }

    pub fn more(path: &str, gathered: Vec<FileItem>, next: MoreFolderContents) -> Self {
        Self {
            at_least: gathered.len() + 1,
            gathered,
            next: Some(next),
            ..Self::new(path, 0)
        }
    }

    pub fn is_more(&self) -> bool {
        self.next.is_some()
    }

    pub fn ask(&mut self, tickets: &mut u64) -> Option<(u64, ToReadFolder)> {
        if self.ticket.is_some() {
            return None;
        }
        *tickets += 1;
        self.ticket = Some(*tickets);
        let read = match self.next.clone() {
            Some(more) => ToReadFolder::More(more),
            None => ToReadFolder::First(self.path.clone()),
        };
        Some((*tickets, read))
    }

    pub fn is_waiting_for(&self, ticket: u64) -> bool {
        self.ticket == Some(ticket)
    }

    pub fn hear(&mut self, page: FolderPage) -> FolderRead {
        self.ticket = None;
        match page {
            Ok(page) => {
                let items = page.entries.into_iter().map(FileItem::from);
                self.gathered.extend(items);
                self.next = page.more;
                if self.next.is_some() && self.gathered.len() < self.at_least {
                    return FolderRead::GoesOn;
                }
                FolderRead::Done(std::mem::take(&mut self.gathered), self.next.take())
            }
            Err(trouble) => FolderRead::Failed(trouble),
        }
    }
}
