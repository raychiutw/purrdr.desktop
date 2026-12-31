use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::counterpart::Counterpart;
use crate::offline_files::LastSaid;
use crate::outbox::Seen;
use crate::relay_access::PairingMark;
use crate::{ChatKey, NotSent, private_files};

const FILE: &str = "messages.json";

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Left {
    InLine,
    UnderWay,
    NotSent(NotSent),
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Unsent {
    pub text: Arc<str>,
    pub quote: Option<Arc<str>>,
    pub said: Option<Arc<str>>,
    pub since: Timestamp,
    #[serde(flatten)]
    pub counterpart: Counterpart,
    #[serde(default)]
    pub last_said: Option<LastSaid>,
    #[serde(default)]
    pub to_group: bool,
    pub left: Left,
    #[serde(default = "in_line_by_default")]
    pub is_in_line: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<Arc<str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent: Option<Sent>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Sent {
    pub message: String,
    pub pairing: Option<PairingMark>,
    pub seen: Seen,
}

fn in_line_by_default() -> bool {
    true
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct UnsentTo {
    pub chat: ChatKey,
    #[serde(flatten)]
    pub message: Unsent,
}

pub(crate) struct UnsentFile {
    folder: Option<PathBuf>,
    written: Vec<UnsentTo>,
}

impl UnsentFile {
    pub fn open(folder: Option<PathBuf>) -> Self {
        let contents = folder
            .as_ref()
            .and_then(|folder| fs::read(folder.join(FILE)).ok());
        let written = contents.and_then(|contents| serde_json::from_slice(&contents).ok());
        Self {
            folder,
            written: written.unwrap_or_default(),
        }
    }

    pub fn read(&self) -> &[UnsentTo] {
        &self.written
    }

    pub fn keep(&mut self, unsent: &[UnsentTo]) -> bool {
        if self.written == unsent {
            return self.folder.is_some();
        }
        let Some(folder) = &self.folder else {
            return false;
        };
        let file = folder.join(FILE);
        let written = if unsent.is_empty() {
            private_files::remove(&file)
        } else {
            private_files::make_folder(folder).and_then(|()| {
                private_files::leave_out_of_backups(folder);
                private_files::write(&file, &serde_json::to_vec(unsent)?)
            })
        };
        if written.is_ok() {
            unsent.clone_into(&mut self.written);
        } else if private_files::remove(&file).is_ok() {
            self.written.clear();
        }
        written.is_ok()
    }
}
