use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use purrdr_relay_client::{
    Cloudflare, CloudflareAccountId, CloudflareError, RelayDeploy, RelayDeployStep, RelayDeployed,
};

use crate::HostId;
use crate::cloudflare::CloudflareDoor;
use crate::secrets::{Asking, SecretStoreFailed};
use crate::services::{Event, Reach, Reporter};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelayUpkeep {
    Updating,
    Updated {
        version: String,
        dropped: Vec<HostId>,
    },
    NotUpdated,
    NotSureUpdated,
    Deleting,
    NotDeleted,
    NotSureDeleted,
    Looking,
    NotInCloudflare,
}

impl RelayUpkeep {
    pub fn is_under_way(&self) -> bool {
        matches!(self, Self::Updating | Self::Deleting | Self::Looking)
    }

    pub(crate) fn is_unsure(&self) -> bool {
        matches!(self, Self::NotSureUpdated | Self::NotSureDeleted)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Tending {
    Update,
    LookIfUpdated,
    Delete,
    LookIfDeleted,
}

pub(crate) struct ToTend {
    pub number: u64,
    pub address: String,
    pub account: String,
    pub known_version: Option<String>,
    pub tending: Tending,
}

pub(crate) enum RelayTended {
    Updated(String),
    NotUpdated,
    NotSureUpdated,
    Deleted,
    NotDeleted,
    NotSureDeleted,
    NotThere,
}

impl ToTend {
    pub async fn run(self, reach: Reach, door: Arc<dyn CloudflareDoor>, reporter: Reporter) {
        let tended = match self.go(&reach, &door, &reporter).await {
            Ok(tended) => tended,
            Err(error) => {
                let is_refused = matches!(
                    error,
                    Some(CloudflareError::TokenRejected | CloudflareError::TokenInactive)
                );
                if let Some(error) = error.filter(|_| is_refused) {
                    let account = self.account.clone();
                    reporter.report(Event::RelayTokenChecked(account, Err(error)));
                }
                match self.tending {
                    Tending::Update => RelayTended::NotUpdated,
                    Tending::LookIfUpdated => RelayTended::NotSureUpdated,
                    Tending::Delete => RelayTended::NotDeleted,
                    Tending::LookIfDeleted => RelayTended::NotSureDeleted,
                }
            }
        };
        reporter.report(Event::RelayTended(self.number, self.address, tended));
    }

    async fn go(
        &self,
        reach: &Reach,
        door: &Arc<dyn CloudflareDoor>,
        reporter: &Reporter,
    ) -> Result<RelayTended, Option<CloudflareError>> {
        let token = reach.relay_token(&self.account, Asking::IfNeeded).await;
        let Some(token) = token.map_err(|SecretStoreFailed| None)? else {
            reporter.report(Event::RelayTokenGone(self.account.clone()));
            return Err(None);
        };
        let account = CloudflareAccountId::parse(&self.account).ok_or(None)?;
        let cloudflare = door.with_token(token.text()).map_err(Some)?;
        let tended = match self.tending {
            Tending::Update => self.update(&cloudflare, account).await,
            Tending::LookIfUpdated => look_if_updated(&cloudflare, &account).await,
            Tending::Delete => delete(&cloudflare, &account).await,
            Tending::LookIfDeleted => look_if_deleted(&cloudflare, &account).await,
        };
        tended.map_err(Some)
    }

    async fn update(
        &self,
        cloudflare: &Cloudflare,
        account: CloudflareAccountId,
    ) -> Result<RelayTended, CloudflareError> {
        let how = RelayDeploy {
            account: Some(account.clone()),
            known_version: self.known_version.clone(),
            is_automatic: true,
        };
        let has_begun = AtomicBool::new(false);
        let step = |step| {
            let changes = matches!(
                step,
                RelayDeployStep::Uploading | RelayDeployStep::Publishing
            );
            has_begun.fetch_or(changes, Ordering::Relaxed);
        };
        match cloudflare.deploy_relay(&how, step).await {
            Ok(RelayDeployed::Done(done)) => Ok(RelayTended::Updated(done.version)),
            Ok(_) => Ok(RelayTended::NotUpdated),
            Err(CloudflareError::NotDeployed) => Ok(RelayTended::NotThere),
            Err(_) if has_begun.load(Ordering::Relaxed) => {
                let looked = look_if_updated(cloudflare, &account).await;
                Ok(looked.unwrap_or(RelayTended::NotSureUpdated))
            }
            Err(error) => Err(error),
        }
    }
}

async fn look_if_updated(
    cloudflare: &Cloudflare,
    account: &CloudflareAccountId,
) -> Result<RelayTended, CloudflareError> {
    let Some(found) = cloudflare.relay_service(account).await? else {
        return Ok(RelayTended::NotThere);
    };
    Ok(match (found.version, found.has_update) {
        (Some(version), Some(false)) => RelayTended::Updated(version),
        (Some(_), Some(true)) => RelayTended::NotUpdated,
        _ => RelayTended::NotSureUpdated,
    })
}

async fn delete(
    cloudflare: &Cloudflare,
    account: &CloudflareAccountId,
) -> Result<RelayTended, CloudflareError> {
    match cloudflare.delete_relay(account).await {
        Ok(()) => Ok(RelayTended::Deleted),
        Err(CloudflareError::OutcomeUnknown) => {
            let looked = look_if_deleted(cloudflare, account).await;
            Ok(looked.unwrap_or(RelayTended::NotSureDeleted))
        }
        Err(error) => Err(error),
    }
}

async fn look_if_deleted(
    cloudflare: &Cloudflare,
    account: &CloudflareAccountId,
) -> Result<RelayTended, CloudflareError> {
    let found = cloudflare.relay_service(account).await?;
    Ok(match found {
        Some(_) => RelayTended::NotDeleted,
        None => RelayTended::Deleted,
    })
}
