use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use purrdr_desktop_core::{Desktop, Services};
use tempfile::TempDir;
use tokio::runtime::{Builder, Runtime};

use crate::{FakeHost, HostHere, HostsOverSsh, MemorySecrets, Relay};

pub struct Computer {
    pub host: FakeHost,
    pub secrets: Arc<MemorySecrets>,
    relay: Relay,
    runtime: Runtime,
    folder: TempDir,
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
            relay,
            runtime: Builder::new_current_thread()
                .enable_time()
                .start_paused(true)
                .build()
                .expect("測試用 runtime"),
            folder: TempDir::new().expect("暫存資料夾"),
        }
    }

    pub fn another_host(&self) -> FakeHost {
        self.relay.add_host()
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

    pub fn services(&self) -> Services {
        Services::new(
            self.runtime.handle().clone(),
            self.relay.client(),
            self.secrets.clone(),
            "Test Laptop",
        )
    }

    pub fn open(&self, system_language: &str) -> Desktop {
        Desktop::open(
            Some(self.settings_file()),
            vec![system_language.into()],
            self.services(),
        )
    }

    pub fn wait(&self, time: Duration) {
        self.runtime
            .block_on(async { tokio::time::sleep(time).await });
    }

    pub fn finishes(&self, work: impl Future<Output = ()>, limit: Duration) -> bool {
        self.runtime
            .block_on(async { tokio::time::timeout(limit, work).await.is_ok() })
    }

    pub fn settle(&self) {
        self.wait(Duration::from_millis(1));
    }

    pub fn finish_retries(&self) {
        self.wait(Duration::from_secs(60));
    }
}
