use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use purrdr_relay_client::{
    Capability, Connection, RelayQuota, SameName, SameNameOutcome, SkipReason, Skipped,
    TransferProgress,
};
use tokio::time::Instant;

use crate::elsewhere_mark::mark_as_from_elsewhere;
use crate::file_paths::name_of;
use crate::host_book::Hosts;
use crate::opening::OpenHow;
use crate::runner::{Hold, Work};
use crate::services::{Event, Reporter};
use crate::{FileChange, FilesOutcome, FilesTrouble, HostId, NotDone};

const AT_ONCE: usize = 2;
const BETWEEN_NEWS: Duration = Duration::from_millis(100);
const BEFORE_ESTIMATING: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TransferId(pub(crate) u64);

#[derive(Clone, PartialEq, Eq)]
pub struct Transfer {
    pub id: TransferId,
    pub batch: u64,
    pub name: String,
    pub is_upload: bool,
    pub is_folder: bool,
    pub arrives_whole: bool,
    pub replaces: bool,
    pub files: Option<u64>,
    pub is_to_open: bool,
    pub done: u64,
    pub total: u64,
    pub time_left: Option<Duration>,
    pub has_started: bool,
    pub is_given_up: bool,
    pub status: TransferStatus,
}

#[derive(Clone, PartialEq, Eq)]
pub enum TransferStatus {
    Waiting,
    AsksAboutRelay,
    UnderWay,
    Done {
        place: Option<PathBuf>,
        kept_as: Option<String>,
        left_out: Vec<NotDone>,
    },
    Failed(FilesTrouble),
}

impl Transfer {
    pub fn is_active(&self) -> bool {
        matches!(
            self.status,
            TransferStatus::Waiting | TransferStatus::AsksAboutRelay | TransferStatus::UnderWay
        )
    }

    pub fn has_failed(&self) -> bool {
        matches!(self.status, TransferStatus::Failed(_))
    }

    pub fn can_try_again(&self) -> bool {
        self.has_failed() && !self.is_unsure() && !self.is_given_up
    }

    pub fn is_unsure(&self) -> bool {
        self.status == TransferStatus::Failed(FilesTrouble::Unsure)
    }

    pub fn left_nothing_behind(&self) -> bool {
        let was_cut_off = matches!(
            self.status,
            TransferStatus::Failed(FilesTrouble::Offline | FilesTrouble::Interrupted)
        );
        self.is_upload && (!self.is_folder || self.arrives_whole) && was_cut_off
    }

    pub fn had_its_part_removed(&self) -> bool {
        let is_part = self.done > 0 && self.done < self.total;
        self.has_failed() && !self.is_upload && !self.is_folder && is_part
    }

    pub fn may_leave_a_part(&self) -> bool {
        let was_cut_off = match self.status {
            TransferStatus::UnderWay => true,
            TransferStatus::Failed(
                FilesTrouble::Interrupted | FilesTrouble::Offline | FilesTrouble::Unsure,
            ) => self.has_started,
            TransferStatus::Failed(_) => self.done > 0,
            _ => false,
        };
        self.is_upload && self.is_folder && !self.arrives_whole && was_cut_off
    }
}

#[derive(Clone)]
pub(crate) enum Task {
    Upload {
        from: PathBuf,
        folder: String,
        choice: Option<SameName>,
    },
    Download {
        path: String,
        into: PathBuf,
    },
}

pub(crate) struct ToTransfer {
    id: TransferId,
    connection: Arc<Connection>,
    task: Task,
    quota: RelayQuota,
}

pub(crate) enum TransferNews {
    Progress(TransferProgress, Instant),
    Ended(Result<Landed, FilesTrouble>, bool),
}

pub(crate) struct Landed {
    place: Option<PathBuf>,
    name: Option<String>,
    same_name: Option<SameNameOutcome>,
    left_out: Vec<NotDone>,
}

impl Landed {
    fn kept_as(&self) -> Option<String> {
        let is_renamed = self.same_name == Some(SameNameOutcome::KeptBoth);
        self.name.clone().filter(|_| is_renamed)
    }
}

