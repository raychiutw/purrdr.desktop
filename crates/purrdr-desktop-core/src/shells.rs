use std::collections::HashMap;
use std::fmt;

use jiff::Timestamp;
use purrdr_relay_client::{Capability, Connection, Shell, ShellId};

use crate::host_book::Hosts;
use crate::runner::{Errand, Work};
use crate::{ChatView, ConnectionKind, FilesTrouble, HostId, TerminalEnd, TerminalStatus};

const MOST_SHELLS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShellKey {
    pub(crate) host: HostId,
    pub(crate) number: u64,
}

impl ShellKey {
    pub fn host(&self) -> &HostId {
        &self.host
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShellAct {
    Open,
    Reattach(ShellId),
    End(ShellId),
    EndIn(ShellKey),
    Close(ShellKey),
    OpenAnotherIn(ShellKey),
    Answer(bool),
    DismissTrouble,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShellBarrier {
    Offline,
    HostTooOld,
    ReadOnly,
    ThroughRelay,
    TooMany,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellQuestion {
    End {
        shell: ShellId,
        window: Option<ShellKey>,
        number: usize,
    },
    GoesOn(ShellKey),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellOnHost {
    pub id: ShellId,
    pub number: usize,
    pub opened_at: Option<Timestamp>,
    pub is_attached: bool,
    pub window: Option<ShellKey>,
    pub is_ending: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostShells {
    pub shells: Option<Vec<ShellOnHost>>,
    pub barrier: Option<ShellBarrier>,
    pub is_loading: bool,
    pub trouble: Option<FilesTrouble>,
    pub not_ended: Option<FilesTrouble>,
}

#[derive(Clone, PartialEq)]
pub struct ShellWindow {
    pub key: ShellKey,
    pub shell: Option<ShellId>,
    pub number: usize,
    pub host_name: String,
    pub barrier: Option<ShellBarrier>,
    pub times_asked: u64,
    pub(crate) view: ChatView,
}

impl fmt::Debug for ShellWindow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ShellWindow")
            .field("key", &self.key)
            .field("terminal", &self.view.terminal)
            .finish_non_exhaustive()
    }
}

impl ShellWindow {
    pub fn is_running(&self) -> bool {
        self.shell.is_some() && !self.is_over()
    }

    pub fn is_over(&self) -> bool {
        matches!(
            self.view.terminal,
            Some(TerminalStatus::Ended(
                TerminalEnd::Exited
                    | TerminalEnd::Ended
                    | TerminalEnd::Idle
                    | TerminalEnd::NotFound
                    | TerminalEnd::HostStopped
                    | TerminalEnd::DeviceRevoked
            ))
        )
    }
}

pub(crate) enum ShellDuty {
    List,
    End(ShellId),
}

pub(crate) enum ShellDone {
    Listed(Result<Vec<Shell>, FilesTrouble>),
    Ended(ShellId, Result<(), FilesTrouble>),
}

impl ShellDuty {
    pub fn leaves_something(&self) -> bool {
        matches!(self, Self::End(_))
    }

    pub async fn run(self, connection: &Connection) -> ShellDone {
        match self {
            Self::List => ShellDone::Listed(connection.shells().await.map_err(FilesTrouble::from)),
            Self::End(shell) => {
                let ended = connection.close_shell(&shell).await;
                ShellDone::Ended(shell, ended.map_err(FilesTrouble::from))
            }
        }
    }
}

#[derive(Default)]
struct Kept {
    known: Option<Vec<Shell>>,
    numbers: Vec<(ShellId, usize)>,
    is_due: bool,
    is_under_way: bool,
    was_reached: bool,
    trouble: Option<FilesTrouble>,
    not_ended: Option<FilesTrouble>,
    to_end: Vec<ShellId>,
    ending: Vec<ShellId>,
}

#[derive(Default)]
pub(crate) struct Shells {
    kept: HashMap<HostId, Kept>,
    windows: Vec<ShellWindow>,
    question: Option<ShellQuestion>,
    last: u64,
    shown_on_page: Option<HostId>,
}

pub(crate) fn barrier(host: &HostId, hosts: &Hosts) -> Option<ShellBarrier> {
    let Some(connection) = hosts.reached(host) else {
        return Some(ShellBarrier::Offline);
    };
    let is_relayed = hosts
        .shown_as(host)
        .is_some_and(|host| host.method_in_use().kind == ConnectionKind::Relay);
    if !connection.supports(Capability::LoginShells) {
        Some(ShellBarrier::HostTooOld)
    } else if hosts.is_read_only(host) {
        Some(ShellBarrier::ReadOnly)
    } else if is_relayed {
        Some(ShellBarrier::ThroughRelay)
    } else {
        None
    }
}

impl Shells {
    pub fn act(
        &mut self,
        host: &HostId,
        act: ShellAct,
        hosts: &Hosts,
        knows_it_goes_on: &mut bool,
    ) {
        match act {
            ShellAct::Open => {
                if hosts.has(host) {
                    self.open(host, None);
                }
            }
            ShellAct::Reattach(shell) => {
                let mut windows = self.windows.iter_mut();
                let window = windows.find(|window| window.shell.as_ref() == Some(&shell));
                if let Some(window) = window {
                    window.times_asked += 1;
                } else if hosts.has(host) {
                    self.open(host, Some(shell));
                }
            }
            ShellAct::End(shell) => self.ask_to_end(host, shell, None),
            ShellAct::EndIn(key) => {
                let window = self.window(&key).filter(|window| window.is_running());
                if let Some(shell) = window.and_then(|window| window.shell.clone()) {
                    self.ask_to_end(host, shell, Some(key));
                }
            }
            ShellAct::Close(key) => {
                let is_running = self.window(&key).is_some_and(ShellWindow::is_running);
                if is_running && !*knows_it_goes_on {
                    self.question = Some(ShellQuestion::GoesOn(key));
                } else {
                    self.close(&key);
                }
            }
            ShellAct::OpenAnotherIn(key) => {
                if let Some(window) = self.windows.iter_mut().find(|kept| kept.key == key) {
                    window.shell = None;
                    window.number = 0;
                    window.view.terminal = None;
                }
                self.read_again(host);
            }
            ShellAct::Answer(agrees) => match self.question.take() {
                Some(ShellQuestion::End { shell, .. }) if agrees => {
                    let kept = self.kept.entry(host.clone()).or_default();
                    kept.not_ended = None;
                    kept.to_end.push(shell);
                }
                Some(ShellQuestion::GoesOn(key)) if agrees => {
                    *knows_it_goes_on = true;
                    self.close(&key);
                }
                _ => {}
            },
            ShellAct::DismissTrouble => {
                if let Some(kept) = self.kept.get_mut(host) {
                    kept.not_ended = None;
                }
            }
        }
    }

    fn open(&mut self, host: &HostId, shell: Option<ShellId>) {
        self.last += 1;
        self.read_again(host);
        let number = shell.as_ref().and_then(|shell| self.number_of(host, shell));
        let mut view = ChatView::of(None, None);
        view.in_terminal = true;
        self.windows.push(ShellWindow {
            key: ShellKey {
                host: host.clone(),
                number: self.last,
            },
            shell,
            number: number.unwrap_or_default(),
            host_name: String::new(),
            barrier: None,
            times_asked: 0,
            view,
        });
    }

    fn close(&mut self, key: &ShellKey) {
        self.windows.retain(|window| window.key != *key);
        self.question.take_if(|question| match question {
            ShellQuestion::End { window, .. } => window.as_ref() == Some(key),
            ShellQuestion::GoesOn(kept) => kept == key,
        });
        self.read_again(&key.host);
    }

    fn ask_to_end(&mut self, host: &HostId, shell: ShellId, window: Option<ShellKey>) {
        let number = self.number_of(host, &shell).unwrap_or(1);
        self.question = Some(ShellQuestion::End {
            shell,
            window,
            number,
        });
    }

    fn number_of(&self, host: &HostId, shell: &ShellId) -> Option<usize> {
        let mut numbers = self.kept.get(host)?.numbers.iter();
        numbers
            .find(|(kept, _)| kept == shell)
            .map(|(_, number)| *number)
    }

    pub fn window(&self, key: &ShellKey) -> Option<&ShellWindow> {
        self.windows.iter().find(|window| window.key == *key)
    }

    pub fn was_opened(&mut self, key: &ShellKey, shell: ShellId) {
        let kept = self.kept.entry(key.host.clone()).or_default();
        let number = kept.name(&shell);
        kept.is_due = true;
        if let Some(window) = self.windows.iter_mut().find(|window| window.key == *key) {
            window.shell = Some(shell);
            window.number = number;
        }
    }

    pub fn read_again(&mut self, host: &HostId) {
        let kept = self.kept.entry(host.clone()).or_default();
        kept.is_due = true;
    }

    pub fn reload(&mut self, host: &HostId) {
        let is_under_way = self.kept.get(host).is_some_and(|kept| kept.is_under_way);
        if !is_under_way {
            self.read_again(host);
        }
    }

    pub fn show_on_page(&mut self, host: Option<HostId>) {
        if self.shown_on_page != host {
            if let Some(host) = &host {
                self.read_again(host);
            }
            self.shown_on_page = host;
        }
    }

    fn barrier(&self, host: &HostId, hosts: &Hosts) -> Option<ShellBarrier> {
        let known = self.kept.get(host).and_then(|kept| kept.known.as_ref());
        let is_full = known.is_some_and(|known| known.len() >= MOST_SHELLS);
        barrier(host, hosts).or(is_full.then_some(ShellBarrier::TooMany))
    }

    pub fn due(&mut self, hosts: &Hosts) -> Vec<Work> {
        self.kept.retain(|host, _| hosts.has(host));
        self.windows.retain(|window| hosts.has(&window.key.host));
        let mut works = Vec::new();
        for (host, kept) in &mut self.kept {
            let connection = hosts.reached(host);
            let is_reached = connection.is_some();
            kept.is_due |= is_reached && !kept.was_reached;
            kept.was_reached = is_reached;
            let Some(connection) = connection else {
                kept.to_end.drain(..).for_each(|_| {
                    kept.not_ended = Some(FilesTrouble::Offline);
                });
                continue;
            };
            let has_shells = connection.supports(Capability::LoginShells);
            let is_wanted = self.shown_on_page.as_ref() == Some(host)
                || self.windows.iter().any(|window| window.key.host == *host)
                || !kept.ending.is_empty();
            let mut duties = Vec::new();
            if has_shells && is_wanted && kept.is_due && !kept.is_under_way {
                kept.is_due = false;
                kept.is_under_way = true;
                duties.push(ShellDuty::List);
            }
            for shell in kept.to_end.drain(..) {
                kept.ending.push(shell.clone());
                duties.push(ShellDuty::End(shell));
            }
            for duty in duties {
                let errand = Errand::Shell(host.clone(), duty);
                works.extend(hosts.run(host, connection.clone(), errand));
            }
        }
        works
    }

    pub fn finished(&mut self, host: &HostId, done: ShellDone) {
        let Some(kept) = self.kept.get_mut(host) else {
            return;
        };
        match done {
            ShellDone::Listed(listed) => {
                kept.is_under_way = false;
                match listed {
                    Ok(mut shells) => {
                        shells.sort_by(|one, other| one.opened_at.cmp(&other.opened_at));
                        kept.trouble = None;
                        kept.numbers
                            .retain(|(id, _)| shells.iter().any(|shell| shell.id == *id));
                        for shell in &shells {
                            kept.name(&shell.id);
                        }
                        kept.known = Some(shells);
                    }
                    Err(trouble) => kept.trouble = Some(trouble),
                }
            }
            ShellDone::Ended(shell, ended) => {
                kept.ending.retain(|ending| *ending != shell);
                kept.is_due = true;
                match ended {
                    Ok(()) => {
                        if let Some(known) = &mut kept.known {
                            known.retain(|known| known.id != shell);
                        }
                        self.windows
                            .retain(|window| window.shell.as_ref() != Some(&shell));
                    }
                    Err(trouble) => kept.not_ended = Some(trouble),
                }
            }
        }
    }

    pub fn on_host(&self, host: &HostId, hosts: &Hosts) -> HostShells {
        let none = Kept::default();
        let kept = self.kept.get(host).unwrap_or(&none);
        let shells = kept.known.as_ref().map(|known| {
            let shells = known.iter().map(|shell| ShellOnHost {
                number: self.number_of(host, &shell.id).unwrap_or(1),
                opened_at: shell.opened_at.parse().ok(),
                is_attached: shell.is_attached,
                window: {
                    let mut windows = self.windows.iter();
                    let window = windows.find(|window| window.shell.as_ref() == Some(&shell.id));
                    window.map(|window| window.key.clone())
                },
                is_ending: kept.ending.contains(&shell.id),
                id: shell.id.clone(),
            });
            shells.collect()
        });
        HostShells {
            shells,
            barrier: self.barrier(host, hosts),
            is_loading: kept.is_under_way || kept.is_due,
            trouble: kept.trouble,
            not_ended: kept.not_ended,
        }
    }

    pub fn shown_on_page(&self, hosts: &Hosts) -> HostShells {
        let host = self.shown_on_page.as_ref();
        host.map(|host| self.on_host(host, hosts))
            .unwrap_or_default()
    }

    pub fn question(&self) -> Option<ShellQuestion> {
        self.question.clone()
    }

    pub fn windows(&self, hosts: &Hosts) -> Vec<ShellWindow> {
        let windows = self.windows.iter().map(|window| ShellWindow {
            host_name: hosts
                .shown_as(&window.key.host)
                .map(|host| host.name)
                .unwrap_or_default(),
            barrier: match &window.shell {
                Some(_) => barrier(&window.key.host, hosts),
                None => self.barrier(&window.key.host, hosts),
            },
            ..window.clone()
        });
        windows.collect()
    }

    pub fn keep_view(&mut self, key: &ShellKey, view: &ChatView) {
        let mut windows = self.windows.iter_mut();
        let Some(window) = windows.find(|window| window.key == *key) else {
            return;
        };
        let was_over = window.is_over();
        window.view = view.clone();
        if window.is_over() && !was_over {
            self.read_again(&key.host);
        }
    }
}

impl Kept {
    fn name(&mut self, shell: &ShellId) -> usize {
        if let Some((_, number)) = self.numbers.iter().find(|(id, _)| id == shell) {
            return *number;
        }
        let is_taken = |number: &usize| self.numbers.iter().any(|(_, taken)| taken == number);
        let number = (1..).find(|number| !is_taken(number)).unwrap_or(1);
        self.numbers.push((shell.clone(), number));
        number
    }
}
