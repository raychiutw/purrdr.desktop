use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, SystemTime};

use purrdr_desktop_core::{Desktop, Services};
use tempfile::TempDir;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc::unbounded_channel;
use tokio::sync::oneshot;
use tokio::time::Instant;

use crate::{FakeCloudflare, FakeGitHub, FakeHost, HostHere, HostsOverSsh, MemorySecrets, Relay};

const LONGEST_WAIT: Duration = Duration::from_secs(60);

pub struct Computer {
    pub host: FakeHost,
    pub secrets: Arc<MemorySecrets>,
    pub github: FakeGitHub,
    pub cloudflare: FakeCloudflare,
    pub version: &'static str,
    pub installer: &'static str,
    pub opens_at: Option<SystemTime>,
    relay: Relay,
    runtime: Runtime,
    folder: TempDir,
    asleep: Arc<AtomicU64>,
}

#[derive(Clone, Copy, Debug)]
pub enum Timers {
    Stop,
    GoOn,
}

impl Default for Computer {
    fn default() -> Self {
        Self::new()
    }
}

impl Computer {
    pub fn new() -> Self {
        let relay = Relay::default();
        Self {
            host: relay.add_host(),
            secrets: Arc::default(),
            github: FakeGitHub::default(),
            cloudflare: FakeCloudflare::default(),
            version: "0.1.0",
            installer: "macos-arm64.dmg",
            opens_at: None,
            relay,
            runtime: Builder::new_current_thread()
                .enable_time()
                .start_paused(true)
                .build()
                .expect("測試用 runtime"),
            folder: TempDir::new().expect("暫存資料夾"),
            asleep: Arc::default(),
        }
    }

    pub fn another_host(&self) -> FakeHost {
        self.relay.add_host()
    }

    pub fn asked(&self) -> BTreeMap<String, usize> {
        self.relay.asked()
    }

    pub fn here(&self) -> &HostHere {
        self.relay.here()
    }

    pub fn ssh(&self) -> &HostsOverSsh {
        self.relay.ssh()
    }

    pub fn settings_file(&self) -> PathBuf {
        self.folder.path().join("purrdr").join("settings.json")
    }

    pub fn local_folder(&self) -> PathBuf {
        self.folder.path().join("purrdr-local")
    }

    pub fn sleeps(&self, time: Duration, timers: Timers) {
        match timers {
            Timers::Stop => {
                self.asleep.fetch_add(time.as_secs(), Ordering::SeqCst);
            }
            Timers::GoOn => self
                .runtime
                .block_on(async { tokio::time::advance(time).await }),
        }
        self.settle();
    }

    fn clock(&self) -> impl Fn() -> SystemTime + Send + Sync + 'static {
        let asleep = self.asleep.clone();
        let runtime = self.runtime.handle().clone();
        let opened = (
            self.opens_at.unwrap_or_else(SystemTime::now),
            self.runtime.block_on(async { Instant::now() }),
        );
        move || {
            let _entered = runtime.enter();
            let asleep = Duration::from_secs(asleep.load(Ordering::SeqCst));
            opened.0 + opened.1.elapsed() + asleep
        }
    }

    pub fn services(&self) -> Services {
        let (ask, asked) = unbounded_channel();
        self.ssh().tells_of_sign_ins(ask);
        Services::new(
            self.runtime.handle().clone(),
            self.relay.client(),
            self.secrets.clone(),
            Arc::new(self.github.clone()),
            "Test Laptop",
        )
        .with_host_keys(Arc::new(self.ssh().clone()))
        .with_cloudflare(Arc::new(self.cloudflare.clone()))
        .with_build(self.version, self.installer)
        .with_clock(self.clock())
        .with_temporary_folder(self.folder.path().to_owned())
        .with_local_folder(Some(self.local_folder()))
        .with_sign_ins(asked)
    }

    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    pub fn open(&self, system_language: &str) -> Desktop {
        Desktop::open(
            Some(self.settings_file()),
            vec![system_language.into()],
            self.services(),
        )
    }

    pub fn wait(&self, time: Duration) {
        self.within_reason(async { tokio::time::sleep(time).await });
    }

    pub fn finishes(&self, work: impl Future<Output = ()>, limit: Duration) -> bool {
        self.within_reason(async { tokio::time::timeout(limit, work).await.is_ok() })
    }

    fn within_reason<T>(&self, work: impl Future<Output = T>) -> T {
        let before = self.relay.asked();
        let (_done, finished) = mpsc::channel::<()>();
        let (tell, too_long) = oneshot::channel();
        thread::spawn(move || {
            if finished.recv_timeout(LONGEST_WAIT) == Err(mpsc::RecvTimeoutError::Timeout) {
                let _ = tell.send(());
            }
        });
        let result = self.runtime.block_on(async {
            tokio::select! {
                result = work => Some(result),
                Ok(()) = too_long => None,
            }
        });
        result.unwrap_or_else(|| {
            let mut asked = self.relay.asked();
            asked.retain(|kind, times| {
                *times -= before.get(kind).copied().unwrap_or_default();
                *times > 0
            });
            panic!("等了 {LONGEST_WAIT:?} 還沒結束,主機這段時間一直收到:{asked:?}")
        })
    }

    pub fn settle(&self) {
        self.wait(Duration::from_millis(1));
    }

    pub fn finish_retries(&self) {
        self.wait(Duration::from_secs(60));
    }
}
