use std::sync::{Mutex, MutexGuard};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use tokio::sync::Notify;

const MOST: usize = 3;

pub struct FakeShells {
    records: Mutex<Records>,
    pushed: Notify,
}

struct Records {
    is_supported: bool,
    open: Vec<Shell>,
    opened: usize,
    typed: String,
    sizes: Vec<(u64, u64)>,
    pushes: Vec<Value>,
    lists: usize,
}

struct Shell {
    id: String,
    opened_at: String,
    is_attached: bool,
    output: Vec<u8>,
    size: (u64, u64),
}

impl Default for FakeShells {
    fn default() -> Self {
        Self {
            records: Mutex::new(Records {
                is_supported: true,
                open: Vec::new(),
                opened: 0,
                typed: String::new(),
                sizes: Vec::new(),
                pushes: Vec::new(),
                lists: 0,
            }),
            pushed: Notify::new(),
        }
    }
}

impl FakeShells {
    pub fn is_too_old(&self) {
        self.records().is_supported = false;
    }

    pub fn has_running(&self, id: &str, opened_at: &str, output: &str) {
        self.records().open.push(Shell {
            id: id.into(),
            opened_at: opened_at.into(),
            is_attached: false,
            output: output.into(),
            size: (80, 24),
        });
    }

    pub fn shows(&self, id: &str, output: &str) {
        let mut records = self.records();
        let shell = records.open.iter_mut().find(|shell| shell.id == id);
        shell
            .expect("有這個 Shell")
            .output
            .extend(output.as_bytes());
        records.pushes.push(json!({
            "type": "shell.output", "shell_id": id, "bytes": STANDARD.encode(output),
        }));
        self.pushed.notify_one();
    }

    pub fn ends(&self, id: &str, reason: &str) {
        let mut records = self.records();
        records.open.retain(|shell| shell.id != id);
        records
            .pushes
            .push(json!({"type": "shell.closed", "shell_id": id, "reason": reason}));
        self.pushed.notify_one();
    }

    pub fn running(&self) -> Vec<String> {
        let records = self.records();
        records.open.iter().map(|shell| shell.id.clone()).collect()
    }

    pub fn attached(&self) -> Vec<String> {
        let records = self.records();
        let attached = records.open.iter().filter(|shell| shell.is_attached);
        attached.map(|shell| shell.id.clone()).collect()
    }

    pub fn typed(&self) -> String {
        self.records().typed.clone()
    }

    pub fn sizes(&self) -> Vec<(u64, u64)> {
        self.records().sizes.clone()
    }

    pub fn times_listed(&self) -> usize {
        self.records().lists
    }

    pub(crate) fn feature(&self) -> Option<&'static str> {
        self.records().is_supported.then_some("login_shell")
    }

    pub(crate) fn is_cut_off(&self) {
        let mut records = self.records();
        records.pushes.clear();
        for shell in &mut records.open {
            shell.is_attached = false;
        }
    }

    pub(crate) async fn pushes(&self) -> Vec<Value> {
        self.pushed.notified().await;
        std::mem::take(&mut self.records().pushes)
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let request = &asked["request_id"];
        let id = asked["shell_id"].as_str().unwrap_or_default();
        let size = || Some((asked["columns"].as_u64()?, asked["rows"].as_u64()?));
        let mut records = self.records();
        let gone = vec![json!({
            "type": "error", "request_id": request, "code": "shell_not_found", "message": "?",
        })];
        match asked["type"].as_str()? {
            "shell.open" if records.open.len() >= MOST => Some(vec![json!({
                "type": "error", "request_id": request, "code": "shell_limit_reached",
                "message": "?",
            })]),
            "shell.open" => {
                records.opened += 1;
                let id = format!("opened-{}", records.opened);
                let size = size()?;
                records.sizes.push(size);
                records.open.push(Shell {
                    id: id.clone(),
                    opened_at: "2026-12-28T06:30:00Z".into(),
                    is_attached: true,
                    output: Vec::new(),
                    size,
                });
                Some(vec![json!({
                    "type": "shell.open.result", "request_id": request, "shell_id": id,
                })])
            }
            "shell.attach" => {
                let Some(shell) = records.open.iter_mut().find(|shell| shell.id == id) else {
                    return Some(gone);
                };
                shell.is_attached = true;
                let (columns, rows) = size().unwrap_or(shell.size);
                let bytes = STANDARD.encode(&shell.output);
                records.sizes.push((columns, rows));
                Some(vec![
                    json!({"type": "shell.attach.result", "request_id": request, "shell_id": id}),
                    json!({
                        "type": "pane.terminal.replay.chunk", "request_id": request, "index": 0,
                        "width": columns, "height": rows, "bytes": bytes,
                    }),
                    json!({
                        "type": "pane.terminal.replay.end", "request_id": request, "chunks": 1,
                        "width": columns, "height": rows, "history_lines": 0,
                        "cursor_row": 0, "cursor_column": 0, "cursor_visible": true,
                        "alt_screen": false, "mouse_mode": "none",
                        "mouse_encoding": "default", "application_cursor": false,
                        "application_keypad": false, "bracketed_paste": false,
                        "focus_reporting": false, "alternate_scroll": false,
                        "kitty_keyboard_flags": 0,
                    }),
                ])
            }
            "shell.detach" => {
                let shell = records.open.iter_mut().find(|shell| shell.id == id);
                if let Some(shell) = shell {
                    shell.is_attached = false;
                }
                Some(vec![])
            }
            "shell.input" => {
                let typed = STANDARD.decode(asked["bytes"].as_str()?).ok()?;
                records.typed.push_str(&String::from_utf8_lossy(&typed));
                Some(vec![])
            }
            "shell.resize" => {
                let size = size()?;
                records.sizes.push(size);
                Some(vec![])
            }
            "shell.close" => {
                let is_there = records.open.iter().any(|shell| shell.id == id);
                if !is_there {
                    return Some(gone);
                }
                records.open.retain(|shell| shell.id != id);
                Some(vec![
                    json!({"type": "shell.close.result", "request_id": request}),
                    json!({"type": "shell.closed", "shell_id": id, "reason": "closed"}),
                ])
            }
            "shell.list" => {
                records.lists += 1;
                let shells = records.open.iter().map(|shell| {
                    json!({
                        "shell_id": shell.id, "opened_at": shell.opened_at,
                        "attached": shell.is_attached,
                        "columns": shell.size.0, "rows": shell.size.1,
                    })
                });
                let shells: Vec<_> = shells.collect();
                Some(vec![json!({
                    "type": "shell.list.result", "request_id": request, "shells": shells,
                })])
            }
            _ => None,
        }
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.records.lock().expect("登入 Shell")
    }
}
