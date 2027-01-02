use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};

use purrdr_desktop_core::{GitHub, GitHubAnswer, GitHubUnreachable};
use serde_json::{Value, json};

const RELEASES_ON_A_PAGE: usize = 100;

const INSTALLERS: [&str; 4] = [
    "linux-x64.deb",
    "macos-arm64.dmg",
    "macos-x64.dmg",
    "windows-x64-setup.exe",
];

#[derive(Clone, Debug)]
pub struct FakeRelease {
    tag: String,
    is_test: bool,
    installers: Vec<String>,
}

impl FakeRelease {
    pub fn new(version: &str) -> Self {
        Self {
            tag: format!("v{version}"),
            is_test: false,
            installers: INSTALLERS
                .map(|name| format!("Purrdr-{version}-{name}"))
                .into(),
        }
    }

    pub fn tagged(tag: &str) -> Self {
        Self {
            tag: tag.into(),
            ..Self::new("9.9.9")
        }
    }

    pub fn for_testing(self) -> Self {
        Self {
            is_test: true,
            ..self
        }
    }

    pub fn only_for(mut self, installer: &str) -> Self {
        self.installers.retain(|name| name.ends_with(installer));
        self
    }

    pub fn with_files(self, names: &[&str]) -> Self {
        Self {
            installers: names.iter().map(|name| (*name).to_owned()).collect(),
            ..self
        }
    }

    /// GitHub 回答的樣子。
    pub fn told(&self) -> Value {
        let assets = self.installers.iter();
        let assets: Vec<_> = assets
            .map(|name| {
                json!({
                    "name": name,
                    "browser_download_url": "https://elsewhere.example/installer",
                })
            })
            .collect();
        json!({
            "tag_name": self.tag,
            "html_url": "https://elsewhere.example/releases",
            "prerelease": self.is_test,
            "assets": assets,
        })
    }
}

#[derive(Default)]
struct Site {
    releases: Vec<FakeRelease>,
    answer: Option<(u16, String)>,
    is_offline: bool,
    is_silent: bool,
    asked: Vec<String>,
}

#[derive(Clone, Default)]
pub struct FakeGitHub(Arc<Mutex<Site>>);

impl FakeGitHub {
    pub fn publishes(&self, newest_first: impl IntoIterator<Item = FakeRelease>) {
        self.site().releases = newest_first.into_iter().collect();
    }

    pub fn is_offline(&self, is_offline: bool) {
        self.site().is_offline = is_offline;
    }

    pub fn is_silent(&self, is_silent: bool) {
        self.site().is_silent = is_silent;
    }

    pub fn answers(&self, status: u16, body: &str) {
        self.site().answer = Some((status, body.into()));
    }

    pub fn asked(&self) -> Vec<String> {
        self.site().asked.clone()
    }

    fn site(&self) -> MutexGuard<'_, Site> {
        self.0.lock().expect("GitHub")
    }

    fn answer(&self, path: &str) -> Result<GitHubAnswer, GitHubUnreachable> {
        let site = self.site();
        if site.is_offline {
            return Err(GitHubUnreachable);
        }
        if let Some((status, body)) = site.answer.clone() {
            return Ok(GitHubAnswer { status, body });
        }
        let (_, page) = path.rsplit_once("page=").expect("頁數");
        let page: usize = page.parse().expect("頁數");
        let releases = site.releases.iter().map(FakeRelease::told);
        let skipped = (page - 1) * RELEASES_ON_A_PAGE;
        let shown: Vec<_> = releases.skip(skipped).take(RELEASES_ON_A_PAGE).collect();
        Ok(GitHubAnswer {
            status: 200,
            body: Value::from(shown).to_string(),
        })
    }
}

impl GitHub for FakeGitHub {
    fn get(
        &self,
        path: String,
    ) -> Pin<Box<dyn Future<Output = Result<GitHubAnswer, GitHubUnreachable>> + Send>> {
        self.site().asked.push(path.clone());
        let github = self.clone();
        Box::pin(async move {
            if github.site().is_silent {
                std::future::pending::<()>().await;
            }
            github.answer(&path)
        })
    }
}
