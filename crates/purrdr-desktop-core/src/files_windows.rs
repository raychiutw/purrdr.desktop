use std::collections::{BTreeSet, VecDeque};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use purrdr_relay_client::{
    AllowedRoots, Capability, Connection, DIRECT_TRANSFER_LIMIT, RELAY_TRANSFER_LIMIT, SameName,
};
use serde::{Deserialize, Serialize};

use crate::browsing::Browsing;
use crate::destination::Picking;
use crate::file_changes::{Changed, Counted, ToChange, count, measure};
use crate::file_kind::Holds;
use crate::file_paths::{
    folder_of, from_home, inside, is_file_name, is_within, name_of, trail_from, whole,
};
use crate::folder_reading::{FolderPage, ToReadFolder};
use crate::host_book::Hosts;
use crate::opening::{TemporaryFiles, holds};
use crate::runner::{Errand, Work};
use crate::same_names::{Placing, ToPlace};
use crate::transfers::{Fetched, Task, ToStart, TransferNews, Transfers};
use crate::{
    Blocked, ConnectionKind, Deleting, DestinationPicker, FileChange, FileItem, FileSelect,
    FileSort, FileToOpen, FilesOutcome, FilesTrouble, FolderChoice, FolderName, HostId, Language,
    Naming, OpenHow, OpensAs, SameNameQuestion, Text, Transfer, TransferId, Typed, WindowPlacement,
};

#[derive(Clone, Debug, PartialEq)]
pub enum FilesAct {
    Allow,
    Go(String),
    GoBack,
    GoForward,
    GoUp,
    Sort(FileSort),
    Search(Typed),
    Select(FileSelect),
    LoadMore,
    Reload,
    DismissOutside,
    DismissProtected,
    Open(String),
    OpenSelected,
    QuickLook {
        can_preview: bool,
    },
    Download {
        paths: Vec<String>,
        into: PathBuf,
    },
    NewFolder,
    Rename(String),
    Name(Typed),
    CancelNaming,
    PickDestination {
        copies: bool,
    },
    PlaceIn(String),
    Unfold(String, bool),
    NewFolderIn(Typed),
    Place,
    CancelPlacing,
    AnswerSameName {
        choice: SameName,
        for_the_rest: bool,
    },
    Delete,
    Answer(bool),
    DismissOutcome,
    TryRestAgain,
    Upload {
        from: Vec<PathBuf>,
        into: Option<String>,
    },
    CancelTransfer(TransferId),
    TryTransferAgain(TransferId),
    DismissTransfer(TransferId),
    ClearTransfers,
    CancelAllTransfers,
}

impl FilesAct {
    fn leaves_what_was_told(&self) -> bool {
        matches!(
            self,
            Self::DismissProtected
                | Self::Go(_)
                | Self::GoBack
                | Self::GoForward
                | Self::GoUp
                | Self::Download { .. }
                | Self::NewFolder
                | Self::Rename(_)
                | Self::PickDestination { .. }
                | Self::Delete
                | Self::Upload { .. }
        )
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum FilesQuestion {
    OpenPage(String),
    LookAtPage(String),
    CannotOpen {
        path: String,
        name: String,
        is_program: bool,
    },
    UseRelay {
        count: usize,
        name: String,
        size: Option<u64>,
    },
    TooLarge(TooLarge),
    SameName(SameNameQuestion),
    Delete(Deleting),
    LeaveTransfers(usize),
}

#[derive(Clone, PartialEq, Eq)]
pub struct TooLarge {
    pub name: String,
    pub count: usize,
    pub size: u64,
    pub limit: u64,
    pub is_relayed: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct FilesUnderWay {
    pub change: FileChange,
    pub count: usize,
    pub into: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AllowedFolders {
    pub is_known: bool,
    pub folders: Vec<AllowedFolder>,
    pub add_command: String,
    pub trouble: Option<FilesTrouble>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct AllowedFolder {
    pub path: String,
    pub shown: String,
    pub name: FolderName,
}

impl fmt::Debug for AllowedFolder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AllowedFolder(..)")
    }
}

#[derive(Clone, PartialEq)]
pub struct FilesWindow {
    pub host: HostId,
    pub host_name: String,
    pub placement: Option<WindowPlacement>,
    pub times_asked: u64,
    pub is_allowed: bool,
    pub is_reached: bool,
    pub is_read_only: bool,
    pub is_too_old: bool,
    pub allowed: AllowedFolders,
    pub folder: Option<String>,
    pub trail: Vec<FolderChoice>,
    pub items: Arc<Vec<FileItem>>,
    pub total: usize,
    pub has_more: bool,
    pub is_read: bool,
    pub is_loading: bool,
    pub is_loading_more: bool,
    pub is_loading_rest: bool,
    pub trouble: Option<FilesTrouble>,
    pub outside: Option<String>,
    pub protected: Option<String>,
    pub selected: BTreeSet<String>,
    pub at: Option<String>,
    pub sort: FileSort,
    pub search: String,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub can_go_up: bool,
    pub naming: Option<Naming>,
    pub destination: Option<DestinationPicker>,
    pub question: Option<FilesQuestion>,
    pub under_way: Option<FilesUnderWay>,
    pub outcome: Option<FilesOutcome>,
    pub transfers: Vec<Transfer>,
    pub takes_uploads: bool,
}

impl fmt::Debug for FilesWindow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FilesWindow")
            .field("host", &self.host)
            .field("trouble", &self.trouble)
            .finish_non_exhaustive()
    }
}

impl FilesWindow {
    pub fn selected_items(&self) -> Vec<&FileItem> {
        let items = self.items.iter();
        items
            .filter(|item| self.selected.contains(&item.path))
            .collect()
    }

    pub fn can_change(&self) -> bool {
        self.is_allowed
            && self.is_reached
            && !self.is_read_only
            && self.under_way.is_none()
            && self.folder.is_some()
            && self.is_read
    }

    pub fn can_upload(&self) -> bool {
        self.is_allowed
            && self.is_reached
            && !self.is_read_only
            && self.takes_uploads
            && self.folder.is_some()
            && self.is_read
    }

    pub fn may_send(&self, transfer: &Transfer) -> bool {
        !(self.is_read_only && transfer.is_upload)
    }

    pub fn can_download(&self) -> bool {
        self.is_reached && !self.selected.is_empty()
    }

