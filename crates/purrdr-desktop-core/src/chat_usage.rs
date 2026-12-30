use jiff::Timestamp;

use crate::plan_usage::{UsageLevel, level_of};
use crate::{HostId, NoUsage, Plan, UsageAgent};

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
}

impl ContextShare {
    pub fn used(&self) -> Option<u8> {
        None
    }

    pub fn level(&self) -> UsageLevel {
        level_of(self.used().unwrap_or_default())
    }
}
