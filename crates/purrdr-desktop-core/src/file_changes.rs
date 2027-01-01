use std::path::{Path, PathBuf};

use jiff::Timestamp;
use purrdr_relay_client::{Connection, Placed, SameName, SameNameOutcome};
use tokio::task::spawn_blocking;

use crate::file_paths::{name_of, numbered};
use crate::same_names::{Source, ToPlace};
use crate::transfers::{Task, ToStart};
use crate::{FileItem, FilesTrouble};

const NAMES: u32 = 1000;
const MOST_COUNTED: u64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileChange {
    CreateFolder,
    Rename,
    Move,
    Copy,
    Delete,
    Upload,
    Download,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Naming {
    pub path: String,
    pub name: String,
    pub is_under_way: bool,
    pub trouble: Option<FilesTrouble>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Deleting {
    pub name: String,
    pub items: usize,
    pub is_folder: bool,
    pub has_folder: bool,
    pub names: Vec<String>,
    pub files: u64,
    pub folders: u64,
    pub is_counting: bool,
    pub trouble: Option<FilesTrouble>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NotDone {
    pub name: String,
    pub trouble: FilesTrouble,
    pub deleted: Option<Counted>,
    pub remaining: Option<Counted>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counted {
    pub files: u64,
    pub folders: u64,
}

impl Counted {
    fn of(count: purrdr_relay_client::FileCount) -> Self {
        Self {
            files: count.files,
            folders: count.folders,
        }
    }

    pub fn is_empty(self) -> bool {
        self.files == 0 && self.folders == 0
    }

    fn and(self, other: Self) -> Self {
        Self {
            files: self.files + other.files,
            folders: self.folders + other.folders,
        }
    }
}

impl NotDone {
    pub fn lost_some(&self) -> bool {
        !self.is_unsure() && self.deleted.is_some_and(|deleted| !deleted.is_empty())
    }

    fn is_unsure(&self) -> bool {
        self.trouble == FilesTrouble::Unsure
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct FilesOutcome {
    pub change: FileChange,
    pub done: usize,
    pub replaced: usize,
    pub kept_both: usize,
    pub skipped: usize,
    pub not_done: Vec<NotDone>,
    pub can_try_again: bool,
    pub may_be_partly_deleted: bool,
}

impl FilesOutcome {
    pub(crate) fn of(change: FileChange) -> Self {
        Self {
            change,
            done: 0,
            replaced: 0,
            kept_both: 0,
            skipped: 0,
            not_done: Vec::new(),
            can_try_again: false,
            may_be_partly_deleted: false,
        }
    }

    pub(crate) fn not_done(&mut self, name: &str, trouble: FilesTrouble) {
        self.not_done.push(NotDone {
            name: name.to_owned(),
            trouble,
            deleted: None,
            remaining: None,
        });
    }

    pub(crate) fn placed(&mut self, same_name: Option<SameNameOutcome>) {
        match same_name {
            Some(SameNameOutcome::Skipped) => return self.skipped += 1,
            Some(SameNameOutcome::Replaced) => self.replaced += 1,
            Some(SameNameOutcome::KeptBoth) => self.kept_both += 1,
            _ => {}
        }
        self.done += 1;
    }

    pub fn partly_deleted(&self) -> Option<&NotDone> {
        match &self.not_done[..] {
            [only] if self.done == 0 && only.lost_some() => Some(only),
            _ => None,
        }
    }

    pub fn has_partly_deleted(&self) -> bool {
        self.not_done.iter().any(NotDone::lost_some)
    }

    pub fn to_try_again(&self) -> usize {
        let not_done = self.not_done.iter();
        not_done.filter(|item| !item.is_unsure()).count()
    }

    pub fn has_unsure(&self) -> bool {
        self.not_done.iter().any(NotDone::is_unsure)
    }

    pub fn is_all_unsure(&self) -> bool {
        self.not_done.iter().all(NotDone::is_unsure)
    }

    pub(crate) fn is_worth_telling(&self) -> bool {
        !self.not_done.is_empty() || self.replaced + self.kept_both + self.skipped > 0
    }
}

#[derive(Clone)]
pub(crate) enum ToChange {
    CreateFolder {
        folder: String,
        name: String,
    },
    Rename {
        path: String,
        name: String,
    },
    Place {
        copies: bool,
        into: String,
        items: Vec<ToPlace>,
    },
    Delete {
        paths: Vec<String>,
        folders: Vec<String>,
        already: Vec<(String, Counted)>,
    },
}

pub(crate) struct Changed {
    pub outcome: FilesOutcome,
    pub placed: Vec<String>,
}

pub(crate) async fn count(
    connection: &Connection,
    paths: &[String],
) -> Result<Counted, FilesTrouble> {
    let mut counted = Counted {
        files: 0,
        folders: 0,
    };
    for item in connection.count_files(paths).await? {
        let count = item.result?;
        counted.files += count.files;
        counted.folders += count.folders;
    }
    Ok(counted)
}

pub(crate) async fn measure(paths: Vec<PathBuf>) -> Vec<Result<ToPlace, (String, FilesTrouble)>> {
    let measured = spawn_blocking(move || paths.into_iter().map(measured).collect());
    measured.await.unwrap_or_default()
}

fn measured(path: PathBuf) -> Result<ToPlace, (String, FilesTrouble)> {
    let shown = path.file_name().unwrap_or(path.as_os_str());
    let shown = shown.to_string_lossy().into_owned();
    let name = path.file_name().and_then(|name| name.to_str());
    let Some(name) = name.map(str::to_owned) else {
        return Err((shown, FilesTrouble::InvalidName));
    };
    match path.metadata() {
        Ok(about) => {
            let held = about.is_dir().then(|| held_in(&path));
            let (holds, held_files) = held.unwrap_or_default();
            Ok(ToPlace {
                name,
                is_folder: about.is_dir(),
                size: if about.is_dir() { 0 } else { about.len() },
                holds,
                held_files,
                modified_at: about
                    .modified()
                    .ok()
                    .and_then(|at| Timestamp::try_from(at).ok()),
                choice: None,
                source: Source::Here(path),
            })
        }
        Err(_) => Err((shown, FilesTrouble::ThisComputer)),
    }
}

fn held_in(folder: &Path) -> (Option<Counted>, Vec<(String, u64)>) {
    let (mut folders, mut is_whole) = (0, true);
    let mut files = Vec::new();
    let mut waiting = vec![folder.to_owned()];
    while let Some(folder) = waiting.pop() {
        let Ok(items) = folder.read_dir() else {
            is_whole = false;
            continue;
        };
        for item in items {
            let about = item.and_then(|item| Ok((item.file_type()?, item.metadata()?.len(), item)));
            let Ok((kind, size, item)) = about else {
                is_whole = false;
                continue;
            };
            if kind.is_dir() {
                folders += 1;
                waiting.push(item.path());
            } else if kind.is_file() {
                files.push((item.file_name().to_string_lossy().into_owned(), size));
            }
        }
    }
    let held = Counted {
        files: files.len() as u64,
        folders,
    };
    is_whole &= held.files + held.folders <= MOST_COUNTED;
    (is_whole.then_some(held), files)
}

impl ToChange {
    pub async fn run(self, connection: &Connection) -> Changed {
        match self {
            Self::CreateFolder { folder, name } => {
                let mut outcome = FilesOutcome::of(FileChange::CreateFolder);
                for number in 0..NAMES {
                    let name = numbered(&name, number);
                    let created = connection.create_folder(&folder, &name).await;
                    match created.map_err(FilesTrouble::of_a_new_name) {
                        Err(FilesTrouble::Exists) => {}
                        Ok(path) => {
                            outcome.done = 1;
                            let placed = vec![path];
                            return Changed { outcome, placed };
                        }
                        Err(trouble) => {
                            outcome.not_done(&name, trouble);
                            break;
                        }
                    }
                }
                Changed {
                    outcome,
                    placed: Vec::new(),
                }
            }
            Self::Rename { path, name } => {
                let result = connection.rename_file(&path, &name, None).await;
                let mut changed = Changed::nothing_yet(FileChange::Rename);
                changed.take((path, result));
                changed
            }
            Self::Place {
                copies,
                into,
                items,
            } => {
                let change = if copies {
                    FileChange::Copy
                } else {
                    FileChange::Move
                };
                let mut changed = Changed::nothing_yet(change);
                for choice in [
                    None,
                    Some(SameName::Replace),
                    Some(SameName::KeepBoth),
                    Some(SameName::Skip),
                ] {
                    let chosen = items.iter().filter(|item| item.choice == choice);
                    let paths: Vec<String> = chosen.filter_map(ToPlace::on_host).collect();
                    if paths.is_empty() {
                        continue;
                    }
                    if choice == Some(SameName::Skip) {
                        changed.outcome.skipped += paths.len();
                        continue;
                    }
                    let placed = if copies {
                        connection.copy_files(&paths, &into, choice).await
                    } else {
                        connection.move_files(&paths, &into, choice).await
                    };
                    match placed {
                        Ok(placed) => placed.into_iter().for_each(|item| {
                            changed.take((item.path, item.result));
                        }),
                        Err(error) => paths.into_iter().for_each(|path| {
                            changed.take((path, Err(error)));
                        }),
                    }
                }
                changed
            }
            Self::Delete { paths, folders, .. } => {
                let mut changed = Changed::nothing_yet(FileChange::Delete);
                match connection.delete_files(&paths).await {
                    Ok(deleted) => {
                        for item in deleted {
                            match item.result {
                                Ok(()) => changed.outcome.done += 1,
                                Err(error) => {
                                    let trouble = error.into();
                                    let is_unsaid = item.deleted.is_none();
                                    changed.outcome.may_be_partly_deleted |= is_unsaid
                                        && may_stop_halfway(trouble)
                                        && folders.contains(&item.path);
                                    changed.outcome.not_done.push(NotDone {
                                        name: name_of(&item.path).to_owned(),
                                        trouble,
                                        deleted: item.deleted.map(Counted::of),
                                        remaining: item.remaining.map(Counted::of),
                                    });
                                }
                            }
                        }
                    }
                    Err(error) => {
                        for path in &paths {
                            changed.outcome.not_done(name_of(path), error.into());
                        }
                    }
                }
                changed
            }
        }
    }

    pub fn change(&self) -> (FileChange, usize) {
        match self {
            Self::CreateFolder { .. } => (FileChange::CreateFolder, 1),
            Self::Rename { .. } => (FileChange::Rename, 1),
            Self::Place { copies, items, .. } => {
                let change = if *copies {
                    FileChange::Copy
                } else {
                    FileChange::Move
                };
                (change, items.len())
            }
            Self::Delete { paths, .. } => (FileChange::Delete, paths.len()),
        }
    }

    pub fn into(&self) -> Option<&str> {
        match self {
            Self::Place { into, .. } => Some(into),
            _ => None,
        }
    }

    pub fn counts_what_went_before(&self, outcome: &mut FilesOutcome) {
        let Self::Delete { already, .. } = self else {
            return;
        };
        let was = outcome.not_done.len();
        outcome.not_done.retain(|item| {
            let is_gone = item.trouble == FilesTrouble::Gone;
            !is_gone || already.iter().all(|(name, _)| *name != item.name)
        });
        outcome.done += was - outcome.not_done.len();
        for item in &mut outcome.not_done {
            let mut before = already.iter().filter(|(name, _)| *name == item.name);
            if let Some((_, before)) = before.next() {
                let now = item.deleted.unwrap_or_default();
                item.deleted = Some(now.and(*before));
            }
        }
    }

    pub fn what_is_left(self, outcome: &FilesOutcome) -> Option<Self> {
        let is_left = |name: &str| {
            let mut left = outcome.not_done.iter();
            left.any(|item| item.name == name && !item.is_unsure())
        };
        match self {
            Self::Place {
                copies,
                into,
                mut items,
            } => {
                items.retain(|item| is_left(&item.name));
                (!items.is_empty()).then_some(Self::Place {
                    copies,
                    into,
                    items,
                })
            }
            Self::Delete {
                mut paths, folders, ..
            } => {
                paths.retain(|path| is_left(name_of(path)));
                let gone = outcome.not_done.iter();
                let gone = gone.filter_map(|item| Some((item.name.clone(), item.deleted?)));
                (!paths.is_empty()).then(|| Self::Delete {
                    paths,
                    folders,
                    already: gone.collect(),
                })
            }
            Self::CreateFolder { .. } | Self::Rename { .. } => None,
        }
    }

    pub fn blocked(self, trouble: FilesTrouble) -> Changed {
        let (change, _) = self.change();
        let mut changed = Changed::nothing_yet(change);
        let names: Vec<String> = match self {
            Self::CreateFolder { name, .. } => vec![name],
            Self::Rename { path, .. } => vec![name_of(&path).to_owned()],
            Self::Place { items, .. } => items.into_iter().map(|item| item.name).collect(),
            Self::Delete { paths, .. } => {
                paths.iter().map(|path| name_of(path).to_owned()).collect()
            }
        };
        for name in names {
            changed.outcome.not_done(&name, trouble);
        }
        changed
    }
}

fn may_stop_halfway(trouble: FilesTrouble) -> bool {
    matches!(
        trouble,
        FilesTrouble::AccessDenied | FilesTrouble::InUse | FilesTrouble::Failed
    )
}

impl ToPlace {
    pub fn of(item: &FileItem) -> Self {
        Self {
            source: Source::Host(item.path.clone()),
            name: name_of(&item.path).to_owned(),
            is_folder: item.is_folder,
            size: item.size.unwrap_or_default(),
            holds: None,
            held_files: Vec::new(),
            modified_at: item.modified_at,
            choice: None,
        }
    }

    pub fn into_upload(self, folder: &str) -> Option<ToStart> {
        let Source::Here(from) = self.source else {
            return None;
        };
        let held = self.held_files.iter().map(|(_, size)| size);
        let size = self.size + held.sum::<u64>();
        Some(ToStart {
            task: Task::Upload {
                from,
                folder: folder.to_owned(),
                choice: self.choice,
            },
            name: self.name,
            is_folder: self.is_folder,
            size,
            files: self.holds.map(|held| held.files),
            opens: None,
            trouble: None,
        })
    }

    pub fn files(&self) -> impl Iterator<Item = (&str, u64)> {
        let itself = (self.name.as_str(), self.size);
        let held = self.held_files.iter();
        [itself]
            .into_iter()
            .chain(held.map(|(name, size)| (name.as_str(), *size)))
    }

    fn on_host(&self) -> Option<String> {
        match &self.source {
            Source::Host(path) => Some(path.clone()),
            Source::Here(_) => None,
        }
    }
}

impl Changed {
    fn nothing_yet(change: FileChange) -> Self {
        Self {
            outcome: FilesOutcome::of(change),
            placed: Vec::new(),
        }
    }

    fn take(&mut self, (path, result): (String, Result<Placed, purrdr_relay_client::Error>)) {
        match result {
            Ok(placed) => {
                self.outcome.placed(placed.same_name);
                if placed.same_name != Some(SameNameOutcome::Skipped) {
                    self.placed.push(placed.path);
                }
            }
            Err(error) => self.outcome.not_done(name_of(&path), error.into()),
        }
    }
}
