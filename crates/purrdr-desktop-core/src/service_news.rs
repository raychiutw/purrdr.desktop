use purrdr_relay_client::{HostServiceStatus, UpdateFailure, UpdateOutcome};

use crate::upkeep::UpkeepTrouble;
use crate::{ServiceUpdate, ServiceUpkeep};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ServiceNews {
    NewVersion {
        running: String,
        latest: String,
    },
    NotUpdated {
        running: String,
        which: String,
        step: Option<UpdateFailure>,
    },
}

const NOT_UPDATED: &str = "not-updated:";

impl ServiceNews {
    pub fn key(&self) -> String {
        match self {
            Self::NewVersion { latest, .. } => latest.clone(),
            Self::NotUpdated { which, .. } => format!("{NOT_UPDATED}{which}"),
        }
    }

    pub fn is_about_a_failure(key: &str) -> bool {
        key.starts_with(NOT_UPDATED)
    }
}

fn recorded(known: &HostServiceStatus) -> Option<UpdateOutcome> {
    known.last_update.as_ref()?.outcome
}

fn tried(known: &HostServiceStatus) -> Option<&str> {
    known.last_update.as_ref()?.to.as_deref()
}

fn which(step: Option<UpdateFailure>, version: Option<&str>) -> String {
    match (step, version) {
        (Some(UpdateFailure::Start), Some(version)) => version.to_owned(),
        (step, version) => {
            let step = match step {
                Some(UpdateFailure::Check) => "check",
                Some(UpdateFailure::RateLimited) => "rate-limited",
                Some(UpdateFailure::Download) => "download",
                Some(UpdateFailure::Verify) => "verify",
                Some(UpdateFailure::Install) => "install",
                Some(UpdateFailure::Start) => "start",
                _ => "unknown",
            };
            format!("{step}:{}", version.unwrap_or_default())
        }
    }
}

impl ServiceUpkeep {
    pub(crate) fn has_gone_well(&self) -> bool {
        let known = self.status.known.as_ref();
        let known = known.filter(|_| self.status.is_settled() && self.status.trouble.is_none());
        known.is_some_and(|known| {
            let went_well = matches!(
                recorded(known),
                Some(UpdateOutcome::Updated | UpdateOutcome::UpToDate)
            );
            went_well && known.rolled_back.is_none()
        })
    }

    pub(crate) fn news(&self) -> Result<Vec<ServiceNews>, UpkeepTrouble> {
        if let Some(trouble) = self.status.trouble {
            return Err(trouble);
        }
        let known = self.status.known.as_ref().ok_or(UpkeepTrouble::Unsure)?;
        if !self.status.is_settled() {
            return Err(UpkeepTrouble::Unsure);
        }
        if self.is_updating() || known.is_updating == Some(true) {
            return Err(UpkeepTrouble::AlreadyUpdating);
        }
        let running = known.running.clone();
        let rolled_back = known.rolled_back.clone();
        let rolled_back = rolled_back.filter(|version| *version != running);
        let not_updated = match recorded(known) {
            Some(UpdateOutcome::Failed(_)) if tried(known) == Some(running.as_str()) => None,
            Some(UpdateOutcome::Failed(step)) => {
                Some((which(step, tried(known)), step, tried(known)))
            }
            Some(_) => rolled_back.as_deref().map(|version| {
                let step = Some(UpdateFailure::Start);
                (which(step, Some(version)), step, Some(version))
            }),
            None => {
                let failed = match self.update {
                    Some(ServiceUpdate::Failed(_)) => known.last_update.as_ref(),
                    _ => None,
                };
                let at = failed.map(|last| last.at.as_str());
                let which = at.or(rolled_back.as_deref());
                which.map(|which| (which.to_owned(), None, None))
            }
        };
        let failed = not_updated.as_ref().and_then(|(.., version)| *version);
        let is_news = |latest: &String| {
            known.has_update
                && !known.auto_update
                && Some(latest) != rolled_back.as_ref()
                && Some(latest.as_str()) != failed
        };
        let new_version = known.latest.clone().filter(is_news);
        let new_version = new_version.map(|latest| ServiceNews::NewVersion {
            running: running.clone(),
            latest,
        });
        let not_updated = not_updated.map(|(which, step, _)| ServiceNews::NotUpdated {
            running: running.clone(),
            which,
            step,
        });
        Ok(not_updated.into_iter().chain(new_version).collect())
    }
}
