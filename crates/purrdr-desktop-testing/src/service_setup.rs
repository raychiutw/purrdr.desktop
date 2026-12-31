use std::sync::{Mutex, MutexGuard};

use purrdr_relay_client::Error;
use purrdr_relay_client::test_support::{HostTask, TaskOutput};
use serde_json::json;
use tokio::sync::watch;

use crate::FakeHost;

const NOT_FOUND: i32 = 127;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installing {
    Works,
    Warns(&'static str),
    Says(&'static str),
    Fails(&'static str, &'static str),
    DoesNotStart,
    IsCutOff { and_works: bool },
    LeavesNoWayBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removing {
    Works,
    Warns(&'static str),
    Says(&'static str),
    IsCutOff { and_works: bool },
    LeavesNoWayBack,
}

pub struct ServiceSetup {
    records: Mutex<Records>,
    working: watch::Sender<bool>,
}

struct Records {
    is_installed: bool,
    is_running: bool,
    is_away: bool,
    installing: Installing,
    removing: Removing,
    installed: usize,
    removed: usize,
}

impl Default for ServiceSetup {
    fn default() -> Self {
        Self {
            records: Mutex::new(Records {
                is_installed: true,
                is_running: true,
                is_away: false,
                installing: Installing::Works,
                removing: Removing::Works,
                installed: 0,
                removed: 0,
            }),
            working: watch::Sender::new(false),
        }
    }
}

fn said(code: i32, text: impl Into<String>) -> TaskOutput {
    TaskOutput {
        code,
        text: text.into(),
    }
}

impl ServiceSetup {
    pub fn is_missing(&self) {
        self.set(false);
    }

    pub fn is_there(&self) {
        self.set(true);
    }

    pub fn starts(&self) {
        self.records().is_running = true;
    }

    pub fn is_back(&self) {
        self.records().is_away = false;
    }

    pub fn installing(&self, installing: Installing) {
        self.records().installing = installing;
    }

    pub fn removing(&self, removing: Removing) {
        self.records().removing = removing;
    }

    pub fn takes_long(&self, takes_long: bool) {
        self.working.send_replace(takes_long);
    }

    pub fn times_installed(&self) -> usize {
        self.records().installed
    }

    pub fn times_removed(&self) -> usize {
        self.records().removed
    }

    pub(crate) fn is_installed(&self) -> bool {
        self.records().is_installed
    }

    pub(crate) fn is_running(&self) -> bool {
        self.records().is_running
    }

    fn set(&self, is_there: bool) {
        let mut records = self.records();
        records.is_installed = is_there;
        records.is_running = is_there;
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.records.lock().expect("安裝紀錄")
    }

    async fn is_done(&self) {
        let mut working = self.working.subscribe();
        let _ = working.wait_for(|working| !working).await;
    }

    pub(crate) async fn runs(&self, task: &HostTask, host: &FakeHost) -> Result<TaskOutput, Error> {
        if self.records().is_away {
            return Err(Error::SshUnreachable);
        }
        match task {
            HostTask::Version if self.is_installed() => Ok(said(0, "purrdr-host-service 0.66.0\n")),
            HostTask::Version => Ok(said(NOT_FOUND, "")),
            HostTask::Install(_) => self.installs(host).await,
            HostTask::Uninstall => self.removes(host).await,
        }
    }

    async fn installs(&self, host: &FakeHost) -> Result<TaskOutput, Error> {
        let installing = {
            let mut records = self.records();
            records.installed += 1;
            records.installing
        };
        self.is_done().await;
        let finished = |warnings: &[&str]| {
            let report = json!({"ok": true, "warnings": warnings});
            Ok(said(0, report.to_string()))
        };
        let works = || {
            self.is_there();
            host.starts_over();
        };
        match installing {
            Installing::Works => {
                works();
                finished(&[])
            }
            Installing::Warns(warning) => {
                works();
                finished(&[warning])
            }
            Installing::Says(text) => Ok(said(1, text)),
            Installing::Fails(kind, message) => {
                let error = json!({"kind": kind, "message": message});
                let report = json!({"ok": false, "error": error});
                Ok(said(1, report.to_string()))
            }
            Installing::DoesNotStart => {
                works();
                self.records().is_running = false;
                finished(&[])
            }
            Installing::IsCutOff { and_works } => {
                if and_works {
                    works();
                }
                Err(Error::SshUnreachable)
            }
            Installing::LeavesNoWayBack => {
                self.records().is_away = true;
                Err(Error::SshUnreachable)
            }
        }
    }

    async fn removes(&self, host: &FakeHost) -> Result<TaskOutput, Error> {
        let removing = {
            let mut records = self.records();
            records.removed += 1;
            records.removing
        };
        self.is_done().await;
        let works = || {
            self.is_missing();
            host.goes_offline();
        };
        match removing {
            Removing::Works => {
                works();
                Ok(said(0, ""))
            }
            Removing::Warns(warning) => {
                works();
                Ok(said(0, format!("warning: {warning}\n")))
            }
            Removing::Says(text) => Ok(said(1, text)),
            Removing::IsCutOff { and_works } => {
                if and_works {
                    works();
                }
                Err(Error::SshUnreachable)
            }
            Removing::LeavesNoWayBack => {
                self.records().is_away = true;
                host.goes_offline();
                Err(Error::SshUnreachable)
            }
        }
    }
}
