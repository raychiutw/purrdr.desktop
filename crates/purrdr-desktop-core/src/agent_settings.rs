use std::collections::HashMap;
use std::time::Duration;

use purrdr_relay_client::{
    self as relay, AgentControls, AgentKind, Connection, Error, LaunchOptions, PermissionMode,
    SwitchOutcome, SwitchReport,
};

use crate::cause::{Cause, Refusal};
use crate::requests::Abilities;
use crate::{Blocked, ChatKey, ChatStatus, HostId};

const BETWEEN_READS: Duration = Duration::from_secs(10);
const RECOMMENDED: &str = "recommended";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    Model(Model),
    Effort(String),
    Mode(PermissionMode),
    Ultracode(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Model,
    Effort,
    Mode,
    Ultracode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhyNotSwitched {
    Working,
    NeedsAnswer,
    NotOffered,
    AgentCannot,
    InputNotEmpty,
    Refused,
    NotConfirmed,
    ChatChanged,
    ReadOnly,
    HostTooOld,
    HostBusy,
    Herdr,
    SourceAway,
    ChatClosed,
    NotSent,
    OutcomeUnknown,
}

impl WhyNotSwitched {
    pub fn may_try_again(self) -> bool {
        matches!(
            self,
            Self::Working
                | Self::NeedsAnswer
                | Self::InputNotEmpty
                | Self::Refused
                | Self::NotConfirmed
                | Self::ChatChanged
                | Self::HostBusy
                | Self::Herdr
                | Self::SourceAway
                | Self::NotSent
        )
    }

    fn of(outcome: SwitchOutcome) -> Option<Self> {
        Some(match outcome {
            SwitchOutcome::Switched | SwitchOutcome::NextTurn => return None,
            SwitchOutcome::Unsupported => Self::AgentCannot,
            SwitchOutcome::NotOffered => Self::NotOffered,
            SwitchOutcome::NeedsAnswer => Self::NeedsAnswer,
            SwitchOutcome::Working => Self::Working,
            SwitchOutcome::InputNotEmpty => Self::InputNotEmpty,
            SwitchOutcome::Refused => Self::Refused,
            _ => Self::NotConfirmed,
        })
    }
}

impl From<Error> for WhyNotSwitched {
    fn from(error: Error) -> Self {
        match error {
            Error::OptionNotOffered => Self::NotOffered,
            Error::PaneGone => Self::ChatClosed,
            Error::ActionUnsupported => Self::AgentCannot,
            Error::ActionRefused => Self::Refused,
            Error::SourceUnavailable => Self::SourceAway,
            error => match Cause::from(error) {
                Cause::OutcomeUnknown => Self::OutcomeUnknown,
                Cause::Refused(Refusal::ChatChanged) => Self::ChatChanged,
                Cause::Refused(Refusal::ReadOnly) => Self::ReadOnly,
                Cause::Refused(Refusal::NeedsAnswer) => Self::NeedsAnswer,
                Cause::HostTooOld => Self::HostTooOld,
                Cause::HostBusy => Self::HostBusy,
                Cause::Herdr(_) => Self::Herdr,
                Cause::Line(_) | Cause::DifferentHost => Self::NotSent,
                Cause::Refused(_)
                | Cause::NotPaired(_)
                | Cause::MessageExpired
                | Cause::Unknown => Self::NotConfirmed,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotSwitched {
    pub wanted: Wanted,
    pub why: WhyNotSwitched,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentSetting<T> {
    pub now: Option<T>,
    pub choices: Vec<T>,
    pub recommended: Option<T>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsLock {
    Blocked(Blocked),
    HostTooOld,
    NeedsAnswer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UltracodeLock {
    Unreadable,
    Working,
    HostTooOld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ultracode {
    pub is_on: Option<bool>,
    pub lock: Option<UltracodeLock>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentSettings {
    pub model: Option<AgentSetting<Model>>,
    pub effort: Option<AgentSetting<String>>,
    pub mode: Option<AgentSetting<PermissionMode>>,
    pub ultracode: Option<Ultracode>,
    pub lock: Option<SettingsLock>,
    pub switching: Option<Wanted>,
    pub not_switched: Option<NotSwitched>,
    pub from_next_turn: Vec<Wanted>,
}

impl AgentSettings {
    pub fn is_empty(&self) -> bool {
        self.model.is_none() && self.effort.is_none() && self.mode.is_none()
    }

    pub fn can_switch(&self) -> bool {
        self.lock.is_none() && self.switching.is_none()
    }
}

impl Wanted {
    fn kind(&self) -> Kind {
        match self {
            Self::Model(_) => Kind::Model,
            Self::Effort(_) => Kind::Effort,
            Self::Mode(_) => Kind::Mode,
            Self::Ultracode(_) => Kind::Ultracode,
        }
    }

    fn switch(&self) -> relay::Switch {
        match self {
            Self::Model(model) => relay::Switch::Model(model.id.clone()),
            Self::Effort(effort) => relay::Switch::Effort(effort.clone()),
            Self::Mode(mode) => relay::Switch::PermissionMode(*mode),
            Self::Ultracode(on) => relay::Switch::Ultracode(*on),
        }
    }

    fn is_in(&self, controls: &AgentControls) -> bool {
        use relay::Setting::Known;
        match self {
            Self::Model(model) => matches!(&controls.model, Known(now) if model.is(now)),
            Self::Effort(effort) => matches!(&controls.effort, Known(now) if now == effort),
            Self::Mode(mode) => controls.permission_mode == Known(*mode),
            Self::Ultracode(on) => controls.ultracode == Known(*on),
        }
    }
}

impl Model {
    fn is(&self, now: &relay::CurrentModel) -> bool {
        is_now(&self.id, &self.name, now)
    }
}

fn is_now(id: &str, name: &str, now: &relay::CurrentModel) -> bool {
    id == now.id || name == now.name || name == now.id
}

pub(crate) struct ToReadSettings {
    ticket: u64,
    key: ChatKey,
    chat: relay::Chat,
    other: Option<relay::OtherChat>,
}

pub(crate) struct SettingsRead {
    ticket: u64,
    pub key: ChatKey,
    controls: Result<AgentControls, Error>,
}

pub(crate) struct ToReadModels(AgentKind);

pub(crate) struct ModelsRead(AgentKind, Result<LaunchOptions, Error>);

pub(crate) struct ToSwitch {
    ticket: u64,
    key: ChatKey,
    chat: relay::Chat,
    other: Option<relay::OtherChat>,
    to: relay::Switch,
}

pub(crate) struct Switched {
    ticket: u64,
    key: ChatKey,
    result: Result<SwitchReport, Error>,
}

impl ToReadSettings {
    pub async fn run(self, connection: &Connection) -> SettingsRead {
        SettingsRead {
            ticket: self.ticket,
            controls: match &self.other {
                Some(other) => connection.other_controls(other).await,
                None => connection.controls(&self.chat).await,
            },
            key: self.key,
        }
    }
}

impl SettingsRead {
    pub fn mode(&self) -> Option<PermissionMode> {
        match self.controls.as_ref().ok()?.permission_mode {
            relay::Setting::Known(mode) => Some(mode),
            _ => None,
        }
    }
}

impl ToReadModels {
    pub async fn run(self, connection: &Connection) -> ModelsRead {
        let options = connection.launch_options(&self.0).await;
        ModelsRead(self.0, options)
    }
}

impl ToSwitch {
    pub async fn run(self, connection: &Connection) -> Switched {
        Switched {
            ticket: self.ticket,
            result: match &self.other {
                Some(other) => connection.switch_other(other, &self.to).await,
                None => connection.switch(&self.chat, &self.to).await,
            },
            key: self.key,
        }
    }
}

enum Models {
    Reading,
    Known(LaunchOptions),
    NotOffered,
    Failed,
}

#[derive(Default)]
struct Kept {
    controls: Option<AgentControls>,
    seen: Option<(relay::ChatStatus, Option<relay::ConversationId>)>,
    is_too_old: bool,
    is_due: bool,
    reading: Option<u64>,
    waiting: Option<u64>,
    switching: Option<(u64, Wanted)>,
    not_switched: Option<NotSwitched>,
    from_next_turn: Vec<Wanted>,
}

#[derive(Default)]
pub(crate) struct SettingsBook {
    chats: HashMap<ChatKey, Kept>,
    models: HashMap<(HostId, AgentKind), Models>,
    cannot_switch: Vec<(HostId, Option<AgentKind>, Kind)>,
    last_ticket: u64,
}

impl SettingsBook {
    fn ticket(&mut self) -> u64 {
        self.last_ticket += 1;
        self.last_ticket
    }

    pub fn wants_a_read(
        &mut self,
        key: &ChatKey,
        chat: &relay::Chat,
        other: Option<&relay::OtherChat>,
    ) -> Option<ToReadSettings> {
        let ticket = self.ticket();
        let kept = self.chats.entry(key.clone()).or_default();
        let sees = (chat.status, chat.conversation.clone());
        if kept.seen.as_ref() != Some(&sees) {
            let known = kept.seen.replace(sees);
            let before = known.as_ref();
            let is_another = before.is_some_and(|(_, was)| *was != chat.conversation);
            if is_another && other.is_none() {
                kept.not_switched = None;
                kept.from_next_turn.clear();
            }
            let has_ended = |status| {
                use relay::ChatStatus::{Done, Idle};
                matches!(status, Done | Idle)
            };
            let has_begun = before.is_some_and(|(was, _)| has_ended(*was))
                && chat.status == relay::ChatStatus::Working;
            if has_begun {
                kept.from_next_turn.clear();
            }
            kept.is_due = true;
        }
        if !kept.is_due || kept.reading.is_some() || kept.switching.is_some() {
            return None;
        }
        kept.is_due = false;
        kept.reading = Some(ticket);
        Some(ToReadSettings {
            ticket,
            key: key.clone(),
            chat: chat.clone(),
            other: other.cloned(),
        })
    }

    pub fn wants_models(&mut self, key: &ChatKey) -> Option<ToReadModels> {
        if key.source().is_some() {
            return None;
        }
        let controls = self.chats.get(key)?.controls.as_ref()?;
        if controls.model == relay::Setting::Unsupported {
            return None;
        }
        let kind = controls.kind.clone()?;
        let place = (key.host().clone(), kind.clone());
        if self.models.contains_key(&place) {
            return None;
        }
        self.models.insert(place, Models::Reading);
        Some(ToReadModels(kind))
    }

    pub fn read(&mut self, read: SettingsRead) {
        let Some(kept) = self.chats.get_mut(&read.key) else {
            return;
        };
        if kept.reading.take_if(|it| *it == read.ticket).is_none() {
            return;
        }
        match read.controls {
            Ok(controls) => {
                kept.is_too_old = false;
                kept.learns(controls);
            }
            Err(Error::HostTooOld) => {
                kept.is_too_old = true;
                kept.controls = None;
            }
            Err(Error::ActionUnsupported) => kept.controls = None,
            Err(_) => {}
        }
        let host = read.key.host();
        self.models
            .retain(|(kept, _), models| kept != host || !matches!(models, Models::Failed));
    }

    pub fn models_read(&mut self, host: &HostId, read: ModelsRead) {
        let ModelsRead(kind, options) = read;
        let models = match options {
            Ok(options) => Models::Known(options),
            Err(Error::OptionsUnavailable | Error::HostTooOld) => Models::NotOffered,
            Err(_) => Models::Failed,
        };
        self.models.insert((host.clone(), kind), models);
    }

    pub fn wait(&mut self, key: &ChatKey, sooner: Option<Duration>) -> Option<(u64, Duration)> {
        let ticket = self.ticket();
        let kept = self.chats.get_mut(key)?;
        let is_resting = !kept.is_due && kept.reading.is_none() && kept.switching.is_none();
        if !is_resting || kept.is_too_old || kept.waiting.is_some() {
            return None;
        }
        kept.waiting = Some(ticket);
        Some((ticket, sooner.unwrap_or(BETWEEN_READS)))
    }

    pub fn waited(&mut self, ticket: u64) {
        for kept in self.chats.values_mut() {
            if kept.waiting.take_if(|waits| *waits == ticket).is_some() {
                kept.is_due = true;
            }
        }
    }

    pub fn switch(
        &mut self,
        key: &ChatKey,
        chat: relay::Chat,
        other: Option<relay::OtherChat>,
        wanted: Wanted,
    ) -> Option<ToSwitch> {
        let ticket = self.ticket();
        let kept = self.chats.get_mut(key)?;
        if kept.switching.is_some() {
            return None;
        }
        let to = wanted.switch();
        kept.not_switched = None;
        kept.reading = None;
        kept.switching = Some((ticket, wanted));
        Some(ToSwitch {
            ticket,
            key: key.clone(),
            chat,
            other,
            to,
        })
    }

    pub fn switched(&mut self, switched: Switched) {
        let Some(kept) = self.chats.get_mut(&switched.key) else {
            return;
        };
        let now = kept
            .switching
            .take_if(|(ticket, _)| *ticket == switched.ticket);
        let Some((_, wanted)) = now else { return };
        let kind = wanted.kind();
        let why = match switched.result {
            Ok(report) => {
                let is_next = report.outcome == SwitchOutcome::NextTurn;
                if is_next || report.outcome == SwitchOutcome::Switched {
                    kept.from_next_turn.retain(|kept| kept.kind() != kind);
                }
                if is_next {
                    kept.from_next_turn.push(wanted.clone());
                }
                kept.learns(report.controls);
                WhyNotSwitched::of(report.outcome)
            }
            Err(error) => {
                kept.is_due = true;
                Some(error.into())
            }
        };
        let is_elsewhere = switched.key.source().is_some();
        if why == Some(WhyNotSwitched::AgentCannot) && is_elsewhere {
            kept.is_due = true;
        } else if why == Some(WhyNotSwitched::AgentCannot) {
            let agent = kept.controls.as_ref();
            let agent = agent.and_then(|controls| controls.kind.clone());
            let host = switched.key.host().clone();
            self.cannot_switch.push((host, agent, kind));
        }
        kept.not_switched = why.map(|why| NotSwitched { wanted, why });
    }

    pub fn said_something(&mut self, chat: &ChatKey) {
        if let Some(kept) = self.chats.get_mut(chat) {
            kept.not_switched = None;
            kept.from_next_turn.clear();
        }
    }

    pub fn host_changed(&mut self, host: &HostId) {
        for (key, kept) in &mut self.chats {
            if key.host() == host {
                kept.is_due = true;
                kept.is_too_old = false;
            }
        }
        self.models.retain(|(kept, _), _| kept != host);
        self.cannot_switch.retain(|(kept, ..)| kept != host);
    }

    pub fn give_up(&mut self, host: &HostId) {
        for (key, kept) in &mut self.chats {
            if key.host() == host {
                kept.reading = None;
                if let Some((_, wanted)) = kept.switching.take() {
                    let why = WhyNotSwitched::OutcomeUnknown;
                    kept.not_switched = Some(NotSwitched { wanted, why });
                }
            }
        }
        self.host_changed(host);
    }

    pub fn forget(&mut self, host: &HostId) {
        self.chats.retain(|key, _| key.host() != host);
        self.models.retain(|(kept, _), _| kept != host);
        self.cannot_switch.retain(|(kept, ..)| kept != host);
    }

    pub fn shown(
        &self,
        key: &ChatKey,
        status: ChatStatus,
        blocked: Option<Blocked>,
        abilities: Abilities,
    ) -> AgentSettings {
        let Some(kept) = self.chats.get(key) else {
            return AgentSettings::default();
        };
        let is_elsewhere = key.source().is_some();
        let may_switch = match is_elsewhere {
            true => abilities.switches_settings_elsewhere,
            false => abilities.switches_settings,
        };
        let lock = match blocked {
            Some(blocked) => Some(SettingsLock::Blocked(blocked)),
            None if kept.is_too_old || !may_switch => Some(SettingsLock::HostTooOld),
            None if status == ChatStatus::NeedsYou => Some(SettingsLock::NeedsAnswer),
            None => None,
        };
        let Some(controls) = &kept.controls else {
            return AgentSettings {
                lock: lock.filter(|_| kept.is_too_old),
                ..AgentSettings::default()
            };
        };
        let can = |kind| {
            let agent = &controls.kind;
            !self
                .cannot_switch
                .iter()
                .any(|(host, kept, it)| (host, kept, *it) == (key.host(), agent, kind))
        };
        let agent = controls.kind.clone();
        let models = agent.and_then(|kind| self.models.get(&(key.host().clone(), kind)));
        let options = match models {
            Some(Models::Known(options)) if !is_elsewhere => Some(options),
            _ => None,
        };
        let model = match &controls.models {
            Some(models) => switchable_model(controls, models),
            None => model(controls, options),
        };
        let effort = effort(controls, options);
        let ultracode = match is_elsewhere {
            true => ultracode_elsewhere(controls),
            false => ultracode(controls, status, abilities),
        };
        let mode = AgentSetting::of(&controls.permission_mode, |mode| *mode);
        let mode = mode.map(|mode| mode.with(controls.permission_modes.clone(), None));
        let (effort, mode) = match is_elsewhere {
            true => (offered(effort), offered(mode)),
            false => (effort, mode),
        };
        let settings = AgentSettings {
            model: shown(model, can(Kind::Model)),
            effort: shown(effort, can(Kind::Effort)),
            mode: shown(mode, can(Kind::Mode)),
            ultracode: ultracode.filter(|_| can(Kind::Ultracode)),
            lock,
            switching: kept.switching.as_ref().map(|(_, wanted)| wanted.clone()),
            not_switched: kept.not_switched.clone(),
            from_next_turn: kept.from_next_turn.clone(),
        };
        let has_nothing_to_update = settings.is_empty() && lock == Some(SettingsLock::HostTooOld);
        AgentSettings {
            lock: lock.filter(|_| !has_nothing_to_update),
            ..settings
        }
    }
}

impl Kept {
    fn learns(&mut self, controls: AgentControls) {
        self.not_switched
            .take_if(|told| told.wanted.is_in(&controls));
        self.controls = Some(controls);
    }
}

impl<T> AgentSetting<T> {
    fn of<S>(setting: &relay::Setting<S>, read: impl FnOnce(&S) -> T) -> Option<Self> {
        let now = match setting {
            relay::Setting::Unsupported => return None,
            relay::Setting::Unknown => None,
            relay::Setting::Known(now) => Some(read(now)),
        };
        Some(Self {
            now,
            choices: Vec::new(),
            recommended: None,
        })
    }

    fn with(self, choices: Vec<T>, recommended: Option<T>) -> Self {
        Self {
            now: self.now,
            choices,
            recommended,
        }
    }
}

fn shown<T>(setting: Option<AgentSetting<T>>, can_switch: bool) -> Option<AgentSetting<T>> {
    let mut setting = setting?;
    if !can_switch {
        setting.choices.clear();
    }
    (setting.now.is_some() || !setting.choices.is_empty()).then_some(setting)
}

fn offered<T>(setting: Option<AgentSetting<T>>) -> Option<AgentSetting<T>> {
    setting.filter(|setting| !setting.choices.is_empty())
}

fn switchable_model(
    controls: &AgentControls,
    models: &[relay::ModelChoice],
) -> Option<AgentSetting<Model>> {
    let choices = models.iter().map(|model| Model {
        id: model.id.clone(),
        name: model.name.clone(),
    });
    offered(model_among(controls, choices.collect(), None))
}

fn model(controls: &AgentControls, options: Option<&LaunchOptions>) -> Option<AgentSetting<Model>> {
    let offered = options.map(|options| options.models.iter());
    let choices: Vec<_> = offered
        .into_iter()
        .flatten()
        .map(|model| Model {
            id: model.id.clone(),
            name: model.name.clone(),
        })
        .collect();
    let default = options.and_then(|options| options.default_model.as_ref());
    let recommended = choices.iter().find(|model| Some(&model.id) == default);
    let recommended = recommended.cloned();
    model_among(controls, choices, recommended)
}

fn model_among(
    controls: &AgentControls,
    choices: Vec<Model>,
    recommended: Option<Model>,
) -> Option<AgentSetting<Model>> {
    let setting = AgentSetting::of(&controls.model, |now| {
        let known = choices.iter().find(|model| model.is(now));
        known.cloned().unwrap_or_else(|| Model {
            id: now.id.clone(),
            name: now.name.clone(),
        })
    });
    setting.map(|setting| setting.with(choices, recommended))
}

fn effort(
    controls: &AgentControls,
    options: Option<&LaunchOptions>,
) -> Option<AgentSetting<String>> {
    let setting = AgentSetting::of(&controls.effort, String::clone)?;
    let model = options.and_then(|options| {
        let relay::Setting::Known(now) = &controls.model else {
            return None;
        };
        let mut models = options.models.iter();
        models.find(|model| is_now(&model.id, &model.name, now))
    });
    let recommended = model.and_then(|model| {
        let mut efforts = model.efforts.iter();
        let marked = efforts.find(|effort| {
            let badge = effort.badge.as_deref();
            badge.is_some_and(|badge| badge.eq_ignore_ascii_case(RECOMMENDED))
        });
        marked
            .map(|effort| effort.id.clone())
            .or(model.default_effort.clone())
    });
    Some(setting.with(controls.efforts.clone(), recommended))
}

fn ultracode_elsewhere(controls: &AgentControls) -> Option<Ultracode> {
    match controls.ultracode {
        relay::Setting::Known(is_on) => Some(Ultracode {
            is_on: Some(is_on),
            lock: None,
        }),
        _ => None,
    }
}

fn ultracode(
    controls: &AgentControls,
    status: ChatStatus,
    abilities: Abilities,
) -> Option<Ultracode> {
    let is_on = match controls.ultracode {
        relay::Setting::Unsupported => return None,
        relay::Setting::Unknown => None,
        relay::Setting::Known(is_on) => Some(is_on),
    };
    let lock = if !abilities.has_ultracode {
        Some(UltracodeLock::HostTooOld)
    } else if status == ChatStatus::Working && !abilities.switches_while_working {
        Some(UltracodeLock::Working)
    } else {
        is_on.is_none().then_some(UltracodeLock::Unreadable)
    };
    Some(Ultracode { is_on, lock })
}
