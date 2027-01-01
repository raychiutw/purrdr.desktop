use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use purrdr_relay_client::{self as relay, Connection, Error, RelayQuota};
use tokio::fs;
use uuid::Uuid;

use crate::elsewhere_mark::mark_as_from_elsewhere;
use crate::file_kind::{FileKind, Holds, HostPath};
use crate::runner::{Held, Hold};
use crate::services::{Event, Reporter};
use crate::{HostId, Typed};

pub const LARGEST_FILE: u64 = relay::FILE_LIMIT;
const LARGE_PICTURE: u64 = 8 * 1024 * 1024;
const LARGE_FILE: u64 = 10 * 1024 * 1024;
const LARGEST_COPY: u64 = 1024 * 1024;
const KEPT_PICTURES: u64 = 64 * 1024 * 1024;
const KEPT_ON_DISK: u64 = 256 * 1024 * 1024;
const LONGEST_NAME: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileAct {
    Look,
    Show,
    Open,
    QuickLook,
    Save(PathBuf),
    CopyText,
    TryAgain,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTrouble {
    Missing,
    NotAFile,
    NotAllowed,
    TooLarge { size: Option<u64> },
    Changed,
    HostTooOld,
    LostConnection,
    Unreadable,
    IsProgram,
    NotRecognized,
    NotText,
    TooLargeToCopy,
    TooLargeToSend { limit: u64 },
    UsesQuota,
    NotSaved,
    UnusableName,
}

impl FileTrouble {
    pub fn stays(self) -> bool {
        matches!(
            self,
            Self::Missing
                | Self::NotAFile
                | Self::NotAllowed
                | Self::TooLarge { .. }
                | Self::HostTooOld
                | Self::UnusableName
        )
    }
}

#[derive(Clone)]
pub struct HostFileContent(Arc<Vec<u8>>);

impl HostFileContent {
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl PartialEq for HostFileContent {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for HostFileContent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("HostFileContent(..)")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FileStage {
    Looking,
    Found,
    Reading(u64),
    Shown(HostFileContent),
    Saved,
    Copied,
    Failed(FileTrouble),
}

#[derive(Clone, Debug, PartialEq)]
pub struct HostFile {
    pub stage: FileStage,
    pub size: Option<u64>,
    pub over_relay: bool,
    pub is_for_copying: bool,
    pub holds_page: bool,
    pub too_large: Option<TooLargeFile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLargeFile {
    pub size: Option<u64>,
    pub can_save: Option<bool>,
}

impl HostFile {
    pub fn kind(&self, file: &HostPath) -> FileKind {
        match self.holds_page {
            true => FileKind::WebPage,
            false => file.kind(),
        }
    }

    fn is_only_found(&self) -> bool {
        matches!(
            self.stage,
            FileStage::Found | FileStage::Saved | FileStage::Copied
        )
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.stage, FileStage::Looking | FileStage::Reading(_))
    }

    pub fn percent(&self) -> Option<u64> {
        match (&self.stage, self.size) {
            (FileStage::Reading(read), Some(size)) if size > 0 => Some(read * 100 / size),
            _ => None,
        }
    }

    pub fn is_being_looked_up(&self) -> bool {
        self.size.is_none() && self.stage == FileStage::Looking
    }

    pub fn picture_uses_quota(&self) -> bool {
        self.over_relay && self.size.is_some_and(|size| size > LARGE_PICTURE)
    }

    pub fn asks_before_reading(&self) -> bool {
        self.over_relay && self.size.is_some_and(|size| size > LARGE_FILE)
    }

    pub fn over_the_limit(&self) -> Option<u64> {
        let limit = largest_saved(self.over_relay);
        self.size.is_some_and(|size| size > limit).then_some(limit)
    }

    fn can_be_saved_whole(&self) -> bool {
        let can_save = self.too_large.and_then(|too_large| too_large.can_save);
        can_save == Some(true)
    }

    pub fn saves_too_large(&self) -> bool {
        self.can_be_saved_whole() && self.over_the_limit().is_none()
    }

    pub fn is_over_the_limit_to_save(&self) -> Option<u64> {
        self.over_the_limit().filter(|_| self.can_be_saved_whole())
    }

    pub fn is_refused_to_open(&self) -> bool {
        matches!(
            self.stage,
            FileStage::Failed(FileTrouble::IsProgram | FileTrouble::NotRecognized)
        )
    }

    pub fn cannot_tell_if_saved(&self) -> bool {
        let too_large = self.too_large;
        too_large.is_some_and(|too_large| too_large.can_save.is_none())
    }

    pub fn is_too_large_to_copy(&self) -> bool {
        self.size.is_some_and(|size| size > LARGEST_COPY)
    }
}

fn largest_saved(over_relay: bool) -> u64 {
    match over_relay {
        true => relay::RELAY_TRANSFER_LIMIT,
        false => relay::DIRECT_TRANSFER_LIMIT,
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum ReadyFile {
    Open(PathBuf),
    QuickLook(PathBuf),
    HoldsPage(HostPath, FileAct),
    Copy(Typed),
}

impl ReadyFile {
    pub fn copied(&self) -> Option<&str> {
        match self {
            Self::Copy(text) => Some(text.text()),
            _ => None,
        }
    }
}

pub(crate) struct ToReadFile {
    file: HostPath,
    number: u64,
    act: FileAct,
    is_page_known: bool,
    large: Option<LargeFile>,
    folder: PathBuf,
    held: Held,
}

#[derive(Clone, Copy)]
struct LargeFile {
    over_relay: bool,
    quota: RelayQuota,
}

pub(crate) struct FileRead {
    file: HostPath,
    number: u64,
    result: Result<Got, FileTrouble>,
}

pub(crate) enum FileProgress {
    Found(u64),
    TooLarge(TooLargeFile),
    Read(u64),
}

enum Got {
    Found,
    Content(Vec<u8>),
    Saved,
    Page,
    Copied(Typed),
    Kept(ReadyFile, OnDisk),
}

impl ToReadFile {
    pub fn host(&self) -> &HostId {
        &self.file.host
    }

    pub async fn run(self, connection: &Connection, reporter: &Reporter) -> Option<FileRead> {
        let mut read = None;
        let Self {
            file,
            number,
            act,
            is_page_known,
            large,
            folder,
            held,
        } = self;
        held.run(async {
            let went_on = |read| {
                reporter.report(Event::FileWentOn(file.clone(), number, read));
            };
            read = Some(match (&act, large) {
                (FileAct::Save(place), Some(large)) => {
                    save_large(&file, large, place, connection, went_on).await
                }
                _ => {
                    let act = (&act, is_page_known);
                    got(&file, number, act, &folder, connection, went_on).await
                }
            });
        })
        .await;
        Some(FileRead {
            result: read?,
            file,
            number,
        })
    }
}

async fn got(
    file: &HostPath,
    number: u64,
    (act, is_page_known): (&FileAct, bool),
    folder: &Path,
    connection: &Connection,
    went_on: impl Fn(FileProgress),
) -> Result<Got, FileTrouble> {
    let found = match connection.find_file(file.path()).await {
        Err(Error::FileTooLarge { size }) => {
            let details = connection.file_details(file.path()).await.ok();
            let too_large = TooLargeFile {
                size: details.as_ref().and_then(|details| details.size).or(size),
                can_save: details.map(|details| details.can_save == Some(true)),
            };
            went_on(FileProgress::TooLarge(too_large));
            let size = too_large.size;
            return Err(FileTrouble::TooLarge { size });
        }
        found => found?,
    };
    went_on(FileProgress::Found(found.size));
    if *act == FileAct::Look {
        return Ok(Got::Found);
    }
    if *act == FileAct::CopyText && found.size > LARGEST_COPY {
        return Err(FileTrouble::TooLargeToCopy);
    }
    let content = connection
        .read_file(&found, |read| went_on(FileProgress::Read(read)))
        .await?;
    match act {
        FileAct::Open | FileAct::QuickLook => {
            match Holds::of(&content) {
                Holds::Program => return Err(FileTrouble::IsProgram),
                Holds::Page if !is_page_known => return Ok(Got::Page),
                Holds::Page | Holds::Other => {}
            }
            let kept = OnDisk {
                host: file.host.clone(),
                folder: folder.join(number.to_string()),
                size: content.len() as u64,
            };
            let place = keep(&kept.folder, file.name(), &content).await;
            let place = place.map_err(|_| FileTrouble::NotSaved)?;
            let ready = match act {
                FileAct::Open => ReadyFile::Open(place),
                _ => ReadyFile::QuickLook(place),
            };
            Ok(Got::Kept(ready, kept))
        }
        FileAct::Save(place) => {
            let saved = write_whole(place, &content).await;
            saved.map_err(|_| FileTrouble::NotSaved)?;
            Ok(Got::Saved)
        }
        FileAct::CopyText => {
            let text = String::from_utf8(content).ok();
            let text = text.filter(|text| !text.contains('\0'));
            let text = text.ok_or(FileTrouble::NotText)?;
            Ok(Got::Copied(Typed::new(text)))
        }
        _ => Ok(Got::Content(content)),
    }
}

async fn save_large(
    file: &HostPath,
    large: LargeFile,
    place: &Path,
    connection: &Connection,
    went_on: impl Fn(FileProgress),
) -> Result<Got, FileTrouble> {
    let beside = place.with_file_name(format!(".purrdr-{}", Uuid::new_v4()));
    let not_saved = |_| FileTrouble::NotSaved;
    private_folder(&beside).await.map_err(not_saved)?;
    let beside = Beside(beside);
    let progress = |progress: relay::TransferProgress| went_on(FileProgress::Read(progress.done));
    let got = connection
        .download_to(&beside.0, file.path(), large.quota, progress)
        .await;
    let got = got.map_err(|error| match error {
        Error::TransferTooLarge { .. } => FileTrouble::TooLargeToSend {
            limit: largest_saved(large.over_relay),
        },
        Error::RelayQuotaUnconfirmed => FileTrouble::UsesQuota,
        Error::LocalFile => FileTrouble::NotSaved,
        Error::InvalidName => FileTrouble::UnusableName,
        error => error.into(),
    })?;
    if got.path.is_dir() {
        return Err(FileTrouble::NotAFile);
    }
    mark_as_from_elsewhere(&got.path).await;
    fs::rename(&got.path, place).await.map_err(not_saved)?;
    Ok(Got::Saved)
}

struct Beside(PathBuf);

impl Drop for Beside {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn write_whole(place: &Path, content: &[u8]) -> std::io::Result<()> {
    let beside = place.with_file_name(format!(".purrdr-{}", Uuid::new_v4()));
    let written = match fs::write(&beside, content).await {
        Ok(()) => {
            mark_as_from_elsewhere(&beside).await;
            fs::rename(&beside, place).await
        }
        Err(error) => Err(error),
    };
    if written.is_err() {
        let _ = fs::remove_file(&beside).await;
    }
    written
}

async fn keep(folder: &Path, name: &str, content: &[u8]) -> std::io::Result<PathBuf> {
    private_folder(folder).await?;
    let place = folder.join(safe_name(name));
    fs::write(&place, content).await?;
    mark_as_from_elsewhere(&place).await;
    Ok(place)
}

async fn private_folder(folder: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(folder).await
}

pub fn safe_name(name: &str) -> String {
    let is_wrong = |letter: char| letter.is_control() || "<>:\"/\\|?*".contains(letter);
    let name = name.replace(is_wrong, "_");
    let name = name.trim_matches(|letter: char| letter == '.' || letter.is_whitespace());
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if extension.chars().count() <= 10 => {
            (stem, format!(".{extension}"))
        }
        _ => (name, String::new()),
    };
    let stem: String = stem.chars().take(LONGEST_NAME).collect();
    let stem = stem.trim_end_matches(|letter: char| letter == '.' || letter.is_whitespace());
    let base = stem.split('.').next().unwrap_or_default().to_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|device| {
        let number = base.strip_prefix(device);
        number.is_some_and(|number| number.len() == 1 && number != "0")
    });
    let is_device = numbered || ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str());
    match (stem.is_empty(), is_device) {
        (true, _) => format!("file{extension}"),
        (_, true) => format!("_{stem}{extension}"),
        _ => format!("{stem}{extension}"),
    }
}

impl From<Error> for FileTrouble {
    fn from(error: Error) -> Self {
        match error {
            Error::FileNotFound => Self::Missing,
            Error::NotAFile => Self::NotAFile,
            Error::FileNotAllowed => Self::NotAllowed,
            Error::FileTooLarge { size } => Self::TooLarge { size },
            Error::FileChanged => Self::Changed,
            Error::HostTooOld | Error::VersionUnsupported | Error::HostUpdateRequired => {
                Self::HostTooOld
            }
            Error::ConnectionFailed | Error::HostOffline | Error::RelayUnreachable => {
                Self::LostConnection
            }
            _ => Self::Unreadable,
        }
    }
}

struct Kept {
    wants: Option<FileAct>,
    last: FileAct,
    number: u64,
    running: Option<Hold>,
    used: u64,
    has_agreed: bool,
}

struct OnDisk {
    host: HostId,
    folder: PathBuf,
    size: u64,
}

impl Drop for OnDisk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

pub(crate) struct HostFiles {
    kept: HashMap<HostPath, Kept>,
    shown: Arc<HashMap<HostPath, HostFile>>,
    ready: Vec<ReadyFile>,
    folder: PathBuf,
    on_disk: Vec<OnDisk>,
    count: u64,
}

impl HostFiles {
    pub fn new(folder: PathBuf) -> Self {
        let _ = std::fs::remove_dir_all(&folder);
        Self {
            kept: HashMap::new(),
            shown: Arc::default(),
            ready: Vec::new(),
            folder,
            on_disk: Vec::new(),
            count: 0,
        }
    }

    pub fn shown(&self) -> Arc<HashMap<HostPath, HostFile>> {
        self.shown.clone()
    }

    pub fn take_ready(&mut self) -> Vec<ReadyFile> {
        std::mem::take(&mut self.ready)
    }

    pub fn act(&mut self, file: &HostPath, act: FileAct, is_connected: bool) {
        self.count += 1;
        let used = self.count;
        let shown = self.shown.get(file);
        let kept = self.kept.get_mut(file);
        let act = match (act, kept) {
            (FileAct::Cancel, Some(kept)) => {
                kept.running = None;
                kept.wants = None;
                kept.number = used;
                return self.show(file, FileStage::Found);
            }
            (FileAct::Cancel | FileAct::TryAgain, None) => return,
            (FileAct::TryAgain, Some(kept)) => kept.last.clone(),
            (FileAct::Look, Some(_)) => return,
            (FileAct::Show, Some(kept)) => {
                kept.used = used;
                if !shown.is_some_and(HostFile::is_only_found) || kept.running.is_some() {
                    return;
                }
                FileAct::Show
            }
            (act, Some(kept)) if kept.running.is_some() && kept.last == act => return,
            (act, _) => act,
        };
        if matches!(act, FileAct::Open | FileAct::QuickLook) && file.kind().is_only_saved() {
            let trouble = match file.kind() {
                FileKind::Program => FileTrouble::IsProgram,
                _ => FileTrouble::NotRecognized,
            };
            return self.show(file, FileStage::Failed(trouble));
        }
        let is_quiet = matches!(act, FileAct::Look | FileAct::Show);
        let is_known = shown.is_some_and(|shown| shown.size.is_some());
        let is_for_copying = act == FileAct::CopyText;
        let kept = Kept {
            wants: Some(act.clone()),
            last: act,
            number: used,
            running: None,
            used,
            has_agreed: shown.is_some_and(HostFile::asks_before_reading),
        };
        self.kept.insert(file.clone(), kept);
        self.show(
            file,
            if is_known {
                FileStage::Reading(0)
            } else {
                FileStage::Looking
            },
        );
        if let Some(shown) = Arc::make_mut(&mut self.shown).get_mut(file) {
            shown.is_for_copying = is_for_copying;
            if is_quiet {
                shown.too_large = None;
            }
        }
        if !is_connected && !is_quiet {
            self.give_up_one(file);
        }
    }

    fn give_up_one(&mut self, file: &HostPath) {
        if let Some(kept) = self.kept.get_mut(file) {
            kept.wants = None;
            kept.running = None;
        }
        self.show(file, FileStage::Failed(FileTrouble::LostConnection));
    }

    fn show(&mut self, file: &HostPath, stage: FileStage) {
        let shown = Arc::make_mut(&mut self.shown);
        let known = shown.entry(file.clone()).or_insert(HostFile {
            stage: FileStage::Looking,
            size: None,
            over_relay: false,
            is_for_copying: false,
            holds_page: false,
            too_large: None,
        });
        known.stage = stage;
    }

    pub fn follow(
        &mut self,
        may_read: impl Fn(&HostId) -> bool,
        over_relay: impl Fn(&HostId) -> bool,
    ) -> Vec<ToReadFile> {
        let mut to_read = Vec::new();
        for (file, kept) in &mut self.kept {
            if kept.running.is_some() || !may_read(&file.host) {
                continue;
            }
            let Some(act) = kept.wants.clone() else {
                continue;
            };
            let hold = Hold::new();
            let shown = self.shown.get(file);
            let kind = shown.map_or(file.kind(), |shown| shown.kind(file));
            let large = shown.filter(|shown| shown.can_be_saved_whole());
            to_read.push(ToReadFile {
                large: large.map(|_| LargeFile {
                    over_relay: over_relay(&file.host),
                    quota: match kept.has_agreed {
                        true => RelayQuota::Confirmed,
                        false => RelayQuota::Ask,
                    },
                }),
                is_page_known: kind == FileKind::WebPage,
                file: file.clone(),
                number: kept.number,
                act,
                folder: self.folder.clone(),
                held: hold.held(),
            });
            kept.running = Some(hold);
        }
        let is_known = |file: &HostPath, shown: &HostFile| {
            !may_read(&file.host) || shown.over_relay == over_relay(&file.host)
        };
        if !self.shown.iter().all(|(file, shown)| is_known(file, shown)) {
            for (file, shown) in Arc::make_mut(&mut self.shown) {
                if may_read(&file.host) {
                    shown.over_relay = over_relay(&file.host);
                }
            }
        }
        to_read
    }

    fn want_again(&mut self, host: &HostId) {
        for (file, kept) in &mut self.kept {
            let shown = Arc::make_mut(&mut self.shown).get_mut(file);
            let lost = FileStage::Failed(FileTrouble::LostConnection);
            if file.host == *host
                && matches!(kept.last, FileAct::Look | FileAct::Show)
                && let Some(shown) = shown.filter(|shown| shown.stage == lost)
            {
                kept.wants = Some(kept.last.clone());
                shown.stage = FileStage::Looking;
            }
        }
    }

    pub fn line_lost(&mut self, host: &HostId) {
        self.want_again(host);
        let lost = self.kept.iter_mut().filter(|(file, kept)| {
            file.host == *host && (kept.running.is_some() || kept.wants.is_some())
        });
        let mut given_up = Vec::new();
        for (file, kept) in lost {
            self.count += 1;
            kept.number = self.count;
            kept.running = None;
            if !matches!(kept.last, FileAct::Look | FileAct::Show) {
                given_up.push(file.clone());
            }
        }
        for file in given_up {
            self.give_up_one(&file);
        }
    }

    pub fn forget(&mut self, host: &HostId) {
        self.kept.retain(|file, _| file.host != *host);
        Arc::make_mut(&mut self.shown).retain(|file, _| file.host != *host);
        self.on_disk.retain(|kept| kept.host != *host);
    }

    pub fn went_on(&mut self, file: &HostPath, number: u64, progress: &FileProgress) {
        let kept = self.kept.get(file);
        if kept.is_none_or(|kept| kept.number != number) {
            return;
        }
        if let Some(shown) = Arc::make_mut(&mut self.shown).get_mut(file) {
            match progress {
                FileProgress::Found(size) => {
                    shown.size = Some(*size);
                    shown.stage = FileStage::Reading(0);
                }
                FileProgress::TooLarge(too_large) => {
                    shown.size = too_large.size;
                    shown.too_large = Some(*too_large);
                }
                FileProgress::Read(read) => shown.stage = FileStage::Reading(*read),
            }
        }
    }

    pub fn read(&mut self, read: FileRead) {
        let kept = self.kept.get_mut(&read.file);
        let Some(kept) = kept.filter(|kept| kept.number == read.number) else {
            return;
        };
        kept.running = None;
        kept.wants = None;
        let stage = match read.result {
            Ok(Got::Found) => FileStage::Found,
            Ok(Got::Content(content)) => FileStage::Shown(HostFileContent(Arc::new(content))),
            Ok(Got::Saved) => FileStage::Saved,
            Ok(Got::Page) => {
                let act = kept.last.clone();
                self.ready
                    .push(ReadyFile::HoldsPage(read.file.clone(), act));
                if let Some(shown) = Arc::make_mut(&mut self.shown).get_mut(&read.file) {
                    shown.holds_page = true;
                }
                FileStage::Found
            }
            Ok(Got::Copied(text)) => {
                self.ready.push(ReadyFile::Copy(text));
                FileStage::Copied
            }
            Ok(Got::Kept(ready, kept)) => {
                self.ready.push(ready);
                self.make_room_on_disk(kept);
                FileStage::Found
            }
            Err(trouble) => FileStage::Failed(trouble),
        };
        let is_shown = matches!(stage, FileStage::Shown(_));
        self.show(&read.file, stage);
        if is_shown {
            self.make_room(&read.file);
        }
    }

    fn make_room(&mut self, newest: &HostPath) {
        let shown = Arc::make_mut(&mut self.shown);
        let mut pictures: Vec<_> = shown
            .iter()
            .filter_map(|(file, shown)| match &shown.stage {
                FileStage::Shown(content) => {
                    let used = self.kept.get(file).map_or(0, |kept| kept.used);
                    Some((used, content.bytes().len() as u64, file.clone()))
                }
                _ => None,
            })
            .collect();
        pictures.sort_by_key(|(used, ..)| *used);
        let mut total: u64 = pictures.iter().map(|(_, size, _)| size).sum();
        for (_, size, file) in pictures {
            if total <= KEPT_PICTURES {
                return;
            }
            if file != *newest {
                total -= size;
                if let Some(shown) = shown.get_mut(&file) {
                    shown.stage = FileStage::Found;
                }
            }
        }
    }

    fn make_room_on_disk(&mut self, newest: OnDisk) {
        self.on_disk.push(newest);
        let mut total: u64 = self.on_disk.iter().map(|kept| kept.size).sum();
        while total > KEPT_ON_DISK && self.on_disk.len() > 1 {
            let oldest = self.on_disk.remove(0);
            total -= oldest.size;
        }
    }

    pub fn clear(&mut self) {
        self.kept.clear();
        self.on_disk.clear();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
