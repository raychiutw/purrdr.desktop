use std::sync::Arc;

use semver::Version;
use serde::Deserialize;

use crate::github::GitHub;

const RELEASES: &str = "/repos/raychiutw/purrdr.desktop/releases";
const RELEASE_PAGES: &str = "https://github.com/raychiutw/purrdr.desktop/releases/tag/";
const ON_A_PAGE: usize = 100;
const LAST_PAGE: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewVersion {
    pub version: String,
    pub page: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VersionCheck {
    #[default]
    NotAsked,
    Checking,
    Found,
    UpToDate,
    Failed(CheckFailure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckFailure {
    Unreachable,
    Busy,
    Unreadable,
}

#[derive(Clone)]
pub(crate) struct Build {
    pub version: Version,
    pub installer: &'static str,
}

impl Build {
    pub fn new(version: &str, installer: &'static str) -> Self {
        Self {
            version: version.parse().expect("版號"),
            installer,
        }
    }

    pub fn current() -> Self {
        Self::new(
            env!("CARGO_PKG_VERSION"),
            match (std::env::consts::OS, std::env::consts::ARCH) {
                ("macos", "aarch64") => "macos-arm64.dmg",
                ("macos", _) => "macos-x64.dmg",
                ("windows", _) => "windows-x64-setup.exe",
                ("linux", "x86_64") => "linux-x64.deb",
                _ => "",
            },
        )
    }
}

pub(crate) struct ToCheck {
    pub github: Arc<dyn GitHub>,
    pub build: Build,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

impl ToCheck {
    pub async fn run(self) -> Result<Option<NewVersion>, CheckFailure> {
        let current = &self.build.version;
        let mut releases = Vec::new();
        for page in 1..=LAST_PAGE {
            let found = self.page(page).await?;
            let is_last = found.len() < ON_A_PAGE;
            releases.extend(found.into_iter().filter_map(Known::of));
            if is_last || releases.iter().any(|known| known.version <= *current) {
                break;
            }
        }
        let mut installed = releases.iter().filter(|known| known.version == *current);
        let takes_tests = !current.pre.is_empty() || installed.any(Known::is_test);
        let newer = releases
            .into_iter()
            .filter(|known| known.version > *current)
            .filter(|known| takes_tests || !known.is_test())
            .filter(|known| known.has_installer(self.build.installer));
        let newest = newer.max_by(|one, other| one.version.cmp(&other.version));
        Ok(newest.map(Known::offered))
    }

    async fn page(&self, number: usize) -> Result<Vec<Release>, CheckFailure> {
        let path = format!("{RELEASES}?per_page={ON_A_PAGE}&page={number}");
        let answer = self.github.get(path).await;
        let answer = answer.map_err(|_| CheckFailure::Unreachable)?;
        match answer.status {
            200 => serde_json::from_str(&answer.body).map_err(|_| CheckFailure::Unreadable),
            403 | 429 => Err(CheckFailure::Busy),
            _ => Err(CheckFailure::Unreadable),
        }
    }
}

struct Known {
    version: Version,
    release: Release,
}

impl Known {
    fn of(release: Release) -> Option<Self> {
        let tag = &release.tag_name;
        let version = tag.strip_prefix('v').unwrap_or(tag).parse().ok()?;
        Some(Self { version, release })
    }

    fn is_test(&self) -> bool {
        self.release.prerelease || !self.version.pre.is_empty()
    }

    fn has_installer(&self, installer: &str) -> bool {
        let wanted = format!("Purrdr-{}-{installer}", self.version);
        self.release.assets.iter().any(|asset| asset.name == wanted)
    }

    fn offered(self) -> NewVersion {
        NewVersion {
            version: self.version.to_string(),
            page: format!("{RELEASE_PAGES}{}", self.release.tag_name),
        }
    }
}
