use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use purrdr_relay_client::{FileAction, Message, Part, Role};
use serde::{Deserialize, Serialize};

use crate::clean::{clean, one_line};
use crate::markdown::pieces;
use crate::{AgentLetter, AgentLetters, Away, Language, Text, Token};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RowId(String);

impl RowId {
    fn new(message: &str, place: usize) -> Self {
        Self(format!("{message}#{place}"))
    }

    pub(crate) fn time(message: &str) -> Self {
        Self(format!("{message}#time"))
    }

    pub(crate) fn away(message: &str) -> Self {
        Self(format!("{message}#away"))
    }

    pub(crate) fn message(&self) -> &str {
        self.0.rsplit_once('#').map_or("", |(message, _)| message)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Row {
    pub id: RowId,
    pub content: RowContent,
}

impl fmt::Debug for Row {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Row(..)")
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum RowContent {
    Time(Timestamp),
    Away(Away),
    User(UserSaid),
    Prose(String),
    Code(Code),
    Table(String),
    Steps(Steps),
    AgentLetters(AgentLetters),
    Quiet,
    Notice(Notice),
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct UserSaid {
    pub text: String,
    pub images: u64,
    pub files: Vec<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Code {
    pub language: Option<String>,
    pub text: String,
    pub shown: String,
    pub colors: Vec<(std::ops::Range<usize>, Token)>,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Notice {
    Host(String),
    Images(u64),
    Stopped,
    ToolNotRun,
    NotUnderstood,
}

impl Notice {
    pub fn text(&self, language: Language) -> String {
        match self {
            Self::Host(text) => text.clone(),
            Self::Images(count) => images(*count, language),
            Self::Stopped => Text::YouStoppedTheAgent.in_language(language).into(),
            Self::ToolNotRun => Text::StepNotRun.in_language(language).into(),
            Self::NotUnderstood => Text::NotUnderstood.in_language(language).into(),
        }
    }
}

pub fn images(count: u64, language: Language) -> String {
    Text::ImageCount
        .in_language(language)
        .replace("{count}", &count.to_string())
}

#[derive(Clone, PartialEq, Eq)]
pub struct Steps {
    pub all: Vec<ToolStep>,
    pub unfolded: bool,
}

impl Steps {
    pub fn summary(&self, language: Language) -> String {
        let mut titles: Vec<(String, usize)> = Vec::new();
        for step in &self.all {
            let title = step.title(language);
            match titles.iter_mut().find(|(known, _)| *known == title) {
                Some((_, count)) => *count += 1,
                None => titles.push((title, 1)),
            }
        }
        let titles = titles.into_iter().map(|(title, count)| match count {
            1 => title,
            _ => format!("{title} ×{count}"),
        });
        titles.collect::<Vec<_>>().join(match language {
            Language::English => ", ",
            Language::TraditionalChinese => "、",
        })
    }

    pub fn count(&self, language: Language) -> String {
        match self.all.len() {
            1 => Text::OneStep.in_language(language).to_owned(),
            count => Text::StepCount
                .in_language(language)
                .replace("{count}", &count.to_string()),
        }
    }

    pub fn has_failed(&self) -> bool {
        self.all.iter().any(ToolStep::has_failed)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ToolStep {
    pub(crate) asked: Arc<Asked>,
    pub(crate) result: Option<Arc<StepResult>>,
}

impl ToolStep {
    pub fn title(&self, language: Language) -> String {
        let text = |text: Text| text.in_language(language).to_owned();
        match &self.asked.doing {
            Doing::Tool(name) => name.clone(),
            Doing::Skill(name) => text(Text::UsedSkill).replace("{name}", name),
            Doing::HandBack(from) => text(Text::ReportFrom).replace("{name}", from),
            Doing::Delegated(Some(title)) => title.clone(),
            Doing::Delegated(None) => text(Text::HandedOff),
            Doing::Thinking => text(Text::Thinking),
            Doing::Command => text(Text::Command),
            Doing::BackgroundWork => text(Text::BackgroundWork),
            Doing::Unknown => text(Text::StepResult),
            Doing::File(FileAction::Created) => text(Text::CreatedFile),
            Doing::File(FileAction::Overwritten | FileAction::Edited) => text(Text::ChangedFile),
            Doing::File(_) => text(Text::Image),
        }
    }

    pub fn input(&self) -> &str {
        &self.asked.input
    }

    pub fn result(&self) -> Option<&StepResult> {
        self.result.as_deref()
    }

    pub fn has_failed(&self) -> bool {
        self.result.as_ref().is_some_and(|result| result.failed)
    }

    pub(crate) fn is(&self, id: &RowId) -> bool {
        self.asked.id == *id || self.result.as_ref().is_some_and(|result| result.id == *id)
    }
}

#[derive(PartialEq, Eq)]
pub(crate) struct Asked {
    pub id: RowId,
    pub call: Option<String>,
    pub doing: Doing,
    input: String,
}

impl Asked {
    pub fn unknown(id: RowId) -> Self {
        Self {
            id,
            call: None,
            doing: Doing::Unknown,
            input: String::new(),
        }
    }
}

#[derive(PartialEq, Eq)]
pub(crate) enum Doing {
    Tool(String),
    Skill(String),
    HandBack(String),
    Delegated(Option<String>),
    File(FileAction),
    Thinking,
    Command,
    BackgroundWork,
    Unknown,
}

#[derive(PartialEq, Eq)]
pub struct StepResult {
    pub(crate) id: RowId,
    pub text: String,
    pub files: Vec<String>,
    pub failed: bool,
    pub truncated: bool,
}

#[derive(PartialEq, Eq)]
pub(crate) enum Item {
    Row(Arc<Row>),
    Step(ToolStep),
    Letter(Arc<AgentLetter>),
    Quiet(RowId),
    Result(String, Arc<StepResult>),
    CommandOutput(Arc<StepResult>),
}

impl Item {
    pub fn starts_turn(&self) -> bool {
        match self {
            Self::Row(row) => matches!(row.content, RowContent::User(_)),
            Self::Letter(letter) => !letter.is_sent,
            _ => false,
        }
    }

    pub fn is_work(&self) -> bool {
        match self {
            Self::Row(_) => self.is_said(),
            Self::Step(step) => step.asked.doing != Doing::Thinking,
            Self::Letter(letter) => letter.is_sent,
            Self::Quiet(_) | Self::Result(..) | Self::CommandOutput(_) => false,
        }
    }

    pub fn is_said(&self) -> bool {
        use RowContent::{Code, Prose, Table};
        matches!(self, Self::Row(row) if matches!(row.content, Prose(_) | Code(_) | Table(_)))
    }
}

#[derive(PartialEq, Eq)]
pub(crate) struct Prepared {
    pub id: String,
    pub at: Option<Timestamp>,
    pub said: String,
    pub is_from_user: bool,
    pub items: Vec<Item>,
}

impl Prepared {
    pub fn is_reply(&self) -> bool {
        !self.is_from_user && self.items.iter().any(Item::is_said)
    }

    pub fn starts_turn(&self) -> bool {
        let is_mine = |item: &Item| match item {
            Item::Row(row) => matches!(row.content, RowContent::User(_)),
            _ => false,
        };
        self.items.iter().any(is_mine)
    }

    pub fn counts_from(&self) -> Option<Timestamp> {
        let counts = |item: &Item| match item {
            Item::Row(row) => !matches!(row.content, RowContent::Notice(_)),
            Item::Step(step) => matches!(
                step.asked.doing,
                Doing::Command | Doing::Delegated(_) | Doing::File(_)
            ),
            Item::Result(_, result) => !result.files.is_empty(),
            Item::Letter(_) => true,
            Item::CommandOutput(_) | Item::Quiet(_) => false,
        };
        self.at.filter(|_| self.items.iter().any(counts))
    }

    pub fn new(message: Message) -> Self {
        let at = message.sent_at.and_then(|at| at.parse().ok());
        let mut items = Items {
            message: message.id,
            at,
            count: 0,
            items: Vec::new(),
        };
        let mut said = Vec::new();
        let is_said =
            |part: &Part| matches!(part, Part::Text(_) | Part::Images(_) | Part::Command(_));
        let is_from_user = message.role == Role::User && message.parts.iter().any(is_said);
        let mut user = UserSaid::default();
        for part in message.parts {
            match (message.role, part) {
                (Role::User, Part::Text(text)) => {
                    let text = clean(&text);
                    if !user.text.is_empty() {
                        user.text.push_str("\n\n");
                    }
                    user.text.push_str(text.trim_matches('\n'));
                    said.push(text);
                }
                (Role::User, Part::Images(count)) => user.images += count,
                (_, Part::Files(files)) => user.files.extend(files.iter().map(|file| clean(file))),
                (Role::System, Part::Text(text)) => {
                    items.row(RowContent::Notice(Notice::Host(clean(&text))));
                }
                (Role::Agent, Part::Text(text)) => {
                    let text = clean(&text);
                    for piece in pieces(&text) {
                        items.row(piece);
                    }
                    said.push(text);
                }
                (_, part) => items.part(part),
            }
        }
        if user != UserSaid::default() {
            let row = RowContent::User(user);
            items.row(row);
        }
        Self {
            id: items.message,
            at,
            said: said.join("\n\n"),
            is_from_user,
            items: items.items,
        }
    }
}

struct Items {
    message: String,
    at: Option<Timestamp>,
    count: usize,
    items: Vec<Item>,
}

impl Items {
    fn id(&mut self) -> RowId {
        self.count += 1;
        RowId::new(&self.message, self.count - 1)
    }

    fn row(&mut self, content: RowContent) {
        let id = self.id();
        self.items.push(Item::Row(Arc::new(Row { id, content })));
    }

    fn step(&mut self, call: Option<String>, doing: Doing, input: &str) {
        let id = self.id();
        self.items.push(Item::Step(ToolStep {
            asked: Arc::new(Asked {
                id,
                call,
                doing,
                input: clean(input),
            }),
            result: None,
        }));
    }

    fn result(&mut self, text: &str, failed: bool, truncated: bool) -> Arc<StepResult> {
        Arc::new(StepResult {
            id: self.id(),
            text: clean(text),
            files: Vec::new(),
            failed,
            truncated,
        })
    }

    fn finished_step(&mut self, doing: Doing, input: &str, result: Option<&str>, failed: bool) {
        self.step(None, doing, input);
        let result = result.map(|text| self.result(text, failed, false));
        if let Some(Item::Step(step)) = self.items.last_mut() {
            step.result = result;
        }
    }

    fn part(&mut self, part: Part) {
        match part {
            Part::Thinking(text) => self.step(None, Doing::Thinking, &text),
            Part::ToolCall { call, tool, input } => {
                self.step(call, Doing::Tool(one_line(&tool)), &input);
            }
            Part::ToolResult {
                call,
                text,
                failed,
                truncated,
                ..
            } => {
                let result = self.result(&text, failed, truncated);
                self.items
                    .push(Item::Result(call.unwrap_or_default(), result));
            }
            Part::Skill(name) => self.step(None, Doing::Skill(one_line(&name)), ""),
            Part::Note(text) => self.row(RowContent::Notice(Notice::Host(clean(&text)))),
            Part::Images(count) => self.row(RowContent::Notice(Notice::Images(count))),
            Part::Stopped => self.row(RowContent::Notice(Notice::Stopped)),
            Part::ToolNotRun => self.row(RowContent::Notice(Notice::ToolNotRun)),
            Part::Delegation {
                call,
                title,
                detail,
                agent,
                model,
                ..
            } => {
                let who = [agent, model].into_iter().flatten().collect::<Vec<_>>();
                let input = [Some(who.join(" · ")), detail]
                    .into_iter()
                    .flatten()
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n");
                let title = title.map(|title| one_line(&title));
                self.step(call, Doing::Delegated(title), &input);
            }
            Part::TaskEnded {
                completed,
                summary,
                result,
                ..
            } => self.finished_step(
                Doing::BackgroundWork,
                &summary.unwrap_or_default(),
                Some(&result.unwrap_or_default()),
                !completed,
            ),
            Part::HandBack { from, report } => {
                self.finished_step(Doing::HandBack(one_line(&from)), "", Some(&report), false);
            }
            Part::Command(command) => self.step(None, Doing::Command, &command),
            Part::CommandOutput {
                stdout,
                stderr,
                truncated,
            } => {
                let text = [stdout, stderr].map(|text| text.trim_end().to_owned());
                let text = text.into_iter().filter(|text| !text.is_empty());
                let text = text.collect::<Vec<_>>().join("\n");
                let result = self.result(&text, false, truncated);
                self.items.push(Item::CommandOutput(result));
            }
            Part::File { action, path } => {
                let path = clean(&path);
                if let Some(Item::Result(_, result)) = self.items.last_mut()
                    && let Some(result) = Arc::get_mut(result)
                {
                    result.files.push(path);
                } else {
                    self.step(None, Doing::File(action), &path);
                }
            }
            Part::AgentMessages {
                direction,
                messages,
            } if !messages.is_empty() => {
                for letter in messages {
                    let letter = AgentLetter::new(self.id(), letter, direction, self.at);
                    self.items.push(Item::Letter(Arc::new(letter)));
                }
            }
            Part::Quiet => {
                let id = self.id();
                self.items.push(Item::Quiet(id));
            }
            Part::Text(_) | Part::Files(_) => {}
            _ => self.row(RowContent::Notice(Notice::NotUnderstood)),
        }
    }
}
