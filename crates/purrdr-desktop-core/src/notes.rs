use std::collections::HashMap;
use std::fmt;

use purrdr_relay_client::{
    self as relay, Connection, ConversationId, Error, Note, NoteAction as Handling,
};

use crate::{ChatKey, HostId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteAct {
    LearnMore,
    KnewIt,
    Dismiss,
    Discuss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteTrouble {
    Changed,
    UpdatedMeanwhile,
    Unsure,
    NotUpdated,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ChatNote {
    pub text: String,
    pub explanation: Option<String>,
    pub can_learn_more: bool,
    pub can_dismiss: bool,
    pub is_read_only: bool,
    pub can_act: bool,
    pub needs_consent: bool,
    pub trouble: Option<NoteTrouble>,
}

impl fmt::Debug for ChatNote {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ChatNote")
            .field("can_act", &self.can_act)
            .field("trouble", &self.trouble)
            .finish_non_exhaustive()
    }
}

pub(crate) struct ToReadNote {
    chat: ChatKey,
    known: relay::Chat,
    turn: u64,
}

pub(crate) struct NoteRead {
    pub chat: ChatKey,
    turn: u64,
    result: Result<Option<Note>, Error>,
}

pub(crate) struct ToHandleNote {
    chat: ChatKey,
    note: Note,
    handling: Handling,
    turn: u64,
}

pub(crate) struct NoteHandled {
    pub chat: ChatKey,
    turn: u64,
    result: Result<(), Error>,
}

impl ToReadNote {
    pub fn host(&self) -> &HostId {
        self.chat.host()
    }

    pub async fn run(self, connection: &Connection) -> NoteRead {
        NoteRead {
            result: connection.note(&self.known).await,
            chat: self.chat,
            turn: self.turn,
        }
    }
}

impl ToHandleNote {
    pub async fn run(self, connection: &Connection) -> NoteHandled {
        NoteHandled {
            result: connection.handle_note(&self.note, self.handling).await,
            chat: self.chat,
            turn: self.turn,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct NoteRights {
    pub can_handle_all: bool,
    pub is_read_only: bool,
    pub can_act: bool,
    pub needs_consent: bool,
}

pub(crate) struct Wanted {
    pub chat: ChatKey,
    pub known: relay::Chat,
    pub can_read: bool,
}

#[derive(Default)]
struct Seen {
    conversation: Option<ConversationId>,
    note: Option<Note>,
    trouble: Option<NoteTrouble>,
    turn: u64,
    is_reading: bool,
    is_updating: bool,
    is_due: bool,
}

#[derive(Default)]
pub(crate) struct Notes {
    seen: HashMap<ChatKey, Seen>,
    is_waiting: bool,
}

impl Notes {
    pub fn follow(&mut self, wanted: &[Wanted]) -> Vec<ToReadNote> {
        self.seen
            .retain(|chat, seen| seen.is_updating || wanted.iter().any(|kept| kept.chat == *chat));
        let to_read = wanted.iter().filter_map(|wanted| {
            let Wanted {
                chat,
                known,
                can_read,
            } = wanted;
            let seen = self.seen.entry(chat.clone()).or_insert_with(|| Seen {
                is_due: true,
                ..Seen::default()
            });
            if seen.conversation != known.conversation {
                *seen = Seen {
                    conversation: known.conversation.clone(),
                    turn: seen.turn + 1,
                    is_due: true,
                    ..Seen::default()
                };
            }
            if !can_read || !seen.is_due || seen.is_reading || seen.is_updating {
                return None;
            }
            seen.is_due = false;
            seen.is_reading = true;
            Some(ToReadNote {
                chat: chat.clone(),
                known: known.clone(),
                turn: seen.turn,
            })
        });
        to_read.collect()
    }

    pub fn starts_to_wait(&mut self) -> bool {
        !self.seen.is_empty() && !std::mem::replace(&mut self.is_waiting, true)
    }

    pub fn waited(&mut self) {
        self.is_waiting = false;
        for seen in self.seen.values_mut() {
            seen.is_due = true;
        }
    }

    pub fn read(&mut self, read: NoteRead) {
        let Some(seen) = self.seen.get_mut(&read.chat) else {
            return;
        };
        if seen.turn != read.turn {
            return;
        }
        seen.is_reading = false;
        let Ok(note) = read.result else {
            return;
        };
        let is_same = match (&seen.note, &note) {
            (Some(before), Some(now)) => is_same(before, now),
            _ => false,
        };
        if !is_same || seen.trouble == Some(NoteTrouble::Unsure) {
            seen.trouble = seen
                .trouble
                .filter(|trouble| *trouble == NoteTrouble::Changed && note.is_some());
        }
        seen.note = note;
    }

    pub fn text(&self, chat: &ChatKey) -> Option<&str> {
        Some(&self.seen.get(chat)?.note.as_ref()?.text)
    }

    pub fn handle(
        &mut self,
        chat: &ChatKey,
        act: NoteAct,
        rights: NoteRights,
    ) -> Option<ToHandleNote> {
        if !rights.can_act || rights.needs_consent {
            return None;
        }
        let handling = match act {
            NoteAct::LearnMore if rights.can_handle_all => Handling::LearnMore,
            NoteAct::Dismiss if rights.can_handle_all => Handling::Dismiss,
            NoteAct::KnewIt => Handling::KnewIt,
            NoteAct::LearnMore | NoteAct::Dismiss | NoteAct::Discuss => return None,
        };
        let seen = self.seen.get_mut(chat).filter(|seen| !seen.is_updating)?;
        let note = seen.note.clone()?;
        seen.is_updating = true;
        seen.is_reading = false;
        seen.trouble = None;
        seen.turn += 1;
        Some(ToHandleNote {
            chat: chat.clone(),
            note,
            handling,
            turn: seen.turn,
        })
    }

    pub fn handled(&mut self, handled: NoteHandled) {
        let Some(seen) = self.seen.get_mut(&handled.chat) else {
            return;
        };
        if seen.turn != handled.turn {
            return;
        }
        seen.is_updating = false;
        seen.trouble = handled.result.err().map(|error| match error {
            Error::OutcomeUnknown => NoteTrouble::Unsure,
            Error::NoteGone => NoteTrouble::Changed,
            Error::NotesChanged => NoteTrouble::UpdatedMeanwhile,
            _ => NoteTrouble::NotUpdated,
        });
        seen.is_due = seen.trouble != Some(NoteTrouble::Unsure);
    }

    pub fn are_due(&mut self, host: &HostId) {
        for (chat, seen) in &mut self.seen {
            if chat.host() == host {
                seen.is_due = true;
            }
        }
    }

    pub fn give_up(&mut self, host: &HostId) {
        for (chat, seen) in &mut self.seen {
            if chat.host() == host {
                seen.turn += 1;
                seen.is_reading = false;
                seen.is_due = true;
                if std::mem::take(&mut seen.is_updating) {
                    seen.trouble = Some(NoteTrouble::Unsure);
                }
            }
        }
    }

    pub fn shown(&self, chat: &ChatKey, rights: NoteRights) -> Option<ChatNote> {
        let seen = self.seen.get(chat)?;
        let note = seen.note.as_ref()?;
        let explanation = note.explanation.clone().filter(|_| note.is_explained);
        Some(ChatNote {
            text: note.text.clone(),
            explanation,
            can_learn_more: note.can_learn_more && rights.can_handle_all,
            can_dismiss: rights.can_handle_all,
            is_read_only: rights.is_read_only,
            can_act: rights.can_act && !seen.is_updating,
            needs_consent: rights.needs_consent,
            trouble: seen.trouble,
        })
    }
}

fn is_same(before: &Note, now: &Note) -> bool {
    before.text == now.text && before.is_explained == now.is_explained
}