impl ToTransfer {
    pub async fn run(self, reporter: Reporter) {
        let id = self.id;
        let started = Instant::now();
        let mut last_told = started;
        let tell = reporter.clone();
        let progress = move |progress: TransferProgress| {
            let now = Instant::now();
            if now - last_told >= BETWEEN_NEWS || progress.done == progress.total {
                last_told = now;
                tell.report(Event::Transfer(id, TransferNews::Progress(progress, now)));
            }
        };
        let result = match &self.task {
            Task::Upload {
                from,
                folder,
                choice,
            } => {
                let sent = self.connection;
                let sent = sent.upload_to(folder, from, self.quota, *choice, progress);
                sent.await.map(|sent| Landed {
                    place: None,
                    name: Some(name_of(&sent.path).to_owned()),
                    same_name: sent.same_name,
                    left_out: left_out(sent.skipped),
                })
            }
            Task::Download { path, into } => {
                let got = self.connection;
                let got = got.download_to(into, path, self.quota, progress);
                let got = got.await;
                if let Ok(got) = &got {
                    mark_as_from_elsewhere(&got.path).await;
                }
                got.map(|got| Landed {
                    name: got
                        .path
                        .file_name()
                        .map(|name| name.to_string_lossy().into()),
                    place: Some(got.path),
                    same_name: got.same_name,
                    left_out: left_out(got.skipped),
                })
            }
        };
        let asks_about_relay =
            result.as_ref().err() == Some(&purrdr_relay_client::Error::RelayQuotaUnconfirmed);
        let result = result.map_err(FilesTrouble::from);
        reporter.report(Event::Transfer(
            id,
            TransferNews::Ended(result, asks_about_relay),
        ));
    }
}

fn left_out(skipped: Vec<Skipped>) -> Vec<NotDone> {
    let skipped = skipped.into_iter().map(|item| NotDone {
        name: item.path,
        deleted: None,
        remaining: None,
        trouble: match item.reason {
            SkipReason::Link => FilesTrouble::IsALink,
            SkipReason::Failed(error) => error.into(),
        },
    });
    skipped.collect()
}

struct Kept {
    host: HostId,
    batch: u64,
    task: Task,
    quota: RelayQuota,
    opens: Option<OpenHow>,
    started: Option<Instant>,
    hold: Option<Hold>,
    same_name: Option<SameNameOutcome>,
    is_skipped: bool,
    shown: Transfer,
}

#[derive(Default)]
pub(crate) struct Transfers {
    kept: Vec<Kept>,
    last_id: u64,
    last_batch: u64,
}

pub(crate) struct Finished {
    pub host: HostId,
    pub folder: Option<String>,
    pub opens: Option<Fetched>,
}

pub(crate) struct Fetched {
    pub from: String,
    pub place: PathBuf,
    pub how: OpenHow,
}

pub(crate) struct ToStart {
    pub task: Task,
    pub name: String,
    pub is_folder: bool,
    pub size: u64,
    pub files: Option<u64>,
    pub opens: Option<OpenHow>,
    pub trouble: Option<FilesTrouble>,
}

impl Transfers {
    pub fn add(&mut self, host: &HostId, batch: Vec<ToStart>) {
        self.last_batch += 1;
        for to_start in batch {
            self.last_id += 1;
            self.kept.push(Kept {
                host: host.clone(),
                batch: self.last_batch,
                quota: RelayQuota::Ask,
                opens: to_start.opens,
                started: None,
                hold: None,
                same_name: None,
                is_skipped: false,
                shown: Transfer {
                    id: TransferId(self.last_id),
                    batch: self.last_batch,
                    name: to_start.name,
                    is_upload: matches!(to_start.task, Task::Upload { .. }),
                    is_folder: to_start.is_folder,
                    arrives_whole: false,
                    replaces: matches!(
                        to_start.task,
                        Task::Upload {
                            choice: Some(SameName::Replace),
                            ..
                        }
                    ),
                    files: to_start.files,
                    is_to_open: to_start.opens.is_some(),
                    done: 0,
                    total: to_start.size,
                    time_left: None,
                    has_started: false,
                    is_given_up: false,
                    status: match to_start.trouble {
                        Some(trouble) => TransferStatus::Failed(trouble),
                        None => TransferStatus::Waiting,
                    },
                },
                task: to_start.task,
            });
        }
    }

    pub fn start(&mut self, hosts: &Hosts) -> Vec<Work> {
        let mut works = Vec::new();
        for place in 0..self.kept.len() {
            let kept = &self.kept[place];
            if kept.shown.status != TransferStatus::Waiting {
                continue;
            }
            let under_way = self.kept.iter().filter(|other| {
                other.host == kept.host && other.shown.status == TransferStatus::UnderWay
            });
            if under_way.count() >= AT_ONCE {
                continue;
            }
            let Some(connection) = hosts.reached(&kept.host) else {
                continue;
            };
            let kept = &mut self.kept[place];
            let hold = Hold::new();
            kept.shown.arrives_whole = kept.shown.is_upload
                && kept.shown.is_folder
                && connection.supports(Capability::WholeFolderUploads);
            let to_transfer = ToTransfer {
                id: kept.shown.id,
                connection,
                task: kept.task.clone(),
                quota: kept.quota,
            };
            works.push(Work::Transfer(to_transfer, hold.held()));
            kept.hold = Some(hold);
            kept.started = None;
            kept.shown.has_started = true;
            kept.shown.status = TransferStatus::UnderWay;
        }
        works
    }

