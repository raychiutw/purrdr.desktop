use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use purrdr_relay_client as relay;
use tokio::runtime::Handle;
use tokio::task::spawn_blocking;

use crate::host_book::Hosts;
use crate::message::Prepared;
use crate::offline_files::{self, About, Copy, Kept, OfflineFiles, Session};
use crate::services::{Event, Reporter};
use crate::{Chat, ChatKey, Conversation, HostId};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfflineContent {
    pub is_on: bool,
    pub chats: usize,
    pub bytes: u64,
    pub news: Option<OfflineNews>,
}

impl OfflineContent {
    pub const MOST_BYTES: u64 = offline_files::MOST_BYTES;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfflineNews {
    Clearing,
    Cleared { freed: u64 },
    NotCleared { left: usize },
    DiskFull,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoOfflineCopy {
    NotRead,
    TurnedOff,
}

enum Job {
    Read(ChatKey, SystemTime),
    Write(Box<ToWrite>),
    Forget(HostId),
    KeepOnly(HostId, Vec<relay::TabId>),
    ForgetChats(Vec<ChatKey>),
    KeepHosts(Vec<HostId>),
    Clear,
}

struct ToWrite {
    about: About,
    messages: Arc<Vec<Arc<Prepared>>>,
    now: SystemTime,
}

enum JobDone {
    Read(ChatKey, Option<Copy>),
    Written,
    DiskFull,
    Cleared { freed: u64 },
    Other,
}

pub(crate) struct Shelved {
    kept: Vec<Kept>,
    done: JobDone,
}

impl Job {
    fn run(self, files: &mut OfflineFiles) -> JobDone {
        match self {
            Self::Read(chat, now) => {
                let copy = files.read(&chat, now);
                JobDone::Read(chat, copy)
            }
            Self::Write(to_write) => {
                let ToWrite {
                    about,
                    messages,
                    now,
                } = *to_write;
                match files.write(about, &messages, now) {
                    Ok(()) => JobDone::Written,
                    Err(error) if is_out_of_space(&error) => JobDone::DiskFull,
                    Err(_) => JobDone::Other,
                }
            }
            Self::Forget(host) => {
                files.remove(|kept| *kept.about.chat.host() == host);
                JobDone::Other
            }
            Self::KeepOnly(host, tabs) => {
                files.remove(|kept| {
                    let chat = &kept.about.chat;
                    *chat.host() == host
                        && chat.source().is_none()
                        && !tabs.iter().any(|tab| chat.is_tab(tab))
                });
                JobDone::Other
            }
            Self::ForgetChats(chats) => {
                files.remove(|kept| chats.contains(&kept.about.chat));
                JobDone::Other
            }
            Self::KeepHosts(hosts) => {
                files.remove(|kept| !hosts.contains(kept.about.chat.host()));
                JobDone::Other
            }
            Self::Clear => JobDone::Cleared {
                freed: files.remove(|_| true),
            },
        }
    }
}

fn is_out_of_space(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{QuotaExceeded, StorageFull};
    matches!(error.kind(), StorageFull | QuotaExceeded)
}

impl Shelved {
    pub fn is_copy(&self) -> bool {
        matches!(self.done, JobDone::Read(..))
    }
}

struct Shelf {
    files: Mutex<OfflineFiles>,
    jobs: Mutex<VecDeque<Job>>,
    done: Mutex<VecDeque<Shelved>>,
    reporter: Reporter,
}

impl Shelf {
    fn jobs(&self) -> MutexGuard<'_, VecDeque<Job>> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn done(&self) -> MutexGuard<'_, VecDeque<Shelved>> {
        self.done.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            let Some(job) = self.jobs().pop_front() else {
                return;
            };
            let done = job.run(&mut files);
            let kept = files.kept().to_vec();
            self.done().push_back(Shelved { kept, done });
        }
    }

    fn report(&self) {
        for shelved in self.done().drain(..) {
            self.reporter.report(Event::Offline(shelved));
        }
    }
}

pub(crate) struct Offline {
    shelf: Option<Arc<Shelf>>,
    handle: Handle,
    is_on: bool,
    kept: Vec<Kept>,
    opening: HashSet<ChatKey>,
    changed: HashSet<ChatKey>,
    is_waiting: bool,
    news: Option<OfflineNews>,
    last_ticket: u64,
}

impl Offline {
    pub fn new(folder: Option<PathBuf>, is_on: bool, handle: Handle, reporter: Reporter) -> Self {
        let files = folder.map(OfflineFiles::open);
        let kept = files.as_ref().map(|files| files.kept().to_vec());
        let shelf = files.map(|files| {
            Arc::new(Shelf {
                files: Mutex::new(files),
                jobs: Mutex::default(),
                done: Mutex::default(),
                reporter,
            })
        });
        let offline = Self {
            shelf,
            handle,
            is_on,
            kept: kept.filter(|_| is_on).unwrap_or_default(),
            opening: HashSet::new(),
            changed: HashSet::new(),
            is_waiting: false,
            news: None,
            last_ticket: 0,
        };
        if !is_on {
            offline.start(Job::Clear);
        }
        offline
    }

    pub fn shown(&self) -> OfflineContent {
        OfflineContent {
            is_on: self.is_on,
            chats: self.kept.len(),
            bytes: self.kept.iter().map(|kept| kept.bytes).sum(),
            news: self.news,
        }
    }

