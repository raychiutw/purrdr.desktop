use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use purrdr_desktop_core::{Desktop, Services};
use tempfile::TempDir;
use tokio::runtime::{Builder, Runtime};

use crate::{FakeHost, MemorySecrets};

pub struct Computer {
    pub host: FakeHost,
    pub secrets: Arc<MemorySecrets>,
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
        Self {
            host: FakeHost::new(),
            secrets: Arc::default(),
            runtime: Builder::new_current_thread()
                .enable_time()
                .start_paused(true)
                .build()
                .expect("測試用 runtime"),
            folder: TempDir::new().expect("暫存資料夾"),
        }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.folder.path().join("purrdr").join("settings.json")
    }

    pub fn services(&self) -> Services {
        Services::new(
            self.runtime.handle().clone(),
            self.host.client(),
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

    pub fn settle(&self) {
        self.wait(Duration::from_millis(1));
    }

    pub fn finish_retries(&self) {
        self.wait(Duration::from_secs(60));
    }
}
