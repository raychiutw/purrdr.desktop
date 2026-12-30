use std::pin::Pin;
use std::time::Duration;

use purrdr_relay_client::{Cloudflare, CloudflareError};
use reqwest::{Client, redirect};
use serde::Deserialize;

const LONGEST_WAIT: Duration = Duration::from_secs(10);
const LONGEST_VERSION: usize = 64;
const LONGEST_ANSWER: u64 = 1 << 10;

pub type RelayVersion = Pin<Box<dyn Future<Output = Option<String>> + Send>>;

pub trait CloudflareDoor: Send + Sync {
    fn with_token(&self, token: &str) -> Result<Cloudflare, CloudflareError>;
    fn relay_version(&self, address: &str) -> RelayVersion;
}

pub(crate) struct PublicCloudflare;

impl CloudflareDoor for PublicCloudflare {
    fn with_token(&self, token: &str) -> Result<Cloudflare, CloudflareError> {
        Cloudflare::new(token)
    }

    fn relay_version(&self, address: &str) -> RelayVersion {
        Box::pin(ask(format!("{address}/version")))
    }
}

#[derive(Deserialize)]
struct Running {
    version: String,
}

async fn ask(page: String) -> Option<String> {
    let client = Client::builder()
        .https_only(true)
        .redirect(redirect::Policy::none())
        .timeout(LONGEST_WAIT)
        .user_agent("Purrdr")
        .build()
        .ok()?;
    let answer = client.get(page).send().await.ok()?;
    let is_short = answer
        .content_length()
        .is_none_or(|length| length <= LONGEST_ANSWER);
    if !answer.status().is_success() || !is_short {
        return None;
    }
    let running: Running = serde_json::from_slice(&answer.bytes().await.ok()?).ok()?;
    let is_version = running.version.len() <= LONGEST_VERSION
        && running.version.bytes().all(|byte| byte.is_ascii_graphic());
    is_version.then_some(running.version)
}