    pub fn can_quick_look(&self) -> bool {
        let mut selected = self.selected_items().into_iter();
        let file = selected.find(|item| !item.is_folder);
        file.is_some_and(|item| {
            let opens = OpensAs::looked_at_in_files(&item.name);
            !matches!(opens, OpensAs::Program | OpensAs::Unknown)
        })
    }

    pub fn active_transfers(&self) -> usize {
        self.transfers
            .iter()
            .filter(|kept| kept.is_active())
            .count()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedFiles {
    host: HostId,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    is_allowed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    is_open: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    placement: Option<WindowPlacement>,
}

pub(crate) enum FilesDuty {
    ReadRoots,
    ReadFolder(u64, ToReadFolder),
    CountForReplacing(u64, String),
    CountForDeleting(u64, Vec<String>),
    Measure(u64, String, Vec<PathBuf>),
    Change(u64, ToChange),
}

pub(crate) enum FilesDone {
    RootsRead(Result<AllowedRoots, FilesTrouble>),
    FolderRead(u64, FolderPage),
    CountedForReplacing(u64, Option<u64>),
    CountedForDeleting(u64, Result<Counted, FilesTrouble>),
    Measured(u64, String, Vec<Result<ToPlace, (String, FilesTrouble)>>),
    Changed(u64, Changed),
}

impl FilesDuty {
    pub fn leaves_something(&self) -> bool {
        matches!(self, Self::Change(..))
    }

    pub async fn run(self, connection: &Connection) -> FilesDone {
        match self {
            Self::ReadRoots => {
                let read = connection.allowed_roots().await;
                FilesDone::RootsRead(read.map_err(FilesTrouble::from))
            }
            Self::ReadFolder(ticket, read) => {
                FilesDone::FolderRead(ticket, read.run(connection).await)
            }
            Self::CountForReplacing(ticket, path) => {
                let counted = count(connection, &[path]).await.ok();
                let counted = counted.map(|counted| counted.files + counted.folders);
                FilesDone::CountedForReplacing(ticket, counted)
            }
            Self::CountForDeleting(ticket, paths) => {
                FilesDone::CountedForDeleting(ticket, count(connection, &paths).await)
            }
            Self::Measure(ticket, into, paths) => {
                FilesDone::Measured(ticket, into, measure(paths).await)
            }
            Self::Change(ticket, change) => {
                FilesDone::Changed(ticket, change.run(connection).await)
            }
        }
    }
}

struct ToDelete {
    paths: Vec<String>,
    folders: Vec<String>,
    asking: Option<u64>,
    is_asked: bool,
    shown: Deleting,
}

enum Asking {
    OpenPage(String),
    LookAtPage(String),
    CannotOpen { path: String, is_program: bool },
    LeaveTransfers,
    TooLarge(TooLarge),
}

#[derive(Default)]
struct Open {
    times_asked: u64,
    browsing: Browsing,
    to_show: Option<String>,
    outside: Option<String>,
    protected: Option<String>,
    asking: Option<Asking>,
    agreed_pages: BTreeSet<String>,
    naming: Option<Naming>,
    picking: Option<Picking>,
    placing: Option<Placing>,
    measuring: Option<(u64, String, Vec<PathBuf>)>,
    measuring_is_sent: bool,
    to_measure: VecDeque<(String, Vec<PathBuf>)>,
    deleting: Option<ToDelete>,
    changing: Option<(u64, ToChange)>,
    to_change: Option<ToChange>,
    makes_folder_for_picking: bool,
    left: Option<ToChange>,
    outcome: Option<FilesOutcome>,
}

struct ToDownload {
    path: String,
    is_folder: bool,
    size: u64,
}

impl ToDownload {
    fn unlisted(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            is_folder: false,
            size: 0,
        }
    }
}

impl From<&FileItem> for ToDownload {
    fn from(item: &FileItem) -> Self {
        Self {
            path: item.path.clone(),
            is_folder: item.is_folder,
            size: item.size.unwrap_or_default(),
        }
    }
}

#[derive(Clone, Copy)]
struct Limits {
    upload: u64,
    download: u64,
    is_relayed: bool,
}

#[derive(Clone, Copy)]
enum Way {
    Upload,
    Download,
}

struct Kept {
    host: HostId,
    is_allowed: bool,
    placement: Option<WindowPlacement>,
    open: Option<Open>,
    was_reached: bool,
    limits: Option<Limits>,
    roots: AllowedFolders,
    roots_due: bool,
    roots_under_way: bool,
}

impl Kept {
    fn new(host: HostId) -> Self {
        Self {
            host,
            is_allowed: false,
            placement: None,
            open: None,
            was_reached: false,
            limits: None,
            roots: AllowedFolders::default(),
            roots_due: true,
            roots_under_way: false,
        }
    }

    fn home(&self) -> Option<&str> {
        let mut folders = self.roots.folders.iter();
        let home = folders.find(|folder| folder.name == FolderName::Home)?;
        Some(&home.path)
    }

    fn root_of(&self, path: &str) -> Option<&AllowedFolder> {
        let roots = self.roots.folders.iter();
        let roots = roots.filter(|root| is_within(path, &root.path));
        roots.max_by_key(|root| root.path.len())
    }

    fn trail(&self, path: &str) -> Vec<FolderChoice> {
        let Some(root) = self.root_of(path) else {
            return Vec::new();
        };
        let root = FolderChoice {
            path: root.path.clone(),
            name: root.name.clone(),
        };
        trail_from(&root, path)
    }

    fn is_too_large<'a>(&mut self, sizes: impl Iterator<Item = (&'a str, u64)>, way: Way) -> bool {
        let Some(limits) = self.limits else {
            return false;
        };
        let limit = match way {
            Way::Upload => limits.upload,
            Way::Download => limits.download,
        };
        let mut large = sizes.filter(|(_, size)| *size > limit);
        let Some((name, size)) = large.next() else {
            return false;
        };
        let told = TooLarge {
            name: name.to_owned(),
            count: large.count() + 1,
            size,
            limit,
            is_relayed: limits.is_relayed,
        };
        if let Some(open) = &mut self.open {
            open.asking = Some(Asking::TooLarge(told));
        }
        true
    }

