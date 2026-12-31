use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use purrdr_relay_client::{
    self as relay, Capability, Connection, Scroll, ShellId, Terminal, TerminalEvent,
    TerminalOpening, TerminalSize,
};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::{Instant, sleep_until};

use crate::cause::{Cause, LineTrouble, Refusal};
use crate::services::{Event, Reporter};
use crate::terminal::Target;
use crate::terminal_screen::{MOST_COLUMNS, MOST_ROWS};
use crate::{HostTrouble, TerminalEnd, TerminalFit, TerminalScreen};

const SIZE_SETTLES: Duration = Duration::from_millis(250);
const FIT_SETTLES: Duration = Duration::from_millis(500);
const BETWEEN_DELIVERIES: Duration = Duration::from_millis(8);

pub(crate) enum Command {
    Input(Vec<u8>),
    Resize(TerminalSize),
    Scroll(Scroll),
}

#[derive(Clone)]
pub(crate) struct SharedScreen(Arc<Mutex<TerminalScreen>>);

impl SharedScreen {
    pub fn new(size: TerminalSize) -> Self {
        Self(Arc::new(Mutex::new(TerminalScreen::new(size))))
    }

    pub fn lock(&self) -> MutexGuard<'_, TerminalScreen> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) enum TerminalNews {
    Opened { read_only: bool },
    ShellOpened(ShellId),
    Changed(Option<OwnedSemaphorePermit>),
    Fits(TerminalFit),
    Ended(TerminalEnd),
}

pub(crate) struct Attachment {
    pub number: u64,
    pub connection: Weak<Connection>,
    pub target: Target,
    pub size: TerminalSize,
    pub take_over: bool,
    pub is_opened_again: bool,
    pub commands: UnboundedReceiver<Command>,
    pub screen: SharedScreen,
}

enum Left {
    LetGo,
    Ended(TerminalEnd),
    OpenAgain,
}

impl Attachment {
    pub async fn run(mut self, reporter: Reporter) {
        loop {
            let terminal = match self.open(&reporter).await {
                Ok(Some(terminal)) => terminal,
                Ok(None) => return,
                Err(end) => return self.tell(&reporter, TerminalNews::Ended(end)),
            };
            self.take_over = false;
            self.is_opened_again = true;
            let read_only = terminal.is_read_only();
            self.tell(&reporter, TerminalNews::Opened { read_only });
            match self.follow(terminal, &reporter).await {
                Left::LetGo => return,
                Left::Ended(end) => return self.tell(&reporter, TerminalNews::Ended(end)),
                Left::OpenAgain => {}
            }
        }
    }

    fn tell(&self, reporter: &Reporter, news: TerminalNews) {
        reporter.report(Event::Terminal(self.number, news));
    }

    async fn open(&mut self, reporter: &Reporter) -> Result<Option<Terminal>, TerminalEnd> {
        let connection = self.connection.upgrade().ok_or(TerminalEnd::Interrupted)?;
        let asked = self.size;
        let target = self.target.clone();
        let take_over = self.take_over;
        let is_opened_again = self.is_opened_again;
        let opening = async {
            let opened = match (&target, take_over) {
                (Target::Chat(chat), true) => connection.take_over_terminal(chat, asked).await,
                (Target::Chat(chat), false) => connection.open_terminal(chat, asked).await,
                (Target::Pane(pane), true) => connection.take_over_pane_terminal(pane, asked).await,
                (Target::Pane(pane), false) => connection.open_pane_terminal(pane, asked).await,
                (Target::Other(chat), _) => {
                    let opening = match is_opened_again {
                        true => TerminalOpening::Automatic,
                        false => TerminalOpening::User,
                    };
                    connection.open_other_terminal(chat, asked, opening).await
                }
                (Target::Shell(Some(shell)), _) => connection.attach_shell(shell, asked).await,
                (Target::Shell(None), _) => {
                    let opened = connection.open_shell(asked).await?;
                    return Ok((opened.terminal, Some(opened.id)));
                }
            };
            opened.map(|terminal| (terminal, None))
        };
        let mut opening = std::pin::pin!(opening);
        let (terminal, shell) = loop {
            tokio::select! {
                opened = &mut opening => break opened.map_err(TerminalEnd::from)?,
                command = self.commands.recv() => match command {
                    Some(Command::Resize(size)) => self.size = size,
                    Some(_) => {}
                    None => return Ok(None),
                },
            }
        };
        if let Some(shell) = shell {
            self.target = Target::Shell(Some(shell.clone()));
            self.tell(reporter, TerminalNews::ShellOpened(shell));
        }
        if self.size != asked && !terminal.is_read_only() {
            let _ = terminal.resize(self.size);
        }
        Ok(Some(terminal))
    }

