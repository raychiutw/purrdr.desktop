use std::time::Duration;

use purrdr_relay_client::{HostServiceStatus, HostServiceUpdate, LastUpdate, UpdateChannel};

use crate::chats::Chat;
use crate::upkeep::{Reading, SettingChange, UpkeepTrouble};
use crate::{ServiceRemoval, SetupStopped, SetupTrouble};

const BETWEEN_LOOKS: Duration = Duration::from_secs(3);
const LONGEST_UPDATE: Duration = Duration::from_mins(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UpdateStep {
    Starting,
    Restarting,
    Reconnecting,
    Checking,
}

impl UpdateStep {
    pub const ALL: [Self; 4] = [
        Self::Starting,
        Self::Restarting,
        Self::Reconnecting,
        Self::Checking,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceUpdate {
    UnderWay {
        to: Option<String>,
        step: UpdateStep,
        is_ours: bool,
    },
    Updated(String),
    UpToDate,
    RolledBack {
        from: String,
        to: String,
    },
    Failed(Option<String>),
    NotStarted(UpkeepTrouble),
    Unsure(Option<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Interrupted<'a> {
    NoOne,
    MaybeSomeone,
    Chats(Vec<&'a Chat>),
}

#[derive(Clone, Debug, PartialEq)]
struct Attempt {
    number: u64,
    was_running: String,
    last_update: Option<LastUpdate>,
    to: Option<String>,
    is_ours: bool,
    is_answered: bool,
    has_started: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServiceUpkeep {
    pub status: Reading<HostServiceStatus>,
    pub update: Option<ServiceUpdate>,
    pub auto_update: Option<SettingChange>,
    pub channel: Option<SettingChange>,
    pub removal: Option<ServiceRemoval>,
    attempt: Option<Attempt>,
    last_attempt: u64,
}

impl ServiceUpkeep {
    pub fn is_updating(&self) -> bool {
        matches!(self.update, Some(ServiceUpdate::UnderWay { .. }))
    }

    pub fn is_busy(&self) -> bool {
        let changes = [self.auto_update, self.channel];
        self.is_updating()
            || changes.contains(&Some(SettingChange::UnderWay))
            || self.removal == Some(ServiceRemoval::UnderWay)
    }

    pub(crate) fn remove(&mut self) -> bool {
        let may = !self.is_busy();
        if may {
            self.removal = Some(ServiceRemoval::UnderWay);
        }
        may
    }

    pub(crate) fn removed(&mut self, removed: Result<Vec<String>, SetupStopped>) {
        self.removal = Some(match removed {
            Ok(warnings) => ServiceRemoval::Removed { warnings },
            Err(stopped) => ServiceRemoval::NotRemoved(stopped),
        });
        if self.is_unsure_it_was_removed() {
            self.status.ask();
        }
    }

    fn is_unsure_it_was_removed(&self) -> bool {
        let unsure = ServiceRemoval::NotRemoved(SetupTrouble::Unsure.into());
        self.removal.as_ref() == Some(&unsure)
    }

    pub(crate) fn update(&mut self) -> bool {
        let Some(latest) = self.status.known.as_ref().map(|known| known.latest.clone()) else {
            return false;
        };
        !self.is_busy() && self.follow(latest, true)
    }

    fn follow(&mut self, to: Option<String>, is_ours: bool) -> bool {
        let Some(known) = &self.status.known else {
            return false;
        };
        self.last_attempt += 1;
        self.attempt = Some(Attempt {
            number: self.last_attempt,
            was_running: known.running.clone(),
            last_update: known.last_update.clone(),
            to: to.clone(),
            is_ours,
            is_answered: !is_ours,
            has_started: !is_ours,
        });
        self.update = Some(ServiceUpdate::UnderWay {
            to,
            step: UpdateStep::Starting,
            is_ours,
        });
        true
    }

    pub(crate) fn update_answered(&mut self, answer: Result<HostServiceUpdate, UpkeepTrouble>) {
        let Some(attempt) = &mut self.attempt else {
            return;
        };
        attempt.is_answered = true;
        match answer {
            Ok(HostServiceUpdate::UpToDate) => {
                self.finish(ServiceUpdate::UpToDate);
                self.status.ask();
            }
            Ok(HostServiceUpdate::Started(started)) => {
                attempt.has_started = true;
                attempt.to = Some(started.to.clone());
                if let Some(ServiceUpdate::UnderWay { to, step, .. }) = &mut self.update {
                    *to = Some(started.to);
                    *step = (*step).max(UpdateStep::Restarting);
                }
                self.status.ask();
            }
            Err(UpkeepTrouble::Unsure) => self.status.ask(),
            Err(UpkeepTrouble::AlreadyUpdating) => {
                attempt.is_ours = false;
                attempt.has_started = true;
                attempt.to = None;
                if let Some(ServiceUpdate::UnderWay { to, is_ours, .. }) = &mut self.update {
                    *to = None;
                    *is_ours = false;
                }
                self.status.ask();
            }
            Err(trouble) => self.finish(ServiceUpdate::NotStarted(trouble)),
        }
    }

    fn finish(&mut self, outcome: ServiceUpdate) {
        self.update = Some(outcome);
        self.attempt = None;
    }

    pub(crate) fn line_changed(&mut self, is_reached: bool) {
        if is_reached {
            self.removal
                .take_if(|removal| *removal != ServiceRemoval::UnderWay);
        }
        if let Some(ServiceUpdate::UnderWay { step, .. }) = &mut self.update {
            *step = match is_reached {
                false => UpdateStep::Reconnecting,
                true if *step == UpdateStep::Reconnecting => UpdateStep::Checking,
                true => *step,
            };
        }
    }

    pub(crate) fn read(&mut self, read: Result<HostServiceStatus, UpkeepTrouble>) {
        if !self.status.finish(read) {
            return;
        }
        for change in [&mut self.auto_update, &mut self.channel] {
            change.take_if(|change| *change == SettingChange::NotChanged(UpkeepTrouble::Unsure));
        }
        if self.is_unsure_it_was_removed() {
            self.removal = Some(ServiceRemoval::NotRemoved(SetupTrouble::CutOff.into()));
        }
        self.judge();
    }

    fn judge(&mut self) {
        let Some(known) = &self.status.known else {
            return;
        };
        let Some(attempt) = &mut self.attempt else {
            if known.is_updating == Some(true) {
                let latest = known.latest.clone();
                self.follow(latest, false);
            }
            return;
        };
        if known.running != attempt.was_running {
            let running = known.running.clone();
            return self.finish(ServiceUpdate::Updated(running));
        }
        if known.is_updating == Some(true) && matches!(self.update, Some(ServiceUpdate::Unsure(_)))
        {
            attempt.is_answered = true;
            attempt.has_started = true;
            self.update = Some(ServiceUpdate::UnderWay {
                to: attempt.to.clone(),
                step: UpdateStep::Restarting,
                is_ours: attempt.is_ours,
            });
        }
        if !attempt.is_answered || known.is_updating != Some(false) {
            return;
        }
        let last = known.last_update.as_ref();
        let last = last.filter(|last| Some(*last) != attempt.last_update.as_ref());
        let rolled_back = known.rolled_back.as_ref().filter(|version| {
            let is_wanted = attempt.to.as_ref().is_none_or(|to| to == *version);
            last.is_some() && is_wanted
        });
        let outcome = if let Some(from) = rolled_back {
            ServiceUpdate::RolledBack {
                from: from.clone(),
                to: known.running.clone(),
            }
        } else if attempt.has_started || last.is_some() {
            ServiceUpdate::Failed(last.map(|last| last.result.clone()))
        } else {
            self.update = Some(ServiceUpdate::Unsure(attempt.to.clone()));
            return;
        };
        self.finish(outcome);
    }

    pub(crate) fn give_up(&mut self, number: u64) {
        let goes_on = self.is_told_to_go_on();
        if let Some(attempt) = &mut self.attempt
            && attempt.number == number
            && matches!(self.update, Some(ServiceUpdate::UnderWay { .. }))
        {
            if goes_on {
                self.last_attempt += 1;
                attempt.number = self.last_attempt;
            } else {
                self.update = Some(ServiceUpdate::Unsure(attempt.to.clone()));
            }
        }
    }

    fn is_told_to_go_on(&self) -> bool {
        let known = self.status.known.as_ref();
        let is_away = matches!(
            self.update,
            Some(ServiceUpdate::UnderWay {
                step: UpdateStep::Reconnecting,
                ..
            })
        );
        !is_away
            && self.status.trouble.is_none()
            && known.is_some_and(|known| known.is_updating == Some(true))
    }

    pub(crate) fn attempt(&self) -> Option<(u64, Duration)> {
        let attempt = self.attempt.as_ref().filter(|_| self.is_updating())?;
        Some((attempt.number, LONGEST_UPDATE))
    }

    pub(crate) fn looks_again_after(&self) -> Option<Duration> {
        let looks = self.is_updating() && self.status.is_settled();
        looks.then_some(BETWEEN_LOOKS)
    }

    pub(crate) fn leave(&mut self) {
        self.removal.take_if(|removal| match removal {
            ServiceRemoval::UnderWay | ServiceRemoval::Removed { .. } => false,
            ServiceRemoval::NotRemoved(stopped) => stopped.trouble != SetupTrouble::Unsure,
        });
        self.update.take_if(|update| {
            !matches!(
                update,
                ServiceUpdate::UnderWay { .. } | ServiceUpdate::Unsure(_)
            )
        });
        for change in [&mut self.auto_update, &mut self.channel] {
            change.take_if(|change| *change != SettingChange::UnderWay);
        }
    }

    pub(crate) fn turn_auto_update(&mut self) -> bool {
        let may = !self.is_busy() && self.status.known.is_some();
        if may {
            self.auto_update = Some(SettingChange::UnderWay);
        }
        may
    }

    pub(crate) fn choose_channel(&mut self, channel: UpdateChannel) -> bool {
        let current = self.status.known.as_ref().map(|known| known.channel);
        let may = !self.is_busy() && current.is_some_and(|current| current != Some(channel));
        if may {
            self.channel = Some(SettingChange::UnderWay);
        }
        may
    }

    pub(crate) fn auto_update_turned(&mut self, is_on: bool, turned: Result<(), UpkeepTrouble>) {
        self.auto_update = turned.err().map(SettingChange::NotChanged);
        if turned.is_ok()
            && let Some(known) = &mut self.status.known
        {
            known.auto_update = is_on;
        }
        self.status.ask();
    }

    pub(crate) fn channel_chosen(
        &mut self,
        channel: UpdateChannel,
        chosen: Result<(), UpkeepTrouble>,
    ) {
        self.channel = chosen.err().map(SettingChange::NotChanged);
        if chosen.is_ok()
            && let Some(known) = &mut self.status.known
        {
            known.channel = Some(channel);
        }
        self.status.ask();
    }
}
