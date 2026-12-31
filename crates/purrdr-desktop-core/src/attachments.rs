use std::collections::{HashMap, VecDeque};
use std::ffi::OsStr;
use std::fmt;
use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use purrdr_relay_client as relay;

use crate::Blocked;
use crate::cause::{Cause, Refusal};
use crate::counterpart::Counterpart;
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
    Reading,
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
    ChatChanged,
    ReadOnly,
    HostTooOld,
    HostBusy,
    HerdrTrouble,
    UsesQuota,
    Unknown,
}

impl From<Cause> for UploadTrouble {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::Line(_) => Self::Disconnected,
            Cause::Refused(Refusal::ChatChanged) => Self::ChatChanged,
            Cause::Refused(Refusal::ReadOnly) => Self::ReadOnly,
            Cause::HostTooOld => Self::HostTooOld,
            Cause::HostBusy => Self::HostBusy,
            Cause::Herdr(_) => Self::HerdrTrouble,
            _ => Self::Unknown,
        }
    }
}

impl From<Blocked> for UploadTrouble {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::Offline => Self::Disconnected,
            Blocked::ChatClosed => Self::ChatChanged,
            Blocked::ReadOnly => Self::ReadOnly,
            Blocked::HostTooOld => Self::HostTooOld,
            Blocked::Herdr => Self::HerdrTrouble,
            Blocked::NotOffered | Blocked::Source(_) => Self::Unknown,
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

impl Attaching {
    pub fn is_busy(&self) -> bool {
        self.is_uploading || self.is_reading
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
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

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
    to_read: VecDeque<PathBuf>,
    reading: HashMap<AttachmentId, Hold>,
    is_sending: bool,
    sends_to: Counterpart,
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

pub(crate) struct ToRead {
    pub id: AttachmentId,
    pub path: PathBuf,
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
        !self.is_sending && self.reading.is_empty()
    }

    pub fn choose(&mut self, paths: Vec<PathBuf>) {
        self.to_read.extend(paths);
    }

    pub fn next_to_read(&mut self) -> Option<ToRead> {
        if self.room() == 0 {
            if self.reading.is_empty() {
                let left_out = self.to_read.len();
                self.to_read.clear();
                self.leave_out(left_out);
            }
            return None;
        }
        let path = self.to_read.pop_front()?;
        let id = self.put_in(name_of(&path), extension_of(&path), Arc::default());
        let hold = Hold::new();
        let held = hold.held();
        self.reading.insert(id, hold);
        Some(ToRead { id, path, held })
    }

    pub fn was_read(&mut self, id: AttachmentId, read: Result<Arc<[u8]>, NotAttached>) {
        if self.reading.remove(&id).is_none() {
            return;
        }
        match read {
            Ok(content) => {
                if let Some(item) = self.items.iter_mut().find(|item| item.id == id) {
                    item.content = FileContent(content);
                }
            }
            Err(why) => {
                self.items.retain(|item| item.id != id);
                self.not_attached.push_back(why);
            }
        }
    }

    fn room(&self) -> usize {
        MOST.saturating_sub(self.items.len())
    }

    pub fn paste(&mut self, name: String, content: Vec<u8>) {
        let size = content.len() as u64;
        let name: Arc<str> = name.into();
        if size > LARGEST_IMAGE {
            self.not_attached
                .push_back(NotAttached::TooLarge { name, size });
        } else if self.room() == 0 {
            self.leave_out(1);
        } else {
            let extension = extension_of(Path::new(&*name));
            self.put_in(name, extension, content.into());
        }
    }

    fn put_in(
        &mut self,
        name: Arc<str>,
        extension: Option<String>,
        content: Arc<[u8]>,
    ) -> AttachmentId {
        self.last_id += 1;
        self.may_use_quota = false;
        let id = AttachmentId(self.last_id);
        self.items.push(Kept {
            id,
            name,
            extension,
            content: FileContent(content),
            uploaded: None,
            has_failed: false,
        });
        id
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
        self.reading.remove(&id);
        if self.items.is_empty() {
            self.is_sending = false;
            self.may_use_quota = false;
        }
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

    pub fn begin(&mut self, to: Counterpart) {
        self.is_sending = true;
        self.sends_to = to;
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

    pub fn stop_if_changed(&mut self, now: Counterpart) {
        if self.is_sending && self.sends_to.is_another(now) {
            self.give_up(UploadTrouble::ChatChanged);
        }
        self.sends_to.follow(now);
    }

    pub fn give_up(&mut self, trouble: UploadTrouble) {
        if self.is_sending {
            self.trouble = Some(trouble);
        }
        if let Some(ticket) = self.under_way.as_ref().map(|upload| upload.ticket) {
            self.ended(ticket, Err(trouble));
        }
        self.is_sending = false;
    }

    pub fn take_if_all_uploaded(&mut self) -> Option<(Vec<Kept>, Counterpart)> {
        let is_done = self.items.iter().all(|item| item.uploaded.is_some());
        if !self.is_sending || !is_done {
            return None;
        }
        self.is_sending = false;
        self.may_use_quota = false;
        Some((std::mem::take(&mut self.items), self.sends_to))
    }

    pub fn shown(&self) -> Attaching {
        let items = self.items.iter().map(|item| {
            let mut shown = item.shown();
            let upload = self.under_way.as_ref().filter(|it| it.item == item.id);
            if self.reading.contains_key(&item.id) {
                shown.status = UploadStatus::Reading;
            } else if let Some(upload) = upload {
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
            is_reading: !self.reading.is_empty(),
            is_uploading: self.is_sending,
            needs_newer_host: false,
            is_not_offered: false,
        }
    }
}

fn name_of(path: &Path) -> Arc<str> {
    path.file_name()
        .map_or_else(|| path.to_string_lossy(), OsStr::to_string_lossy)
        .into()
}

fn extension_of(path: &Path) -> Option<String> {
    path.extension().and_then(OsStr::to_str).map(str::to_owned)
}

pub(crate) fn unreadable(path: &Path) -> NotAttached {
    NotAttached::Unreadable {
        name: name_of(path),
    }
}

pub(crate) fn read(path: &Path) -> Result<Arc<[u8]>, NotAttached> {
    let extension = extension_of(path);
    let is_image = extension.as_deref().and_then(ImageKind::of).is_some();
    let limit = if is_image {
        LARGEST_IMAGE
    } else {
        LARGEST_FILE
    };
    let too_large = |size: u64| NotAttached::TooLarge {
        name: name_of(path),
        size,
    };
    let cannot_read = |_| unreadable(path);
    let about = std::fs::metadata(path).map_err(cannot_read)?;
    if !about.is_file() {
        return Err(unreadable(path));
    }
    if about.len() > limit {
        return Err(too_large(about.len()));
    }
    let mut content = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut content))
        .map_err(cannot_read)?;
    if content.len() as u64 > limit {
        return Err(too_large(content.len() as u64));
    }
    Ok(content.into())
}
