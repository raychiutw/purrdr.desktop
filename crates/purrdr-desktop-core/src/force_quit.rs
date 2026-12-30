use purrdr_relay_client::{self as relay, ForceStopOutcome};

use crate::cause::{Cause, Refusal};
use crate::outbox::Blocked;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForceQuit {
    Offered { can_ask: bool },
    ReadOnly,
    HostTooOld,
    UnderWay,
    Quit { tab_is_open: bool },
    StillRunning,
    Unsure,
    NotSent(NotForced),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotForced {
    NeedsAnswer,
    AlreadyStopped,
    ChatChanged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Offered,
    Asking,
    Pressed(u64),
    Quit,
    StillRunning,
    Unsure { was_cut_off: bool },
    NotSent(NotForced),
}

#[derive(Default)]
pub(crate) struct Forcing {
    now: Option<(relay::Chat, Phase)>,
}

pub(crate) enum Now<'a> {
    Unknown,
    Gone,
    Here(&'a relay::Chat),
}

impl Forcing {
    pub fn offer(&mut self, chat: relay::Chat) {
        self.now = Some((chat, Phase::Offered));
    }

    pub fn forget(&mut self) {
        self.now = None;
    }

    pub fn dismiss(&mut self) {
        if let Some((_, Phase::Offered | Phase::NotSent(_))) = self.now {
            self.now = None;
        }
    }

    pub fn works_again(&mut self) {
        if let Some((_, Phase::NotSent(_))) = self.now {
            self.now = None;
        }
    }

    pub fn is_under_way(&self) -> bool {
        matches!(self.now, Some((_, Phase::Asking | Phase::Pressed(_))))
    }

    pub fn ask(&mut self, now: &relay::Chat) -> Option<relay::Chat> {
        let Some((chat, phase)) = &mut self.now else {
            let why = match now.status {
                relay::ChatStatus::NeedsYou => NotForced::NeedsAnswer,
                relay::ChatStatus::Idle | relay::ChatStatus::Done => NotForced::AlreadyStopped,
                _ => NotForced::ChatChanged,
            };
            self.now = Some((now.clone(), Phase::NotSent(why)));
            return None;
        };
        if *phase != Phase::Offered {
            return None;
        }
        if !is_same(chat, now) {
            *phase = Phase::NotSent(NotForced::ChatChanged);
            return None;
        }
        *phase = Phase::Asking;
        Some(now.clone())
    }

    pub fn answered(&mut self, result: Result<ForceStopOutcome, Cause>, wait: u64) -> bool {
        let Some((_, phase)) = &mut self.now else {
            return false;
        };
        if *phase != Phase::Asking {
            return false;
        }
        *phase = match result {
            Ok(ForceStopOutcome::Requested) => Phase::Pressed(wait),
            Ok(ForceStopOutcome::NothingRunning) => Phase::NotSent(NotForced::AlreadyStopped),
            Ok(ForceStopOutcome::NeedsAnswer) => Phase::NotSent(NotForced::NeedsAnswer),
            Err(Cause::Refused(Refusal::ChatChanged)) => Phase::NotSent(NotForced::ChatChanged),
            Err(Cause::OutcomeUnknown) => Phase::Unsure { was_cut_off: false },
            Ok(_) | Err(_) => Phase::StillRunning,
        };
        matches!(phase, Phase::Pressed(_))
    }

    pub fn waited(&mut self, wait: u64, is_connected: bool) {
        if let Some((_, phase)) = &mut self.now
            && *phase == Phase::Pressed(wait)
        {
            *phase = match is_connected {
                true => Phase::StillRunning,
                false => Phase::Unsure { was_cut_off: true },
            };
        }
    }

    pub fn follow(&mut self, now: &Now<'_>) -> bool {
        let Some((chat, phase)) = &mut self.now else {
            return false;
        };
        let is_sent = matches!(
            phase,
            Phase::Pressed(_) | Phase::StillRunning | Phase::Unsure { .. }
        );
        let status = match now {
            Now::Unknown => {
                if let Phase::Unsure { was_cut_off } = phase {
                    *was_cut_off = true;
                }
                return false;
            }
            Now::Here(now) if is_same(chat, now) => now.status,
            Now::Gone => {
                match phase {
                    Phase::Asking | Phase::Quit => {}
                    _ if is_sent => *phase = Phase::Quit,
                    _ => self.now = None,
                }
                return false;
            }
            Now::Here(_) => {
                if !matches!(phase, Phase::Asking | Phase::NotSent(_)) {
                    self.now = None;
                }
                return false;
            }
        };
        let is_over = !matches!(phase, Phase::Asking | Phase::NotSent(_))
            && !matches!(
                status,
                relay::ChatStatus::Working | relay::ChatStatus::Unknown
            );
        if is_over {
            self.now = None;
        } else if *phase == (Phase::Unsure { was_cut_off: true }) {
            *phase = Phase::StillRunning;
        }
        is_over && matches!(status, relay::ChatStatus::Idle | relay::ChatStatus::Done)
    }

    pub fn give_up(&mut self) {
        if let Some((_, phase)) = &mut self.now
            && matches!(phase, Phase::Asking | Phase::Pressed(_))
        {
            *phase = Phase::Unsure { was_cut_off: true };
        }
    }

    pub fn shown(&self, barrier: Option<Blocked>, tab_is_open: bool) -> Option<ForceQuit> {
        let (_, phase) = self.now.as_ref()?;
        Some(match phase {
            Phase::Offered => match barrier {
                None => ForceQuit::Offered { can_ask: true },
                Some(Blocked::ReadOnly) => ForceQuit::ReadOnly,
                Some(Blocked::HostTooOld) => ForceQuit::HostTooOld,
                Some(
                    Blocked::ChatClosed
                    | Blocked::Herdr
                    | Blocked::Offline
                    | Blocked::NotOffered
                    | Blocked::Source(_),
                ) => ForceQuit::Offered { can_ask: false },
            },
            Phase::Asking | Phase::Pressed(_) => ForceQuit::UnderWay,
            Phase::Quit => ForceQuit::Quit { tab_is_open },
            Phase::StillRunning => ForceQuit::StillRunning,
            Phase::Unsure { .. } => ForceQuit::Unsure,
            Phase::NotSent(why) => ForceQuit::NotSent(*why),
        })
    }
}

fn is_same(before: &relay::Chat, now: &relay::Chat) -> bool {
    let is_same_conversation =
        before.conversation.is_none() || before.conversation == now.conversation;
    before.id == now.id && before.agent == now.agent && is_same_conversation
}
