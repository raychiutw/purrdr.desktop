use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fmt;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use purrdr_relay_client as relay;

use crate::Blocked;
use crate::cause::Cause;
use crate::runner::{Held, Hold};

const MOST: usize = 10;
const MEGABYTE: u64 = 1024 * 1024;
const LARGEST_IMAGE: u64 = 20 * MEGABYTE;
const LARGEST_FILE: u64 = 25 * MEGABYTE;
const NOTICEABLE_QUOTA: u64 = 10 * MEGABYTE;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AttachmentId(u64);

impl From<AttachmentId> for u64 {
    fn from(id: AttachmentId) -> Self {
        id.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
    Webp,
    Heic,
}

impl ImageKind {
    fn of(extension: &str) -> Option<Self> {
        match &*extension.to_lowercase() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "webp" => Some(Self::Webp),
            "heic" => Some(Self::Heic),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum ToAttach {
    Files(Vec<PathBuf>),
    Pasted { name: String, content: Vec<u8> },
}

impl fmt::Debug for ToAttach {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Files(_) => "Files(..)",
            Self::Pasted { .. } => "Pasted(..)",
        })
    }
}

#[derive(Clone)]
pub struct FileContent(Arc<[u8]>);

impl FileContent {
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl PartialEq for FileContent {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for FileContent {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadStatus {
    Waiting,
    Uploading { percent: u8 },
    Uploaded,
    NotUploaded,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Attached {
    pub id: AttachmentId,
    pub name: Arc<str>,
    pub kind: Option<ImageKind>,
    pub content: FileContent,
    pub status: UploadStatus,
}

impl Attached {
    pub fn size(&self) -> u64 {
        self.content.0.len() as u64
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum NotAttached {
    TooLarge { name: Arc<str>, size: u64 },
    TooMany { left_out: usize },
    Unreadable { name: Arc<str> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadTrouble {
    Disconnected,
    Unknown,
}

impl From<Cause> for UploadTrouble {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::Line(_) => Self::Disconnected,
            _ => Self::Unknown,
        }
    }
}

impl From<Blocked> for UploadTrouble {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::Offline => Self::Disconnected,
            Blocked::ReadOnly
            | Blocked::HostTooOld
            | Blocked::ChatClosed
            | Blocked::Herdr
            | Blocked::NotOffered
            | Blocked::Source(_) => Self::Unknown,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct QuotaToUse {
    pub name: Option<Arc<str>>,
    pub count: usize,
    pub size: u64,
}

impl fmt::Debug for QuotaToUse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "QuotaToUse({} bytes)", self.size)
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Attaching {
    pub items: Vec<Attached>,
    pub not_attached: Option<NotAttached>,
    pub trouble: Option<UploadTrouble>,
    pub is_reading: bool,
    pub is_uploading: bool,
    pub needs_newer_host: bool,
    pub is_not_offered: bool,
}

pub fn told_size(size: u64) -> String {
    let (size, unit) = if size < MEGABYTE {
        (size.div_ceil(1024) * 10, "KB")
    } else {
        ((size * 10).div_ceil(MEGABYTE), "MB")
    };
    match size % 10 {
        0 => format!("{} {unit}", size / 10),
        tenth => format!("{}.{tenth} {unit}", size / 10),
    }
}

#[derive(Clone)]
pub(crate) struct Kept {
    id: AttachmentId,
    name: Arc<str>,
    extension: Option<String>,
    content: FileContent,
    uploaded: Option<relay::Attachment>,
    has_failed: bool,
}

impl Kept {
    fn size(&self) -> u64 {
        self.content.0.len() as u64
    }

    fn kind(&self) -> Option<ImageKind> {
        self.extension.as_deref().and_then(ImageKind::of)
    }

    pub fn uploaded(&self) -> Option<&relay::Attachment> {
        self.uploaded.as_ref()
    }

    pub fn shown(&self) -> Attached {
        Attached {
            id: self.id,
            name: self.name.clone(),
            kind: self.kind(),
            content: self.content.clone(),
            status: match (&self.uploaded, self.has_failed) {
                (Some(_), _) => UploadStatus::Uploaded,
                (None, true) => UploadStatus::NotUploaded,
                (None, false) => UploadStatus::Waiting,
            },
        }
    }
}

pub(crate) enum Read {
    File {
        name: Arc<str>,
        extension: Option<String>,
        content: Arc<[u8]>,
    },
    Not(NotAttached),
}

struct Upload {
    ticket: u64,
    item: AttachmentId,
    sent: u64,
    _hold: Hold,
}

#[derive(Default)]
pub(crate) struct Tray {
    items: Vec<Kept>,
    not_attached: VecDeque<NotAttached>,
    trouble: Option<UploadTrouble>,
    reads: usize,
    is_sending: bool,
    may_use_quota: bool,
    under_way: Option<Upload>,
    last_id: u64,
    last_ticket: u64,
}

pub(crate) struct ToUpload {
    pub ticket: u64,
    pub extension: Option<String>,
    pub content: FileContent,
    pub held: Held,
}

impl Tray {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn ids(&self) -> Vec<AttachmentId> {
        self.items.iter().map(|item| item.id).collect()
    }

    pub fn is_sending(&self) -> bool {
        self.is_sending
    }

    pub fn can_send(&self) -> bool {
        !self.is_sending && self.reads == 0
    }

    pub fn begin_reading(&mut self) {
        self.reads += 1;
    }

    pub fn finish_reading(&mut self, read: Vec<Read>) {
        self.reads = self.reads.saturating_sub(1);
        self.add(read);
    }

    pub fn room(&self) -> usize {
        MOST.saturating_sub(self.items.len())
    }

    pub fn add(&mut self, read: Vec<Read>) {
        let mut left_out = 0;
        for read in read {
            match read {
                Read::Not(NotAttached::TooMany { left_out: more }) => left_out += more,
                Read::Not(why) => self.not_attached.push_back(why),
                Read::File { .. } if self.room() == 0 => left_out += 1,
                Read::File {
                    name,
                    extension,
                    content,
                } => {
                    self.last_id += 1;
                    self.may_use_quota = false;
                    self.items.push(Kept {
                        id: AttachmentId(self.last_id),
                        name,
                        extension,
                        content: FileContent(content),
                        uploaded: None,
                        has_failed: false,
                    });
                }
            }
        }
        self.leave_out(left_out);
    }

    fn leave_out(&mut self, left_out: usize) {
        if left_out > 0 {
            self.not_attached
                .push_back(NotAttached::TooMany { left_out });
        }
    }

    pub fn put_back(&mut self, mut items: Vec<Kept>) {
        let left_out = items.len().saturating_sub(self.room());
        items.truncate(self.room());
        for item in &mut items {
            self.last_id += 1;
            item.id = AttachmentId(self.last_id);
        }
        items.append(&mut self.items);
        self.items = items;
        self.leave_out(left_out);
    }

    pub fn remove(&mut self, id: AttachmentId) {
        self.items.retain(|item| item.id != id);
        self.under_way.take_if(|upload| upload.item == id);
        if !self.items.iter().any(|item| item.has_failed) {
            self.trouble = None;
        }
    }

    pub fn dismiss(&mut self) {
        self.not_attached.pop_front();
    }

    pub fn quota_to_use(&self) -> Option<QuotaToUse> {
        let waiting: Vec<_> = self
            .items
            .iter()
            .filter(|it| it.uploaded.is_none())
            .collect();
        let size = waiting.iter().map(|item| item.size()).sum();
        if self.may_use_quota || size < NOTICEABLE_QUOTA {
            return None;
        }
        let name = match &waiting[..] {
            [only] => Some(only.name.clone()),
            _ => None,
        };
        Some(QuotaToUse {
            name,
            count: waiting.len(),
            size,
        })
    }

    pub fn use_quota(&mut self) {
        self.may_use_quota = true;
    }

    pub fn begin(&mut self) {
        self.is_sending = true;
        self.trouble = None;
        for item in &mut self.items {
            item.has_failed = false;
        }
    }

    pub fn next(&mut self) -> Option<ToUpload> {
        if !self.is_sending || self.under_way.is_some() {
            return None;
        }
        let next = self.items.iter().find(|item| item.uploaded.is_none())?;
        self.last_ticket += 1;
        let hold = Hold::new();
        let held = hold.held();
        self.under_way = Some(Upload {
            ticket: self.last_ticket,
            item: next.id,
            sent: 0,
            _hold: hold,
        });
        Some(ToUpload {
            ticket: self.last_ticket,
            extension: next.extension.clone(),
            content: next.content.clone(),
            held,
        })
    }

    pub fn went_on(&mut self, ticket: u64, sent: u64) {
        if let Some(upload) = self.under_way.as_mut().filter(|it| it.ticket == ticket) {
            upload.sent = sent;
        }
    }

    pub fn ended(&mut self, ticket: u64, result: Result<relay::Attachment, UploadTrouble>) {
        let Some(upload) = self.under_way.take_if(|upload| upload.ticket == ticket) else {
            return;
        };
        let item = self.items.iter_mut().find(|item| item.id == upload.item);
        match (item, result) {
            (Some(item), Ok(uploaded)) => item.uploaded = Some(uploaded),
            (Some(item), Err(trouble)) => {
                item.has_failed = true;
                self.is_sending = false;
                self.trouble = Some(trouble);
            }
            (None, _) => {}
        }
    }

    pub fn give_up(&mut self, trouble: UploadTrouble) {
        if let Some(ticket) = self.under_way.as_ref().map(|upload| upload.ticket) {
            self.ended(ticket, Err(trouble));
        }
        self.is_sending = false;
    }

    pub fn take_if_all_uploaded(&mut self) -> Option<Vec<Kept>> {
        let is_done = self.items.iter().all(|item| item.uploaded.is_some());
        if !self.is_sending || !is_done {
            return None;
        }
        self.is_sending = false;
        self.may_use_quota = false;
        Some(std::mem::take(&mut self.items))
    }

    pub fn shown(&self) -> Attaching {
        let items = self.items.iter().map(|item| {
            let mut shown = item.shown();
            let upload = self.under_way.as_ref().filter(|it| it.item == item.id);
            if let Some(upload) = upload {
                let percent = upload.sent * 100 / item.size().max(1);
                shown.status = UploadStatus::Uploading {
                    percent: percent.min(100) as u8,
                };
            } else if self.is_sending && item.uploaded.is_none() {
                shown.status = UploadStatus::Uploading { percent: 0 };
            }
            shown
        });
        Attaching {
            items: items.collect(),
            not_attached: self.not_attached.front().cloned(),
            trouble: self.trouble,
            is_reading: self.reads > 0,
            is_uploading: self.is_sending,
            needs_newer_host: false,
            is_not_offered: false,
        }
    }
}

pub(crate) fn pasted(name: String, content: Vec<u8>) -> Read {
    let size = content.len() as u64;
    let name: Arc<str> = name.into();
    if size > LARGEST_IMAGE {
        return Read::Not(NotAttached::TooLarge { name, size });
    }
    Read::File {
        extension: extension_of(Path::new(&*name)),
        name,
        content: content.into(),
    }
}

pub(crate) fn read(paths: &[PathBuf], room: usize) -> Vec<Read> {
    let mut taken = 0;
    let mut done = Vec::new();
    for (place, path) in paths.iter().enumerate() {
        if taken == room {
            let left_out = paths.len() - place;
            done.push(Read::Not(NotAttached::TooMany { left_out }));
            break;
        }
        let name: Arc<str> = path
            .file_name()
            .map_or_else(|| path.to_string_lossy(), OsStr::to_string_lossy)
            .into();
        let read = read_one(path, &name).unwrap_or(Read::Not(NotAttached::Unreadable { name }));
        taken += usize::from(matches!(read, Read::File { .. }));
        done.push(read);
    }
    done
}

fn extension_of(path: &Path) -> Option<String> {
    path.extension().and_then(OsStr::to_str).map(str::to_owned)
}

fn read_one(path: &Path, name: &Arc<str>) -> io::Result<Read> {
    let extension = extension_of(path);
    let is_image = extension.as_deref().and_then(ImageKind::of).is_some();
    let limit = if is_image {
        LARGEST_IMAGE
    } else {
        LARGEST_FILE
    };
    let too_large = |size| {
        Ok(Read::Not(NotAttached::TooLarge {
            name: name.clone(),
            size,
        }))
    };
    let about = std::fs::metadata(path)?;
    if !about.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if about.len() > limit {
        return too_large(about.len());
    }
    let mut content = Vec::new();
    File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut content)?;
    if content.len() as u64 > limit {
        return too_large(content.len() as u64);
    }
    Ok(Read::File {
        name: name.clone(),
        extension,
        content: content.into(),
    })
}