    pub fn heard(&mut self, id: TransferId, news: TransferNews) -> Option<Finished> {
        let kept = self.kept.iter_mut();
        let mut kept = kept.filter(|kept| kept.shown.status == TransferStatus::UnderWay);
        let kept = kept.find(|kept| kept.shown.id == id)?;
        match news {
            TransferNews::Progress(progress, now) => {
                kept.shown.done = progress.done;
                kept.shown.total = progress.total;
                let started = *kept.started.get_or_insert(now);
                kept.shown.time_left = time_left(progress, now - started);
                None
            }
            TransferNews::Ended(result, asks_about_relay) => {
                kept.hold = None;
                kept.shown.time_left = None;
                match result {
                    Ok(landed) => {
                        let is_not_replaced =
                            landed.same_name == Some(SameNameOutcome::NotReplaced);
                        kept.same_name = landed.same_name;
                        kept.is_skipped = landed.same_name == Some(SameNameOutcome::Skipped);
                        kept.shown.done = kept.shown.total;
                        let opens = match (&kept.task, landed.place.clone(), kept.opens) {
                            (Task::Download { path, .. }, Some(place), Some(how)) => {
                                Some(Fetched {
                                    from: path.clone(),
                                    place,
                                    how,
                                })
                            }
                            _ => None,
                        };
                        let first = landed.left_out.first().map(|item| item.trouble);
                        kept.shown.status = if is_not_replaced {
                            TransferStatus::Failed(first.unwrap_or(FilesTrouble::Interrupted))
                        } else {
                            TransferStatus::Done {
                                kept_as: landed.kept_as(),
                                place: landed.place,
                                left_out: landed.left_out,
                            }
                        };
                        Some(Finished {
                            host: kept.host.clone(),
                            folder: kept.folder(),
                            opens,
                        })
                    }
                    Err(_) if asks_about_relay => {
                        kept.shown.has_started = false;
                        kept.shown.status = TransferStatus::AsksAboutRelay;
                        None
                    }
                    Err(trouble) => {
                        kept.shown.status = TransferStatus::Failed(trouble);
                        Some(Finished {
                            host: kept.host.clone(),
                            folder: kept.folder(),
                            opens: None,
                        })
                    }
                }
            }
        }
    }

    pub fn take_outcome(&mut self, host: &HostId) -> Option<FilesOutcome> {
        let of_host = |kept: &&Kept| kept.host == *host;
        let last = self.kept.iter().rfind(of_host)?.batch;
        let mut batch = self.kept.iter_mut().filter(|kept| kept.batch == last);
        let batch: Vec<_> = batch.by_ref().collect();
        if batch.iter().any(|kept| kept.shown.is_active()) {
            return None;
        }
        let mut outcome = FilesOutcome::of(FileChange::Upload);
        for kept in batch {
            if kept.shown.is_upload && !kept.shown.has_failed() {
                outcome.placed(kept.same_name.take());
            }
        }
        (outcome.replaced + outcome.kept_both + outcome.skipped > 0).then_some(outcome)
    }

    pub fn answer_about_relay(&mut self, host: &HostId, agrees: bool) {
        self.kept.retain_mut(|kept| {
            if kept.host != *host || kept.shown.status != TransferStatus::AsksAboutRelay {
                return true;
            }
            kept.quota = RelayQuota::Confirmed;
            kept.shown.status = TransferStatus::Waiting;
            agrees
        });
    }

    pub fn cancel(&mut self, id: TransferId) {
        self.stop(|kept| kept.shown.id == id);
    }

    pub fn cancel_all(&mut self, host: &HostId) {
        self.stop(|kept| kept.host == *host);
    }

    fn stop(&mut self, is_it: impl Fn(&Kept) -> bool) {
        self.kept.retain_mut(|kept| {
            if !is_it(kept) || !kept.shown.is_active() {
                return true;
            }
            let leaves_a_part = kept.shown.may_leave_a_part();
            if leaves_a_part {
                kept.fails(FilesTrouble::Interrupted);
            }
            leaves_a_part
        });
    }

