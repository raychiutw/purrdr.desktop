use std::time::Duration;

use purrdr_relay_client::PermissionMode;

use crate::ChatKey;

const MOST_READS: usize = 3;
pub(crate) const BETWEEN_READS: Duration = Duration::from_secs(3);

pub(crate) struct ModeCheck {
    chat: ChatKey,
    wanted: PermissionMode,
    last: Option<PermissionMode>,
    reads: usize,
    outcome: Outcome,
}

enum Outcome {
    Checking,
    NotApplied(PermissionMode),
    Done,
}

impl ModeCheck {
    pub fn new(chat: ChatKey, wanted: PermissionMode) -> Self {
        Self {
            chat,
            wanted,
            last: None,
            reads: 0,
            outcome: Outcome::Checking,
        }
    }

    pub fn chat(&self) -> &ChatKey {
        &self.chat
    }

    pub fn is_checking(&self) -> bool {
        matches!(self.outcome, Outcome::Checking)
    }

    pub fn read(&mut self, read: Option<PermissionMode>) {
        if !self.is_checking() {
            return;
        }
        self.reads += 1;
        let last = std::mem::replace(&mut self.last, read);
        self.outcome = match read {
            Some(mode) if mode == self.wanted => Outcome::Done,
            Some(mode) if last == Some(mode) => Outcome::NotApplied(mode),
            _ if self.reads < MOST_READS => Outcome::Checking,
            _ => Outcome::Done,
        };
    }

    pub fn not_applied(&self) -> Option<PermissionMode> {
        match self.outcome {
            Outcome::NotApplied(mode) => Some(mode),
            _ => None,
        }
    }
}
