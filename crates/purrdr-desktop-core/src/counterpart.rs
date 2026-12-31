use std::hash::{Hash as _, Hasher as _};

use purrdr_relay_client::Chat;
use serde::{Deserialize, Serialize};

use crate::NotSent;
use crate::offline_files::{Session, StableHash};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct AgentKind(u64);

impl AgentKind {
    pub fn of(agent: &str) -> Self {
        let mut hash = StableHash::default();
        agent.hash(&mut hash);
        Self(hash.finish())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Counterpart {
    pub session: Option<Session>,
    #[serde(default)]
    pub agent: Option<AgentKind>,
}

impl Counterpart {
    pub fn of(chat: &Chat) -> Self {
        Self {
            session: chat.conversation.as_ref().map(Session::of),
            agent: chat.agent.as_deref().map(AgentKind::of),
        }
    }

    pub fn follow(&mut self, now: Self) {
        self.session = self.session.or(now.session);
    }

    pub fn is_another(self, now: Self) -> bool {
        self.why_not(now) == Some(NotSent::ConversationChanged)
    }

    pub fn changes_to(&mut self, now: Self) {
        self.session = now.session;
    }

    fn has_other_agent(self, now: Self) -> bool {
        let agents = self.agent.zip(now.agent);
        agents.is_some_and(|(before, after)| before != after)
    }

    pub fn why_not(self, now: Self) -> Option<NotSent> {
        match (self.session, now.session) {
            (Some(before), Some(after)) if before == after && !self.has_other_agent(now) => None,
            (Some(_), _) => Some(NotSent::ConversationChanged),
            (None, _) if self.agent.is_some() && self.agent != now.agent => {
                Some(NotSent::ConversationChanged)
            }
            (None, Some(_)) => Some(NotSent::MayHaveChanged),
            (None, None) => None,
        }
    }
}
