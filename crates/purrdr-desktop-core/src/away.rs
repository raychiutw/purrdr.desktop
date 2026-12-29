use std::ops::Range;
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};

use crate::Text;
use crate::conversation::MOST_PAGES_LOOKED_IN;
use crate::message::{Item, Prepared};

pub(crate) const AWAY: SignedDuration = SignedDuration::from_mins(15);

#[derive(Clone, PartialEq)]
pub(crate) struct TimeAway {
    pub is_folded: bool,
    pub pages: usize,
    from: Timestamp,
    until: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Away {
    Reading,
    Done {
        turns: usize,
        minutes: i64,
        is_folded: bool,
    },
}

impl Away {
    pub(crate) fn is_folded(self) -> bool {
        matches!(
            self,
            Self::Done {
                is_folded: true,
                ..
            }
        )
    }

    pub fn text(self, write: impl Fn(Text) -> String) -> String {
        let Self::Done { turns, minutes, .. } = self else {
            return write(Text::ReadingWhileAway);
        };
        let turns = match turns {
            1 => write(Text::OneTurn),
            _ => write(Text::Turns).replace("{count}", &turns.to_string()),
        };
        write(Text::WhileYouWereAway)
            .replace("{turns}", &turns)
            .replace("{minutes}", &minutes.to_string())
    }
}

pub(crate) struct Told {
    pub away: Away,
    pub first: usize,
    pub reply: usize,
}

impl TimeAway {
    pub fn new(from: Timestamp, until: Timestamp) -> Option<Self> {
        (until.duration_since(from) >= AWAY).then_some(Self {
            is_folded: false,
            pages: 0,
            from,
            until,
        })
    }

    pub fn told(&self, messages: &[Arc<Prepared>], has_older: bool) -> Option<Told> {
        let is_whole = !has_older || self.reaches_back(messages);
        if !is_whole && self.pages >= MOST_PAGES_LOOKED_IN {
            return None;
        }
        let first = messages
            .iter()
            .position(|message| message.counts_from().is_some_and(|at| at > self.from))?;
        let mut turns = Vec::new();
        let mut turn = Turn::default();
        let mut reply = None;
        for (place, message) in messages.iter().enumerate().skip(first) {
            if message.counts_from().is_some_and(|at| at > self.until) {
                break;
            }
            if message.starts_turn() {
                turns.push(std::mem::take(&mut turn));
            }
            turn.add(message);
            if message.is_reply() {
                reply = Some(place);
            }
        }
        turns.push(turn);
        turns.retain(|turn| turn.has_reply);
        let worked: SignedDuration = turns.iter().filter_map(Turn::length).sum();
        let away = if is_whole {
            Away::Done {
                turns: turns.len(),
                minutes: (worked.as_secs() + 30) / 60,
                is_folded: self.is_folded,
            }
        } else {
            Away::Reading
        };
        let reply = reply?;
        Some(Told { away, first, reply })
    }

    pub fn wants_older(&self, messages: &[Arc<Prepared>]) -> bool {
        self.pages < MOST_PAGES_LOOKED_IN && !self.reaches_back(messages)
    }

    fn reaches_back(&self, messages: &[Arc<Prepared>]) -> bool {
        let oldest = messages.iter().find_map(|message| message.at);
        oldest.is_some_and(|at| at <= self.from)
    }
}

#[derive(Default)]
struct Turn {
    span: Option<Range<Timestamp>>,
    has_reply: bool,
}

impl Turn {
    fn add(&mut self, message: &Prepared) {
        self.has_reply |= message.is_reply();
        if let Some(at) = message.counts_from() {
            let span = self.span.take().unwrap_or(at..at);
            self.span = Some(span.start.min(at)..span.end.max(at));
        }
    }

    fn length(&self) -> Option<SignedDuration> {
        let span = self.span.as_ref()?;
        Some(span.end.duration_since(span.start))
    }
}

pub(crate) fn last_words(items: &[Item]) -> usize {
    let end = items.iter().rposition(Item::is_said);
    let end = end.map_or(0, |last| last + 1);
    let said = items[..end].iter().rev().take_while(|item| item.is_said());
    end - said.count()
}