    fn settle_place(&mut self) {
        if !self.roots.is_known || !self.is_allowed {
            return;
        }
        let Some(to_show) = self.open.as_mut().map(|open| open.to_show.take()) else {
            return;
        };
        let first = self.roots.folders.first().map(|root| root.path.clone());
        let home = self.home().map(str::to_owned);
        let expanded = to_show.map(|path| match (path.strip_prefix("~/"), &home) {
            (Some(below), Some(home)) => inside(home, below),
            _ => path,
        });
        let reached = expanded.map(|path| {
            let root = self.root_of(&path).map(|root| root.path.clone());
            (path, root)
        });
        let Some(open) = &mut self.open else { return };
        match reached {
            Some((path, Some(root))) => {
                open.outside = None;
                if whole(&path) == whole(&root) {
                    open.browsing.go(root);
                } else {
                    open.browsing.go(folder_of(&path).to_owned());
                    open.browsing.select_when_read([path]);
                }
            }
            Some((path, None)) => open.outside = Some(from_home(&path, home.as_deref())),
            None => {}
        }
        if open.browsing.folder.is_none()
            && let Some(first) = first
        {
            open.browsing.go(first);
        }
    }
}

pub(crate) struct FilesWindows {
    kept: Vec<Kept>,
    transfers: Transfers,
    temporary: TemporaryFiles,
    to_open: Vec<FileToOpen>,
    to_edit: Vec<(HostId, String)>,
    shown_on_page: Option<HostId>,
    tickets: u64,
}

impl FilesWindows {
    pub fn restored(saved: Vec<SavedFiles>, temporary: PathBuf) -> Self {
        let kept = saved.into_iter().map(|saved| Kept {
            is_allowed: saved.is_allowed,
            placement: saved.placement,
            open: saved.is_open.then(Open::default),
            ..Kept::new(saved.host)
        });
        Self {
            kept: kept.collect(),
            transfers: Transfers::default(),
            temporary: TemporaryFiles::within(temporary),
            to_open: Vec::new(),
            to_edit: Vec::new(),
            shown_on_page: None,
            tickets: 0,
        }
    }

    pub fn saved(&self) -> Vec<SavedFiles> {
        let kept = self.kept.iter();
        let kept =
            kept.filter(|kept| kept.is_allowed || kept.open.is_some() || kept.placement.is_some());
        kept.map(|kept| SavedFiles {
            host: kept.host.clone(),
            is_allowed: kept.is_allowed,
            is_open: kept.open.is_some(),
            placement: kept.placement.clone(),
        })
        .collect()
    }

    fn kept(&mut self, host: &HostId) -> &mut Kept {
        let place = self.kept.iter().position(|kept| kept.host == *host);
        let place = place.unwrap_or_else(|| {
            self.kept.push(Kept::new(host.clone()));
            self.kept.len() - 1
        });
        &mut self.kept[place]
    }

    pub fn allow(&mut self, host: &HostId, is_allowed: bool) {
        let kept = self.kept(host);
        kept.is_allowed = is_allowed;
        if is_allowed {
            kept.settle_place();
        } else {
            self.transfers.cancel_all(host);
            let kept = self.kept(host);
            kept.roots = AllowedFolders::default();
            kept.roots_due = true;
            if let Some(open) = &mut kept.open {
                *open = Open::default();
            }
        }
    }

    pub fn told_from_home(&self, host: &HostId, path: &str) -> String {
        let kept = self.kept.iter().find(|kept| kept.host == *host);
        from_home(path, kept.and_then(Kept::home))
    }

    pub fn is_allowed(&self, host: &HostId) -> bool {
        let mut kept = self.kept.iter();
        kept.any(|kept| kept.host == *host && kept.is_allowed)
    }

    pub fn open(&mut self, host: &HostId, path: Option<String>) {
        let kept = self.kept(host);
        kept.roots_due |= kept.open.is_none();
        let open = kept.open.get_or_insert_default();
        open.times_asked += 1;
        if path.is_some() {
            open.to_show = path;
        }
        kept.settle_place();
    }

    pub fn close(&mut self, host: &HostId) {
        let is_transferring = self.transfers.shown(host).iter().any(Transfer::is_active);
        if let Some(open) = &mut self.kept(host).open {
            if is_transferring {
                open.asking = Some(Asking::LeaveTransfers);
            } else {
                self.kept(host).open = None;
                self.transfers.clear(host);
            }
        }
    }

    pub fn place_window(&mut self, host: &HostId, placement: WindowPlacement) {
        self.kept(host).placement = Some(placement);
    }

    pub fn show_on_page(&mut self, host: Option<HostId>) {
        if let Some(host) = host
            .as_ref()
            .filter(|host| self.shown_on_page.as_ref() != Some(host))
        {
            self.kept(host).roots_due = true;
        }
        self.shown_on_page = host;
    }

    pub fn reload(&mut self, host: &HostId) {
        let kept = self.kept(host);
        kept.roots_due |= !kept.roots_under_way;
        if let Some(open) = &mut kept.open {
            open.browsing.reload_if_idle();
        }
    }

    pub fn reload_folder(&mut self, host: &HostId, folder: &str) {
        let kept = self.kept.iter_mut().find(|kept| kept.host == *host);
        if let Some(open) = kept.and_then(|kept| kept.open.as_mut())
            && open.browsing.folder.as_deref() == Some(folder)
        {
            open.browsing.reload();
        }
    }