    fn fit_settles(
        &self,
        terminal: &Terminal,
        told: Option<TerminalFit>,
        settles: Option<Instant>,
    ) -> Option<Instant> {
        let is_new = self.fit(terminal) != told;
        is_new.then(|| settles.unwrap_or_else(|| Instant::now() + FIT_SETTLES))
    }

    fn fit(&self, terminal: &Terminal) -> Option<TerminalFit> {
        if !matches!(self.target, Target::Other(_)) || terminal.is_read_only() {
            return None;
        }
        Some(match terminal.is_sized_here() {
            true => TerminalFit::Window,
            false => TerminalFit::Host {
                can_change: self
                    .connection
                    .upgrade()
                    .is_some_and(|connection| connection.supports(Capability::OtherTerminalSizes)),
            },
        })
    }

    async fn follow(&mut self, mut terminal: Terminal, reporter: &Reporter) -> Left {
        let room = Arc::new(Semaphore::new(1));
        let mut changed = false;
        let mut next_delivery = Instant::now();
        let mut shown_size = self.size;
        let mut size_settles = None;
        let mut told_fit = None;
        let mut fit_settles = None;
        loop {
            tokio::select! {
                biased;
                command = self.commands.recv() => match command {
                    Some(Command::Input(bytes)) => {
                        if terminal.input(&bytes).is_err_and(|error| cannot_keep_up(error.into())) {
                            return Left::Ended(TerminalEnd::Interrupted);
                        }
                    }
                    Some(Command::Scroll(scroll)) => drop(terminal.scroll(scroll)),
                    Some(Command::Resize(size)) => {
                        self.size = size;
                        size_settles = Some(Instant::now() + SIZE_SETTLES);
                    }
                    None => return Left::LetGo,
                },
                () = sleep_until(size_settles.unwrap_or_else(Instant::now)),
                    if size_settles.is_some() => {
                    size_settles = None;
                    if self.size != shown_size {
                        if terminal.is_read_only() {
                            return Left::OpenAgain;
                        }
                        match terminal.resize(self.size) {
                            Ok(()) => shown_size = self.size,
                            Err(_) => size_settles = Some(Instant::now() + SIZE_SETTLES),
                        }
                    }
                }
                () = sleep_until(fit_settles.unwrap_or_else(Instant::now)),
                    if fit_settles.is_some() => {
                    fit_settles = None;
                    let fit = self.fit(&terminal);
                    if let Some(fit) = fit.filter(|_| fit != told_fit) {
                        told_fit = Some(fit);
                        self.tell(reporter, TerminalNews::Fits(fit));
                    }
                }
                permit = next_turn(room.clone(), next_delivery), if changed => {
                    next_delivery = Instant::now() + BETWEEN_DELIVERIES;
                    changed = false;
                    self.tell(reporter, TerminalNews::Changed(permit));
                }
                event = terminal.next() => match event {
                    Some(
                        TerminalEvent::Replay { size, .. } | TerminalEvent::Output { size, .. },
                    ) if size.columns > MOST_COLUMNS || size.rows > MOST_ROWS => {
                        return Left::Ended(TerminalEnd::Interrupted);
                    }
                    Some(TerminalEvent::Replay { size, bytes, .. }) => {
                        let remembered = TerminalScreen::remembered(size, &bytes);
                        *self.screen.lock() = remembered;
                        changed = true;
                        fit_settles = self.fit_settles(&terminal, told_fit, fit_settles);
                    }
                    Some(TerminalEvent::Output { size, bytes }) => {
                        let mut screen = self.screen.lock();
                        match self.target {
                            Target::Shell(_) => screen.show_as_it_comes(size, &bytes),
                            _ => screen.show(size, &bytes),
                        }
                        changed = true;
                        fit_settles = self.fit_settles(&terminal, told_fit, fit_settles);
                    }
                    Some(TerminalEvent::Closed(end)) => return Left::Ended(end.into()),
                    None => return Left::Ended(TerminalEnd::Interrupted),
                },
            }
        }
    }
}

