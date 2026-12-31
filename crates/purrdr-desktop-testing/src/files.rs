use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

#[derive(Default)]
pub struct FakeFiles(Mutex<Records>);

#[derive(Default)]
struct Records {
    kept: HashMap<String, Kept>,
    pauses_after: Option<u64>,
    looked: Vec<String>,
    read: Vec<String>,
    savable: HashMap<String, bool>,
    fails_after: HashMap<String, usize>,
}

enum Kept {
    File { content: Vec<u8>, version: u64 },
    Refused(&'static str, Option<u64>),
}

impl FakeFiles {
    pub fn has(&self, path: &str, content: impl Into<Vec<u8>>) {
        let mut records = self.records();
        let version = match records.kept.get(path) {
            Some(Kept::File { version, .. }) => version + 1,
            _ => 1,
        };
        let content = content.into();
        let file = Kept::File { content, version };
        records.kept.insert(path.into(), file);
    }

    pub fn says(&self, path: &str, status: &'static str) {
        let refused = Kept::Refused(status, None);
        self.records().kept.insert(path.into(), refused);
    }

    pub fn is_too_large(&self, path: &str, size: u64) {
        let refused = Kept::Refused("too_large", Some(size));
        self.records().kept.insert(path.into(), refused);
    }

    pub fn can_be_saved(&self, path: &str, can_be: bool) {
        self.records().savable.insert(path.into(), can_be);
    }

    pub fn fails_once_after(&self, path: &str, looks: usize) {
        self.records().fails_after.insert(path.into(), looks);
    }

    pub fn pauses_after(&self, bytes: Option<u64>) {
        self.records().pauses_after = bytes;
    }

    pub fn looked(&self) -> Vec<String> {
        self.records().looked.clone()
    }

    pub fn read(&self) -> Vec<String> {
        self.records().read.clone()
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.0.lock().expect("主機檔案")
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let mut records = self.records();
        let path = asked["path"].as_str().unwrap_or_default().to_owned();
        let mut answer = match asked["type"].as_str()? {
            "file.stat" => {
                records.looked.push(path.clone());
                match records.fails_after.get_mut(&path) {
                    Some(0) => {
                        records.fails_after.remove(&path);
                        json!({"type": "error", "code": "internal", "message": "?"})
                    }
                    Some(left) => {
                        *left -= 1;
                        records.found(&path)
                    }
                    None => records.found(&path),
                }
            }
            "file.read" => {
                let offset = asked["offset"].as_u64()?;
                if records.pauses_after.is_some_and(|after| offset >= after) {
                    return Some(Vec::new());
                }
                if offset == 0 {
                    records.read.push(path.clone());
                }
                records.piece(&path, asked, offset)?
            }
            _ => return None,
        };
        answer["request_id"] = asked["request_id"].clone();
        Some(vec![answer])
    }
}

impl Records {
    fn found(&self, path: &str) -> Value {
        match self.kept.get(path) {
            Some(Kept::File { content, version }) => json!({
                "type": "file.stat.result", "status": "file",
                "size": content.len(), "version": version.to_string(),
            }),
            Some(Kept::Refused(status, size)) => {
                let mut refused = json!({"type": "file.stat.result", "status": status});
                if let Some(size) = size {
                    refused["size"] = (*size).into();
                }
                if let Some(can_be) = self.savable.get(path) {
                    refused["can_download"] = (*can_be).into();
                }
                refused
            }
            None => json!({"type": "file.stat.result", "status": "missing"}),
        }
    }

    fn piece(&self, path: &str, asked: &Value, offset: u64) -> Option<Value> {
        let Some(Kept::File { content, version }) = self.kept.get(path) else {
            return Some(json!({"type": "file.read.result", "status": "missing"}));
        };
        if asked["version"].as_str() != Some(version.to_string().as_str()) {
            return Some(json!({"type": "error", "code": "file_changed", "message": "?"}));
        }
        let from = usize::try_from(offset).ok()?.min(content.len());
        let length = usize::try_from(asked["length"].as_u64()?).ok()?;
        let until = (from + length).min(content.len());
        Some(json!({
            "type": "file.read.result", "status": "file",
            "bytes": STANDARD.encode(&content[from..until]),
        }))
    }
}
