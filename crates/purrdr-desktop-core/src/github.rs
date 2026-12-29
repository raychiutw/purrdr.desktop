use std::pin::Pin;

use reqwest::header::{ACCEPT, HeaderMap, HeaderValue};
use reqwest::{Client, redirect};

const API: &str = "https://api.github.com";
const ACCEPTED: HeaderValue = HeaderValue::from_static("application/vnd.github+json");
const API_VERSION: HeaderValue = HeaderValue::from_static("2022-11-28");
const LONGEST_ANSWER: usize = 16 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubAnswer {
    pub status: u16,
    pub body: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GitHubUnreachable;

impl From<reqwest::Error> for GitHubUnreachable {
    fn from(_: reqwest::Error) -> Self {
        Self
    }
}

type Answering = Pin<Box<dyn Future<Output = Result<GitHubAnswer, GitHubUnreachable>> + Send>>;

pub trait GitHub: Send + Sync {
    fn get(&self, path: String) -> Answering;
}

pub(crate) struct PublicGitHub;

impl GitHub for PublicGitHub {
    fn get(&self, path: String) -> Answering {
        Box::pin(ask(path))
    }
}

async fn ask(path: String) -> Result<GitHubAnswer, GitHubUnreachable> {
    let headers = HeaderMap::from_iter([
        (ACCEPT, ACCEPTED),
        (
            "x-github-api-version"
                .parse()
                .map_err(|_| GitHubUnreachable)?,
            API_VERSION,
        ),
    ]);
    let client = Client::builder()
        .https_only(true)
        .redirect(redirect::Policy::none())
        .user_agent("Purrdr")
        .default_headers(headers)
        .build()?;
    let mut answer = client.get(format!("{API}{path}")).send().await?;
    let status = answer.status().as_u16();
    let mut body = Vec::new();
    while let Some(part) = answer.chunk().await? {
        body.extend_from_slice(&part);
        if body.len() > LONGEST_ANSWER {
            return Err(GitHubUnreachable);
        }
    }
    Ok(GitHubAnswer {
        status,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}
