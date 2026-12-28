use purrdr_relay_client::{Credentials, Error, SshDestination, SshHostKey, SshJoin};
use tokio::sync::oneshot;

use crate::adding::{Progress, Teller};
use crate::cause::Cause;
use crate::services::Reach;

const PROGRAM: &str = "ssh";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SshTrouble {
    NotInstalled,
    Unreachable,
    PasswordRequired,
    KeyRefused,
    HostKeyUnknown,
    HostKeyChanged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresentedHostKey {
    pub destination: String,
    pub algorithm: String,
    pub fingerprint: String,
}

impl From<&SshHostKey> for PresentedHostKey {
    fn from(key: &SshHostKey) -> Self {
        Self {
            destination: key.destination().to_string(),
            algorithm: key.algorithm().to_owned(),
            fingerprint: key.fingerprint().to_owned(),
        }
    }
}

pub(crate) fn destination_in(typed: &str) -> Option<SshDestination> {
    let typed = typed.trim();
    let after_the_program = typed
        .strip_prefix(PROGRAM)
        .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace));
    SshDestination::parse(after_the_program.unwrap_or(typed)).ok()
}

impl Reach {
    pub(crate) async fn join_over_ssh(
        &self,
        destination: &SshDestination,
        cancelled: &mut oneshot::Receiver<()>,
        teller: &Teller,
    ) -> Option<Credentials> {
        let joined = tokio::select! {
            biased;
            _ = cancelled => return None,
            joined = self.sign_in_over_ssh(destination, teller) => joined,
        };
        joined.unwrap_or_else(|error| {
            teller.tell(Progress::Failed(Cause::from(error).into()));
            None
        })
    }

    async fn sign_in_over_ssh(
        &self,
        destination: &SshDestination,
        teller: &Teller,
    ) -> Result<Option<Credentials>, Error> {
        loop {
            let key = match self.client.join_ssh(destination, &self.device_name).await? {
                SshJoin::Joined(credentials) => return Ok(Some(credentials)),
                SshJoin::ConfirmHostKey(key) => key,
            };
            let (answer, agreed) = oneshot::channel();
            teller.tell(Progress::ConfirmHostKey((&key).into(), answer));
            if agreed.await.is_err() {
                return Ok(None);
            }
            self.client.trust_ssh_host_key(&key).await?;
        }
    }
}
