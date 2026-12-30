use std::fs::{self, File};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::task::spawn_blocking;
use tokio::time::sleep;

use crate::services::{Event, Reporter};
use crate::settings::{Settings, SettingsTrouble};

const SETTLING: Duration = Duration::from_millis(300);
const MOST_COPIES: usize = 99;

#[derive(Default)]
pub(crate) struct Opened {
    pub settings: Settings,
    pub trouble: Option<SettingsTrouble>,
    pub may_write: bool,
}

pub(crate) fn open(file: &Path) -> Opened {
    let unreadable = || Opened {
        settings: Settings::default(),
        trouble: Some(SettingsTrouble::Unreadable),
        may_write: false,
    };
    let contents = match fs::read(file) {
        Ok(contents) => contents,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Opened {
                settings: Settings::default(),
                trouble: None,
                may_write: true,
            };
        }
        Err(_) => return unreadable(),
    };
    let (settings, is_whole) = Settings::read(&contents);
    let trouble = if is_whole {
        None
    } else {
        match keep_aside(file, &contents) {
            Ok(kept_as) => Some(SettingsTrouble::Damaged { kept_as }),
            Err(_) => return unreadable(),
        }
    };
    Opened {
        settings,
        trouble,
        may_write: true,
    }
}

fn keep_aside(file: &Path, contents: &[u8]) -> io::Result<String> {
    for number in 1..=MOST_COPIES {
        let name = match number {
            1 => "settings.damaged.json".to_owned(),
            _ => format!("settings.damaged-{number}.json"),
        };
        let copy = file.with_file_name(&name);
        match File::create_new(&copy) {
            Ok(mut kept) => {
                let written = kept.write_all(contents).and_then(|()| kept.sync_all());
                if let Err(error) = written {
                    drop(kept);
                    fs::remove_file(copy).ok();
                    return Err(error);
                }
                return Ok(name);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                if fs::read(&copy).is_ok_and(|kept| kept == contents) {
                    return Ok(name);
                }
            }
            Err(error) => return Err(error),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

fn write(settings: &Settings, file: &Path) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let unfinished = file.with_extension("tmp");
    let mut writing = File::create(&unfinished)?;
    writing.write_all(&serde_json::to_vec_pretty(settings)?)?;
    writing.sync_all()?;
    drop(writing);
    fs::rename(unfinished, file)
}

struct Waiting {
    settings: Option<Settings>,
    is_planned: bool,
    is_saved: bool,
}

struct Shared {
    file: Option<PathBuf>,
    writing: Mutex<()>,
    waiting: Mutex<Waiting>,
}

impl Shared {
    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> bool {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let settings = {
            let mut waiting = self.waiting();
            waiting.is_planned = false;
            waiting.settings.take()
        };
        let Some((settings, file)) = settings.zip(self.file.as_deref()) else {
            return false;
        };
        let is_saved = write(&settings, file).is_ok();
        let mut waiting = self.waiting();
        let has_changed = std::mem::replace(&mut waiting.is_saved, is_saved) != is_saved;
        if !is_saved && waiting.settings.is_none() {
            waiting.settings = Some(settings);
        }
        has_changed
    }
}

pub(crate) struct Keeper {
    shared: Arc<Shared>,
    last: Option<Settings>,
    is_damaged: bool,
    has_only_seen: bool,
    handle: Handle,
    reporter: Reporter,
}

impl Keeper {
    pub fn new(
        file: Option<PathBuf>,
        opened: Settings,
        is_damaged: bool,
        handle: Handle,
        reporter: Reporter,
    ) -> Self {
        let waiting = Waiting {
            settings: None,
            is_planned: false,
            is_saved: true,
        };
        Self {
            shared: Arc::new(Shared {
                file,
                writing: Mutex::new(()),
                waiting: Mutex::new(waiting),
            }),
            last: Some(opened),
            is_damaged,
            has_only_seen: false,
            handle,
            reporter,
        }
    }

    pub fn is_saved(&self) -> bool {
        self.shared.waiting().is_saved
    }

    pub fn after_action(&mut self, settings: Settings) {
        let last = self.last.as_ref();
        if last.is_some_and(|last| last.differs_only_in_traffic(&settings)) {
            self.has_only_seen = true;
            self.last = Some(settings);
        } else if last != Some(&settings) {
            return self.later(settings);
        }
        let waiting = self.shared.waiting();
        if waiting.settings.is_some() {
            self.plan(waiting);
        }
    }

    pub fn after_update(&mut self, settings: Settings) {
        let last = self.last.as_ref();
        let only_saw = last.is_some_and(|last| last.differs_only_in_what_was_seen(&settings));
        if self.is_damaged || only_saw {
            self.has_only_seen |= only_saw;
            self.last = Some(settings);
        } else if self.last.as_ref() != Some(&settings) {
            self.later(settings);
        }
    }

    pub fn replace_damaged(&mut self) {
        self.last = None;
    }

    fn later(&mut self, settings: Settings) {
        self.last = Some(settings.clone());
        self.is_damaged = false;
        self.has_only_seen = false;
        let mut waiting = self.shared.waiting();
        if self.shared.file.is_none() {
            waiting.is_saved = false;
            return;
        }
        waiting.settings = Some(settings);
        self.plan(waiting);
    }

    fn plan(&self, mut waiting: MutexGuard<'_, Waiting>) {
        if std::mem::replace(&mut waiting.is_planned, true) {
            return;
        }
        let (shared, reporter) = (self.shared.clone(), self.reporter.clone());
        self.handle.spawn(async move {
            sleep(SETTLING).await;
            if matches!(spawn_blocking(move || shared.write()).await, Ok(true)) {
                reporter.report(Event::SettingsWritten);
            }
        });
    }

    pub fn now(&mut self, settings: Settings) -> bool {
        self.later(settings);
        self.finish()
    }

    pub fn only_if_saved(&mut self, settings: Settings) -> bool {
        self.finish();
        let last = self.last.clone();
        let is_damaged = self.is_damaged;
        let (unwritten, was_saved) = {
            let waiting = self.shared.waiting();
            (waiting.settings.clone(), waiting.is_saved)
        };
        if self.now(settings) {
            return true;
        }
        self.last = last;
        self.is_damaged = is_damaged;
        let mut waiting = self.shared.waiting();
        waiting.settings = unwritten;
        waiting.is_saved = was_saved;
        false
    }

    pub fn catch_up(&mut self, settings: Settings) {
        self.after_update(settings.clone());
        if self.has_only_seen && !self.is_damaged && self.shared.file.is_some() {
            self.later(settings);
        }
    }

    pub fn close(&mut self, settings: Settings) -> bool {
        self.catch_up(settings);
        self.finish()
    }

    pub fn finish(&self) -> bool {
        self.shared.write();
        self.is_saved()
    }
}