    pub fn chats_of<'a>(&'a self, host: &'a HostId, name: &'a str) -> impl Iterator<Item = Chat> {
        let kept = self.kept.iter().filter(|_| self.is_on);
        let kept = kept.map(|kept| &kept.about);
        let listed = kept.filter(move |about| *about.chat.host() == *host);
        listed.map(move |about| about.shown(name))
    }

    pub fn session_of(&self, chat: &ChatKey) -> Option<Session> {
        let kept = self.kept.iter().find(|kept| kept.about.chat == *chat)?;
        kept.about.session
    }

    pub fn turn(&mut self, is_on: bool) {
        self.is_on = is_on;
        if is_on {
            self.news = None;
        } else {
            self.clear();
        }
    }

    pub fn clear(&mut self) {
        self.changed.clear();
        if self.start(Job::Clear) {
            self.news = Some(OfflineNews::Clearing);
        }
    }

    pub fn open(
        &mut self,
        chat: &ChatKey,
        session: Option<Session>,
        now: SystemTime,
    ) -> Result<(), NoOfflineCopy> {
        if self.opening.contains(chat) {
            return Ok(());
        }
        if !self.is_on {
            return Err(NoOfflineCopy::TurnedOff);
        }
        let is_it = |kept: &Kept| {
            kept.about.chat == *chat && (session.is_none() || kept.about.session == session)
        };
        if !self.kept.iter().any(is_it) {
            return Err(NoOfflineCopy::NotRead);
        }
        self.opening.insert(chat.clone());
        self.start(Job::Read(chat.clone(), now));
        Ok(())
    }

    pub fn has_changed(&mut self, chat: &ChatKey) -> bool {
        if !self.is_on || self.shelf.is_none() {
            return false;
        }
        self.changed.insert(chat.clone());
        !std::mem::replace(&mut self.is_waiting, true)
    }

    pub fn take_changed(&mut self) -> Vec<ChatKey> {
        self.is_waiting = false;
        self.changed.drain().collect()
    }

    pub fn keep_if_changed(&mut self, chat: &Chat, conversation: &Conversation, now: SystemTime) {
        if self.changed.contains(&chat.key) && self.keep(chat, conversation, now) {
            self.changed.remove(&chat.key);
        }
    }

    pub fn keep(&mut self, chat: &Chat, conversation: &Conversation, now: SystemTime) -> bool {
        let kept = conversation.to_keep(About::of(chat, conversation.id()));
        kept.is_some_and(|(about, messages)| {
            self.start(Job::Write(Box::new(ToWrite {
                about,
                messages,
                now,
            })))
        })
    }

    pub fn forget(&mut self, host: &HostId) {
        self.changed.retain(|chat| chat.host() != host);
        self.start(Job::Forget(host.clone()));
    }

    pub fn listed(&mut self, host: &HostId, chats: &[relay::Chat]) {
        if !chats.is_empty() && self.has_any_of(host) {
            let tabs = chats.iter().map(|chat| chat.tab.clone()).collect();
            self.start(Job::KeepOnly(host.clone(), tabs));
        }
    }

    pub fn listed_elsewhere(&self, host: &HostId, hosts: &Hosts) {
        let chats = self.kept.iter().map(|kept| &kept.about.chat);
        let chats = chats.filter(|chat| chat.host() == host && chat.source().is_some());
        let closed: Vec<_> = chats
            .filter(|chat| hosts.is_closed(chat))
            .cloned()
            .collect();
        if !closed.is_empty() {
            self.start(Job::ForgetChats(closed));
        }
    }

    pub fn keep_hosts(&self, hosts: Vec<HostId>) {
        let is_known = |kept: &Kept| hosts.contains(kept.about.chat.host());
        if !self.kept.iter().all(is_known) {
            self.start(Job::KeepHosts(hosts));
        }
    }

    pub fn heard(&mut self, shelved: Shelved) -> Option<(ChatKey, Option<Copy>)> {
        self.kept = shelved.kept;
        match shelved.done {
            JobDone::Read(chat, copy) => {
                self.opening.remove(&chat);
                return Some((chat, copy));
            }
            JobDone::Written => {
                self.news
                    .take_if(|news| matches!(news, OfflineNews::DiskFull));
            }
            JobDone::DiskFull => self.news = Some(OfflineNews::DiskFull),
            JobDone::Cleared { freed } => {
                self.news = match self.kept.len() {
                    0 if self.news.is_none() || !self.is_on => None,
                    0 => Some(OfflineNews::Cleared { freed }),
                    left => Some(OfflineNews::NotCleared { left }),
                };
            }
            JobDone::Other => {}
        }
        None
    }

    pub fn next_ticket(&mut self) -> u64 {
        self.last_ticket += 1;
        self.last_ticket
    }

    pub fn finish(&self) {
        if let Some(shelf) = &self.shelf {
            shelf.work();
            shelf.report();
        }
    }

    fn has_any_of(&self, host: &HostId) -> bool {
        let mut kept = self.kept.iter();
        kept.any(|kept| kept.about.chat.host() == host)
    }

    fn start(&self, job: Job) -> bool {
        let Some(shelf) = self.shelf.clone() else {
            return false;
        };
        shelf.jobs().push_back(job);
        self.handle.spawn(async move {
            let working = shelf.clone();
            let _ = spawn_blocking(move || working.work()).await;
            shelf.report();
        });
        true
    }
}
