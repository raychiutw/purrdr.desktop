use std::fmt;
use std::sync::Arc;

use purrdr_relay_client::{Connection, TEXT_LIMIT, TextFile, TextSave, TextVersion};

use crate::file_paths::{folder_of, inside, is_file_name, name_of};
use crate::files_windows::FilesWindows;
use crate::host_book::Hosts;
use crate::line_endings::Written;
use crate::runner::{Errand, Work};
use crate::{FilesTrouble, HostId, LineEnding, Typed};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EditorId(u64);

#[derive(Clone, Debug, PartialEq)]
pub enum EditorAct {
    Write(Typed),
    Save,
    StartSavingAs,
    SaveAs(Typed),
    CancelSavingAs,
    Reload,
    Check,
    Answer(EditorAnswer),
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditorAnswer {
    Cancel,
    Save,
    Discard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditorQuestion {
    HostChanged,
    DiscardToReload,
    SaveBeforeClosing,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SavingAs {
    pub name: String,
    pub is_under_way: bool,
    pub trouble: Option<FilesTrouble>,
}

#[derive(Clone, PartialEq)]
pub struct TextEditor {
    pub id: EditorId,
    pub host: HostId,
    pub host_name: String,
    pub path: String,
    pub name: String,
    pub folder: String,
    pub text: Arc<str>,
    pub revision: u64,
    pub times_asked: u64,
    pub is_loading: bool,
    pub is_read: bool,
    pub is_read_only: bool,
    pub is_reached: bool,
    pub is_changed: bool,
    pub is_saving: bool,
    pub ending: LineEnding,
    pub size: u64,
    pub trouble: Option<FilesTrouble>,
    pub not_saved: Option<FilesTrouble>,
    pub question: Option<EditorQuestion>,
    pub saving_as: Option<SavingAs>,
    pub last_save: Option<LastSave>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastSave {
    pub number: u64,
    pub is_elsewhere: bool,
}

impl fmt::Debug for TextEditor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TextEditor")
            .field("id", &self.id)
            .field("trouble", &self.trouble)
            .finish_non_exhaustive()
    }
}

impl TextEditor {
    pub fn can_edit(&self) -> bool {
        self.is_read && !self.is_read_only
    }

    pub fn can_save(&self) -> bool {
        self.can_edit() && self.is_changed && !self.is_saving
    }
}

pub(crate) enum EditorDuty {
    Read(String, u64),
    Save(String, String, TextVersion),
    Create(String, String),
}

pub(crate) enum EditorDone {
    Read(u64, Result<TextFile, FilesTrouble>),
    Saved(String, Result<TextSave, FilesTrouble>),
    Created(String, String, Result<TextVersion, FilesTrouble>),
}

impl EditorDuty {
    pub fn leaves_something(&self) -> bool {
        !matches!(self, Self::Read(..))
    }

    pub async fn run(self, connection: &Connection) -> EditorDone {
        match self {
            Self::Read(path, number) => EditorDone::Read(
                number,
                connection
                    .read_text(&path)
                    .await
                    .map_err(FilesTrouble::from),
            ),
            Self::Save(path, text, over) => {
                let saved = connection.save_text(&path, &text, &over).await;
                EditorDone::Saved(text, saved.map_err(FilesTrouble::from))
            }
            Self::Create(path, text) => {
                let created = connection.create_text(&path, &text).await;
                EditorDone::Created(path, text, created.map_err(FilesTrouble::of_a_new_name))
            }
        }
    }
}

struct Kept {
    id: EditorId,
    host: HostId,
    host_name: String,
    path: String,
    written: Written,
    whole: String,
    version: Option<TextVersion>,
    shown: Arc<str>,
    draft: String,
    read_over: Option<String>,
    revision: u64,
    times_asked: u64,
    reading: Reading,
    readings: u64,
    trouble: Option<FilesTrouble>,
    not_saved: Option<FilesTrouble>,
    saving: Option<String>,
    unsure: Option<String>,
    is_checking: bool,
    question: Option<EditorQuestion>,
    saving_as: Option<SavingAs>,
    last_save: Option<LastSave>,
    closes_when_saved: bool,
    to_do: Option<EditorDuty>,
    is_over: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    Due,
    UnderWay,
    Settled,
}

#[derive(Default)]
pub(crate) struct TextEditors {
    kept: Vec<Kept>,
    last: u64,
}

impl TextEditors {
    pub fn open(&mut self, host: &HostId, path: &str) {
        let mut kept = self.kept.iter_mut();
        if let Some(kept) = kept.find(|kept| kept.host == *host && kept.path == path) {
            kept.times_asked += 1;
            return;
        }
        self.last += 1;
        self.kept.push(Kept {
            id: EditorId(self.last),
            host: host.clone(),
            host_name: String::new(),
            path: path.to_owned(),
            written: Written::of(""),
            whole: String::new(),
            version: None,
            shown: Arc::from(""),
            draft: String::new(),
            read_over: None,
            revision: 0,
            times_asked: 0,
            reading: Reading::Due,
            readings: 0,
            trouble: None,
            not_saved: None,
            saving: None,
            unsure: None,
            is_checking: false,
            question: None,
            saving_as: None,
            last_save: None,
            closes_when_saved: false,
            to_do: None,
            is_over: false,
        });
    }

    pub fn act(&mut self, id: EditorId, act: EditorAct, hosts: &Hosts, files: &FilesWindows) {
        let mut kept = self.kept.iter_mut();
        let Some(kept) = kept.find(|kept| kept.id == id) else {
            return;
        };
        let is_allowed = files.is_allowed(&kept.host);
        let may_change = if is_allowed {
            hosts.may_tend(&kept.host).map_err(FilesTrouble::from)
        } else {
            Err(FilesTrouble::TurnedOff)
        };
        match act {
            EditorAct::Write(text) => {
                if kept.version.is_some() && !hosts.is_read_only(&kept.host) {
                    kept.draft = text.into_text();
                }
            }
            EditorAct::Save => kept.save(may_change.map(drop)),
            EditorAct::StartSavingAs => {
                if kept.version.is_some() {
                    kept.question = None;
                    kept.saving_as = Some(SavingAs {
                        name: name_of(&kept.path).to_owned(),
                        is_under_way: false,
                        trouble: None,
                    });
                }
            }
            EditorAct::SaveAs(name) => kept.save_as(name.into_text(), may_change.map(drop)),
            EditorAct::CancelSavingAs => {
                kept.saving_as.take_if(|saving| !saving.is_under_way);
            }
            EditorAct::Reload | EditorAct::Check if !is_allowed => {
                kept.not_saved = Some(FilesTrouble::TurnedOff);
            }
            EditorAct::Reload => {
                if kept.is_changed() {
                    kept.question = Some(EditorQuestion::DiscardToReload);
                } else {
                    kept.read_again();
                }
            }
            EditorAct::Check => {
                if let Some(sent) = kept.unsure.take() {
                    kept.saving = Some(sent);
                    kept.not_saved = None;
                    kept.is_checking = true;
                    kept.reading = Reading::Due;
                }
            }
            EditorAct::Answer(answer) => {
                let question = kept.question.take();
                match (question, answer) {
                    (_, EditorAnswer::Cancel) | (None, _) => {}
                    (Some(EditorQuestion::SaveBeforeClosing), EditorAnswer::Save) => {
                        kept.closes_when_saved = true;
                        kept.save(may_change.map(drop));
                    }
                    (Some(EditorQuestion::SaveBeforeClosing), EditorAnswer::Discard) => {
                        kept.is_over = true;
                    }
                    (Some(_), EditorAnswer::Discard) => kept.read_again(),
                    (Some(_), EditorAnswer::Save) => {}
                }
            }
            EditorAct::Close => {
                if kept.is_changed() {
                    kept.question = Some(EditorQuestion::SaveBeforeClosing);
                } else {
                    kept.is_over = true;
                }
            }
        }
        self.kept.retain(|kept| !kept.is_over);
    }

    pub fn due(&mut self, hosts: &Hosts) -> Vec<Work> {
        let mut works = Vec::new();
        for kept in &mut self.kept {
            if let Some(host) = hosts.shown_as(&kept.host) {
                kept.host_name = host.name;
            }
            let Some(connection) = hosts.reached(&kept.host) else {
                continue;
            };
            let read = (kept.reading == Reading::Due).then(|| {
                kept.reading = Reading::UnderWay;
                kept.readings += 1;
                EditorDuty::Read(kept.path.clone(), kept.readings)
            });
            for duty in [read, kept.to_do.take()].into_iter().flatten() {
                let errand = Errand::EditText(kept.id, duty);
                works.extend(hosts.run(&kept.host, connection.clone(), errand));
            }
        }
        works
    }

    pub fn finished(&mut self, id: EditorId, done: EditorDone) -> Option<(HostId, String)> {
        let mut kept = self.kept.iter_mut();
        let kept = kept.find(|kept| kept.id == id)?;
        let leaves_something = !matches!(done, EditorDone::Read(..));
        let place = (kept.host.clone(), folder_of(&kept.path).to_owned());
        match done {
            EditorDone::Read(number, _)
                if number != kept.readings || kept.reading != Reading::UnderWay => {}
            EditorDone::Read(_, read) if kept.is_checking => kept.checked(read),
            EditorDone::Read(_, read) => {
                kept.reading = Reading::Settled;
                match read {
                    Ok(_) if kept.was_written_since() => {
                        kept.question = Some(EditorQuestion::DiscardToReload);
                    }
                    Ok(file) => kept.take(file),
                    Err(trouble) => kept.trouble = Some(trouble),
                }
            }
            EditorDone::Saved(text, saved) => match saved {
                Ok(TextSave::Saved(version)) => kept.saved(text, version),
                Ok(TextSave::Changed(_)) => {
                    kept.saving = None;
                    kept.closes_when_saved = false;
                    kept.question = Some(EditorQuestion::HostChanged);
                }
                Err(FilesTrouble::Unsure) if kept.saving.is_some() => {
                    kept.is_checking = true;
                    kept.reading = Reading::Due;
                }
                Err(trouble) => kept.failed(trouble),
            },
            EditorDone::Created(path, text, created) => match created {
                Ok(version) => {
                    kept.path = path;
                    kept.saving_as = None;
                    kept.saved(text, version);
                    if let Some(last) = &mut kept.last_save {
                        last.is_elsewhere = true;
                    }
                }
                Err(trouble) => {
                    kept.saving = None;
                    if let Some(saving) = &mut kept.saving_as {
                        saving.is_under_way = false;
                        saving.trouble = Some(trouble);
                    }
                }
            },
        }
        self.kept.retain(|kept| !kept.is_over);
        leaves_something.then_some(place)
    }

    pub fn forget(&mut self, host: &HostId) {
        self.kept
            .retain(|kept| kept.host != *host || kept.is_changed());
    }

    pub fn host_is_gone(&mut self, host: &HostId) {
        let kept = self.kept.iter_mut().filter(|kept| kept.host == *host);
        for kept in kept {
            kept.ends_without_a_host();
        }
    }

    pub fn shown(&self, hosts: &Hosts) -> Vec<TextEditor> {
        let kept = self.kept.iter();
        kept.map(|kept| TextEditor {
            id: kept.id,
            host: kept.host.clone(),
            host_name: kept.host_name.clone(),
            path: kept.path.clone(),
            name: name_of(&kept.path).to_owned(),
            folder: folder_of(&kept.path).to_owned(),
            text: kept.shown.clone(),
            revision: kept.revision,
            times_asked: kept.times_asked,
            is_loading: kept.reading != Reading::Settled && !kept.is_checking,
            is_read: kept.version.is_some(),
            is_read_only: hosts.is_read_only(&kept.host),
            is_reached: hosts.reached(&kept.host).is_some(),
            is_changed: kept.is_changed(),
            is_saving: kept.saving.is_some(),
            ending: kept.written.ending(),
            size: kept.whole.len() as u64,
            trouble: kept.trouble,
            not_saved: kept.not_saved,
            question: kept.question,
            saving_as: kept.saving_as.clone(),
            last_save: kept.last_save,
        })
        .collect()
    }
}

fn too_large(whole: &str) -> Option<FilesTrouble> {
    let size = whole.len() as u64;
    (size > TEXT_LIMIT).then_some(FilesTrouble::TextTooLarge { size: Some(size) })
}

impl Kept {
    fn is_changed(&self) -> bool {
        self.version.is_some() && *self.draft != *self.shown
    }

    fn was_written_since(&self) -> bool {
        self.version.is_some()
            && self
                .read_over
                .as_ref()
                .is_some_and(|read_over| *read_over != self.draft)
    }

    fn read_again(&mut self) {
        self.read_over = Some(self.draft.clone());
        self.reading = Reading::Due;
        self.trouble = None;
    }

    fn take(&mut self, file: TextFile) {
        self.written = Written::of(&file.text);
        self.shown = Arc::from(self.written.shown());
        self.draft = self.shown.to_string();
        self.whole = file.text;
        self.version = Some(file.version);
        self.revision += 1;
        self.trouble = None;
        self.not_saved = None;
    }

    fn save(&mut self, may_change: Result<(), FilesTrouble>) {
        let Some(version) = self.version.clone() else {
            return;
        };
        if !self.is_changed() || self.saving.is_some() {
            return;
        }
        let whole = self.written.edited(&self.draft);
        let trouble = may_change.err();
        let too_large = too_large(&whole);
        if let Some(trouble) = trouble.or(too_large) {
            return self.failed(trouble);
        }
        self.not_saved = None;
        self.unsure = None;
        self.saving = Some(self.draft.clone());
        self.to_do = Some(EditorDuty::Save(self.path.clone(), whole, version));
    }

    fn save_as(&mut self, name: String, may_change: Result<(), FilesTrouble>) {
        let whole = self.written.edited(&self.draft);
        let Some(saving) = &mut self.saving_as else {
            return;
        };
        if saving.is_under_way || self.saving.is_some() {
            return;
        }
        name.trim().clone_into(&mut saving.name);
        let bad_name = (!is_file_name(&saving.name)).then_some(FilesTrouble::InvalidName);
        let too_large = too_large(&whole);
        saving.trouble = bad_name.or(may_change.err()).or(too_large);
        if saving.trouble.is_none() {
            saving.is_under_way = true;
            let path = inside(folder_of(&self.path), &saving.name);
            self.saving = Some(self.draft.clone());
            self.to_do = Some(EditorDuty::Create(path, whole));
        }
    }

    fn saved(&mut self, whole: String, version: TextVersion) {
        self.written = Written::of(&whole);
        self.whole = whole;
        self.version = Some(version);
        self.not_saved = None;
        self.last_save = Some(LastSave {
            number: self.last_save.map_or(1, |last| last.number + 1),
            is_elsewhere: false,
        });
        if let Some(saved) = self.saving.take().or(self.unsure.take()) {
            self.shown = Arc::from(saved);
        }
        self.is_over = self.closes_when_saved && !self.is_changed();
        self.closes_when_saved = false;
    }

    fn failed(&mut self, trouble: FilesTrouble) {
        self.saving = None;
        self.closes_when_saved = false;
        self.not_saved = Some(trouble);
    }

    fn ends_without_a_host(&mut self) {
        self.reading = Reading::Settled;
        self.to_do = None;
        self.is_checking = false;
        self.saving_as = None;
        self.closes_when_saved = false;
        if let Some(sent) = self.saving.take() {
            self.unsure = Some(sent);
            self.not_saved = Some(FilesTrouble::Unsure);
        }
    }

    fn checked(&mut self, read: Result<TextFile, FilesTrouble>) {
        self.reading = Reading::Settled;
        self.is_checking = false;
        let sent = self
            .saving
            .as_deref()
            .map(|draft| self.written.edited(draft));
        match read {
            Ok(file) if Some(&file.text) == sent.as_ref() => self.saved(file.text, file.version),
            Ok(file) if Some(&file.version) == self.version.as_ref() => {
                self.failed(FilesTrouble::Interrupted);
            }
            Ok(_) => {
                self.saving = None;
                self.closes_when_saved = false;
                self.question = Some(EditorQuestion::HostChanged);
            }
            Err(_) => {
                self.unsure = self.saving.take();
                self.failed(FilesTrouble::Unsure);
            }
        }
    }
}