    pub fn act(&mut self, host: &HostId, act: FilesAct, hosts: &Hosts, language: Language) {
        if act == FilesAct::Allow {
            return self.allow(host, true);
        }
        let connection = hosts.reached(host);
        let has = |capability| {
            let connection = connection.as_ref();
            connection.is_some_and(|connection| connection.supports(capability))
        };
        let can_choose = has(Capability::SameNameChoices);
        let may_change = hosts.may_tend(host).is_ok();
        let may_transfer = match &act {
            FilesAct::TryTransferAgain(id) => may_change || !self.transfers.is_upload(*id),
            _ => true,
        };
        let kept = self.kept(host);
        if !kept.is_allowed || !may_transfer {
            return;
        }
        let folder = kept
            .open
            .as_ref()
            .and_then(|open| open.browsing.folder.clone());
        let trail = folder.map(|folder| kept.trail(&folder)).unwrap_or_default();
        let up = trail.len().checked_sub(2);
        let up = up.map(|above| trail[above].path.clone());
        let is_inside = |path: &str| kept.root_of(path).is_some();
        let is_inside = match &act {
            FilesAct::Go(path) | FilesAct::PlaceIn(path) | FilesAct::Unfold(path, _) => {
                is_inside(path)
            }
            _ => true,
        };
        let Some(open) = kept.open.as_mut().filter(|_| is_inside) else {
            return;
        };
        if act.leaves_what_was_told() {
            open.protected = None;
        }
        let browsing = &mut open.browsing;
        let is_free = open.changing.is_none() && open.to_change.is_none();
        match act {
            FilesAct::Allow => {}
            FilesAct::Go(path) => {
                open.outside = None;
                browsing.go(path);
            }
            FilesAct::GoBack => browsing.go_back(),
            FilesAct::GoForward => browsing.go_forward(),
            FilesAct::GoUp => {
                if let Some(up) = up {
                    browsing.go(up);
                }
            }
            FilesAct::Sort(sort) => browsing.sort(sort),
            FilesAct::Search(search) => browsing.search(search.into_text()),
            FilesAct::Select(select) => {
                browsing.arrange(language);
                browsing.select(select);
            }
            FilesAct::LoadMore => browsing.load_more(),
            FilesAct::Reload => {
                kept.roots_due |= !kept.roots_under_way;
                browsing.reload_if_idle();
            }
            FilesAct::DismissOutside => open.outside = None,
            FilesAct::DismissProtected => {}
            FilesAct::Open(path) => self.open_item(host, &path, false),
            FilesAct::OpenSelected => {
                let selected = browsing.selected_items();
                let has_one = selected.len() == 1;
                for item in selected {
                    if has_one || !item.is_folder {
                        self.open_item(host, &item.path, false);
                    }
                }
            }
            FilesAct::QuickLook { can_preview } => {
                let item = browsing.selected_items().into_iter();
                let item = item.filter(|item| !item.is_folder);
                if let Some(item) = item.take(1).next() {
                    self.open_item(host, &item.path, can_preview);
                }
            }
            FilesAct::Download { paths, into } => {
                let roots = &kept.roots.folders;
                let is_inside = |path: &str| roots.iter().any(|root| is_within(path, &root.path));
                let items = paths.iter().filter_map(|path| match browsing.item(path) {
                    Some(item) => Some(ToDownload::from(item)),
                    None => is_inside(path).then(|| ToDownload::unlisted(path)),
                });
                let items = items.collect();
                self.download(host, items, &into);
            }
            FilesAct::NewFolder => {
                if may_change
                    && is_free
                    && let Some(folder) = browsing.folder.clone()
                {
                    let name = Text::UntitledFolder.in_language(language).to_owned();
                    open.makes_folder_for_picking = false;
                    open.to_change = Some(ToChange::CreateFolder { folder, name });
                }
            }
            FilesAct::Rename(path) => {
                if may_change
                    && is_free
                    && let Some(item) = browsing.item(&path)
                {
                    open.naming = Some(Naming {
                        name: name_of(&item.path).to_owned(),
                        path,
                        is_under_way: false,
                        trouble: None,
                    });
                }
            }
            FilesAct::Name(name) => {
                if may_change {
                    open.name(name.into_text());
                }
            }
            FilesAct::CancelNaming => {
                open.naming.take_if(|naming| !naming.is_under_way);
            }
            FilesAct::PickDestination { copies } => {
                let selected = browsing.selected_items();
                if may_change && is_free && !selected.is_empty() {
                    let items = selected.iter().map(ToPlace::of).collect();
                    open.picking = Some(Picking::new(copies, items, &trail));
                }
            }
            FilesAct::PlaceIn(path) => {
                if let Some(picking) = &mut open.picking {
                    picking.choose(path);
                }
            }
            FilesAct::Unfold(path, is_unfolded) => {
                if let Some(picking) = &mut open.picking {
                    picking.unfold(&path, is_unfolded);
                }
            }
            FilesAct::NewFolderIn(name) => {
                let name = name.into_text().trim().to_owned();
                if may_change
                    && is_free
                    && let Some(picking) = &mut open.picking
                {
                    if is_file_name(&name) {
                        let folder = picking.chosen.clone();
                        open.makes_folder_for_picking = true;
                        open.to_change = Some(ToChange::CreateFolder { folder, name });
                    } else {
                        picking.trouble = Some(FilesTrouble::InvalidName);
                    }
                }
            }
            FilesAct::Place => {
                if may_change
                    && is_free
                    && let Some(picking) = open.picking.take_if(|picking| picking.can_choose())
                {
                    let placement = if picking.copies {
                        crate::Placement::Copy
                    } else {
                        crate::Placement::Move
                    };
                    let (into, items) = (picking.chosen, picking.items);
                    open.placing = Some(Placing::new(placement, &into, items, can_choose));
                }
            }
            FilesAct::CancelPlacing => {
                open.picking = None;
                open.placing = None;
            }
            FilesAct::AnswerSameName {
                choice,
                for_the_rest,
            } => {
                let needs_update = |placing: &Placing| {
                    let question = placing.question();
                    question.is_some_and(|question| question.needs_update)
                };
                if connection.is_none() {
                    if open.placing.as_ref().is_some_and(needs_update) {
                        open.give_up_placing(FilesTrouble::Offline);
                    }
                } else if let Some(placing) = &mut open.placing {
                    placing.choose(choice, for_the_rest);
                }
            }
            FilesAct::Delete => {
                let selected = browsing.selected_items();
                if may_change
                    && is_free
                    && let Some(first) = selected.first()
                {
                    open.deleting = Some(ToDelete {
                        paths: selected.iter().map(|item| item.path.clone()).collect(),
                        folders: selected
                            .iter()
                            .filter(|item| item.is_folder)
                            .map(|item| item.path.clone())
                            .collect(),
                        asking: None,
                        is_asked: false,
                        shown: Deleting {
                            name: first.name.clone(),
                            items: selected.len(),
                            is_folder: first.is_folder,
                            has_folder: selected.iter().any(|item| item.is_folder),
                            names: selected.iter().map(|item| item.name.clone()).collect(),
                            files: 0,
                            folders: 0,
                            is_counting: true,
                            trouble: None,
                        },
                    });
                }
            }
            FilesAct::Answer(agrees) => self.answer(host, agrees, hosts.may_tend(host).err()),
            FilesAct::DismissOutcome => {
                open.outcome = None;
                open.left = None;
            }
            FilesAct::TryRestAgain => {
                if may_change && is_free {
                    open.outcome = None;
                    open.to_change = open.left.take();
                }
            }
            FilesAct::Upload { from, into } => {
                let into = into.filter(|into| browsing.item(into).is_some_and(|to| to.is_folder));
                if may_change
                    && has(Capability::FolderUploads)
                    && let Some(into) = into.or(browsing.folder.clone())
                {
                    let goes_on = open.measuring.is_some()
                        || open.placing.is_some()
                        || open.asking.is_some()
                        || !open.to_measure.is_empty();
                    if !goes_on {
                        open.outcome
                            .take_if(|told| told.change == FileChange::Upload);
                    }
                    open.to_measure.push_back((into, from));
                }
            }
            FilesAct::CancelTransfer(id) => self.transfers.cancel(id),
            FilesAct::TryTransferAgain(id) => match self.transfers.take_failed_opening(id) {
                Some((path, how)) => self.fetch(host, &path, how),
                None => self.transfers.try_again(id),
            },
            FilesAct::DismissTransfer(id) => self.transfers.dismiss(id),
            FilesAct::ClearTransfers => self.transfers.clear(host),
            FilesAct::CancelAllTransfers => self.transfers.cancel_all(host),
        }
    }

