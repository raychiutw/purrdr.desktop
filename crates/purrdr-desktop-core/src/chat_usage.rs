use std::mem::{replace, take};

use jiff::Timestamp;
use purrdr_relay_client::{self as relay, Connection, ContextUsage, ConversationId, Error};

use crate::plan_usage::{Asked, UsageLevel, level_of};
use crate::{ChatKey, ChatStatus, HostId, NoUsage, Plan, UsageAgent};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatUsage {
    pub host: HostId,
    pub host_name: String,
    pub agent: Option<UsageAgent>,
    pub context: ChatContext,
    pub plan: ChatPlan,
    pub read_only: bool,
    pub is_offline: bool,
    pub is_reading: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatContext {
    Reading,
    NoneYet,
    Known(ContextShare),
    NotRead,
    HostTooOld,
    NotGiven,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextShare {
    pub tokens: u64,
    pub limit: Option<u64>,
    pub read_at: Option<Timestamp>,
    pub is_old: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatPlan {
    NoneForAgent,
    Reading,
    Known(Plan),
    Nothing(NoUsage),
    HostTooOld,
    NotGiven,
}

impl ChatUsage {
    pub(crate) fn only_what_is_given(self) -> Option<Self> {
        let context = match self.context {
            ChatContext::Known(_) | ChatContext::NotRead => self.context,
            ChatContext::Reading if self.is_reading => ChatContext::Reading,
            _ => ChatContext::NotGiven,
        };
        let plan = match self.plan {
            ChatPlan::Known(_) | ChatPlan::Nothing(NoUsage::NotRead) => self.plan,
            ChatPlan::Reading if self.is_reading => ChatPlan::Reading,
            _ => ChatPlan::NotGiven,
        };
        let is_empty = (&context, &plan) == (&ChatContext::NotGiven, &ChatPlan::NotGiven);
        (!is_empty).then_some(Self {
            context,
            plan,
            ..self
        })
    }
}

impl ContextShare {
    pub fn used(&self) -> Option<u8> {
        let limit = u128::from(self.limit.filter(|limit| *limit > 0)?);
        let share = (u128::from(self.tokens) * 100 + limit / 2) / limit;
        Some(u8::try_from(share).unwrap_or(100).min(100))
    }

    pub fn level(&self) -> UsageLevel {
        level_of(self.used().unwrap_or_default())
    }
}

#[derive(Default)]
pub(crate) struct ContextBook {
    seen: Option<Seen>,
    turn: u64,
}

struct Seen {
    chat: ChatKey,
    conversation: Option<ConversationId>,
    turn: u64,
    is_shown: bool,
    was_connected: bool,
    was_busy: bool,
    is_due: bool,
    is_reading: bool,
    plan_due: Option<Asked>,
    context: Option<ChatContext>,
}

pub(crate) struct Following<'a> {
    pub chat: &'a ChatKey,
    pub known: Option<&'a relay::Chat>,
    pub other: Option<&'a relay::OtherChat>,
    pub status: ChatStatus,
    pub is_shown: bool,
    pub is_connected: bool,
}

#[derive(Default)]
pub(crate) struct Wants {
    pub context: Option<ToReadContext>,
    pub plan: Option<Asked>,
}

pub(crate) struct ToReadContext {
    known: relay::Chat,
    other: Option<relay::OtherChat>,
    chat: ChatKey,
    turn: u64,
}

pub(crate) struct ContextRead {
    chat: ChatKey,
    turn: u64,
    result: Result<Option<ContextUsage>, Error>,
}

impl ToReadContext {
    pub async fn run(self, connection: &Connection) -> ContextRead {
        ContextRead {
            result: match &self.other {
                Some(other) => connection.other_context_usage(other).await,
                None => connection.context_usage(&self.known).await,
            },
            chat: self.chat,
            turn: self.turn,
        }
    }
}

impl Seen {
    fn new(chat: ChatKey, turn: u64) -> Self {
        Self {
            chat,
            conversation: None,
            turn,
            is_shown: false,
            was_connected: false,
            was_busy: false,
            is_due: true,
            is_reading: false,
            plan_due: None,
            context: None,
        }
    }

    fn starts_over(&mut self, turn: u64) {
        self.turn = turn;
        self.is_reading = false;
        self.is_due = true;
    }

    fn hear(&mut self, result: Result<Option<ContextUsage>, Error>, now: Option<Timestamp>) {
        self.is_reading = false;
        self.context = Some(match result {
            Ok(Some(context)) => ChatContext::Known(ContextShare {
                tokens: context.tokens,
                limit: context.limit,
                read_at: now,
                is_old: false,
            }),
            Ok(None) | Err(Error::ConversationUnavailable | Error::ActionUnsupported) => {
                ChatContext::NoneYet
            }
            Err(Error::HostTooOld) => ChatContext::HostTooOld,
            Err(_) => match self.context.take() {
                Some(ChatContext::Known(context)) => ChatContext::Known(ContextShare {
                    is_old: true,
                    ..context
                }),
                _ => ChatContext::NotRead,
            },
        });
    }
}

impl ContextBook {
    pub fn follow(&mut self, following: Option<Following<'_>>) -> Wants {
        let Some(following) = following else {
            self.seen = None;
            return Wants::default();
        };
        let seen = match self.seen.take() {
            Some(seen) if seen.chat == *following.chat => seen,
            _ => {
                self.turn += 1;
                Seen::new(following.chat.clone(), self.turn)
            }
        };
        let seen = self.seen.insert(seen);
        let has_finished = match following.status {
            ChatStatus::Working | ChatStatus::NeedsYou => {
                seen.was_busy = true;
                false
            }
            ChatStatus::Done | ChatStatus::Idle => take(&mut seen.was_busy),
            ChatStatus::Unknown => false,
        };
        let was_shown = replace(&mut seen.is_shown, following.is_shown);
        let was_connected = replace(&mut seen.was_connected, following.is_connected);
        let is_back = following.is_connected && !was_connected;
        if has_finished || is_back || following.is_shown && !was_shown {
            seen.is_due = true;
            seen.plan_due = seen.plan_due.max(Some(Asked::Latest));
        }
        if let Some(known) = following.known
            && known.conversation != seen.conversation
        {
            seen.conversation.clone_from(&known.conversation);
            seen.context = None;
            self.turn += 1;
            seen.starts_over(self.turn);
        }
        if !following.is_connected && seen.is_reading {
            self.turn += 1;
            seen.starts_over(self.turn);
        }
        let known = following.known.filter(|_| following.is_connected);
        let Some(known) = known.filter(|_| following.is_shown) else {
            return Wants::default();
        };
        let reads = seen.is_due && !seen.is_reading;
        if reads {
            seen.is_due = false;
            seen.is_reading = true;
        }
        Wants {
            context: reads.then(|| ToReadContext {
                known: known.clone(),
                other: following.other.cloned(),
                chat: seen.chat.clone(),
                turn: seen.turn,
            }),
            plan: seen.plan_due.take(),
        }
    }

    pub fn read(&mut self, read: ContextRead, now: Option<Timestamp>) {
        let is_this = |seen: &&mut Seen| (&seen.chat, seen.turn) == (&read.chat, read.turn);
        if let Some(seen) = self.seen.as_mut().filter(is_this) {
            seen.hear(read.result, now);
        }
    }

    pub fn reload(&mut self) {
        if let Some(seen) = &mut self.seen {
            seen.is_due |= !seen.is_reading;
            seen.plan_due = Some(Asked::Anew);
        }
    }

    pub fn is_reading(&self) -> bool {
        self.seen.as_ref().is_some_and(|seen| seen.is_reading)
    }

    pub fn shown(&self) -> ChatContext {
        let Some(seen) = &self.seen else {
            return ChatContext::Reading;
        };
        match &seen.context {
            Some(ChatContext::Known(context)) => ChatContext::Known(ContextShare {
                is_old: context.is_old || !seen.was_connected,
                ..*context
            }),
            Some(context) => context.clone(),
            None => ChatContext::Reading,
        }
    }
}

pub fn told_tokens(tokens: u64) -> String {
    match tokens {
        0..1_000 => tokens.to_string(),
        1_000..999_500 => format!("{}K", (tokens + 500) / 1_000),
        _ => {
            let tenths = (tokens + 50_000) / 100_000;
            match tenths % 10 {
                0 => format!("{}M", tenths / 10),
                left => format!("{}.{left}M", tenths / 10),
            }
        }
    }
}
