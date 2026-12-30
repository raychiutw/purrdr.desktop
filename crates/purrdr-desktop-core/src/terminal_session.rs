use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use purrdr_relay_client::{
    self as relay, Connection, Scroll, Terminal, TerminalEvent, TerminalSize,
};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::{Instant, sleep_until};

use crate::cause::{Cause, LineTrouble, Refusal};
use crate::services::{Event, Reporter};
use crate::terminal::Target;
use crate::terminal_screen::{MOST_COLUMNS, MOST_ROWS};
use crate::{HostTrouble, TerminalEnd, TerminalScreen};

const SIZE_SETTLES: Duration = Duration::from_millis(250);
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
    Changed(Option<OwnedSemaphorePermit>),
    Ended(TerminalEnd),
}

pub(crate) struct Attachment {
    pub number: u64,
    pub connection: Weak<Connection>,
    pub target: Target,
    pub size: TerminalSize,
    pub take_over: bool,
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
            let terminal = match self.open().await {
                Ok(Some(terminal)) => terminal,
                Ok(None) => return,
                Err(end) => return self.tell(&reporter, TerminalNews::Ended(end)),
            };
            self.take_over = false;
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

    async fn open(&mut self) -> Result<Option<Terminal>, TerminalEnd> {
        let connection = self.connection.upgrade().ok_or(TerminalEnd::Interrupted)?;
        let asked = self.size;
        let opening = async {
            match (&self.target, self.take_over) {
                (Target::Chat(chat), true) => connection.take_over_terminal(chat, asked).await,
                (Target::Chat(chat), false) => connection.open_terminal(chat, asked).await,
                (Target::Pane(pane), true) => connection.take_over_pane_terminal(pane, asked).await,
                (Target::Pane(pane), false) => connection.open_pane_terminal(pane, asked).await,
            }
        };
        let mut opening = std::pin::pin!(opening);
        let terminal = loop {
            tokio::select! {
                opened = &mut opening => break opened.map_err(Cause::from)?,
                command = self.commands.recv() => match command {
                    Some(Command::Resize(size)) => self.size = size,
                    Some(_) => {}
                    None => return Ok(None),
                },
            }
        };
        if self.size != asked && !terminal.is_read_only() {
            let _ = terminal.resize(self.size);
        }
        Ok(Some(terminal))
    }

    async fn follow(&mut self, mut terminal: Terminal, reporter: &Reporter) -> Left {
        let room = Arc::new(Semaphore::new(1));
        let mut changed = false;
        let mut next_delivery = Instant::now();
        let mut shown_size = self.size;
        let mut size_settles = None;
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
                    }
                    Some(TerminalEvent::Output { size, bytes }) => {
                        self.screen.lock().show(size, &bytes);
                        changed = true;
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
            _ => Self::Unknown,
        }
    }
}

impl From<Cause> for TerminalEnd {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::Line(LineTrouble::Lost) | Cause::OutcomeUnknown => Self::Interrupted,
            Cause::Refused(Refusal::ChatChanged) => Self::NotFound,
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
                | Refusal::NotOffered
                | Refusal::NotNow
                | Refusal::SourceUnavailable,
            )
            | Cause::NotPaired(_)
            | Cause::Unknown => Self::NotOpened(cause.into()),
        }
    }
}
