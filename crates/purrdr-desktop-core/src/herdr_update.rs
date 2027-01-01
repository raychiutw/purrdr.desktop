use std::time::Duration;

use purrdr_relay_client::{
    HerdrByCommand, HerdrUpdateFailure, HerdrUpdateProgress, HerdrUpdateWay, HerdrVersions,
    NewestHerdr,
};

use crate::upkeep::{Reading, SettingChange, UpkeepTrouble};

const BETWEEN_LOOKS: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HerdrUpdate {
    pub versions: Reading<HerdrVersions>,
    pub progress: Reading<HerdrUpdateProgress>,
    asked: Option<SettingChange>,
    is_followed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HerdrUpdateNews {
    Updating,
    NotAsked(UpkeepTrouble),
    NotSure,
    NotUpdated {
        reason: HerdrUpdateFailure,
        detail: Option<String>,
        command: Option<String>,
    },
    NeedsRestart,
    Updated,
}

impl HerdrUpdate {
    pub fn newer(&self) -> Option<&str> {
        match &self.versions.known.as_ref()?.newest {
            NewestHerdr::Newer(version) => Some(version),
            _ => None,
        }
    }

    pub fn by_command(&self) -> Option<(&str, HerdrByCommand)> {
        match &self.versions.known.as_ref()?.way {
            HerdrUpdateWay::ByCommand { command, reason } => Some((command, *reason)),
            _ => None,
        }
    }

    pub fn way_is_unknown(&self) -> bool {
        let known = self.versions.known.as_ref();
        known.is_some_and(|known| known.way == HerdrUpdateWay::Unknown)
    }

    pub fn may_be_asked(&self) -> bool {
        let known = self.versions.known.as_ref();
        let is_unsure = self.asked == Some(SettingChange::NotChanged(UpkeepTrouble::Unsure));
        self.newer().is_some()
            && known.is_some_and(|known| known.way == HerdrUpdateWay::ByHost)
            && !self.is_under_way()
            && !is_unsure
    }

    pub fn is_under_way(&self) -> bool {
        self.asked == Some(SettingChange::UnderWay) || self.is_updating()
    }

    pub fn news(&self) -> Option<HerdrUpdateNews> {
        if self.is_under_way() {
            return Some(HerdrUpdateNews::Updating);
        }
        if let Some(SettingChange::NotChanged(trouble)) = self.asked {
            return Some(HerdrUpdateNews::NotAsked(trouble));
        }
        match &self.progress.known {
            Some(HerdrUpdateProgress::Failed {
                reason,
                detail,
                command,
            }) if self.is_followed || self.newer().is_some() => Some(HerdrUpdateNews::NotUpdated {
                reason: *reason,
                detail: detail.clone(),
                command: command.clone(),
            }),
            _ if self.runs_an_older_one() => Some(HerdrUpdateNews::NeedsRestart),
            Some(HerdrUpdateProgress::Done { .. }) if self.is_followed => {
                Some(HerdrUpdateNews::Updated)
            }
            Some(_) if self.is_followed && self.versions.is_read() && self.progress.is_read() => {
                let known = self.versions.known.as_ref();
                match known.is_some_and(|known| known.newest == NewestHerdr::UpToDate) {
                    true => Some(HerdrUpdateNews::Updated),
                    false => Some(HerdrUpdateNews::NotSure),
                }
            }
            _ => None,
        }
    }

    fn runs_an_older_one(&self) -> bool {
        let known = self.versions.known.as_ref();
        let versions = known.and_then(|known| known.installed.as_ref().zip(known.running.as_ref()));
        versions.is_some_and(|(installed, running)| installed != running)
    }

    fn is_updating(&self) -> bool {
        self.progress.known == Some(HerdrUpdateProgress::Updating)
    }

    pub(crate) fn ask(&mut self) {
        self.versions.ask();
        self.progress.ask();
    }

    pub(crate) fn ask_unless_under_way(&mut self) {
        self.versions.ask_unless_under_way();
        self.progress.ask_unless_under_way();
    }

    pub(crate) fn start(&mut self) -> bool {
        let may = self.may_be_asked();
        if may {
            self.asked = Some(SettingChange::UnderWay);
            self.is_followed = true;
        }
        may
    }

    pub(crate) fn answered(&mut self, answer: Result<HerdrUpdateProgress, UpkeepTrouble>) -> bool {
        match answer {
            Ok(progress) => {
                self.asked = None;
                self.progress.replace(progress);
                let has_ended = !self.is_updating();
                if has_ended {
                    self.versions.ask();
                }
                has_ended
            }
            Err(trouble) => {
                self.asked = Some(SettingChange::NotChanged(trouble));
                if trouble == UpkeepTrouble::Unsure {
                    self.ask();
                }
                false
            }
        }
    }

    pub(crate) fn progress_read(
        &mut self,
        read: Result<HerdrUpdateProgress, UpkeepTrouble>,
    ) -> bool {
        let before = self.progress.known.clone();
        if !self.progress.finish(read) {
            return false;
        }
        self.is_followed |= self.is_updating();
        let has_changed = before.is_some() && before != self.progress.known;
        let has_ended = has_changed && !self.is_updating();
        if has_ended {
            self.versions.ask();
        }
        self.settle();
        has_ended
    }

    pub(crate) fn versions_read(&mut self, read: Result<HerdrVersions, UpkeepTrouble>) {
        if self.versions.finish(read) {
            self.settle();
        }
    }

    fn settle(&mut self) {
        let is_read = self.versions.is_read() && self.progress.is_read();
        self.asked
            .take_if(|asked| is_read && *asked == SettingChange::NotChanged(UpkeepTrouble::Unsure));
    }

    pub(crate) fn leave(&mut self) {
        let unsure = SettingChange::NotChanged(UpkeepTrouble::Unsure);
        self.asked
            .take_if(|asked| *asked != SettingChange::UnderWay && *asked != unsure);
        self.is_followed &= self.is_under_way() || self.asked.is_some();
    }

    pub(crate) fn looks_again_after(&self) -> Option<Duration> {
        let looks = self.is_updating() && self.progress.is_settled();
        looks.then_some(BETWEEN_LOOKS)
    }
}
