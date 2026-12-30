use crate::upkeep::UpkeepTrouble;
use crate::{ServiceUpdate, ServiceUpkeep};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ServiceNews {
    NewVersion { running: String, latest: String },
    NotUpdated { running: String, which: String },
}

impl ServiceNews {
    pub fn key(&self) -> String {
        match self {
            Self::NewVersion { latest, .. } => latest.clone(),
            Self::NotUpdated { which, .. } => format!("not-updated:{which}"),
        }
    }
}

impl ServiceUpkeep {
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
        let failed = match self.update {
            Some(ServiceUpdate::Failed(_)) => known.last_update.as_ref(),
            _ => None,
        };
        let which = failed.map(|last| last.at.clone()).or(rolled_back.clone());
        let not_updated = which.map(|which| ServiceNews::NotUpdated {
            running: running.clone(),
            which,
        });
        let latest = known.latest.clone().filter(|latest| {
            known.has_update && !known.auto_update && Some(latest) != rolled_back.as_ref()
        });
        let new_version = latest.map(|latest| ServiceNews::NewVersion { running, latest });
        Ok(not_updated.into_iter().chain(new_version).collect())
    }
}
