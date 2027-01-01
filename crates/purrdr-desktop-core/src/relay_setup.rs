use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use purrdr_relay_client::{
    Cloudflare, CloudflareAccount, CloudflareAccountId, CloudflareError, RelayDeploy,
    RelayDeployStep, RelayDeployed, RelayServiceChange,
};
use serde::{Deserialize, Serialize};

use crate::Typed;
use crate::cloudflare::CloudflareDoor;
use crate::services::{Event, Reporter};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayAccount {
    pub id: String,
    pub name: String,
}

impl fmt::Debug for RelayAccount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RelayAccount(..)")
    }
}

impl From<CloudflareAccount> for RelayAccount {
    fn from(account: CloudflareAccount) -> Self {
        Self {
            id: account.id.as_str().to_owned(),
            name: account.name,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelayStep {
    CheckToken,
    FindAccount,
    PrepareAddress,
    SetUp,
    TurnOn,
}

impl From<RelayDeployStep> for RelayStep {
    fn from(step: RelayDeployStep) -> Self {
        match step {
            RelayDeployStep::CheckingToken => Self::CheckToken,
            RelayDeployStep::FindingAccount => Self::FindAccount,
            RelayDeployStep::PreparingAddress => Self::PrepareAddress,
            RelayDeployStep::Uploading => Self::SetUp,
            _ => Self::TurnOn,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayTrouble {
    TokenRejected,
    TokenInactive,
    NoPermission,
    NoAccount,
    OtherRelay,
    Unreachable,
    Unsettled,
    Refused,
    TokenNotSaved,
}

impl RelayTrouble {
    pub fn needs_another_token(self) -> bool {
        matches!(
            self,
            Self::TokenRejected
                | Self::TokenInactive
                | Self::NoPermission
                | Self::NoAccount
                | Self::OtherRelay
        )
    }
}

impl From<CloudflareError> for RelayTrouble {
    fn from(error: CloudflareError) -> Self {
        match error {
            CloudflareError::TokenRejected => Self::TokenRejected,
            CloudflareError::TokenInactive => Self::TokenInactive,
            CloudflareError::PermissionMissing(_) => Self::NoPermission,
            CloudflareError::NoAccount => Self::NoAccount,
            CloudflareError::Unreachable => Self::Unreachable,
            CloudflareError::OutcomeUnknown | CloudflareError::VersionUnknown => Self::Unsettled,
            _ => Self::Refused,
        }
    }
}

#[derive(Clone)]
pub(crate) struct ReadyRelay {
    pub address: String,
    pub version: Option<String>,
    pub account: RelayAccount,
    pub expires_at: Option<Timestamp>,
    pub was_there: bool,
}

pub(crate) enum SetupNews {
    Step(RelayStep),
    LooksAgain,
    ChooseAccount(Vec<RelayAccount>),
    Ready(ReadyRelay),
    Failed(RelayTrouble),
}

pub(crate) enum ForRelay {
    New {
        account: Option<RelayAccount>,
        known_version: Option<String>,
    },
    At(String),
}

pub(crate) struct ToSetUp {
    pub number: u64,
    pub token: Typed,
    pub relay: ForRelay,
}

impl ToSetUp {
    pub async fn run(self, door: Arc<dyn CloudflareDoor>, reporter: Reporter) {
        let number = self.number;
        let report = |news| reporter.report(Event::RelaySetup(number, news));
        let finished = match door.with_token(self.token.text()) {
            Ok(cloudflare) => self.go(&cloudflare, &report).await,
            Err(error) => Err(error.into()),
        };
        report(finished.unwrap_or_else(SetupNews::Failed));
    }

    async fn go(
        &self,
        cloudflare: &Cloudflare,
        report: &impl Fn(SetupNews),
    ) -> Result<SetupNews, RelayTrouble> {
        match &self.relay {
            ForRelay::New {
                account,
                known_version,
            } => {
                let how = RelayDeploy {
                    account: account
                        .as_ref()
                        .and_then(|account| CloudflareAccountId::parse(&account.id)),
                    known_version: known_version.clone(),
                    is_automatic: false,
                };
                let step = |step: RelayDeployStep| report(SetupNews::Step(step.into()));
                if let Some(older) = older_one(account.as_ref(), cloudflare, &step).await? {
                    return Ok(SetupNews::Ready(older));
                }
                let deployed = match cloudflare.deploy_relay(&how, step).await {
                    Err(CloudflareError::OutcomeUnknown) => {
                        report(SetupNews::LooksAgain);
                        cloudflare.deploy_relay(&how, step).await
                    }
                    deployed => deployed,
                };
                deployed_as(deployed?, account.as_ref(), cloudflare).await
            }
            ForRelay::At(address) => sees(address, cloudflare).await.map(SetupNews::Ready),
        }
    }
}

async fn older_one(
    account: Option<&RelayAccount>,
    cloudflare: &Cloudflare,
    step: &impl Fn(RelayDeployStep),
) -> Result<Option<ReadyRelay>, RelayTrouble> {
    step(RelayDeployStep::CheckingToken);
    let token = cloudflare.check_token().await?;
    step(RelayDeployStep::FindingAccount);
    let mut accounts = cloudflare.accounts().await?;
    let account = match account {
        Some(account) => account.clone(),
        None if accounts.len() == 1 => accounts.remove(0).into(),
        None => return Ok(None),
    };
    let Some(id) = CloudflareAccountId::parse(&account.id) else {
        return Ok(None);
    };
    let mut found = cloudflare.relay_service(&id).await?;
    if found.as_ref().is_some_and(|found| found.version.is_none()) {
        found = cloudflare.relay_service(&id).await?;
    }
    let Some(found) = found.filter(|found| found.has_update == Some(true)) else {
        return Ok(None);
    };
    Ok(found.address.map(|address| ReadyRelay {
        address,
        version: found.version,
        account,
        expires_at: moment(token.expires_at.as_deref()),
        was_there: true,
    }))
}

async fn deployed_as(
    deployed: RelayDeployed,
    account: Option<&RelayAccount>,
    cloudflare: &Cloudflare,
) -> Result<SetupNews, RelayTrouble> {
    let done = match deployed {
        RelayDeployed::Done(done) => done,
        RelayDeployed::ChooseAccount(accounts) => {
            let accounts = accounts.into_iter().map(RelayAccount::from);
            return Ok(SetupNews::ChooseAccount(accounts.collect()));
        }
        _ => return Err(RelayTrouble::Refused),
    };
    let account = match account {
        Some(account) => account.clone(),
        None => {
            let listed = cloudflare.accounts().await.unwrap_or_default();
            let named = listed.into_iter().find(|listed| listed.id == done.account);
            named.map_or_else(
                || RelayAccount {
                    id: done.account.as_str().to_owned(),
                    name: String::new(),
                },
                RelayAccount::from,
            )
        }
    };
    Ok(SetupNews::Ready(ReadyRelay {
        address: done.address,
        version: Some(done.version),
        account,
        expires_at: moment(done.token_expires_at.as_deref()),
        was_there: done.change != RelayServiceChange::Deployed,
    }))
}

async fn sees(address: &str, cloudflare: &Cloudflare) -> Result<ReadyRelay, RelayTrouble> {
    let token = cloudflare.check_token().await?;
    let mut trouble = RelayTrouble::OtherRelay;
    for account in cloudflare.accounts().await? {
        match cloudflare.relay_service(&account.id).await {
            Ok(Some(found)) if found.address.as_deref() == Some(address) => {
                return Ok(ReadyRelay {
                    address: address.to_owned(),
                    version: found.version,
                    account: account.into(),
                    expires_at: moment(token.expires_at.as_deref()),
                    was_there: true,
                });
            }
            Ok(_) => {}
            Err(error) => trouble = error.into(),
        }
    }
    Err(trouble)
}

pub(crate) fn moment(told: Option<&str>) -> Option<Timestamp> {
    told?.parse().ok()
}
