use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

#[derive(Default)]
pub struct FakeChanges(Mutex<Records>);

#[derive(Default)]
struct Records {
    branch: Option<String>,
    files: Vec<FakeFile>,
    is_incomplete: bool,
    fails_alone: bool,
    times_read: usize,
}

#[derive(Clone)]
pub struct FakeFile {
    path: String,
    change: &'static str,
    renamed_from: Option<String>,
    diff: Result<String, &'static str>,
    only_alone: bool,
    measured: Value,
}

impl FakeFile {
    pub fn new(change: &'static str, path: &str, diff: &str) -> Self {
        Self {
            path: path.into(),
            change,
            renamed_from: None,
            diff: Ok(diff.into()),
            only_alone: false,
            measured: json!({}),
        }
    }

    pub fn omitted(change: &'static str, path: &str, why: &'static str) -> Self {
        Self {
            diff: Err(why),
            ..Self::new(change, path, "")
        }
    }

    pub fn too_large(path: &str, lines: Option<(u64, u64)>, size: Option<u64>) -> Self {
        let mut measured = json!({});
        match lines {
            Some((added, removed)) => {
                measured["added_lines"] = added.into();
                measured["removed_lines"] = removed.into();
            }
            None => measured["lines_unknown"] = true.into(),
        }
        if let Some(size) = size {
            measured["size"] = size.into();
        }
        Self {
            measured,
            ..Self::omitted("modified", path, "too_large")
        }
    }

    pub fn renamed(from: &str, to: &str) -> Self {
        Self {
            renamed_from: Some(from.into()),
            ..Self::new("added", to, "")
        }
    }

    pub fn too_large_with_the_others(mut self) -> Self {
        self.only_alone = true;
        self
    }

    fn listed(&self) -> Value {
        let mut listed = self.measured.clone();
        listed["path"] = self.path.as_str().into();
        listed["change"] = self.change.into();
        if let Some(from) = &self.renamed_from {
            listed["renamed_from"] = from.as_str().into();
        }
        listed
    }

    fn with_diff(&self, is_alone: bool) -> Value {
        let mut listed = self.listed();
        match &self.diff {
            _ if self.only_alone && !is_alone => listed["omitted"] = "too_large".into(),
            Ok(diff) => listed["diff"] = diff.as_str().into(),
            Err(why) => listed["omitted"] = (*why).into(),
        }
        listed
    }
}

impl FakeChanges {
    pub fn are(&self, branch: &str, files: impl IntoIterator<Item = FakeFile>) {
        let mut records = self.records();
        records.branch = Some(branch.into());
        records.files = files.into_iter().collect();
    }

    pub fn are_too_many_to_list(&self) {
        self.records().is_incomplete = true;
    }

    pub fn cannot_be_read_alone(&self) {
        self.records().fails_alone = true;
    }

    pub fn times_read(&self) -> usize {
        self.records().times_read
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let mut records = self.records();
        if asked["type"] == "git.diff" && asked["path"].is_null() {
            records.times_read += 1;
        }
        if records.fails_alone && asked["type"] == "git.diff" && !asked["path"].is_null() {
            let code = json!({"type": "error", "code": "internal_error", "message": "?",
                "request_id": asked["request_id"]});
            return Some(vec![code]);
        }
        let mut answer = match asked["type"].as_str()? {
            "git.status" if records.branch.is_some() => json!({
                "type": "git.status.result", "branch": records.branch,
                "files": records.files.iter().map(FakeFile::listed).collect::<Vec<_>>(),
            }),
            "git.diff" => {
                let alone = asked["path"].as_str();
                let files = records.files.iter();
                let files = files.filter(|file| alone.is_none_or(|path| path == file.path));
                let files: Vec<_> = files.map(|file| file.with_diff(alone.is_some())).collect();
                let is_truncated =
                    alone.is_none() && records.files.iter().any(|file| file.only_alone);
                json!({"type": "git.diff.result", "files": files, "truncated": is_truncated})
            }
            _ => return None,
        };
        if records.is_incomplete {
            answer["incomplete"] = true.into();
        }
        answer["request_id"] = asked["request_id"].clone();
        Some(vec![answer])
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.0.lock().expect("變更")
    }
}
