use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use jiff::Timestamp;

use crate::markdown::words;
use crate::{Row, RowContent, RowId, StepResult, Typed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingProgress {
    Looking,
    Stopped,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitPlace {
    Text,
    Input,
    Result,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub row: RowId,
    pub place: HitPlace,
    pub nth: usize,
}

type Words = HashMap<RowId, (Arc<Row>, Arc<str>)>;

#[derive(Clone, Default, PartialEq)]
pub struct ConversationSearch {
    text: Typed,
    hits: Arc<Vec<Hit>>,
    at: usize,
    steps: usize,
    has_older: bool,
    is_stopped: bool,
    reached: Option<Timestamp>,
    words: Arc<Words>,
}

impl ConversationSearch {
    pub fn text(&self) -> &str {
        self.text.text().trim()
    }

    pub fn count(&self) -> usize {
        self.hits.len()
    }

    pub fn number(&self) -> Option<usize> {
        (!self.hits.is_empty()).then_some(self.at + 1)
    }

    pub fn current(&self) -> Option<&Hit> {
        self.hits.get(self.at)
    }

    pub fn steps(&self) -> usize {
        self.steps
    }

    pub fn is_in(&self, row: &RowId) -> bool {
        self.hits.iter().any(|hit| hit.row == *row)
    }

    pub fn reached(&self) -> Option<Timestamp> {
        self.reached
    }

    pub fn progress(&self) -> FindingProgress {
        match (self.has_older, self.is_stopped) {
            (false, _) => FindingProgress::Finished,
            (true, true) => FindingProgress::Stopped,
            (true, false) => FindingProgress::Looking,
        }
    }

    pub(crate) fn wants_older(&self) -> bool {
        !self.text().is_empty() && self.progress() == FindingProgress::Looking
    }

    pub(crate) fn look_for(&mut self, text: Typed) {
        if text == self.text {
            return;
        }
        self.text = text;
        self.hits = Arc::default();
        self.at = 0;
    }

    pub(crate) fn stop(&mut self, is_stopped: bool) {
        self.is_stopped = is_stopped;
    }

    pub(crate) fn step(&mut self, down: bool) {
        let count = self.hits.len();
        self.steps += 1;
        if count > 0 {
            self.at = (self.at + if down { 1 } else { count - 1 }) % count;
        }
    }

    pub(crate) fn look_through(
        &mut self,
        rows: &[Arc<Row>],
        has_older: bool,
        reached: Option<Timestamp>,
    ) {
        self.has_older = has_older;
        self.reached = reached;
        let looked_for = self.text().to_owned();
        let before = self.current().cloned();
        let mut known = std::mem::take(Arc::make_mut(&mut self.words));
        let mut words = Words::with_capacity(rows.len());
        let mut hits = Vec::new();
        let mut look = |row: &RowId, place, text: &str| {
            let count = matches_in(text, &looked_for).len();
            hits.extend((0..count).map(|nth| Hit {
                row: row.clone(),
                place,
                nth,
            }));
        };
        for row in rows {
            match &row.content {
                RowContent::User(said) => look(&row.id, HitPlace::Text, &said.text),
                RowContent::Code(code) => look(&row.id, HitPlace::Text, &code.shown),
                RowContent::Diagram(source) => look(&row.id, HitPlace::Text, source),
                RowContent::Formula(formula) => {
                    look(&row.id, HitPlace::Text, &formula.written());
                }
                RowContent::OutsidePicture(picture) => {
                    look(&row.id, HitPlace::Text, &picture.told);
                }
                RowContent::Prose(text) | RowContent::Table(text) => {
                    let known = known.remove(&row.id);
                    let known = known.filter(|(known, _)| Arc::ptr_eq(known, row));
                    let (row, text) = known.unwrap_or_else(|| (row.clone(), words_of(text)));
                    look(&row.id, HitPlace::Text, &text);
                    words.insert(row.id.clone(), (row, text));
                }
                RowContent::Steps(steps) => {
                    for step in &steps.all {
                        look(step.id(), HitPlace::Input, step.input());
                        let result = step.result().map(StepResult::told);
                        look(step.id(), HitPlace::Result, &result.unwrap_or_default());
                    }
                }
                RowContent::AgentLetters(letters) => {
                    for letter in &letters.all {
                        let subject = letter.subject.as_deref().unwrap_or_default();
                        look(&letter.id, HitPlace::Input, subject);
                        look(&letter.id, HitPlace::Text, &letter.body);
                    }
                }
                RowContent::HostCommand(ran) => {
                    look(&row.id, HitPlace::Input, &ran.command);
                    let output = ran.output.as_ref().map(|output| output.told());
                    look(&row.id, HitPlace::Result, &output.unwrap_or_default());
                }
                RowContent::Time(_)
                | RowContent::Away(_)
                | RowContent::Pictures(_)
                | RowContent::UndrawablePicture(_)
                | RowContent::Files(_)
                | RowContent::Quiet
                | RowContent::Notice(_) => {}
            }
        }
        let last = hits.len().saturating_sub(1);
        self.at = match before {
            Some(before) => {
                let same = hits.iter().position(|hit| *hit == before);
                same.unwrap_or(self.at.min(last))
            }
            None => last,
        };
        self.hits = Arc::new(hits);
        self.words = Arc::new(words);
    }
}

fn words_of(text: &str) -> Arc<str> {
    words(text).into()
}

pub fn matches_in(text: &str, looked_for: &str) -> Vec<Range<usize>> {
    let wanted: Vec<char> = looked_for.trim().chars().flat_map(folded).collect();
    let mut found = Vec::new();
    let Some(first) = wanted.first() else {
        return found;
    };
    let mut from = 0;
    while let Some(letter) = text[from..].chars().next() {
        let next = from + letter.len_utf8();
        let end = folded(letter).next().filter(|letter| letter == first);
        match end.and_then(|_| match_end(&text[from..], &wanted)) {
            Some(length) => {
                found.push(from..from + length);
                from += length;
            }
            None => from = next,
        }
    }
    found
}

fn match_end(text: &str, wanted: &[char]) -> Option<usize> {
    let mut wanted = wanted.iter();
    for (place, letter) in text.char_indices() {
        for part in folded(letter) {
            if wanted.next() != Some(&part) {
                return None;
            }
        }
        if wanted.as_slice().is_empty() {
            return Some(place + letter.len_utf8());
        }
    }
    None
}

fn folded(letter: char) -> impl Iterator<Item = char> {
    let letter = if letter.is_whitespace() { ' ' } else { letter };
    letter.to_lowercase()
}
