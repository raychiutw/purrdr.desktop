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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoteNumber(u64);

#[derive(Clone, PartialEq, Eq)]
pub struct ChatNote {
    pub number: NoteNumber,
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
    number: NoteNumber,
    trouble: Option<NoteTrouble>,
    was_seen_since: bool,
    is_wanted: bool,
    turn: u64,
    is_reading: bool,
    is_updating: bool,
    is_outdated: bool,
    is_due: bool,
}

impl Seen {
    fn may_act(&self) -> bool {
        !self.is_updating && !self.is_outdated
    }
}

#[derive(Default)]
pub(crate) struct Notes {
    seen: HashMap<ChatKey, Seen>,
    last_number: u64,
    is_waiting: bool,
}

impl Notes {
    pub fn follow(&mut self, wanted: &[Wanted]) -> Vec<ToReadNote> {
        self.seen.retain(|chat, seen| {
            seen.is_wanted = wanted.iter().any(|kept| kept.chat == *chat);
            seen.is_wanted || seen.is_updating || seen.trouble == Some(NoteTrouble::Unsure)
        });
        let to_read = wanted.iter().filter_map(|wanted| {
            let Wanted {
                chat,
                known,
                can_read,
            } = wanted;
            let seen = self.seen.entry(chat.clone()).or_insert_with(|| Seen {
                is_wanted: true,
                is_due: true,
                ..Seen::default()
            });
            if seen.conversation != known.conversation {
                *seen = Seen {
                    conversation: known.conversation.clone(),
                    turn: seen.turn + 1,
                    is_wanted: true,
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
        let is_wanted = self.seen.values().any(|seen| seen.is_wanted);
        is_wanted && !std::mem::replace(&mut self.is_waiting, true)
    }

    pub fn also_waits(&mut self) -> bool {
        !std::mem::replace(&mut self.is_waiting, true)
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
        seen.is_outdated = false;
        let is_told_long_enough = std::mem::replace(&mut seen.was_seen_since, true);
        seen.trouble = seen.trouble.filter(|trouble| match trouble {
            NoteTrouble::Changed => note.is_some(),
            NoteTrouble::Unsure => is_same && !is_told_long_enough,
            NoteTrouble::UpdatedMeanwhile | NoteTrouble::NotUpdated => is_same,
        });
        if !is_same {
            self.last_number += 1;
            seen.number = NoteNumber(self.last_number);
        }
        seen.note = note;
    }

    pub fn text(&self, chat: &ChatKey, number: NoteNumber) -> Option<&str> {
        let seen = self.seen.get(chat).filter(|seen| seen.number == number)?;
        Some(&seen.note.as_ref()?.text)
    }

    pub fn handle(
        &mut self,
        chat: &ChatKey,
        number: NoteNumber,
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
        let seen = self.seen.get_mut(chat).filter(|seen| seen.may_act())?;
        let note = seen.note.clone()?;
        if seen.number != number {
            seen.trouble = Some(NoteTrouble::Changed);
            return None;
        }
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
        seen.is_outdated = !matches!(
            seen.trouble,
            Some(NoteTrouble::UpdatedMeanwhile | NoteTrouble::NotUpdated)
        );
        seen.was_seen_since = false;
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
                    seen.is_outdated = true;
                    seen.was_seen_since = false;
                }
            }
        }
    }

    pub fn shown(&self, chat: &ChatKey, rights: NoteRights) -> Option<ChatNote> {
        let seen = self.seen.get(chat)?;
        let note = seen.note.as_ref()?;
        let explanation = note.explanation.clone().filter(|_| note.is_explained);
        Some(ChatNote {
            number: seen.number,
            text: note.text.clone(),
            explanation,
            can_learn_more: note.can_learn_more && rights.can_handle_all,
            can_dismiss: rights.can_handle_all,
            is_read_only: rights.is_read_only,
            can_act: rights.can_act && seen.may_act(),
            needs_consent: rights.needs_consent,
            trouble: seen.trouble,
        })
    }
}

fn is_same(before: &Note, now: &Note) -> bool {
    before.text == now.text && before.is_explained == now.is_explained
}
