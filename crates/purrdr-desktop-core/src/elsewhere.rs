use std::collections::HashSet;
use std::fmt;
use std::mem::replace;
use std::time::Duration;

use purrdr_relay_client::{self as relay, Ability, ConversationId, SourceId, SourceState};
use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use crate::offline_files::LastSaid;
use crate::outbox::Blocked;
use crate::{ChatKey, Language, Text};

pub(crate) const HERDR_NAME: &str = "herdr";
const KEPT_WHEN_MISSING: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceTrouble {
    NotRunning,
    ReconnectRequired,
    UnsupportedVersion,
    Unknown,
}

impl SourceTrouble {
    fn of(state: SourceState) -> Option<Self> {
        match state {
            SourceState::Available => None,
            SourceState::NotRunning => Some(Self::NotRunning),
            SourceState::ReconnectRequired => Some(Self::ReconnectRequired),
            SourceState::UnsupportedVersion => Some(Self::UnsupportedVersion),
            _ => Some(Self::Unknown),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatAbilities {
    pub reads: bool,
    pub sends: bool,
    pub answers: bool,
    pub stops: bool,
    pub opens_terminal: bool,
    pub posts_to_group: bool,
    pub has_tab: bool,
}

impl ChatAbilities {
    pub(crate) const IN_HERDR: Self = Self {
        reads: true,
        sends: true,
        answers: true,
        stops: true,
        opens_terminal: true,
        posts_to_group: false,
        has_tab: true,
    };

    fn of(chat: &relay::OtherChat) -> Self {
        Self {
            reads: chat.can(Ability::Read),
            sends: chat.can(Ability::Send),
            answers: chat.can(Ability::Answer),
            stops: chat.can(Ability::Stop),
            opens_terminal: chat.can(Ability::Terminal),
            posts_to_group: chat.can(Ability::PostToGroup),
            has_tab: false,
        }
    }

    pub fn writes(self) -> bool {
        self.sends || self.posts_to_group
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunningElsewhere {
    pub agents: u64,
    pub commands: u64,
    pub others: u64,
}

impl From<relay::BackgroundWork> for RunningElsewhere {
    fn from(work: relay::BackgroundWork) -> Self {
        Self {
            agents: work.agents,
            commands: work.commands,
            others: work.others,
        }
    }
}

impl RunningElsewhere {
    pub(crate) fn may_run(known: Option<Self>) -> bool {
        known != Some(Self::default())
    }

    pub(crate) fn covers(self, others: Self) -> bool {
        self.agents >= others.agents
            && self.commands >= others.commands
            && self.others >= others.others
    }

    pub fn total(self) -> u64 {
        self.agents
            .saturating_add(self.commands)
            .saturating_add(self.others)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DoingNow {
    pub tool: String,
    pub detail: Option<String>,
}

impl fmt::Debug for DoingNow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("DoingNow")
    }
}

impl DoingNow {
    pub(crate) fn of(activity: &relay::Activity) -> Self {
        Self {
            tool: activity.tool.clone(),
            detail: activity.detail.clone(),
        }
    }

    pub fn told(&self, language: Language) -> String {
        let (named, alone) = match self.tool.to_lowercase().as_str() {
            "bash" | "shell" | "exec_command" | "powershell" => {
                (Text::DoingCommand, Text::DoingACommand)
            }
            "read" => (Text::DoingRead, Text::DoingARead),
            "edit" | "multiedit" | "write" | "notebookedit" | "apply_patch" => {
                (Text::DoingEdit, Text::DoingAnEdit)
            }
            "grep" | "glob" | "websearch" | "web_search" => (Text::DoingSearch, Text::DoingASearch),
            "webfetch" | "web_fetch" => (Text::DoingFetch, Text::DoingAFetch),
            _ => {
                let using = Text::DoingTool.in_language(language);
                return using.replace("{name}", &self.tool);
            }
        };
        match &self.detail {
            Some(detail) => named.in_language(language).replace("{name}", detail),
            None => alone.in_language(language).to_owned(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Said {
    NotReadYet,
    Unknown,
    Last(LastSaid),
}

pub(crate) struct OtherChat {
    pub known: relay::OtherChat,
    pub chat: relay::Chat,
    pub abilities: ChatAbilities,
    pub trouble: Option<SourceTrouble>,
    pub has_ended: bool,
    said_now: Option<relay::LastMessage>,
}

impl OtherChat {
    fn new(
        known: relay::OtherChat,
        abilities: ChatAbilities,
        trouble: Option<SourceTrouble>,
        has_ended: bool,
    ) -> Self {
        let id = known.id.pane().as_str().to_owned();
        let name = known.name.as_ref().or(known.group.as_ref());
        let name = name.or(known.agent.as_ref()).cloned();
        let chat = relay::Chat {
            id: known.id.clone(),
            tab: id.into(),
            agent: known.agent.clone(),
            name: name.unwrap_or_else(|| known.source_name.clone()),
            workspace: known.folder.as_deref().map(folder_name).unwrap_or_default(),
            status: match trouble {
                Some(_) => relay::ChatStatus::Unknown,
                None => known.status,
            },
            conversation: known.conversation.clone(),
            last_message: known.last_message.clone(),
        };
        Self {
            known,
            chat,
            abilities,
            trouble,
            has_ended,
            said_now: None,
        }
    }
}

fn folder_name(path: &str) -> String {
    let mut parts = path.rsplit(['/', '\\']);
    let name = parts.find(|part| !part.is_empty());
    name.unwrap_or_default().to_owned()
}

#[derive(Default)]
pub(crate) struct OtherChats {
    sources: Vec<relay::ChatSource>,
    missing: Vec<(SourceId, Instant)>,
    chats: Vec<OtherChat>,
    worked: HashSet<SourceId>,
    was_listed: bool,
    has_new_line: bool,
    host_is_too_old: bool,
    is_reading_last: bool,
    last_read: HashSet<ConversationId>,
}

impl OtherChats {
    pub fn were_listed(&self) -> bool {
        self.was_listed
    }

    pub fn are_listed(&self) -> bool {
        self.was_listed && !self.has_new_line
    }

    pub fn waits_for_the_list(&self) -> bool {
        self.has_new_line && !self.host_is_too_old
    }

    pub fn knows_chats_of(&self, source: &str) -> bool {
        let mut sources = self.sources.iter();
        let has_worked = |known: &relay::ChatSource| self.worked.contains(&known.id);
        self.was_listed
            && sources
                .find(|known| known.id.as_str() == source)
                .is_none_or(has_worked)
    }

    pub fn is_on_a_new_line(&mut self) {
        self.has_new_line = true;
        self.host_is_too_old = false;
        self.is_reading_last = false;
        self.last_read.clear();
    }

    pub fn host_is_too_old(&self) -> bool {
        self.host_is_too_old
    }

    pub fn cannot_be_listed(&mut self) {
        self.host_is_too_old = true;
    }

    pub fn said(&self, chat: &OtherChat) -> Said {
        if self.has_new_line {
            return Said::NotReadYet;
        }
        match (&chat.said_now, &chat.known.conversation) {
            (Some(message), _) => LastSaid::of(message).map_or(Said::Unknown, Said::Last),
            (None, Some(id)) if !self.last_read.contains(id) => Said::NotReadYet,
            (None, _) => Said::Unknown,
        }
    }

    pub fn starts_reading_last(&mut self) -> bool {
        !replace(&mut self.is_reading_last, true)
    }

    pub fn has_read_last(&mut self) {
        self.is_reading_last = false;
        let read = self.chats.iter();
        self.last_read = read
            .filter_map(|chat| chat.known.conversation.clone())
            .collect();
    }

    pub fn list(&mut self, listed: relay::OtherChats, at: Instant) {
        let before = std::mem::take(self);
        let gone = before.sources.iter().map(|source| (source.id.clone(), at));
        let missing = before.missing.iter().cloned().chain(gone);
        let is_listed = |id: &SourceId| listed.sources.iter().any(|source| source.id == *id);
        let missing = missing.filter(|(id, _)| !is_listed(id)).collect();
        let working = listed.sources.iter();
        let working = working.filter(|source| source.state == SourceState::Available);
        let working = working.map(|source| source.id.clone());
        let mut now = Self {
            chats: Vec::new(),
            worked: before.worked.into_iter().chain(working).collect(),
            was_listed: true,
            sources: listed.sources,
            missing,
            has_new_line: false,
            host_is_too_old: false,
            is_reading_last: before.is_reading_last,
            last_read: before.last_read,
        };
        let chats = listed.chats.into_iter().map(|mut known| {
            let was = before.chats.iter().find(|was| was.known.id == known.id);
            let said_now = known.last_message.clone();
            let trouble = now.trouble(known.source.as_str());
            if let Some(was) = was.filter(|was| {
                trouble.is_some()
                    || was.trouble.is_some()
                    || before.has_new_line
                    || was.known.conversation == known.conversation
            }) {
                known.last_message = known
                    .last_message
                    .or_else(|| was.known.last_message.clone());
            }
            let could_open = was.is_some_and(|was| was.has_ended || was.abilities.opens_terminal);
            let was = was.filter(|_| trouble.is_some());
            let abilities = was.map_or_else(|| ChatAbilities::of(&known), |was| was.abilities);
            let has_ended = could_open && !abilities.opens_terminal;
            OtherChat {
                said_now,
                ..OtherChat::new(known, abilities, trouble, has_ended)
            }
        });
        now.chats = chats.collect();
        let is_told = |was: &OtherChat| now.chats.iter().any(|chat| chat.known.id == was.known.id);
        let is_away = |was: &OtherChat| now.trouble(was.known.source.as_str()).is_some();
        let kept = before.chats.into_iter().filter(|was| {
            now.is_missing(was) || now.is_listed(was) && is_away(was) && !is_told(was)
        });
        let kept = kept.map(|was| {
            let trouble = now.trouble(was.known.source.as_str());
            OtherChat::new(was.known, was.abilities, trouble, was.has_ended)
        });
        let kept: Vec<_> = kept.collect();
        now.chats.extend(kept);
        *self = now;
        self.forget_missing(at);
    }

    fn is_listed(&self, chat: &OtherChat) -> bool {
        self.sources
            .iter()
            .any(|source| source.id == chat.known.source)
    }

    fn is_missing(&self, chat: &OtherChat) -> bool {
        let mut missing = self.missing.iter();
        missing.any(|(id, _)| *id == chat.known.source)
    }

    pub fn forget_missing(&mut self, now: Instant) {
        let Self { missing, chats, .. } = self;
        missing.retain(|(id, since)| {
            let is_kept = now.duration_since(*since) < KEPT_WHEN_MISSING;
            if !is_kept {
                chats.retain(|chat| chat.known.source != *id);
            }
            is_kept
        });
    }

    pub fn all(&self) -> &[OtherChat] {
        &self.chats
    }

    pub fn chat(&self, key: &ChatKey) -> Option<&OtherChat> {
        self.chats.iter().find(|chat| key.names_other(&chat.known))
    }

    pub fn are_set_up(&self) -> bool {
        !self.sources.is_empty() || !self.missing.is_empty()
    }

    pub fn any_works(&self) -> bool {
        self.sources
            .iter()
            .any(|source| source.state == SourceState::Available)
    }

    pub fn trouble(&self, source: &str) -> Option<SourceTrouble> {
        let mut sources = self.sources.iter();
        let known = sources.find(|known| known.id.as_str() == source);
        known.map_or(Some(SourceTrouble::Unknown), |known| {
            SourceTrouble::of(known.state)
        })
    }

    pub fn named(&self) -> Vec<(SourceId, String)> {
        let sources = self.sources.iter();
        sources.map(|it| (it.id.clone(), it.name.clone())).collect()
    }

    pub fn states(&self) -> Vec<(SourceId, SourceState)> {
        let sources = self.sources.iter();
        sources.map(|it| (it.id.clone(), it.state)).collect()
    }

    pub fn sources(&self) -> impl Iterator<Item = &str> {
        let listed = self.sources.iter().map(|source| &source.id);
        let missing = self.missing.iter().map(|(id, _)| id);
        listed.chain(missing).map(SourceId::as_str)
    }

    pub fn working(&self) -> impl Iterator<Item = &str> {
        let sources = self.sources.iter();
        sources
            .filter(|source| source.state == SourceState::Available)
            .map(|source| source.id.as_str())
    }
}

impl From<SourceTrouble> for Blocked {
    fn from(trouble: SourceTrouble) -> Self {
        Self::Source(trouble)
    }
}
