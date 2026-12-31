use std::fmt;
use std::sync::Arc;

use purrdr_relay_client as relay;
use relay::OptionEffect;

use crate::allowance::Allowance;
use crate::clean::{clean, hides_letters, one_line};
use crate::{Language, SourceTrouble, Typed};

const LONGEST_ANSWER: usize = 2000;
const HOST_CUTS_AT: usize = 2000;
const CUT: char = '…';

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RequestKey(pub(crate) u64);

impl fmt::Display for RequestKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "request-{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    AllowOnce,
    Deny,
    Choose(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum RequestAct {
    Answer(Verdict),
    StartNote(Verdict),
    WriteNote(Typed),
    DropNote,
    SendNote,
    Pick { question: usize, option: usize },
    Write { question: usize, text: Typed },
    ShowQuestion(usize),
    SendAnswers,
    Discuss,
}

impl RequestAct {
    pub(crate) fn is_writing(&self) -> bool {
        !matches!(
            self,
            Self::Answer(_) | Self::SendNote | Self::SendAnswers | Self::Discuss
        )
    }
}

#[derive(Clone, PartialEq)]
pub enum Asked {
    Approval(Arc<ApprovalAsked>),
    Questions(Arc<QuestionsAsked>),
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Withheld {
    Shortened,
    Collapsed { lines: Option<u32> },
    PartlyOffscreen,
    Unreadable,
    Unrecognized,
    NothingSaid,
    HostTooOld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Command,
    Path,
    Paths,
    Link,
    Other,
}

#[derive(PartialEq)]
pub struct ApprovalAsked {
    pub tool: String,
    pub kind: ActionKind,
    pub is_from_screen: bool,
    pub summary: Option<String>,
    pub text: Option<String>,
    pub note: Option<String>,
    pub question: Option<String>,
    pub folder: Option<String>,
    pub tail: Option<String>,
    pub withheld: Option<Withheld>,
    pub hid_letters: bool,
    pub can_allow_once: bool,
    pub can_deny: bool,
    pub can_explain: bool,
    pub choices: Vec<Choice>,
    pub has_unexplained_choices: bool,
    pub has_only_choices: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Choice {
    pub number: i64,
    offer: Offer,
    description: Option<String>,
    pub is_remembered: bool,
    pub takes_text: bool,
    denies: bool,
}

#[derive(Clone, PartialEq, Eq)]
enum Offer {
    Named(String),
    Allows(Allowance),
}

#[derive(PartialEq)]
pub struct QuestionsAsked {
    pub questions: Vec<QuestionAsked>,
    pub can_discuss: bool,
    pub hid_letters: bool,
    pub(crate) only_in_terminal: bool,
}

#[derive(PartialEq)]
pub struct QuestionAsked {
    pub title: Option<String>,
    pub text: String,
    pub options: Vec<AnswerOption>,
    pub multiple: bool,
    pub takes_text: bool,
}

#[derive(PartialEq)]
pub struct AnswerOption {
    pub label: String,
    pub description: Option<String>,
    pub preview: Option<String>,
    original: String,
}

#[derive(Clone, Default, PartialEq)]
pub struct Draft {
    pub note: Option<Note>,
    pub answers: Vec<AnswerDraft>,
    pub question: usize,
}

#[derive(Clone, PartialEq)]
pub struct Note {
    pub verdict: Verdict,
    pub text: String,
}

#[derive(Clone, Default, PartialEq)]
pub struct AnswerDraft {
    pub picked: Vec<usize>,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hindrance {
    ReadOnly,
    OnlyInTerminal,
    Offline,
    HostTooOld,
    Herdr,
    Source(SourceTrouble),
    Changed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NotSent,
    NotAccepted,
    MaybeNotReceived,
    ChangedBeforeAllowing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestNotice {
    AnsweredElsewhere,
    HandedOver,
    TextNotDelivered,
    TooLate,
    Gone,
    Unconfirmed,
    ScreenChanged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookElsewhere {
    Terminal,
    UpdateHost,
    Source,
}

#[derive(Clone, PartialEq)]
pub struct RequestCard {
    pub key: RequestKey,
    pub asked: Asked,
    pub draft: Draft,
    pub more: usize,
    pub hindrance: Option<Hindrance>,
    pub problem: Option<Problem>,
    pub(crate) sending: bool,
    pub(crate) settled: bool,
}

impl RequestCard {
    pub fn is_sending(&self) -> bool {
        self.sending
    }

    pub fn can_answer(&self) -> bool {
        self.settled && self.can_write()
    }

    pub fn can_write(&self) -> bool {
        !self.sending && self.hindrance.is_none()
    }

    pub fn can_send_answers(&self) -> bool {
        self.can_answer() && self.asked.replies(&self.draft).is_some()
    }

    pub fn can_send_note(&self) -> bool {
        let note = self.draft.note.as_ref();
        self.can_answer() && note.is_some_and(|note| !is_too_long(&note.text))
    }
}

impl fmt::Debug for RequestCard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RequestCard")
            .field("key", &self.key)
            .field("more", &self.more)
            .field("hindrance", &self.hindrance)
            .field("problem", &self.problem)
            .field("sending", &self.sending)
            .field("settled", &self.settled)
            .finish_non_exhaustive()
    }
}

impl RequestNotice {
    pub(crate) fn passes(self) -> bool {
        matches!(
            self,
            Self::AnsweredElsewhere | Self::HandedOver | Self::Gone | Self::ScreenChanged
        )
    }

    pub fn needs_a_look(self) -> bool {
        matches!(self, Self::Unconfirmed | Self::TooLate)
    }
}

impl Asked {
    pub(crate) fn read(content: &relay::RequestContent, can_explain: bool) -> Self {
        match content {
            relay::RequestContent::Approval(approval) => {
                Self::Approval(Arc::new(ApprovalAsked::read(approval, can_explain)))
            }
            relay::RequestContent::Questions(questions) => {
                Self::Questions(Arc::new(QuestionsAsked::read(questions)))
            }
            _ => Self::Unknown,
        }
    }

    pub(crate) fn is_only_in_terminal(&self) -> bool {
        match self {
            Self::Approval(approval) => {
                !approval.can_allow_once && !approval.can_deny && approval.choices.is_empty()
            }
            Self::Questions(questions) => questions.only_in_terminal,
            Self::Unknown => true,
        }
    }

    pub(crate) fn draft(&self) -> Draft {
        let count = match self {
            Self::Questions(asked) => asked.questions.len(),
            _ => 0,
        };
        Draft {
            answers: vec![AnswerDraft::default(); count],
            ..Draft::default()
        }
    }

    pub(crate) fn decision(&self, verdict: Verdict, note: Option<&str>) -> Option<relay::Decision> {
        let Self::Approval(approval) = self else {
            return None;
        };
        let note = note.map(one_line).filter(|note| !note.is_empty());
        if note.as_deref().is_some_and(is_too_long) {
            return None;
        }
        Some(match verdict {
            Verdict::AllowOnce if approval.can_allow_once && note.is_none() => {
                relay::Decision::AllowOnce
            }
            Verdict::Deny if approval.can_deny && (note.is_none() || approval.can_explain) => {
                relay::Decision::Deny { reason: note }
            }
            Verdict::Choose(number) => {
                let mut choices = approval.choices.iter();
                let choice = choices.find(|choice| choice.number == number)?;
                if note.is_some() && !choice.takes_text {
                    return None;
                }
                relay::Decision::Choose {
                    option: number,
                    text: note,
                }
            }
            _ => return None,
        })
    }

    pub(crate) fn allows(&self, verdict: Verdict) -> bool {
        let Self::Approval(approval) = self else {
            return false;
        };
        match verdict {
            Verdict::AllowOnce => true,
            Verdict::Deny => false,
            Verdict::Choose(number) => approval
                .choices
                .iter()
                .any(|choice| choice.number == number && !choice.denies),
        }
    }

    pub(crate) fn withholds(&self) -> bool {
        matches!(self, Self::Approval(approval) if !approval.is_all_shown())
    }

    pub(crate) fn takes_note(&self, verdict: Verdict) -> bool {
        self.decision(verdict, Some("?")).is_some()
    }

    pub(crate) fn replies(&self, draft: &Draft) -> Option<Vec<relay::QuestionReply>> {
        let Self::Questions(asked) = self else {
            return None;
        };
        let replies = asked.questions.iter().zip(&draft.answers);
        replies
            .map(|(question, answer)| question.reply(answer))
            .collect()
    }
}

impl ApprovalAsked {
    pub fn says_nothing(&self) -> bool {
        let parts = [&self.summary, &self.text, &self.note, &self.question];
        parts.into_iter().all(Option::is_none)
    }

    pub fn is_all_shown(&self) -> bool {
        self.withheld.is_none() && !self.hid_letters
    }

    pub fn shows_only_paths(&self) -> bool {
        matches!(self.kind, ActionKind::Path | ActionKind::Paths)
    }

    fn read(approval: &relay::Approval, can_explain: bool) -> Self {
        let preview = approval.preview.as_ref();
        let screen = approval.on_screen.as_deref();
        let has_labels = approval.options.iter().any(|option| option.label.is_some());
        let once = |effect| {
            let options = approval.options.iter();
            options.filter(move |option| option.effect == effect && !option.remembered)
        };
        let has_only_choices = approval.has_only_options;
        let explains = once(OptionEffect::Deny).find(|option| option.accepts_text);
        let can_deny =
            !has_only_choices && (!has_labels || once(OptionEffect::Deny).next().is_some());
        let takes_reasons = can_explain;
        let can_explain = can_explain && can_deny && (!has_labels || explains.is_some());
        let plain = once(OptionEffect::Deny).find(|option| !option.accepts_text);
        let plain = plain.or_else(|| once(OptionEffect::Deny).next());
        let fixed = [
            once(OptionEffect::Allow).next(),
            plain,
            explains.filter(|_| can_explain),
        ];
        let fixed = fixed.map(|option| option.map(|option| option.number));
        let rest = approval.options.iter();
        let rest = rest.filter(|option| has_only_choices || !fixed.contains(&Some(option.number)));
        let summary = screen.and_then(|screen| screen.summary.as_deref());
        let note = screen.and_then(|screen| screen.note.as_deref());
        let question = screen.and_then(|screen| screen.question.as_deref());
        let content = screen.map(|screen| screen.content.join("\n"));
        let content = content.as_deref().filter(|content| says_something(content));
        let text = content.or(preview.map(|preview| preview.text.as_str()));
        let shown = [
            Some(approval.tool.as_str()),
            summary,
            content,
            note,
            question,
            preview.map(|preview| preview.text.as_str()),
            preview.and_then(|preview| preview.working_directory.as_deref()),
        ];
        let hid_letters = shown.into_iter().flatten().any(hides_letters);
        let [summary, text, note, question] = [summary, text, note, question]
            .map(|part| part.map(clean).filter(|it| says_something(it)));
        let says_nothing = [&summary, &text, &note, &question]
            .into_iter()
            .all(Option::is_none);
        let says_what = [&summary, &text, &note].into_iter().any(Option::is_some);
        let withheld = match approval.completeness {
            relay::Completeness::Complete if says_nothing && !approval.has_no_input => {
                Some(Withheld::NothingSaid)
            }
            relay::Completeness::Complete => None,
            relay::Completeness::Truncated if screen.is_some() => Some(Withheld::Collapsed {
                lines: text
                    .as_deref()
                    .and_then(collapsed)
                    .and_then(|(_, lines)| lines),
            }),
            relay::Completeness::Truncated => Some(Withheld::Shortened),
            relay::Completeness::PartlyOffscreen => Some(Withheld::PartlyOffscreen),
            relay::Completeness::Unreadable => Some(Withheld::Unreadable),
            relay::Completeness::HostTooOld => {
                let is_cut = screen.is_some_and(|screen| screen.is_cut)
                    || preview.is_some_and(|preview| {
                        preview.text.ends_with(CUT) && preview.text.chars().count() > HOST_CUTS_AT
                    });
                let says_enough = says_what || says_nothing && approval.has_no_input;
                (is_cut || !says_enough).then_some(Withheld::HostTooOld)
            }
            _ => Some(Withheld::Unrecognized),
        };
        let (text, tail) = match text {
            Some(text) if matches!(withheld, Some(Withheld::Collapsed { .. })) => {
                match collapsed(&text) {
                    Some((start, _)) => {
                        let tail = text[start..].trim().to_owned();
                        let kept = text[..start].trim_end().to_owned();
                        (Some(kept).filter(|text| says_something(text)), Some(tail))
                    }
                    None => (Some(text), None),
                }
            }
            text => (text, None),
        };
        let is_all_shown = withheld.is_none() && !hid_letters;
        let mut choices = Vec::new();
        let mut has_unexplained_choices = false;
        let only_denies = |option: &relay::ApprovalOption| {
            option.effect == OptionEffect::Deny && option.grants.is_none()
        };
        let may_explain = match has_only_choices {
            true => takes_reasons,
            false => can_explain || !has_labels,
        };
        for option in rest.filter(|option| is_all_shown || only_denies(option)) {
            match Choice::read(option, may_explain) {
                Some(choice) => choices.push(choice),
                None => has_unexplained_choices = true,
            }
        }
        Self {
            tool: one_line(&approval.tool),
            kind: match preview.map(|preview| preview.kind) {
                Some(relay::PreviewKind::Command) => ActionKind::Command,
                Some(relay::PreviewKind::Path) => ActionKind::Path,
                Some(relay::PreviewKind::Paths) => ActionKind::Paths,
                Some(relay::PreviewKind::Url) => ActionKind::Link,
                _ => ActionKind::Other,
            },
            tail,
            withheld,
            hid_letters,
            is_from_screen: screen.is_some(),
            summary,
            text,
            note,
            question,
            folder: preview
                .and_then(|preview| preview.working_directory.as_deref())
                .map(one_line)
                .filter(|folder| !folder.is_empty()),
            can_allow_once: !has_only_choices
                && is_all_shown
                && (!has_labels || once(OptionEffect::Allow).next().is_some()),
            can_deny,
            can_explain,
            choices,
            has_unexplained_choices,
            has_only_choices,
        }
    }
}

impl Choice {
    pub fn label(&self, language: Language) -> &str {
        match &self.offer {
            Offer::Named(label) => label,
            Offer::Allows(allowance) => allowance.label(language),
        }
    }

    pub fn told(&self, language: Language) -> Vec<String> {
        match &self.offer {
            Offer::Named(_) => self.description.iter().cloned().collect(),
            Offer::Allows(allowance) => allowance.told(language),
        }
    }

    pub fn allows_anything(&self) -> bool {
        matches!(&self.offer, Offer::Allows(allowance) if allowance.is_anything())
    }

    fn read(option: &relay::ApprovalOption, can_explain: bool) -> Option<Self> {
        if option.description.as_deref().is_some_and(hides_letters) {
            return None;
        }
        let offer = match &option.label {
            Some(label) => {
                let shown = one_line(label);
                if shown.is_empty() || hides_letters(label) {
                    return None;
                }
                Offer::Named(shown)
            }
            None => Offer::Allows(Allowance::read(option.grants.as_ref()?)?),
        };
        Some(Self {
            number: option.number,
            offer,
            description: option
                .description
                .as_deref()
                .map(clean)
                .filter(|text| !text.trim().is_empty()),
            is_remembered: option.remembered,
            denies: option.effect == OptionEffect::Deny,
            takes_text: option.accepts_text && can_explain,
        })
    }
}

impl QuestionsAsked {
    fn read(asked: &relay::Questions) -> Self {
        let questions: Vec<_> = asked.questions.iter().map(QuestionAsked::read).collect();
        let cannot_be_answered = questions.iter().any(|question| {
            let nameless = question
                .options
                .iter()
                .any(|option| option.label.is_empty());
            nameless || question.options.is_empty() && !question.takes_text
        });
        let texts = asked.questions.iter().flat_map(|question| {
            let options = question.options.iter().flat_map(|option| {
                [
                    Some(&option.label),
                    option.description.as_ref(),
                    option.preview.as_ref(),
                ]
            });
            [Some(&question.text), question.title.as_ref()]
                .into_iter()
                .chain(options)
        });
        let hid_letters = texts.flatten().any(|text| hides_letters(text));
        Self {
            can_discuss: asked.can_discuss,
            only_in_terminal: asked.only_in_terminal || questions.is_empty() || cannot_be_answered,
            hid_letters,
            questions,
        }
    }
}

impl QuestionAsked {
    fn read(question: &relay::Question) -> Self {
        let options = question.options.iter().map(|option| AnswerOption {
            label: one_line(&option.label),
            description: option.description.as_deref().map(clean),
            preview: option.preview.as_deref().map(clean),
            original: option.label.clone(),
        });
        Self {
            title: question.title.as_deref().map(one_line),
            text: clean(&question.text),
            options: options.collect(),
            multiple: question.multiple,
            takes_text: question.accepts_text,
        }
    }

    pub fn is_answered(&self, answer: &AnswerDraft) -> bool {
        self.reply(answer).is_some()
    }

    fn reply(&self, answer: &AnswerDraft) -> Option<relay::QuestionReply> {
        let text = one_line(&answer.text);
        let text = Some(text).filter(|text| !text.is_empty() && self.takes_text);
        let picked = answer.picked.iter();
        let selected: Option<Vec<_>> = picked
            .map(|picked| Some(self.options.get(*picked)?.original.clone()))
            .collect();
        let selected = selected?;
        let count = selected.len() + usize::from(text.is_some());
        let fits = match self.multiple {
            true => count > 0,
            false => count == 1,
        };
        (fits && !text.as_deref().is_some_and(is_too_long))
            .then_some(relay::QuestionReply { selected, text })
    }

    pub(crate) fn pick(&self, option: usize, answer: &mut AnswerDraft) {
        if option >= self.options.len() {
            return;
        }
        if !self.multiple {
            answer.picked = vec![option];
            answer.text.clear();
        } else if answer.picked.contains(&option) {
            answer.picked.retain(|picked| *picked != option);
        } else {
            answer.picked.push(option);
            answer.picked.sort_unstable();
        }
    }

    pub(crate) fn write(&self, text: String, answer: &mut AnswerDraft) {
        if !self.takes_text {
            return;
        }
        if !self.multiple && !text.trim().is_empty() {
            answer.picked.clear();
        }
        answer.text = text;
    }
}

pub fn is_too_long(text: &str) -> bool {
    text.trim().chars().count() > LONGEST_ANSWER
}

fn says_something(text: &str) -> bool {
    !text.trim().is_empty()
}

fn collapsed(text: &str) -> Option<(usize, Option<u32>)> {
    let shown = text.trim_end();
    let start = shown.rfind('\n').map_or(0, |at| at + 1);
    let last = shown[start..].trim_start_matches(|letter: char| !"…⋯@".contains(letter));
    let digits = last.trim_start_matches(|letter: char| !letter.is_ascii_digit());
    let end = digits.find(|letter: char| !letter.is_ascii_digit());
    let (count, rest) = digits.split_at(end.unwrap_or(digits.len()));
    let is_marker = rest.trim_start().starts_with("line");
    is_marker.then(|| (start, count.parse().ok()))
}