    fn answer(&mut self, host: &HostId, agrees: bool, blocked: Option<Blocked>) {
        let relay = self.asks_about_relay(host);
        let Some(open) = self.kept(host).open.as_mut() else {
            return;
        };
        if let Some(deleting) = open.deleting.take() {
            let may_delete = !deleting.shown.is_counting && deleting.shown.trouble.is_none();
            if agrees && may_delete {
                let change = ToChange::Delete {
                    paths: deleting.paths,
                    folders: deleting.folders,
                    already: Vec::new(),
                };
                match blocked {
                    None => open.to_change = Some(change),
                    Some(blocked) => {
                        let changed = change.clone().blocked(blocked.into());
                        open.changed(change, changed);
                    }
                }
            }
            return;
        }
        match open.asking.take() {
            Some(Asking::OpenPage(path)) => {
                if agrees {
                    self.fetch(host, &path, OpenHow::Browser);
                }
            }
            Some(Asking::LookAtPage(path)) => {
                if agrees {
                    open.agreed_pages.insert(path.clone());
                    self.fetch(host, &path, OpenHow::QuickLook);
                }
            }
            Some(Asking::CannotOpen { .. } | Asking::TooLarge(_)) => {}
            Some(Asking::LeaveTransfers) if agrees && relay.is_some() => {}
            Some(Asking::LeaveTransfers) => {
                if !agrees {
                    self.transfers.cancel_all(host);
                }
                self.kept(host).open = None;
                self.transfers.clear(host);
            }
            None if relay.is_some() => self.transfers.answer_about_relay(host, agrees),
            None => {}
        }
    }

    fn open_item(&mut self, host: &HostId, path: &str, only_looks: bool) {
        let Some(open) = self.kept(host).open.as_mut() else {
            return;
        };
        let Some(item) = open.browsing.item(path).cloned() else {
            return;
        };
        if item.is_folder {
            open.browsing.go(item.path);
            return;
        }
        let opens = if only_looks {
            OpensAs::looked_at_in_files(name_of(path))
        } else {
            OpensAs::in_files(name_of(path))
        };
        let path_to_ask = path.to_owned();
        match opens {
            OpensAs::Program | OpensAs::Unknown => {
                open.asking = Some(Asking::CannotOpen {
                    path: path_to_ask,
                    is_program: opens == OpensAs::Program,
                });
            }
            OpensAs::Page if only_looks => open.asking = Some(Asking::LookAtPage(path_to_ask)),
            OpensAs::Page => open.asking = Some(Asking::OpenPage(path_to_ask)),
            OpensAs::Text => self.to_edit.push((host.clone(), path_to_ask)),
            OpensAs::Other if only_looks => self.fetch(host, path, OpenHow::QuickLook),
            OpensAs::Other => self.fetch(host, path, OpenHow::DefaultProgram),
        }
    }

    fn fetch(&mut self, host: &HostId, path: &str, how: OpenHow) {
        if self.transfers.is_getting(host, path, how) {
            return;
        }
        let kept = self.kept(host);
        let item = kept.open.as_ref().and_then(|open| open.browsing.item(path));
        let size = item.and_then(|item| item.size).unwrap_or_default();
        if kept.is_too_large([(name_of(path), size)].into_iter(), Way::Download) {
            return;
        }
        let room = self.temporary.room_for(size);
        let trouble = room.is_err().then_some(FilesTrouble::ThisComputer);
        let to_start = ToStart {
            task: Task::download(path, &room.unwrap_or_default()),
            name: name_of(path).to_owned(),
            is_folder: false,
            size,
            files: None,
            opens: Some(how),
            trouble,
        };
        self.transfers.add(host, vec![to_start]);
    }

    fn download(&mut self, host: &HostId, items: Vec<ToDownload>, into: &Path) {
        let kept = self.kept(host);
        let sizes = items.iter().map(|item| (name_of(&item.path), item.size));
        kept.is_too_large(sizes, Way::Download);
        let limit = kept.limits.map_or(u64::MAX, |limits| limits.download);
        let items = items.into_iter().filter(|item| item.size <= limit);
        let items = items.map(|item| ToStart {
            task: Task::download(&item.path, into),
            name: name_of(&item.path).to_owned(),
            is_folder: item.is_folder,
            size: item.size,
            files: None,
            opens: None,
            trouble: None,
        });
        self.transfers.add(host, items.collect());
    }

    fn asks_about_relay(&self, host: &HostId) -> Option<FilesQuestion> {
        let transfers = self.transfers.shown(host);
        let mut asking = transfers
            .iter()
            .filter(|kept| kept.status == crate::TransferStatus::AsksAboutRelay);
        let first = asking.next()?;
        let rest: Vec<_> = asking.collect();
        let sizes = [first].into_iter().chain(rest.iter().copied());
        let sizes = sizes.map(|kept| (kept.total > 0).then_some(kept.total));
        Some(FilesQuestion::UseRelay {
            count: rest.len() + 1,
            name: first.name.clone(),
            size: sizes.sum(),
        })
    }

