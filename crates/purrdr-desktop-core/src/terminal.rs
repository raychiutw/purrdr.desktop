use std::fmt;
use std::sync::{MutexGuard, Weak};

use purrdr_relay_client::{
    ChatId, Connection, OtherChat, PaneId, Scroll, ScrollDirection, ScrollSource, ShellId,
    StatusBar, TerminalSize,
};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::runner::Work;
use crate::terminal_keys::pasted;
use crate::terminal_screen::{MOST_COLUMNS, MOST_ROWS};
use crate::terminal_session::{Attachment, Command, SharedScreen, TerminalNews};
use crate::{
    ChatKey, HostId, HostTrouble, KeyModifiers, ScreenPoint, SelectionUnit, ShellKey, TerminalKey,
    TerminalScreen,
};

const LONGEST_PASTE: usize = 48 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalStatus {
    Connecting,
    Open,
    ReadOnly,
    Reconnecting,
    Ended(TerminalEnd),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalEnd {
    Detached,
    TakenOver,
    InUse,
    NotFound,
    Exited,
    Interrupted,
    NotOpened(HostTrouble),
    Ended,
    Idle,
    HostStopped,
    DeviceRevoked,
    TooManyShells,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalFit {
    Window,
    Host { can_change: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TerminalLine {
    Fine,
    Lost,
    SourceAway,
    Gone,
}

impl TerminalEnd {
    fn may_come_back(self) -> bool {
        matches!(
            self,
            Self::Detached | Self::Interrupted | Self::NotOpened(_) | Self::Unknown
        )
    }

    pub fn is_someone_else(self) -> bool {
        matches!(self, Self::TakenOver | Self::InUse)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pasted {
    Sent,
    Nothing,
    TooLong,
}

#[derive(Clone)]
pub(crate) enum Target {
    Chat(ChatId),
    Pane(PaneId),
    Shell(Option<ShellId>),
    Other(Box<OtherChat>),
}

#[derive(Clone, PartialEq)]
pub(crate) enum Seat {
    Chat(ChatKey),
    Pane(HostId, PaneId),
    Shell(ShellKey),
}

impl Seat {
    pub fn host(&self) -> &HostId {
        match self {
            Self::Chat(chat) => chat.host(),
            Self::Pane(host, _) => host,
            Self::Shell(shell) => shell.host(),
        }
    }
}

pub(crate) struct TerminalPlace {
    pub target: Target,
    pub connection: Weak<Connection>,
}

struct Session {
    number: u64,
    seat: Seat,
    commands: UnboundedSender<Command>,
    opened: Option<TerminalStatus>,
    fit: Option<TerminalFit>,
}

#[derive(Default)]
pub struct ChatTerminal {
    in_sight: bool,
    size: Option<TerminalSize>,
    status: Option<TerminalStatus>,
    take_over: bool,
    comes_back: bool,
    is_opened_again: bool,
    screen: Option<SharedScreen>,
    session: Option<Session>,
    status_bar: StatusBarWatch,
}

#[derive(Default)]
struct StatusBarWatch {
    found: Option<HiddenRows>,
    is_due: bool,
    is_busy: bool,
    asked_over: Vec<String>,
}

struct HiddenRows {
    rows: u16,
    size: TerminalSize,
    shown: Vec<String>,
}

impl HiddenRows {
    fn first(&self) -> usize {
        usize::from(self.size.rows - self.rows) - 1
    }
}

impl fmt::Debug for ChatTerminal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ChatTerminal")
            .field("status", &self.status)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl ChatTerminal {
    pub fn screen(&self) -> Option<MutexGuard<'_, TerminalScreen>> {
        self.screen.as_ref().map(SharedScreen::lock)
    }

    pub fn type_text(&mut self, text: &str) {
        self.input(text);
    }

    pub fn press(&mut self, key: TerminalKey, modifiers: KeyModifiers) {
        let up = match key {
            TerminalKey::PageUp => true,
            TerminalKey::PageDown => false,
            _ => {
                let screen = self.screen();
                let application =
                    screen.is_some_and(|screen| screen.uses_application_cursor_keys());
                return self.input(&key.sent(modifiers, application));
            }
        };
        let Some(mut screen) = self.screen() else {
            return;
        };
        let rows = screen.size().rows;
        if self.is_shell() && screen.is_full_screen() {
            let sent = key.sent(modifiers, screen.uses_application_cursor_keys());
            drop(screen);
            return self.input(&sent);
        }
        let here = modifiers.shift || self.status != Some(TerminalStatus::Open);
        if here && screen.has_history() {
            return screen.scroll(if up { rows.into() } else { -i32::from(rows) });
        }
        drop(screen);
        self.scroll_host(up, rows, ScrollSource::PageKey, (0, 0));
    }

    pub fn paste(&mut self, text: &str) -> Pasted {
        let brackets = !self.is_shell()
            || self
                .screen()
                .is_some_and(|screen| screen.takes_bracketed_paste());
        let Some(text) = pasted(text, brackets) else {
            return Pasted::Nothing;
        };
        if self.status != Some(TerminalStatus::Open) {
            return Pasted::Nothing;
        }
        if text.len() > LONGEST_PASTE {
            return Pasted::TooLong;
        }
        self.input(&text);
        Pasted::Sent
    }

    pub fn wheel(&mut self, lines: i32, point: ScreenPoint) {
        let Some(mut screen) = self.screen() else {
            return;
        };
        if self.is_shell()
            && let Some(sent) = screen.wheel_sent(lines > 0, point)
        {
            drop(screen);
            let count = lines.unsigned_abs().min(MOST_ROWS.into());
            return self.type_quietly(&sent.repeat(count as usize));
        }
        if screen.has_history() {
            return screen.scroll(lines);
        }
        drop(screen);
        let place = |cell: usize| u16::try_from(cell).unwrap_or(u16::MAX);
        let place = (place(point.column), place(point.row));
        let count = u16::try_from(lines.unsigned_abs()).unwrap_or(u16::MAX);
        if count > 0 {
            self.scroll_host(lines > 0, count, ScrollSource::Wheel, place);
        }
    }

    pub fn scroll_to_latest(&mut self) {
        if let Some(mut screen) = self.screen() {
            screen.scroll_to_latest();
        }
    }

    pub fn select(&mut self, unit: SelectionUnit, point: ScreenPoint) {
        if let Some(mut screen) = self.screen() {
            screen.select(unit, point);
        }
    }

    pub fn extend_selection(&mut self, point: ScreenPoint) {
        if let Some(mut screen) = self.screen() {
            screen.extend_selection(point);
        }
    }

    pub fn clear_selection(&mut self) {
        if let Some(mut screen) = self.screen() {
            screen.clear_selection();
        }
    }

    fn input(&mut self, text: &str) {
        if text.is_empty() || self.status != Some(TerminalStatus::Open) {
            return;
        }
        self.clear_selection();
        self.scroll_to_latest();
        self.type_quietly(text);
    }

    fn type_quietly(&self, text: &str) {
        if self.status == Some(TerminalStatus::Open) && !text.is_empty() {
            self.tell(Command::Input(text.as_bytes().to_vec()));
        }
    }

    fn is_shell(&self) -> bool {
        let seat = self.session.as_ref().map(|session| &session.seat);
        matches!(seat, Some(Seat::Shell(_)))
    }

    pub fn hidden_rows(&self) -> u16 {
        let Some((found, screen)) = self.status_bar.found.as_ref().zip(self.screen()) else {
            return 0;
        };
        let is_there = screen.is_at_latest()
            && screen.size() == found.size
            && screen.rows_from(found.first()) == found.shown;
        if is_there { found.rows } else { 0 }
    }

    pub(crate) fn wants_status_bar(&mut self) -> Option<u64> {
        let shown = self.screen().map(|screen| screen.rows_from(0));
        let session = self.session.as_ref()?;
        let watch = &mut self.status_bar;
        let is_wanted = session.opened.is_some() && watch.is_due && !watch.is_busy;
        is_wanted.then(|| {
            watch.is_due = false;
            watch.is_busy = true;
            watch.asked_over = shown.unwrap_or_default();
            session.number
        })
    }

    pub(crate) fn status_bar_read(&mut self, read: Option<StatusBar>) {
        let asked_over = std::mem::take(&mut self.status_bar.asked_over);
        self.status_bar.found = self.screen().and_then(|screen| {
            let size = screen.size();
            let found = HiddenRows {
                rows: read?.rows_in(size)?,
                size,
                shown: Vec::new(),
            };
            if found.rows >= size.rows {
                return None;
            }
            let shown = screen.rows_from(found.first());
            let is_same = asked_over.get(found.first()..) == Some(shown.as_slice());
            is_same.then_some(HiddenRows { shown, ..found })
        });
    }

    pub(crate) fn may_read_status_bar_again(&mut self) {
        self.status_bar.is_busy = false;
    }

    pub(crate) fn shows_status_bar(&mut self) {
        self.status_bar.found = None;
        self.status_bar.is_due = true;
    }

    fn scroll_host(&self, up: bool, lines: u16, source: ScrollSource, place: (u16, u16)) {
        if self.status != Some(TerminalStatus::Open) {
            return;
        }
        let (column, row) = place;
        let direction = if up {
            ScrollDirection::Up
        } else {
            ScrollDirection::Down
        };
        self.tell(Command::Scroll(Scroll {
            direction,
            lines,
            column,
            row,
            source,
        }));
    }

    fn tell(&self, command: Command) {
        if let Some(session) = &self.session {
            let _ = session.commands.send(command);
        }
    }

    pub(crate) fn status(&self) -> Option<TerminalStatus> {
        self.status
    }

    pub(crate) fn fit_shown(&self) -> Option<TerminalFit> {
        self.session.as_ref()?.fit
    }

    pub(crate) fn fit_here(&mut self) {
        if self.fit_shown() == Some(TerminalFit::Host { can_change: true }) {
            self.session = None;
        }
    }

    pub(crate) fn see(&mut self, in_sight: bool) {
        self.in_sight = in_sight;
    }

    pub(crate) fn fit(&mut self, size: TerminalSize) {
        let size = TerminalSize {
            columns: size.columns.min(MOST_COLUMNS),
            rows: size.rows.min(MOST_ROWS),
        };
        if self.size.replace(size) != Some(size) {
            self.tell(Command::Resize(size));
        }
    }

    pub(crate) fn open_again(&mut self, take_over: bool) {
        if matches!(self.status, Some(TerminalStatus::Ended(_))) {
            self.status = Some(TerminalStatus::Connecting);
            self.take_over = take_over;
            self.is_opened_again = false;
        }
    }

    pub(crate) fn leave(&mut self) {
        self.session = None;
        self.status = None;
        self.screen = None;
        self.take_over = false;
        self.comes_back = false;
        self.status_bar = StatusBarWatch::default();
        self.is_opened_again = false;
    }

    pub(crate) fn keep(
        &mut self,
        number: u64,
        seat: Seat,
        place: Option<TerminalPlace>,
        line: TerminalLine,
    ) -> Option<Work> {
        match (line, self.status) {
            (TerminalLine::SourceAway, Some(TerminalStatus::Ended(end)))
                if !end.may_come_back() => {}
            (TerminalLine::SourceAway, _) => {
                self.session = None;
                self.is_opened_again = true;
                self.status = Some(TerminalStatus::Reconnecting);
                return None;
            }
            (TerminalLine::Gone, status) => {
                self.session = None;
                if !matches!(status, Some(TerminalStatus::Ended(_))) {
                    self.status = Some(TerminalStatus::Ended(TerminalEnd::Exited));
                }
                return None;
            }
            _ => {}
        }
        if let Some(TerminalStatus::Ended(end)) = self.status {
            if !self.comes_back || end != TerminalEnd::Interrupted {
                return None;
            }
            if place.is_none() {
                self.status = Some(TerminalStatus::Reconnecting);
                return None;
            }
        }
        if !self.in_sight || self.session.as_ref().is_some_and(|old| old.seat != seat) {
            self.session = None;
        }
        let mut work = None;
        if self.session.is_none()
            && self.in_sight
            && let (Some(place), Some(size)) = (place, self.size)
        {
            work = Some(self.open(number, seat, place, size));
        }
        let opened = self.session.as_ref().and_then(|session| session.opened);
        self.status = Some(match opened {
            None if self.comes_back => TerminalStatus::Reconnecting,
            Some(_) if line == TerminalLine::Lost => TerminalStatus::Reconnecting,
            Some(opened) => opened,
            None => TerminalStatus::Connecting,
        });
        work
    }

    fn open(&mut self, number: u64, seat: Seat, place: TerminalPlace, size: TerminalSize) -> Work {
        let (commands, received) = unbounded_channel();
        let screen = self.screen.get_or_insert_with(|| SharedScreen::new(size));
        let attachment = Attachment {
            number,
            connection: place.connection,
            target: place.target,
            size,
            take_over: std::mem::take(&mut self.take_over),
            is_opened_again: std::mem::take(&mut self.is_opened_again),
            commands: received,
            screen: screen.clone(),
        };
        self.session = Some(Session {
            number,
            seat,
            commands,
            opened: None,
            fit: None,
        });
        self.status_bar = StatusBarWatch::default();
        Work::Terminal(attachment)
    }

    pub(crate) fn has_session(&self, number: u64) -> bool {
        let session = self.session.as_ref();
        session.is_some_and(|session| session.number == number)
    }

    pub(crate) fn heard(&mut self, news: TerminalNews) {
        let Some(session) = &mut self.session else {
            return;
        };
        let is_shell = matches!(session.seat, Seat::Shell(_));
        match news {
            TerminalNews::Opened { read_only: true } => {
                session.opened = Some(TerminalStatus::ReadOnly);
            }
            TerminalNews::Opened { read_only: false } => {
                session.opened = Some(TerminalStatus::Open);
                self.comes_back = is_shell;
            }
            TerminalNews::ShellOpened(_) => {}
            TerminalNews::Changed(_permit) => self.status_bar.is_due = true,
            TerminalNews::Fits(fit) => session.fit = Some(fit),
            TerminalNews::Ended(end) => {
                self.comes_back &= session.opened.is_some();
                self.session = None;
                self.status = Some(TerminalStatus::Ended(end));
            }
        }
    }
}
