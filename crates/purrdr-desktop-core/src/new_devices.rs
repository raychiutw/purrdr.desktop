use std::mem::take;
use std::time::Duration;

use jiff::Timestamp;
use purrdr_relay_client::{
    Connection, NewDevice as AskingDevice, NewDeviceAnswer, NewDeviceChange, NewDeviceEnd,
    NewDeviceId,
};

use crate::host_book::Hosts;
use crate::{HostId, NotificationTag, Typed, UpkeepTrouble};

pub const CODE_LENGTH: usize = 6;
const LONGEST_WAIT: Duration = Duration::from_secs(600);
const NOT_BY_ACCIDENT: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NewDeviceKey(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerTrouble {
    WrongCode,
    NotSure,
    NotSent(UpkeepTrouble),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewDeviceOver {
    TimedOut,
    AllowedElsewhere,
    NotAdded,
    TooManyWrongCodes,
    NotSureAllowed,
    NotSureRefused,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewDeviceStep {
    Asking(Option<AnswerTrouble>),
    Answering { allows: bool },
    Over(NewDeviceOver),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewDevice {
    pub key: NewDeviceKey,
    pub host: HostId,
    pub name: String,
    pub is_read_only: bool,
    pub step: NewDeviceStep,
    pub is_put_away: bool,
    pub may_answer: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum NewDeviceWait {
    Expires(NewDeviceKey),
    MayAnswer(NewDeviceKey, u64),
}

struct Kept {
    shown: NewDevice,
    id: NewDeviceId,
    tag: NotificationTag,
    ended: Option<NewDeviceEnd>,
    unsure: Option<bool>,
    may_still_wait: bool,
    appeared: u64,
}

pub(crate) struct ToAnswerDevice {
    key: NewDeviceKey,
    id: NewDeviceId,
    code: Option<Typed>,
}

pub(crate) struct DeviceAnswered {
    key: NewDeviceKey,
    answer: Result<NewDeviceAnswer, UpkeepTrouble>,
}

#[derive(Default)]
pub(crate) struct NewDevices {
    last: u64,
    kept: Vec<Kept>,
    to_wait: Vec<(NewDeviceWait, Duration)>,
}

impl NewDevice {
    pub fn is_over(&self) -> bool {
        matches!(self.step, NewDeviceStep::Over(_))
    }
}

impl NewDeviceOver {
    fn may_be_told_better(self) -> bool {
        matches!(
            self,
            Self::Unknown | Self::NotSureAllowed | Self::NotSureRefused
        )
    }
}

impl From<NewDeviceEnd> for NewDeviceOver {
    fn from(reason: NewDeviceEnd) -> Self {
        match reason {
            NewDeviceEnd::Approved => Self::AllowedElsewhere,
            NewDeviceEnd::Denied => Self::NotAdded,
            NewDeviceEnd::Expired => Self::TimedOut,
            _ => Self::Unknown,
        }
    }
}

impl ToAnswerDevice {
    pub async fn send(self, connection: &Connection) -> DeviceAnswered {
        let answer = match &self.code {
            Some(code) => connection.approve_new_device(&self.id, code.text()).await,
            None => connection.deny_new_device(&self.id).await,
        };
        DeviceAnswered {
            key: self.key,
            answer: answer.map_err(UpkeepTrouble::from),
        }
    }

    pub fn blocked(self, trouble: UpkeepTrouble) -> DeviceAnswered {
        DeviceAnswered {
            key: self.key,
            answer: Err(trouble),
        }
    }
}

fn is_code(typed: &Typed) -> bool {
    let code = typed.text();
    code.len() == CODE_LENGTH && code.bytes().all(|digit| digit.is_ascii_digit())
}

fn how_long(device: &AskingDevice) -> Duration {
    let from = device.requested_at.parse::<Timestamp>().ok();
    let until = device.expires_at.parse::<Timestamp>().ok();
    let long = from.zip(until);
    let long = long.and_then(|(from, until)| until.duration_since(from).try_into().ok());
    long.unwrap_or(LONGEST_WAIT).min(LONGEST_WAIT)
}

impl NewDevices {
    pub fn shown(&self) -> Vec<NewDevice> {
        self.kept.iter().map(|kept| kept.shown.clone()).collect()
    }

    pub fn waiting(&self) -> impl Iterator<Item = (&NotificationTag, &NewDevice)> {
        let waiting = self.kept.iter();
        let waiting = waiting.filter(|kept| !kept.shown.is_over() && kept.unsure.is_none());
        waiting.map(|kept| (&kept.tag, &kept.shown))
    }

    pub fn tagged(&self, tag: &NotificationTag) -> Option<NewDeviceKey> {
        let kept = self.kept.iter().find(|kept| kept.tag == *tag)?;
        Some(kept.shown.key)
    }

    pub fn change(&mut self, host: &HostId, change: NewDeviceChange) {
        match change {
            NewDeviceChange::All(waiting) => self.all(host, waiting),
            NewDeviceChange::Waiting(device) => self.waits(host, device),
            NewDeviceChange::Ended { id, reason } => self.ended(host, &id, reason),
        }
    }

    fn all(&mut self, host: &HostId, waiting: Vec<AskingDevice>) {
        let of_host = self.kept.iter().filter(|kept| kept.shown.host == *host);
        let gone = of_host.filter(|kept| waiting.iter().all(|device| device.id != kept.id));
        let gone: Vec<_> = gone.map(|kept| kept.id.clone()).collect();
        for id in gone {
            self.ended(host, &id, NewDeviceEnd::Unrecognized);
        }
        for device in waiting {
            self.waits(host, device);
        }
    }

    fn waits(&mut self, host: &HostId, device: AskingDevice) {
        let mut kept = self.kept.iter_mut();
        let known = kept.find(|kept| kept.shown.host == *host && kept.id == device.id);
        if let Some(known) = known {
            let was_answered = known.unsure.take().is_some();
            known.may_still_wait = false;
            let may_change = match known.shown.step {
                NewDeviceStep::Over(_) => true,
                NewDeviceStep::Asking(_) => was_answered,
                NewDeviceStep::Answering { .. } => false,
            };
            if may_change {
                let trouble = AnswerTrouble::NotSent(UpkeepTrouble::Offline);
                known.shown.step = NewDeviceStep::Asking(was_answered.then_some(trouble));
            }
            return;
        }
        self.last += 1;
        let key = NewDeviceKey(self.last);
        self.to_wait
            .push((NewDeviceWait::Expires(key), how_long(&device)));
        self.kept.push(Kept {
            tag: NotificationTag::about_new_device(host, &device.requested_at, self.last),
            shown: NewDevice {
                key,
                host: host.clone(),
                name: device.name,
                is_read_only: device.is_read_only,
                step: NewDeviceStep::Asking(None),
                is_put_away: false,
                may_answer: false,
            },
            id: device.id,
            ended: None,
            unsure: None,
            may_still_wait: false,
            appeared: 0,
        });
    }

    fn ended(&mut self, host: &HostId, id: &NewDeviceId, reason: NewDeviceEnd) {
        let mut kept = self.kept.iter_mut();
        let known = kept.find(|kept| kept.shown.host == *host && kept.id == *id);
        let Some(known) = known else {
            return;
        };
        known.may_still_wait = false;
        match known.shown.step {
            NewDeviceStep::Asking(_) => {
                let key = known.shown.key;
                known.shown.step = NewDeviceStep::Over(why_over(known.unsure, reason));
                if known.shown.is_put_away || known.unsure.is_some_and(|allows| did(allows, reason))
                {
                    self.drop_it(key);
                }
            }
            NewDeviceStep::Answering { .. } => {
                if known
                    .ended
                    .is_none_or(|ended| ended == NewDeviceEnd::Unrecognized)
                {
                    known.ended = Some(reason);
                }
            }
            NewDeviceStep::Over(over) => {
                if over.may_be_told_better() && reason != NewDeviceEnd::Unrecognized {
                    let key = known.shown.key;
                    known.shown.step = NewDeviceStep::Over(reason.into());
                    if known.unsure.is_some_and(|allows| did(allows, reason)) {
                        self.drop_it(key);
                    }
                }
            }
        }
    }

    fn find(&mut self, key: NewDeviceKey) -> Option<&mut Kept> {
        self.kept.iter_mut().find(|kept| kept.shown.key == key)
    }

    fn drop_it(&mut self, key: NewDeviceKey) {
        self.kept.retain(|kept| kept.shown.key != key);
    }

    pub fn answer(
        &mut self,
        key: NewDeviceKey,
        code: Option<Typed>,
    ) -> Option<(HostId, ToAnswerDevice)> {
        if code.as_ref().is_some_and(|code| !is_code(code)) {
            return None;
        }
        let kept = self.find(key)?;
        if !matches!(kept.shown.step, NewDeviceStep::Asking(_)) || !kept.shown.may_answer {
            return None;
        }
        let allows = code.is_some();
        kept.shown.step = NewDeviceStep::Answering { allows };
        let id = kept.id.clone();
        Some((kept.shown.host.clone(), ToAnswerDevice { key, id, code }))
    }

    pub fn answered(&mut self, DeviceAnswered { key, answer }: DeviceAnswered) {
        let Some(kept) = self.find(key) else {
            return;
        };
        let NewDeviceStep::Answering { allows } = kept.shown.step else {
            return;
        };
        let ended = kept.ended.take();
        match answer {
            Err(UpkeepTrouble::Unsure) => kept.unsure = Some(allows),
            Ok(NewDeviceAnswer::WrongCode | NewDeviceAnswer::TooManyWrongCodes) => {
                kept.unsure = None;
            }
            _ => {}
        }
        let unsure = kept.unsure;
        let came_through = unsure
            .zip(ended)
            .is_some_and(|(allows, reason)| did(allows, reason));
        if answer == Ok(NewDeviceAnswer::Done) || came_through {
            return self.drop_it(key);
        }
        kept.shown.is_put_away = false;
        kept.shown.step = match (answer, ended) {
            (Ok(NewDeviceAnswer::TooManyWrongCodes), _) => {
                NewDeviceStep::Over(NewDeviceOver::TooManyWrongCodes)
            }
            (_, Some(reason)) => NewDeviceStep::Over(why_over(unsure, reason)),
            (Err(UpkeepTrouble::Unsure), None) => {
                kept.may_still_wait = true;
                NewDeviceStep::Over(not_sure(allows))
            }
            (Ok(NewDeviceAnswer::WrongCode), None) => {
                NewDeviceStep::Asking(Some(AnswerTrouble::WrongCode))
            }
            (Ok(_), None) => NewDeviceStep::Over(why_over(unsure, NewDeviceEnd::Unrecognized)),
            (Err(trouble), None) => NewDeviceStep::Asking(Some(AnswerTrouble::NotSent(trouble))),
        };
    }

    pub fn appears(&mut self, key: NewDeviceKey) {
        if let Some(kept) = self.find(key) {
            kept.appeared += 1;
            kept.shown.may_answer = false;
            let wait = NewDeviceWait::MayAnswer(key, kept.appeared);
            self.to_wait.push((wait, NOT_BY_ACCIDENT));
        }
    }

    pub fn put_away(&mut self, key: NewDeviceKey) {
        if let Some(kept) = self.find(key) {
            kept.shown.is_put_away |= !kept.shown.is_over();
        }
    }

    pub fn show(&mut self, key: NewDeviceKey) {
        let place = self.kept.iter().position(|kept| kept.shown.key == key);
        if let Some(place) = place {
            let mut kept = self.kept.remove(place);
            kept.shown.is_put_away = false;
            for other in &mut self.kept {
                other.shown.may_answer = false;
            }
            self.kept.insert(0, kept);
        }
    }

    pub fn dismiss(&mut self, key: NewDeviceKey) {
        let Some(kept) = self.find(key) else {
            return;
        };
        if kept.may_still_wait {
            kept.may_still_wait = false;
            kept.shown.step = NewDeviceStep::Asking(Some(AnswerTrouble::NotSure));
            kept.shown.is_put_away = true;
        } else if kept.shown.is_over() {
            self.drop_it(key);
        }
    }

    pub fn waited(&mut self, wait: NewDeviceWait, hosts: &Hosts) {
        match wait {
            NewDeviceWait::Expires(key) => self.expires(key, hosts),
            NewDeviceWait::MayAnswer(key, appeared) => {
                if let Some(kept) = self.find(key)
                    && kept.appeared == appeared
                {
                    kept.shown.may_answer = true;
                }
            }
        }
    }

    fn expires(&mut self, key: NewDeviceKey, hosts: &Hosts) {
        let Some(kept) = self.find(key) else {
            return;
        };
        if hosts.reached(&kept.shown.host).is_none() {
            let (host, id) = (kept.shown.host.clone(), kept.id.clone());
            self.ended(&host, &id, NewDeviceEnd::Unrecognized);
        }
    }

    pub fn give_up(&mut self, host: &HostId) {
        self.kept.retain(|kept| kept.shown.host != *host);
    }

    pub fn take_waits(&mut self) -> Vec<(NewDeviceWait, Duration)> {
        take(&mut self.to_wait)
    }
}

fn did(allows: bool, reason: NewDeviceEnd) -> bool {
    match allows {
        true => reason == NewDeviceEnd::Approved,
        false => reason == NewDeviceEnd::Denied,
    }
}

fn why_over(unsure: Option<bool>, reason: NewDeviceEnd) -> NewDeviceOver {
    match unsure {
        Some(allows) if reason == NewDeviceEnd::Unrecognized => not_sure(allows),
        _ => reason.into(),
    }
}

fn not_sure(allowed: bool) -> NewDeviceOver {
    match allowed {
        true => NewDeviceOver::NotSureAllowed,
        false => NewDeviceOver::NotSureRefused,
    }
}
