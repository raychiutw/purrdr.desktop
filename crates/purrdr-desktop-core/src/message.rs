use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use purrdr_relay_client::{self as relay, FileAction, Message, OutputId, Part, Role};
use serde::{Deserialize, Serialize};

use crate::Formula;
use crate::background::about_delegation;
use crate::clean::{clean, one_line};
use crate::file_kind::{FileKind, is_shown_as_a_card, is_undrawable_picture, may_be_drawn};
use crate::highlight::colors as colors_of;
use crate::markdown::pieces;
use crate::path_mentions::is_on_a_drive;
use crate::{AgentLetter, AgentLetters, Away, Language, Text, Token};

const TAB: &str = "    ";
const SHELL_TOOLS: [&str; 2] = ["Bash", "PowerShell"];
const SHELL_IN_BACKGROUND: [&str; 3] = [
    "running in background with ID: ",
    "backgrounded by user with ID: ",
    "moved to the background (ID: ",
];
const ANTIGRAVITY_IN_BACKGROUND: &str = "running as a background task with task id: ";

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

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub id: RowId,
    pub content: RowContent,
}

impl fmt::Debug for Row {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Row(..)")
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowContent {
    #[serde(skip)]
    Time(Timestamp),
    #[serde(skip)]
    Away(Away),
    User(UserSaid),
    Prose(String),
    Code(Code),
    Diagram(String),
    Formula(Formula),
    Table(String),
    Pictures(Vec<HostPicture>),
    OutsidePicture(OutsidePicture),
    UndrawablePicture(HostPicture),
    Files(Vec<String>),

    #[serde(skip)]
    Steps(Steps),
    AgentLetters(AgentLetters),
    Quiet,
    Notice(Notice),
    HostCommand(HostCommand),
}

impl RowContent {
    pub fn is_said(&self) -> bool {
        use RowContent::{Code, Diagram, Formula, Prose, Table};
        matches!(
            self,
            Prose(_) | Code(_) | Diagram(_) | Formula(_) | Table(_)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PictureSource {
    Read,
    Captured,
    Generated,
}

impl PictureSource {
    fn of(source: relay::ImageSource) -> Option<Self> {
        match source {
            relay::ImageSource::Read => Some(Self::Read),
            relay::ImageSource::Captured => Some(Self::Captured),
            relay::ImageSource::Generated => Some(Self::Generated),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostPicture {
    pub path: String,
    pub told: String,
    #[serde(default)]
    pub source: Option<PictureSource>,
}

impl HostPicture {
    pub(crate) fn new(path: impl Into<String>, told: &str) -> Self {
        Self {
            path: path.into(),
            told: told.trim().to_owned(),
            source: None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutsidePicture {
    pub told: String,
    pub link: String,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSaid {
    pub text: String,
    pub images: u64,
    pub pictures: Vec<HostPicture>,
    pub undrawable_pictures: Vec<String>,
    pub files: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostCommand {
    pub command: String,
    pub output: Option<Arc<StepResult>>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "PlainCode", into = "PlainCode")]
pub struct Code {
    pub language: Option<String>,
    pub text: String,
    pub shown: String,
    pub colors: Vec<(std::ops::Range<usize>, Token)>,
}

#[derive(Serialize, Deserialize)]
struct PlainCode {
    language: Option<String>,
    text: String,
}

impl From<PlainCode> for Code {
    fn from(plain: PlainCode) -> Self {
        Self::new(plain.language, plain.text)
    }
}

impl From<Code> for PlainCode {
    fn from(code: Code) -> Self {
        Self {
            language: code.language,
            text: code.text,
        }
    }
}

impl Code {
    pub(crate) fn new(language: Option<String>, text: String) -> Self {
        let shown = text.replace('\t', TAB);
        let colors = language.as_deref();
        let colors = colors.map_or_else(Vec::new, |language| colors_of(language, &shown));
        Self {
            language,
            text,
            shown,
            colors,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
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
            Doing::BackgroundWork => text(Text::BackgroundWork),
            Doing::Unknown => text(Text::StepResult),
            Doing::File(FileWork::Created) => text(Text::CreatedFile),
            Doing::File(FileWork::Changed) => text(Text::ChangedFile),
            Doing::File(FileWork::Image) => text(Text::Image),
        }
    }

    pub fn id(&self) -> &RowId {
        &self.asked.id
    }

    pub fn input(&self) -> &str {
        &self.asked.input
    }

    pub fn result(&self) -> Option<&StepResult> {
        self.result.as_deref()
    }

    pub fn is_left_out(&self) -> bool {
        self.asked.is_left_out
    }

    pub fn has_failed(&self) -> bool {
        self.result.as_ref().is_some_and(|result| result.failed)
    }

    pub fn work(&self) -> Option<&str> {
        let is_work = matches!(self.asked.doing, Doing::Delegated(_));
        self.asked.call.as_deref().filter(|_| is_work)
    }

    pub fn may_print_more(&self) -> bool {
        let is_tool = matches!(self.asked.doing, Doing::Tool(_));
        let is_over = self.result.is_some() && !self.runs_in_background();
        is_tool && self.call().is_some() && !is_over
    }

    pub fn runs_in_background(&self) -> bool {
        let Doing::Tool(tool) = &self.asked.doing else {
            return false;
        };
        let own_task = self.call().and_then(antigravity_task);
        let is_told = |line: &str| match &own_task {
            Some(task) => line
                .split_once(ANTIGRAVITY_IN_BACKGROUND)
                .is_some_and(|(_, told)| told.trim_end().ends_with(task)),
            None => {
                SHELL_TOOLS.contains(&&**tool)
                    && line.starts_with("Command ")
                    && SHELL_IN_BACKGROUND.iter().any(|told| line.contains(told))
            }
        };
        let result = self.result.as_ref().filter(|result| !result.failed);
        result.is_some_and(|result| result.text.lines().any(is_told))
    }

    pub(crate) fn call(&self) -> Option<&str> {
        self.asked.call.as_deref().filter(|call| !call.is_empty())
    }

    pub fn has_whole_output(&self) -> bool {
        self.result
            .as_ref()
            .is_some_and(|result| result.full.is_some())
    }

    pub(crate) fn is(&self, id: &RowId) -> bool {
        self.asked.id == *id || self.result.as_ref().is_some_and(|result| result.id == *id)
    }
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Asked {
    pub id: RowId,
    pub call: Option<String>,
    pub doing: Doing,
    #[serde(skip)]
    input: String,
    #[serde(skip, default = "left_out")]
    is_left_out: bool,
}

fn left_out() -> bool {
    true
}

fn antigravity_task(call: &str) -> Option<String> {
    let step = call.strip_prefix("agy-")?.strip_suffix(":0")?;
    let step: u64 = step.parse().ok()?;
    Some(format!("/task-{}", step + 1))
}

impl Asked {
    pub fn of(result: &StepResult) -> Self {
        Self {
            id: result.id.clone(),
            call: None,
            doing: Doing::Unknown,
            input: String::new(),
            is_left_out: result.is_left_out,
        }
    }
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum FileWork {
    Created,
    Changed,
    Image,
}

impl From<relay::FileAction> for FileWork {
    fn from(action: relay::FileAction) -> Self {
        match action {
            relay::FileAction::Created => Self::Created,
            relay::FileAction::Overwritten | relay::FileAction::Edited => Self::Changed,
            _ => Self::Image,
        }
    }
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Doing {
    Tool(String),
    Skill(String),
    HandBack(String),
    Delegated(Option<String>),
    File(FileWork),
    Thinking,
    BackgroundWork,
    Unknown,
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
pub struct StepResult {
    pub(crate) id: RowId,
    #[serde(skip)]
    pub text: String,
    #[serde(skip)]
    pub files: Vec<String>,
    pub failed: bool,
    pub truncated: bool,
    #[serde(skip, default = "left_out")]
    pub is_left_out: bool,
    #[serde(skip)]
    pub(crate) full: Option<OutputId>,
    #[serde(default)]
    pub exit_code: Option<i64>,
}

impl StepResult {
    pub fn told(&self) -> String {
        let text = Some(&self.text).filter(|text| !text.is_empty());
        let parts: Vec<_> = text.into_iter().chain(&self.files).cloned().collect();
        parts.join("\n")
    }
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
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
        let is_said = |row: &Row| {
            row.content.is_said() || matches!(row.content, RowContent::OutsidePicture(_))
        };
        matches!(self, Self::Row(row) if is_said(row))
    }
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Prepared {
    pub id: String,
    pub at: Option<Timestamp>,
    pub said: String,
    pub is_from_user: bool,
    pub items: Vec<Item>,
    #[serde(skip)]
    pub delegation: Option<Message>,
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
            Item::Step(step) => matches!(step.asked.doing, Doing::Delegated(_) | Doing::File(_)),
            Item::Result(_, result) => !result.files.is_empty(),
            Item::Letter(_) => true,
            Item::CommandOutput(_) | Item::Quiet(_) => false,
        };
        self.at.filter(|_| self.items.iter().any(counts))
    }

    pub fn new(message: Message) -> Self {
        let at = message.sent_at.as_ref().and_then(|at| at.parse().ok());
        let delegation = about_delegation(&message);
        let mut items = Items {
            message: message.id,
            at,
            count: 0,
            items: Vec::new(),
        };
        let mut said = Vec::new();
        let is_said = |part: &Part| {
            matches!(
                part,
                Part::Text(_) | Part::Images { .. } | Part::Files(_) | Part::Command(_)
            )
        };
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
                (Role::User, Part::Images { count, paths }) => {
                    user.images += count.saturating_sub(paths.len() as u64);
                    user.attach(paths);
                }
                (_, Part::Files(files)) => user.attach(files),
                (Role::System, Part::Text(text)) => {
                    items.row(RowContent::Notice(Notice::Host(clean(&text))));
                }
                (Role::Agent, Part::Text(text)) => {
                    let text = clean(&text);
                    for piece in pieces(&text) {
                        match piece {
                            RowContent::Pictures(pictures) => items.pictures(pictures),
                            piece => items.row(piece),
                        }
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
            delegation,
        }
    }
}

impl UserSaid {
    fn attach(&mut self, paths: Vec<String>) {
        for path in paths {
            let path = clean(&path);
            if is_picture_on_host(&path) {
                self.pictures.push(HostPicture::new(path, ""));
            } else if is_on_host(&path) && is_undrawable_picture(&path) {
                self.undrawable_pictures.push(path);
            } else {
                self.files.push(path);
            }
        }
    }
}

fn is_on_host(path: &str) -> bool {
    path.starts_with('/') || is_on_a_drive(path)
}

fn is_picture_on_host(path: &str) -> bool {
    is_on_host(path) && FileKind::of(path) == FileKind::Picture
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

    fn pictures(&mut self, more: Vec<HostPicture>) {
        for picture in more {
            if !may_be_drawn(&picture.path) {
                self.row(RowContent::UndrawablePicture(picture));
            } else if let Some(Item::Row(row)) = self.items.last_mut()
                && let Some(row) = Arc::get_mut(row)
                && let RowContent::Pictures(pictures) = &mut row.content
            {
                pictures.push(picture);
            } else {
                self.row(RowContent::Pictures(vec![picture]));
            }
        }
    }

    fn step(&mut self, call: Option<String>, doing: Doing, input: &str) {
        let id = self.id();
        self.items.push(Item::Step(ToolStep {
            asked: Arc::new(Asked {
                id,
                call,
                doing,
                input: clean(input),
                is_left_out: false,
            }),
            result: None,
        }));
    }

    fn result(
        &mut self,
        text: &str,
        failed: bool,
        truncated: bool,
        full: Option<OutputId>,
    ) -> Arc<StepResult> {
        Arc::new(StepResult {
            id: self.id(),
            text: clean(text),
            files: Vec::new(),
            failed,
            truncated,
            is_left_out: false,
            full,
            exit_code: None,
        })
    }

    fn finished_step(&mut self, doing: Doing, input: &str, result: Option<&str>, failed: bool) {
        self.step(None, doing, input);
        let result = result.map(|text| self.result(text, failed, false, None));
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
                full,
                ..
            } => {
                let result = self.result(&text, failed, truncated, full);
                self.items
                    .push(Item::Result(call.unwrap_or_default(), result));
            }
            Part::Skill(name) => self.step(None, Doing::Skill(one_line(&name)), ""),
            Part::Note(text) => self.row(RowContent::Notice(Notice::Host(clean(&text)))),
            Part::Images { count, .. } => self.row(RowContent::Notice(Notice::Images(count))),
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
            Part::Command(command) => self.row(RowContent::HostCommand(HostCommand {
                command: clean(&command),
                output: None,
            })),
            Part::CommandOutput {
                stdout,
                stderr,
                truncated,
                exit_code,
            } => {
                let text = [stdout, stderr].map(|text| text.trim_end().to_owned());
                let text = text.into_iter().filter(|text| !text.is_empty());
                let text = text.collect::<Vec<_>>().join("\n");
                let mut result = self.result(&text, false, truncated, None);
                if let Some(result) = Arc::get_mut(&mut result) {
                    result.exit_code = exit_code;
                }
                self.items.push(Item::CommandOutput(result));
            }
            Part::File {
                action,
                path,
                image,
            } => {
                let path = clean(&path);
                let is_new = matches!(action, FileAction::Created | FileAction::Overwritten);
                let is_picture = match action {
                    FileAction::Image => is_on_host(&path),
                    _ => is_new && is_picture_on_host(&path),
                };
                if is_picture {
                    let source = image.and_then(PictureSource::of);
                    let picture = HostPicture::new(path, "");
                    return self.pictures(vec![HostPicture { source, ..picture }]);
                }
                let shown = is_shown_as_a_card(&path);
                let card = (is_new && shown && is_on_host(&path)).then(|| path.clone());
                if let Some(Item::Result(_, result)) = self.items.last_mut()
                    && let Some(result) = Arc::get_mut(result)
                {
                    result.files.push(path);
                } else {
                    self.step(None, Doing::File(action.into()), &path);
                }
                if let Some(file) = card {
                    self.row(RowContent::Files(vec![file]));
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