    pub fn due(&mut self, hosts: &Hosts) -> Vec<Work> {
        self.kept.retain(|kept| hosts.has(&kept.host));
        let mut works = Vec::new();
        for kept in &mut self.kept {
            let connection = hosts.reached(&kept.host);
            let is_reached = connection.is_some();
            if let Some(open) = &mut kept.open {
                open.end_naming_elsewhere();
            }
            if !is_reached {
                self.transfers.give_up_answered(&kept.host);
                if let Some(open) = &mut kept.open
                    && open.placing.as_ref().is_some_and(Placing::waits_to_be_sent)
                {
                    open.give_up_placing(FilesTrouble::Offline);
                }
            }
            if is_reached && !kept.was_reached {
                kept.roots_due = true;
                if let Some(open) = &mut kept.open {
                    open.browsing.reload();
                }
            }
            kept.was_reached = is_reached;
            let host = hosts.shown_as(&kept.host);
            let is_relayed =
                host.is_some_and(|host| host.method_in_use().kind == ConnectionKind::Relay);
            kept.limits = connection.as_ref().map(|connection| Limits {
                upload: connection.upload_limit(),
                download: if is_relayed {
                    RELAY_TRANSFER_LIMIT
                } else {
                    DIRECT_TRANSFER_LIMIT
                },
                is_relayed,
            });
            let Some(connection) = connection else {
                continue;
            };
            let is_on_page = self.shown_on_page.as_ref() == Some(&kept.host);
            let is_needed = kept.open.is_some() || is_on_page && kept.is_allowed;
            let mut duties = Vec::new();
            if is_needed && kept.roots_due && !kept.roots_under_way {
                kept.roots_due = false;
                kept.roots_under_way = true;
                duties.push(FilesDuty::ReadRoots);
            }
            if let Some(open) = kept.open.as_mut().filter(|_| kept.is_allowed) {
                duties.extend(open.due(&mut self.tickets, hosts.may_tend(&kept.host).err()));
            }
            for duty in duties {
                let errand = Errand::Files(kept.host.clone(), duty);
                works.extend(hosts.run(&kept.host, connection.clone(), errand));
            }
        }
        for kept in &mut self.kept {
            let Some(open) = &mut kept.open else { continue };
            let is_upload = |placing: &mut Placing| {
                placing.placement == crate::Placement::Upload && placing.is_settled()
            };
            if let Some(placing) = open.placing.take_if(is_upload) {
                let host = kept.host.clone();
                let items = placing.items.into_iter();
                let items = items.filter_map(|item| item.into_upload(&placing.into));
                self.transfers.add(&host, items.collect());
            }
        }
        works.extend(self.transfers.start(hosts));
        works
    }

    pub fn finished(&mut self, host: &HostId, done: FilesDone, hosts: &Hosts) {
        let connection = hosts.reached(host);
        let can_choose = connection
            .as_ref()
            .is_some_and(|connection| connection.supports(Capability::SameNameChoices));
        let Some(kept) = self.kept.iter_mut().find(|kept| kept.host == *host) else {
            return;
        };
        if let FilesDone::RootsRead(read) = done {
            kept.roots_under_way = false;
            match read {
                Ok(roots) => {
                    kept.roots = AllowedFolders::from(roots);
                    kept.settle_place();
                }
                Err(trouble) => kept.roots.trouble = Some(trouble),
            }
            return;
        }
        let Some(open) = &mut kept.open else { return };
        match done {
            FilesDone::RootsRead(_) => {}
            FilesDone::FolderRead(ticket, page) => open.folder_read(ticket, page),
            FilesDone::CountedForReplacing(ticket, count) => {
                if let Some(placing) = &mut open.placing {
                    placing.counted(ticket, count);
                }
            }
            FilesDone::CountedForDeleting(ticket, counted) => {
                if let Some(deleting) = &mut open.deleting
                    && deleting.asking == Some(ticket)
                {
                    deleting.shown.is_counting = false;
                    match counted {
                        Ok(counted) => {
                            deleting.shown.files = counted.files;
                            deleting.shown.folders = counted.folders;
                        }
                        Err(FilesTrouble::HoldsProtected) => {
                            open.protected = Some(deleting.shown.name.clone());
                            open.deleting = None;
                        }
                        Err(trouble) => deleting.shown.trouble = Some(trouble),
                    }
                }
            }
            FilesDone::Measured(ticket, into, mut measured) => {
                let is_it = |(asked, ..): &mut (u64, String, Vec<PathBuf>)| *asked == ticket;
                if open.measuring.take_if(is_it).is_none() {
                    return;
                }
                let sizes = measured.iter().flatten().flat_map(ToPlace::files);
                kept.is_too_large(sizes, Way::Upload);
                let limit = kept.limits.map_or(u64::MAX, |limits| limits.upload);
                measured.retain(|item| {
                    item.as_ref().is_ok_and(|item| item.size <= limit) || item.is_err()
                });
                if let Some(open) = &mut kept.open {
                    open.measured(&into, measured, can_choose);
                }
            }
            FilesDone::Changed(ticket, changed) => {
                if let Some((_, change)) = open.changing.take_if(|(asked, _)| *asked == ticket) {
                    open.changed(change, changed);
                }
            }
        }
    }

    pub fn heard(&mut self, id: TransferId, news: TransferNews) {
        let Some(finished) = self.transfers.heard(id, news) else {
            if let Some(host) = self.transfers.asks_about_relay(id)
                && self.kept(&host).open.is_none()
            {
                self.open(&host, None);
            }
            return;
        };
        if let Some(folder) = &finished.folder {
            self.reload_folder(&finished.host, folder);
        }
        if let Some(Fetched { from, place, how }) = finished.opens {
            let open = &mut self.kept(&finished.host).open;
            let is_agreed = open
                .as_mut()
                .is_some_and(|open| open.agreed_pages.remove(&from));
            let asking = match (holds(&place), how) {
                (Holds::Program, _) => Some(Asking::CannotOpen {
                    path: from,
                    is_program: true,
                }),
                (Holds::Page, OpenHow::DefaultProgram) => Some(Asking::OpenPage(from)),
                (Holds::Page, OpenHow::QuickLook) if !is_agreed => Some(Asking::LookAtPage(from)),
                _ => None,
            };
            if let Some(asking) = asking {
                fs::remove_file(&place).ok();
                if self.kept(&finished.host).open.is_none() {
                    self.open(&finished.host, None);
                }
                if let Some(open) = &mut self.kept(&finished.host).open {
                    open.asking = Some(asking);
                }
                return;
            }
            self.to_open.push(FileToOpen {
                host: finished.host.clone(),
                path: place,
                how,
            });
        }
        if let Some(outcome) = self.transfers.take_outcome(&finished.host)
            && let Some(open) = &mut self.kept(&finished.host).open
        {
            open.outcome = Some(outcome);
        }
    }

    pub fn take_to_open(&mut self) -> Vec<FileToOpen> {
        std::mem::take(&mut self.to_open)
    }

