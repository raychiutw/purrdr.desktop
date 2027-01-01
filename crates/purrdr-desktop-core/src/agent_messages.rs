use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use purrdr_relay_client::{AgentMessage, AgentMessageDirection, AgentMessagePurpose};
use serde::{Deserialize, Serialize};

use crate::clean::{clean, one_line};
use crate::{Language, RowId, Text};

const MOST_NAMES: usize = 3;
const NAMES_BEFORE_OTHERS: usize = 2;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentLetter {
    pub id: RowId,
    pub name: Option<String>,
    pub subject: Option<String>,
    pub body: String,
    pub at: Option<Timestamp>,
    pub is_sent: bool,
    #[serde(default)]
    pub is_question: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentLetters {
    pub all: Vec<Arc<AgentLetter>>,
    pub unfolded: bool,
}

impl fmt::Debug for AgentLetter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AgentLetter(..)")
    }
}

impl AgentLetter {
    pub(crate) fn new(
        id: RowId,
        letter: AgentMessage,
        direction: AgentMessageDirection,
        at: Option<Timestamp>,
    ) -> Self {
        let line = |text: Option<String>| {
            let text = text.map(|text| one_line(&text));
            text.filter(|text| !text.is_empty())
        };
        Self {
            id,
            name: line(letter.name),
            subject: line(letter.subject),
            body: clean(&letter.body).trim_matches('\n').to_owned(),
            at,
            is_sent: direction == AgentMessageDirection::Sent,
            is_question: letter.purpose == Some(AgentMessagePurpose::Question),
        }
    }

    pub fn who(&self, language: Language) -> &str {
        let unknown = Text::AnotherAgent.in_language(language);
        self.name.as_deref().unwrap_or(unknown)
    }

    pub fn heading(&self, language: Language) -> String {
        let who = self.who(language);
        match &self.subject {
            Some(subject) => format!("{who} · {subject}"),
            None => who.to_owned(),
        }
    }

    pub fn about(&self) -> Option<&str> {
        let first_line = || {
            let mut lines = self.body.lines().map(str::trim);
            lines.find(|line| !line.is_empty())
        };
        self.subject.as_deref().or_else(first_line)
    }

    pub fn copied(&self) -> String {
        let subject = self.subject.as_deref();
        let body = Some(self.body.as_str()).filter(|body| !body.is_empty());
        let parts = subject.into_iter().chain(body);
        parts.collect::<Vec<_>>().join("\n\n")
    }
}

impl AgentLetters {
    pub fn title(&self, language: Language) -> String {
        let mut names: Vec<Option<&str>> = Vec::new();
        for letter in &self.all {
            let name = letter.name.as_deref();
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let is_sent = self.all.first().is_some_and(|letter| letter.is_sent);
        let only_asks = self.all.iter().all(|letter| letter.is_question);
        if is_sent && names == [None] {
            let to = match only_asks {
                true => Text::QuestionForAnotherAgent,
                false => Text::ToAnotherAgent,
            };
            return to.in_language(language).to_owned();
        }
        let unknown = Text::AnotherAgent.in_language(language);
        let shown = match names.len() {
            ..=MOST_NAMES => names.len(),
            _ => NAMES_BEFORE_OTHERS,
        };
        let others = names.len() - shown;
        let names = names.into_iter().take(shown);
        let names: Vec<_> = names.map(|name| name.unwrap_or(unknown)).collect();
        let names = names.join(match language {
            Language::English => ", ",
            Language::TraditionalChinese => "、",
        });
        let names = match others {
            0 => names,
            _ => Text::AndOthers
                .in_language(language)
                .replace("{count}", &others.to_string())
                .replace("{names}", &names),
        };
        let to = match (is_sent, only_asks) {
            (true, true) => Text::QuestionFor,
            (true, false) => Text::HandedTo,
            (false, _) => return names,
        };
        to.in_language(language).replace("{name}", &names)
    }

    pub fn about(&self, language: Language) -> Option<String> {
        match &self.all[..] {
            [only] => only.about().map(str::to_owned),
            all => Some(
                Text::MessageCount
                    .in_language(language)
                    .replace("{count}", &all.len().to_string()),
            ),
        }
    }

    pub fn at(&self) -> Option<Timestamp> {
        self.all.last()?.at
    }

    pub fn copied(&self, language: Language) -> String {
        let letters = self.all.iter().map(|letter| {
            let body = letter.copied();
            match self.all.len() {
                1 => body,
                _ => format!("{}\n{body}", letter.who(language)),
            }
        });
        letters.collect::<Vec<_>>().join("\n\n")
    }
}