    pub fn give_up_answered(&mut self, host: &HostId) {
        let kept = self.kept.iter_mut().filter(|kept| kept.host == *host);
        let is_not_sent = |kept: &&mut Kept| {
            matches!(
                kept.shown.status,
                TransferStatus::Waiting | TransferStatus::AsksAboutRelay
            )
        };
        for kept in kept.filter(is_not_sent) {
            let is_answered = matches!(
                kept.task,
                Task::Upload {
                    choice: Some(_),
                    ..
                }
            );
            if is_answered {
                kept.shown.is_given_up = true;
                kept.fails(FilesTrouble::Offline);
            }
        }
    }

    pub fn asks_about_relay(&self, id: TransferId) -> Option<HostId> {
        let mut kept = self.kept.iter();
        let kept = kept.find(|kept| kept.shown.id == id)?;
        let asks = kept.shown.status == TransferStatus::AsksAboutRelay;
        asks.then(|| kept.host.clone())
    }

    pub fn is_upload(&self, id: TransferId) -> bool {
        let mut kept = self.kept.iter();
        kept.any(|kept| kept.shown.id == id && kept.shown.is_upload)
    }

    pub fn try_again(&mut self, id: TransferId) {
        let mut kept = self.kept.iter_mut();
        if let Some(kept) = kept.find(|kept| kept.shown.id == id && kept.shown.can_try_again()) {
            kept.shown.done = 0;
            kept.shown.status = TransferStatus::Waiting;
        }
    }

    pub fn take_failed_opening(&mut self, id: TransferId) -> Option<(String, OpenHow)> {
        let mut kept = self.kept.iter();
        let place = kept.position(|kept| kept.shown.id == id && kept.shown.has_failed())?;
        let kept = &self.kept[place];
        let Task::Download { path, .. } = &kept.task else {
            return None;
        };
        let opening = (path.clone(), kept.opens?);
        self.kept.remove(place);
        Some(opening)
    }

    pub fn clear(&mut self, host: &HostId) {
        self.kept
            .retain(|kept| kept.host != *host || kept.shown.is_active());
    }

    pub fn dismiss(&mut self, id: TransferId) {
        self.kept
            .retain(|kept| kept.shown.id != id || kept.shown.is_active());
    }

    pub fn forget(&mut self, host: &HostId) {
        self.kept.retain(|kept| kept.host != *host);
    }

    pub fn shown(&self, host: &HostId) -> Vec<Transfer> {
        let kept = self.kept.iter().filter(|kept| kept.host == *host);
        kept.filter(|kept| !kept.is_skipped)
            .filter(|kept| {
                kept.opens.is_none() || !matches!(kept.shown.status, TransferStatus::Done { .. })
            })
            .map(|kept| kept.shown.clone())
            .collect()
    }

    pub fn under_way(&self) -> usize {
        let kept = self.kept.iter();
        kept.filter(|kept| kept.shown.is_active()).count()
    }

    pub fn folder_uploads_under_way(&self) -> usize {
        let kept = self.kept.iter();
        kept.filter(|kept| kept.shown.is_active() && kept.shown.may_leave_a_part())
            .count()
    }

    pub fn is_getting(&self, host: &HostId, wanted: &str, how: OpenHow) -> bool {
        self.kept.iter().any(|kept| {
            let is_it = matches!(&kept.task, Task::Download { path, .. } if path == wanted);
            is_it && kept.host == *host && kept.opens == Some(how) && kept.shown.is_active()
        })
    }
}

impl Kept {
    fn fails(&mut self, trouble: FilesTrouble) {
        self.hold = None;
        self.shown.time_left = None;
        self.shown.status = TransferStatus::Failed(trouble);
    }

    fn folder(&self) -> Option<String> {
        match &self.task {
            Task::Upload { folder, .. } => Some(folder.clone()),
            Task::Download { .. } => None,
        }
    }
}

impl Task {
    pub fn download(path: &str, into: &Path) -> Self {
        Self::Download {
            path: path.to_owned(),
            into: into.to_owned(),
        }
    }
}

fn time_left(progress: TransferProgress, passed: Duration) -> Option<Duration> {
    if passed < BEFORE_ESTIMATING || progress.done == 0 {
        return None;
    }
    let left = progress.total.saturating_sub(progress.done) as f64 / progress.done as f64;
    Some(Duration::from_secs(
        (passed.as_secs_f64() * left).ceil() as u64
    ))
}