    pub fn take_to_edit(&mut self) -> Vec<(HostId, String)> {
        std::mem::take(&mut self.to_edit)
    }

    pub fn transfers_under_way(&self) -> usize {
        self.transfers.under_way()
    }

    pub fn folder_uploads_under_way(&self) -> usize {
        self.transfers.folder_uploads_under_way()
    }

    pub fn cancel_everything(&mut self) {
        let hosts: Vec<_> = self.kept.iter().map(|kept| kept.host.clone()).collect();
        for host in hosts {
            self.transfers.cancel_all(&host);
        }
    }

    pub fn forget(&mut self, host: &HostId) {
        self.kept.retain(|kept| kept.host != *host);
        self.transfers.forget(host);
    }

    pub fn allowed_on_page(&self) -> AllowedFolders {
        let shown = self.shown_on_page.as_ref();
        let mut kept = self.kept.iter();
        let kept = kept.find(|kept| Some(&kept.host) == shown);
        kept.map(|kept| kept.roots.clone()).unwrap_or_default()
    }

    pub fn shown(&mut self, hosts: &Hosts, language: Language) -> Vec<FilesWindow> {
        let mut windows = Vec::new();
        for place in 0..self.kept.len() {
            let kept = &mut self.kept[place];
            if let Some(open) = &mut kept.open {
                open.browsing.arrange(language);
            }
            let kept = &self.kept[place];
            let Some(open) = &kept.open else { continue };
            let connection = hosts.reached(&kept.host);
            let has = |capability| {
                let connection = connection.as_ref();
                connection.is_none_or(|connection| connection.supports(capability))
            };
            let host = hosts.shown_as(&kept.host);
            let browsing = &open.browsing;
            let trail = browsing.folder.as_deref().map(|folder| kept.trail(folder));
            let trail = trail.unwrap_or_default();
            let transfers = self.transfers.shown(&kept.host);
            windows.push(FilesWindow {
                host: kept.host.clone(),
                host_name: host.map(|host| host.name).unwrap_or_default(),
                placement: kept.placement.clone(),
                times_asked: open.times_asked,
                is_allowed: kept.is_allowed,
                is_reached: connection.is_some(),
                is_read_only: hosts.is_read_only(&kept.host),
                is_too_old: !has(Capability::FileManagement),
                allowed: kept.roots.clone(),
                folder: browsing.folder.clone(),
                can_go_up: trail.len() > 1,
                trail,
                items: browsing.items.clone(),
                total: browsing.total(),
                has_more: browsing.has_more(),
                is_read: browsing.is_read(),
                is_loading: browsing.is_loading() || kept.roots_under_way && !kept.roots.is_known,
                is_loading_more: browsing.is_loading_more(),
                is_loading_rest: connection.is_some() && browsing.is_loading_rest(),
                trouble: browsing.trouble,
                outside: open.outside.clone(),
                selected: browsing.selected.clone(),
                at: browsing.at.clone(),
                sort: browsing.sort,
                search: browsing.search.clone(),
                can_go_back: browsing.can_go_back(),
                can_go_forward: browsing.can_go_forward(),
                naming: open.naming.clone(),
                destination: open.picking.as_ref().map(|picking| {
                    let roots = kept.roots.folders.iter();
                    picking.shown(roots.map(|root| FolderChoice {
                        path: root.path.clone(),
                        name: root.name.clone(),
                    }))
                }),
                question: open
                    .question(transfers.iter().filter(|kept| kept.is_active()).count())
                    .or_else(|| self.asks_about_relay(&kept.host)),
                under_way: open.changing.as_ref().map(|(_, under_way)| {
                    let (change, count) = under_way.change();
                    let into = under_way.into().map(|into| name_of(into).to_owned());
                    FilesUnderWay {
                        change,
                        count,
                        into,
                    }
                }),
                outcome: open.outcome.clone(),
                protected: open.protected.clone(),
                transfers,
                takes_uploads: has(Capability::FolderUploads),
            });
        }
        windows
    }
}

impl Open {
    fn question(&self, active: usize) -> Option<FilesQuestion> {
        if let Some(deleting) = &self.deleting {
            return Some(FilesQuestion::Delete(deleting.shown.clone()));
        }
        if let Some(question) = self.placing.as_ref().and_then(Placing::question) {
            return Some(FilesQuestion::SameName(question));
        }
        match self.asking.as_ref()? {
            Asking::OpenPage(path) => Some(FilesQuestion::OpenPage(name_of(path).to_owned())),
            Asking::LookAtPage(path) => Some(FilesQuestion::LookAtPage(name_of(path).to_owned())),
            Asking::CannotOpen { path, is_program } => Some(FilesQuestion::CannotOpen {
                path: path.clone(),
                name: name_of(path).to_owned(),
                is_program: *is_program,
            }),
            Asking::LeaveTransfers => Some(FilesQuestion::LeaveTransfers(active)),
            Asking::TooLarge(told) => Some(FilesQuestion::TooLarge(told.clone())),
        }
    }

    fn name(&mut self, name: String) {
        let Some(naming) = &mut self.naming else {
            return;
        };
        let name = name.trim().to_owned();
        if naming.is_under_way {
            return;
        }
        if name.is_empty() || name == name_of(&naming.path) {
            self.naming = None;
            return;
        }
        naming.name.clone_from(&name);
        if !is_file_name(&name) {
            naming.trouble = Some(FilesTrouble::InvalidName);
            return;
        }
        if self.browsing.item(&naming.path).is_none() {
            self.naming = None;
            return;
        }
        if self.browsing.has_named(&name) {
            naming.trouble = Some(FilesTrouble::Exists);
            return;
        }
        naming.trouble = None;
        naming.is_under_way = true;
        self.to_change = Some(ToChange::Rename {
            path: naming.path.clone(),
            name,
        });
    }

