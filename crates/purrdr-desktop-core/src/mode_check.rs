use std::time::Duration;

use purrdr_relay_client::{Chat, Connection, PermissionMode, Setting};

use crate::ChatKey;

const MOST_READS: usize = 3;
pub(crate) const BETWEEN_READS: Duration = Duration::from_secs(3);

pub(crate) struct ModeCheck {
    chat: ChatKey,
    wanted: PermissionMode,
    last: Option<PermissionMode>,
    reads: usize,
    step: Step,
}

enum Step {
    Wanted,
    UnderWay(u64),
    Between { wait: Option<u64> },
    NotApplied(PermissionMode),
    Done,
}

pub(crate) struct ToReadMode {
    ticket: u64,
    chat: Chat,
}

pub(crate) struct ModeRead {
    ticket: u64,
    mode: Option<PermissionMode>,
}

impl ToReadMode {
    pub async fn run(self, connection: &Connection) -> ModeRead {
        let controls = connection.controls(&self.chat).await;
        ModeRead {
            ticket: self.ticket,
            mode: match controls.map(|controls| controls.permission_mode) {
                Ok(Setting::Known(mode)) => Some(mode),
                _ => None,
            },
        }
    }
}

impl ModeCheck {
    pub fn new(chat: ChatKey, wanted: PermissionMode) -> Self {
        Self {
            chat,
            wanted,
            last: None,
            reads: 0,
            step: Step::Wanted,
        }
    }

    pub fn chat(&self) -> &ChatKey {
        &self.chat
    }

    pub fn wants_a_read(&self) -> bool {
        matches!(self.step, Step::Wanted)
    }

    pub fn start(&mut self, ticket: u64, chat: Chat) -> ToReadMode {
        self.step = Step::UnderWay(ticket);
        ToReadMode { ticket, chat }
    }

    pub fn read(&mut self, read: ModeRead) {
        if !matches!(self.step, Step::UnderWay(ticket) if ticket == read.ticket) {
            return;
        }
        self.reads += 1;
        let last = std::mem::replace(&mut self.last, read.mode);
        self.step = match read.mode {
            Some(mode) if mode == self.wanted => Step::Done,
            Some(mode) if last == Some(mode) => Step::NotApplied(mode),
            _ if self.reads < MOST_READS => Step::Between { wait: None },
            _ => Step::Done,
        };
    }

    pub fn wait(&mut self) -> Option<&mut Option<u64>> {
        match &mut self.step {
            Step::Between { wait } => Some(wait),
            _ => None,
        }
    }

    pub fn waited(&mut self, ticket: u64) {
        if matches!(self.step, Step::Between { wait } if wait == Some(ticket)) {
            self.step = Step::Wanted;
        }
    }

    pub fn not_applied(&self) -> Option<PermissionMode> {
        match self.step {
            Step::NotApplied(mode) => Some(mode),
            _ => None,
        }
    }
}