fn cannot_keep_up(cause: Cause) -> bool {
    match cause {
        Cause::HostBusy => true,
        Cause::Line(_)
        | Cause::HostTooOld
        | Cause::DifferentHost
        | Cause::Herdr(_)
        | Cause::Refused(_)
        | Cause::NotPaired(_)
        | Cause::OutcomeUnknown
        | Cause::MessageExpired
        | Cause::Unknown => false,
    }
}

async fn next_turn(room: Arc<Semaphore>, at: Instant) -> Option<OwnedSemaphorePermit> {
    sleep_until(at).await;
    room.acquire_owned().await.ok()
}

impl From<relay::TerminalEnd> for TerminalEnd {
    fn from(end: relay::TerminalEnd) -> Self {
        match end {
            relay::TerminalEnd::Detached => Self::Detached,
            relay::TerminalEnd::TakenOver => Self::TakenOver,
            relay::TerminalEnd::InUse => Self::InUse,
            relay::TerminalEnd::NotFound => Self::NotFound,
            relay::TerminalEnd::Exited => Self::Exited,
            relay::TerminalEnd::HerdrMissing => Self::NotOpened(HostTrouble::HerdrMissing),
            relay::TerminalEnd::Interrupted => Self::Interrupted,
            relay::TerminalEnd::Ended => Self::Ended,
            relay::TerminalEnd::Idle => Self::Idle,
            relay::TerminalEnd::DeviceRevoked => Self::DeviceRevoked,
            relay::TerminalEnd::HostStopped => Self::HostStopped,
            _ => Self::Unknown,
        }
    }
}

impl From<relay::Error> for TerminalEnd {
    fn from(error: relay::Error) -> Self {
        match error {
            relay::Error::ShellLimit => Self::TooManyShells,
            relay::Error::ShellGone => Self::NotFound,
            error => Cause::from(error).into(),
        }
    }
}

impl From<Cause> for TerminalEnd {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::Line(LineTrouble::Lost) | Cause::OutcomeUnknown => Self::Interrupted,
            Cause::Refused(Refusal::ChatChanged | Refusal::NotOffered) => Self::NotFound,
            Cause::Refused(Refusal::SourceUnavailable) => Self::Interrupted,
            Cause::Line(
                LineTrouble::HostOffline
                | LineTrouble::HostUnreachable
                | LineTrouble::HostNotTrusted
                | LineTrouble::RelayUnreachable
                | LineTrouble::RelayBusy
                | LineTrouble::TooManyDevices
                | LineTrouble::Removed
                | LineTrouble::NotInstalled
                | LineTrouble::NotRunning
                | LineTrouble::Ssh(_),
            )
            | Cause::HostTooOld
            | Cause::DifferentHost
            | Cause::HostBusy
            | Cause::Herdr(_)
            | Cause::Refused(
                Refusal::ReadOnly
                | Refusal::NeedsAnswer
                | Refusal::InvalidAnswer
                | Refusal::NoConversation
                | Refusal::NotNow,
            )
            | Cause::NotPaired(_)
            | Cause::MessageExpired
            | Cause::Unknown => Self::NotOpened(cause.into()),
        }
    }
}