    fn due(&mut self, tickets: &mut u64, blocked: Option<Blocked>) -> Vec<FilesDuty> {
        let mut duties = Vec::new();
        let mut read = |asked: Option<(u64, ToReadFolder)>| {
            duties.extend(asked.map(|(ticket, read)| FilesDuty::ReadFolder(ticket, read)));
        };
        read(self.browsing.ask(tickets));
        if let Some(picking) = &mut self.picking {
            for asked in picking.ask(tickets) {
                read(Some(asked));
            }
        }
        if let Some(placing) = &mut self.placing {
            read(placing.ask(tickets));
            let count = placing.wants_count(tickets);
            duties.extend(count.map(|(ticket, path)| FilesDuty::CountForReplacing(ticket, path)));
        }
        if let Some(deleting) = &mut self.deleting
            && !deleting.is_asked
        {
            *tickets += 1;
            deleting.is_asked = true;
            deleting.asking = Some(*tickets);
            duties.push(FilesDuty::CountForDeleting(
                *tickets,
                deleting.paths.clone(),
            ));
        }
        if self.measuring.is_none()
            && self.placing.is_none()
            && self.asking.is_none()
            && let Some((into, paths)) = self.to_measure.pop_front()
        {
            self.measuring_is_sent = false;
            self.measuring = Some((0, into, paths));
        }
        if let Some((ticket, into, paths)) = &mut self.measuring
            && !self.measuring_is_sent
        {
            *tickets += 1;
            *ticket = *tickets;
            self.measuring_is_sent = true;
            let paths = std::mem::take(paths);
            duties.push(FilesDuty::Measure(*ticket, into.clone(), paths));
        }
        let is_change = |placing: &mut Placing| {
            placing.placement != crate::Placement::Upload && placing.is_settled()
        };
        if let Some(placing) = self.placing.take_if(is_change) {
            self.to_change = placing.into_change();
        }
        if let Some(change) = self.to_change.take() {
            *tickets += 1;
            self.outcome = None;
            self.left = None;
            match blocked {
                None => {
                    self.changing = Some((*tickets, change.clone()));
                    duties.push(FilesDuty::Change(*tickets, change));
                }
                Some(blocked) => {
                    let changed = change.clone().blocked(blocked.into());
                    self.changed(change, changed);
                }
            }
        }
        duties
    }

    fn folder_read(&mut self, ticket: u64, page: FolderPage) {
        if self.browsing.is_waiting_for(ticket) {
            return self.browsing.hear(page);
        }
        if let Some(picking) = &mut self.picking
            && picking.is_waiting_for(ticket)
        {
            return picking.hear(ticket, page);
        }
        if let Some(placing) = &mut self.placing
            && placing.is_waiting_for(ticket)
            && let Err(trouble) = placing.hear(page)
        {
            self.give_up_placing(trouble);
        }
    }

    fn give_up_placing(&mut self, trouble: FilesTrouble) {
        let Some(placing) = self.placing.take() else {
            return;
        };
        let change = match placing.placement {
            crate::Placement::Upload => FileChange::Upload,
            crate::Placement::Copy => FileChange::Copy,
            crate::Placement::Move => FileChange::Move,
        };
        let mut outcome = FilesOutcome::of(change);
        for item in &placing.items {
            outcome.not_done(&item.name, trouble);
        }
        self.outcome = Some(outcome);
        self.left = None;
    }

    fn end_naming_elsewhere(&mut self) {
        let folder = self.browsing.folder.as_deref().map(whole);
        self.naming
            .take_if(|naming| Some(whole(folder_of(&naming.path))) != folder);
    }

    fn measured(
        &mut self,
        into: &str,
        measured: Vec<Result<ToPlace, (String, FilesTrouble)>>,
        can_choose: bool,
    ) {
        let before = self.outcome.take();
        let before = before.filter(|told| told.change == FileChange::Upload);
        let mut outcome = before.unwrap_or_else(|| FilesOutcome::of(FileChange::Upload));
        let mut items = Vec::new();
        for item in measured {
            match item {
                Ok(item) => items.push(item),
                Err((name, trouble)) => outcome.not_done(&name, trouble),
            }
        }
        self.outcome = outcome.is_worth_telling().then_some(outcome);
        if !items.is_empty() {
            let placement = crate::Placement::Upload;
            self.placing = Some(Placing::new(placement, into, items, can_choose));
        }
    }

    fn changed(&mut self, change: ToChange, changed: Changed) {
        let Changed {
            mut outcome,
            placed,
        } = changed;
        change.counts_what_went_before(&mut outcome);
        let was_done = outcome.done > 0;
        self.left = change.what_is_left(&outcome);
        outcome.can_try_again = self.left.is_some();
        match outcome.change {
            FileChange::Rename => {
                let trouble = outcome.not_done.first().map(|item| item.trouble);
                match (&mut self.naming, trouble) {
                    (Some(naming), Some(trouble)) if trouble != FilesTrouble::Unsure => {
                        naming.is_under_way = false;
                        naming.trouble = Some(trouble);
                    }
                    (naming, Some(_)) => {
                        *naming = None;
                        self.outcome = Some(outcome);
                    }
                    (naming, None) => *naming = None,
                }
            }
            FileChange::CreateFolder if self.picking.is_some() => {
                let trouble = outcome.not_done.first().map(|item| item.trouble);
                if let Some(picking) = &mut self.picking {
                    match placed.first() {
                        Some(path) => picking.was_made(path.clone()),
                        None => picking.trouble = trouble,
                    }
                }
            }
            FileChange::CreateFolder => {
                if outcome.not_done.is_empty() && self.makes_folder_for_picking {
                    self.naming = None;
                } else if outcome.not_done.is_empty() {
                    self.naming = placed.first().map(|path| Naming {
                        name: name_of(path).to_owned(),
                        path: path.clone(),
                        is_under_way: false,
                        trouble: None,
                    });
                } else {
                    self.outcome = Some(outcome);
                }
            }
            _ => self.outcome = outcome.is_worth_telling().then_some(outcome),
        }
        if was_done {
            let folder = self.browsing.folder.as_deref();
            let here = placed.into_iter();
            let here = here.filter(|path| Some(folder_of(path)) == folder);
            let here: Vec<_> = here.collect();
            self.browsing.select_when_read(here);
        }
        self.browsing.reload();
    }
}

impl From<AllowedRoots> for AllowedFolders {
    fn from(allowed: AllowedRoots) -> Self {
        let roots = allowed.roots;
        let home = roots.iter().find(|root| root.is_default);
        let home = home.map(|root| root.path.clone());
        let folders = roots.into_iter().map(|root| AllowedFolder {
            shown: from_home(&root.path, home.as_deref()),
            name: if root.is_default {
                FolderName::Home
            } else {
                FolderName::Named(name_of(&root.path).to_owned())
            },
            path: root.path,
        });
        Self {
            is_known: true,
            folders: folders.collect(),
            add_command: allowed.add_command,
            trouble: None,
        }
    }
}
