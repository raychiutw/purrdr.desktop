use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use crate::host::conversation;

#[derive(Default)]
pub struct FakeNotes(Mutex<Records>);

#[derive(Default)]
struct Records {
    notes: Vec<(String, Value)>,
    version: u64,
    handled: Vec<&'static str>,
    refusal: Option<&'static str>,
    times_undone: usize,
    cannot_handle_all: bool,
}

impl FakeNotes {
    pub fn says(&self, tab: &str, line: &str, explanation: Option<&str>) {
        let mut view = json!({"kind": "offer", "line": line, "shownAt": 1});
        if let Some(explanation) = explanation {
            view["explanation"] = explanation.into();
        }
        self.keeps(tab, Some(view));
    }

    pub fn says_nothing(&self, tab: &str) {
        self.keeps(tab, None);
    }

    pub fn refuses(&self, code: Option<&'static str>) {
        self.records().refusal = code;
    }

    pub fn can_only_mark_as_known(&self) {
        self.records().cannot_handle_all = true;
    }

    pub fn handled(&self) -> Vec<&'static str> {
        self.records().handled.clone()
    }

    pub fn times_undone(&self) -> usize {
        self.records().times_undone
    }

    pub(crate) fn feature(&self) -> Option<&'static str> {
        (!self.records().cannot_handle_all).then_some("you_should_know_actions")
    }

    fn keeps(&self, tab: &str, view: Option<Value>) {
        let mut records = self.records();
        let session = conversation(tab);
        records.notes.retain(|(kept, _)| *kept != session);
        records.notes.extend(view.map(|view| (session, view)));
        records.version += 1;
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let kind = asked["type"].as_str()?.strip_prefix("you_should_know.")?;
        let mut records = self.records();
        let mut answer = match kind {
            "read" if records.version == 0 => json!({"found": false}),
            "read" => {
                let notes = records.notes.iter();
                let sessions: Vec<_> = notes
                    .map(|(session, view)| json!({"id": session, "tag": "Heads up", "view": view}))
                    .collect();
                json!({
                    "found": true, "version": records.version.to_string(),
                    "store": json!({"sessions": sessions}).to_string(),
                })
            }
            _ if let Some(code) = records.refusal => {
                return Some(vec![json!({
                    "type": "error", "request_id": asked["request_id"], "code": code, "message": "?",
                })]);
            }
            "restore" => {
                records.times_undone += 1;
                json!({"restored": true})
            }
            act => {
                let mut notes = records.notes.iter_mut();
                let note = notes.find(|(session, view)| {
                    asked["session_id"] == **session && asked["line"] == view["line"]
                });
                let version = asked["expected_version"].as_str()?;
                assert!(note.is_some(), "主機上有這則註記");
                assert_eq!(version, records.version.to_string());
                let session = asked["session_id"].as_str()?;
                let done = match act {
                    "learn_more" => {
                        for (_, view) in records.notes.iter_mut().filter(|(id, _)| id == session) {
                            view["kind"] = "explained".into();
                            view["text"] = view["explanation"].take();
                        }
                        "learn_more"
                    }
                    "knew_it" => {
                        records.notes.retain(|(id, _)| id != session);
                        "knew_it"
                    }
                    "dismiss" => {
                        records.notes.retain(|(id, _)| id != session);
                        "dismiss"
                    }
                    _ => return None,
                };
                records.handled.push(done);
                records.version += 1;
                json!({"version": records.version.to_string()})
            }
        };
        answer["type"] = format!("you_should_know.{kind}.result").into();
        answer["request_id"] = asked["request_id"].clone();
        Some(vec![answer])
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.0.lock().expect("註記")
    }
}
