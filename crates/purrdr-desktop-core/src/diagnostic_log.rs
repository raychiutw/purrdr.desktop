use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::panic::{self, Location};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use jiff::{Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};

use crate::services::Clock;
use crate::{ConnectionKind, Host, HostId, HostStatus, private_files, system_version};

const FILE: &str = "log.jsonl";
const RUNNING: &str = "running";
const MOST_BYTES: usize = 256 * 1024;
const PLACE_PARTS: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diagnostics {
    pub closed_unexpectedly: bool,
    pub has_log: bool,
    pub export: Option<LogExport>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogExport {
    Saving,
    Saved(PathBuf),
    NotSaved,
}

pub fn diagnostic_log_name(now: Timestamp) -> String {
    let now = now.to_zoned_datetime(TimeZone::UTC);
    now.strftime("purrdr-diagnostic-log-%Y%m%d-%H%MZ.jsonl")
        .to_string()
}

#[derive(Serialize, Deserialize)]
struct Line {
    at: Timestamp,
    #[serde(flatten)]
    entry: Entry,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Entry {
    Started {
        version: String,
        system: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        system_version: Option<String>,
        processor: String,
    },
    Hosts {
        count: usize,
    },
    Connection {
        host: usize,
        method: ConnectionKind,
        status: String,
    },
    Panicked {
        place: String,
    },
    ClosedUnexpectedly {
        last_known: Option<Timestamp>,
        #[serde(skip_serializing_if = "Option::is_none")]
        place: Option<String>,
    },
    Ended,
}

struct Files {
    folder: PathBuf,
    size: usize,
}

impl Files {
    fn open(folder: PathBuf) -> io::Result<Self> {
        private_files::make_folder(&folder)?;
        let mut files = Self { folder, size: 0 };
        files.size = files.contents().len();
        Ok(files)
    }

    fn log(&self) -> PathBuf {
        self.folder.join(FILE)
    }

    fn running(&self) -> PathBuf {
        self.folder.join(RUNNING)
    }

    fn contents(&self) -> String {
        let contents = fs::read(self.log()).unwrap_or_default();
        String::from_utf8_lossy(&contents).into_owned()
    }

    fn lines(&self) -> Vec<Line> {
        let contents = self.contents();
        let lines = contents.lines();
        lines
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    fn write(&mut self, line: &Line) -> io::Result<()> {
        let text = written(line);
        if self.size + text.len() > MOST_BYTES {
            return self.write_without_the_oldest(&text);
        }
        let mut options = OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(self.log())?.write_all(text.as_bytes())?;
        self.size += text.len();
        Ok(())
    }

    fn write_without_the_oldest(&mut self, newest: &str) -> io::Result<()> {
        let kept: Vec<_> = self.lines().iter().map(written).collect();
        let mut room = MOST_BYTES / 2;
        let fitting = kept.iter().rev().take_while(|line| {
            let fits = line.len() <= room;
            room = room.saturating_sub(line.len());
            fits
        });
        let fitting = fitting.count();
        let mut text = kept[kept.len() - fitting..].concat();
        text.push_str(newest);
        private_files::write(&self.log(), text.as_bytes())?;
        self.size = text.len();
        Ok(())
    }
}

fn written(line: &Line) -> String {
    let mut text = serde_json::to_string(line).unwrap_or_default();
    text.push('\n');
    text
}

#[derive(Clone)]
pub(crate) struct DiagnosticLog {
    files: Option<Arc<Mutex<Files>>>,
    clock: Clock,
    seen: Vec<(HostId, ConnectionKind, HostStatus)>,
}

impl DiagnosticLog {
    pub fn open(folder: Option<PathBuf>, clock: Clock, version: &str) -> (Self, Diagnostics) {
        let files = folder.and_then(|folder| Files::open(folder).ok());
        let has_log = files.is_some();
        let files = files.map(|files| Arc::new(Mutex::new(files)));
        let log = Self {
            files,
            clock,
            seen: Vec::new(),
        };
        let closed_unexpectedly = log.closed_unexpectedly(version);
        log.note(Entry::Started {
            version: version.to_owned(),
            system: std::env::consts::OS.to_owned(),
            system_version: system_version::read(),
            processor: std::env::consts::ARCH.to_owned(),
        });
        log.note(Entry::Hosts { count: 0 });
        if let Some(files) = log.files() {
            private_files::write(&files.running(), version.as_bytes()).ok();
        }
        let diagnostics = Diagnostics {
            closed_unexpectedly,
            has_log,
            export: None,
        };
        (log, diagnostics)
    }

    fn closed_unexpectedly(&self, version: &str) -> bool {
        let Some(files) = self.files() else {
            return false;
        };
        let Ok(running) = fs::read(files.running()) else {
            return false;
        };
        let lines = files.lines();
        drop(files);
        let last_run = lines.iter().rev();
        let mut last_run = last_run.take_while(|line| !matches!(line.entry, Entry::Started { .. }));
        let place = last_run.find_map(|line| match &line.entry {
            Entry::Panicked { place } => Some(place.clone()),
            _ => None,
        });
        if place.is_none() && running != version.as_bytes() {
            return false;
        }
        self.note(Entry::ClosedUnexpectedly {
            last_known: lines.last().map(|line| line.at),
            place,
        });
        true
    }

    fn files(&self) -> Option<MutexGuard<'_, Files>> {
        let files = self.files.as_ref()?;
        Some(files.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn line(&self, entry: Entry) -> Option<Line> {
        let at = Timestamp::try_from((self.clock)()).ok()?;
        Some(Line { at, entry })
    }

    fn note(&self, entry: Entry) {
        if let Some(line) = self.line(entry)
            && let Some(mut files) = self.files()
        {
            files.write(&line).ok();
        }
    }

    pub fn note_hosts(&mut self, hosts: &[Host]) {
        let seen = hosts.iter();
        let seen = seen.map(|host| (host.id.clone(), host.method_in_use().kind, host.status));
        let seen: Vec<_> = seen.collect();
        if seen == self.seen {
            return;
        }
        if seen.len() != self.seen.len() {
            self.note(Entry::Hosts { count: seen.len() });
        }
        for (number, now) in (1..).zip(&seen) {
            if !self.seen.contains(now) {
                self.note(Entry::Connection {
                    host: number,
                    method: now.1,
                    status: format!("{:?}", now.2),
                });
            }
        }
        self.seen = seen;
    }

    pub fn note_panics(&self, says_what: bool) {
        let log = self.clone();
        let before = panic::take_hook();
        panic::set_hook(Box::new(move |panicked| {
            if let Some(place) = panicked.location() {
                log.note_panic(place);
                if !says_what {
                    let place = place_in_code(place.file(), place.line());
                    let told = "Purrdr stopped unexpectedly / Purrdr 意外停止";
                    writeln!(io::stderr(), "{told}:{place}").ok();
                }
            }
            if says_what {
                before(panicked);
            }
        }));
    }

    fn note_panic(&self, place: &Location<'_>) {
        let place = Entry::Panicked {
            place: place_in_code(place.file(), place.line()),
        };
        let (Some(line), Some(files)) = (self.line(place), &self.files) else {
            return;
        };
        let mut files = match files.try_lock() {
            Ok(files) => files,
            Err(TryLockError::Poisoned(files)) => files.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        files.write(&line).ok();
    }

    pub fn save_to(&self, file: &Path) -> io::Result<()> {
        let files = self.files().ok_or(ErrorKind::NotFound)?;
        let lines: Vec<_> = files.lines().iter().map(written).collect();
        drop(files);
        private_files::write_new(file, lines.concat().as_bytes())
    }

    pub fn end(&self) {
        let is_running = self
            .files()
            .is_some_and(|files| fs::remove_file(files.running()).is_ok());
        if is_running {
            self.note(Entry::Ended);
        }
    }
}

fn place_in_code(file: &str, line: u32) -> String {
    let parts: Vec<_> = file.split(['/', '\\']).collect();
    let kept = &parts[parts.len().saturating_sub(PLACE_PARTS)..];
    format!("{}:{line}", kept.join("/"))
}
