use purrdr_relay_client::{self as relay, Ability, SourceState};

use crate::ChatKey;
use crate::outbox::Blocked;

pub(crate) const HERDR_NAME: &str = "herdr";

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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

pub(crate) struct OtherChat {
    pub known: relay::OtherChat,
    pub chat: relay::Chat,
    pub abilities: ChatAbilities,
    pub trouble: Option<SourceTrouble>,
    pub has_ended: bool,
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
            last_message: None,
        };
        Self {
            known,
            chat,
            abilities,
            trouble,
            has_ended,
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
    chats: Vec<OtherChat>,
}

impl OtherChats {
    pub fn new(listed: relay::OtherChats, before: &Self) -> Self {
        let mut now = Self {
            chats: Vec::new(),
            sources: listed.sources,
        };
        let chats = listed.chats.into_iter().map(|known| {
            let was = before.chats.iter().find(|was| was.known.id == known.id);
            let trouble = now.trouble(known.source.as_str());
            let could_open = was.is_some_and(|was| was.has_ended || was.abilities.opens_terminal);
            let was = was.filter(|_| trouble.is_some());
            let abilities = was.map_or_else(|| ChatAbilities::of(&known), |was| was.abilities);
            let has_ended = could_open && !abilities.opens_terminal;
            OtherChat::new(known, abilities, trouble, has_ended)
        });
        now.chats = chats.collect();
        now
    }

    pub fn all(&self) -> &[OtherChat] {
        &self.chats
    }

    pub fn chat(&self, key: &ChatKey) -> Option<&OtherChat> {
        self.chats.iter().find(|chat| key.names_other(&chat.known))
    }

    pub fn are_set_up(&self) -> bool {
        !self.sources.is_empty()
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

    pub fn sources(&self) -> impl Iterator<Item = &str> {
        self.sources.iter().map(|source| source.id.as_str())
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
