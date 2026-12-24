use std::fmt;
use std::sync::{MutexGuard, Weak};

use purrdr_relay_client::{
    ChatId, Connection, Scroll, ScrollDirection, ScrollSource, TerminalSize,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::services::Reporter;
use crate::terminal_keys::pasted;
use crate::terminal_screen::{MOST_COLUMNS, MOST_ROWS};
use crate::terminal_session::{Attachment, Command, SharedScreen, TerminalNews};
use crate::{
    ChatKey, HostTrouble, KeyModifiers, ScreenPoint, SelectionUnit, TerminalKey, TerminalScreen,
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
    Unknown,
}

impl TerminalEnd {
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

pub(crate) struct TerminalPlace {
    pub target: ChatId,
    pub connection: Weak<Connection>,
}

struct Session {
    number: u64,
    chat: ChatKey,
    commands: UnboundedSender<Command>,
    opened: Option<TerminalStatus>,
}

#[derive(Default)]
pub struct ChatTerminal {
    in_sight: bool,
    size: Option<TerminalSize>,
    status: Option<TerminalStatus>,
    take_over: bool,
    screen: Option<SharedScreen>,
    session: Option<Session>,
    sessions: u64,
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
        let here = modifiers.shift || self.status != Some(TerminalStatus::Open);
        if here && screen.has_history() {
            return screen.scroll(if up { rows.into() } else { -i32::from(rows) });
        }
        drop(screen);
        self.scroll_host(up, rows, ScrollSource::PageKey, (0, 0));
    }

    pub fn paste(&mut self, text: &str) -> Pasted {
        let Some(text) = pasted(text) else {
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
        self.tell(Command::Input(text.as_bytes().to_vec()));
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
        }
    }

    pub(crate) fn leave(&mut self) {
        self.session = None;
        self.status = None;
        self.screen = None;
        self.take_over = false;
    }

    pub(crate) fn keep(
        &mut self,
        chat: ChatKey,
        place: Option<TerminalPlace>,
        lost: bool,
        handle: &Handle,
        reporter: &Reporter,
    ) {
        if matches!(self.status, Some(TerminalStatus::Ended(_))) {
            return;
        }
        if !self.in_sight || self.session.as_ref().is_some_and(|old| old.chat != chat) {
            self.session = None;
        }
        if self.session.is_none()
            && self.in_sight
            && !lost
            && let (Some(place), Some(size)) = (place, self.size)
        {
            self.open(chat, place, size, handle, reporter);
        }
        let opened = self.session.as_ref().and_then(|session| session.opened);
        self.status = Some(match opened {
            Some(_) if lost => TerminalStatus::Reconnecting,
            Some(opened) => opened,
            None => TerminalStatus::Connecting,
        });
    }

    fn open(
        &mut self,
        chat: ChatKey,
        place: TerminalPlace,
        size: TerminalSize,
        handle: &Handle,
        reporter: &Reporter,
    ) {
        self.sessions += 1;
        let (commands, received) = unbounded_channel();
        let screen = self.screen.get_or_insert_with(|| SharedScreen::new(size));
        let attachment = Attachment {
            number: self.sessions,
            connection: place.connection,
            chat: place.target,
            size,
            take_over: std::mem::take(&mut self.take_over),
            commands: received,
            screen: screen.clone(),
            reporter: reporter.clone(),
        };
        handle.spawn(attachment.run());
        self.session = Some(Session {
            number: self.sessions,
            chat,
            commands,
            opened: None,
        });
    }

    pub(crate) fn heard(&mut self, number: u64, news: TerminalNews) {
        let Some(session) = &mut self.session else {
            return;
        };
        if session.number != number {
            return;
        }
        match news {
            TerminalNews::Opened { read_only: true } => {
                session.opened = Some(TerminalStatus::ReadOnly);
            }
            TerminalNews::Opened { read_only: false } => {
                session.opened = Some(TerminalStatus::Open);
            }
            TerminalNews::Changed(_permit) => {}
            TerminalNews::Ended(end) => {
                self.session = None;
                self.status = Some(TerminalStatus::Ended(end));
            }
        }
    }
}
