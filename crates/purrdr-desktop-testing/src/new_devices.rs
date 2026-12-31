use std::mem::take;
use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};
use tokio::sync::Notify;

const FEATURE: &str = "device_approval";
const ANSWER: &str = "device_approval.answer";
const MOST_WRONG_CODES: usize = 5;

#[derive(Default)]
pub struct FakeNewDevices {
    records: Mutex<Records>,
    pushed: Notify,
}

struct Waiting {
    id: &'static str,
    code: &'static str,
    wrong_codes: usize,
    shown: Value,
}

#[derive(Default)]
struct Records {
    is_missing: bool,
    ignores_answers: bool,
    waiting: Vec<Waiting>,
    streams: Vec<Value>,
    pushes: Vec<Value>,
    asked: Vec<(String, bool)>,
    let_in: Vec<&'static str>,
}

impl FakeNewDevices {
    pub fn are_not_supported(&self) {
        self.records().is_missing = true;
    }

    pub fn asks(&self, id: &'static str, name: &str, code: &'static str) {
        self.asks_as(id, name, code, false);
    }

    pub fn asks_to_look(&self, id: &'static str, name: &str, code: &'static str) {
        self.asks_as(id, name, code, true);
    }

    fn asks_as(&self, id: &'static str, name: &str, code: &'static str, is_read_only: bool) {
        let shown = json!({
            "approval_id": id, "device_name": name, "read_only": is_read_only,
            "requested_at": "2026-12-24T10:00:00Z", "expires_at": "2026-12-24T10:10:00Z",
        });
        let mut records = self.records();
        records.push(json!({"type": "device_approval.opened", "approval": shown}));
        records.waiting.push(Waiting {
            id,
            code,
            wrong_codes: 0,
            shown,
        });
        self.pushed.notify_one();
    }

    pub fn ends(&self, id: &str, outcome: &str) {
        self.records().end(id, outcome);
        self.pushed.notify_one();
    }

    pub fn forgets(&self, id: &str) {
        self.records().waiting.retain(|waiting| waiting.id != id);
    }

    pub fn ignores_answers(&self) {
        self.records().ignores_answers = true;
    }

    pub fn answers(&self) {
        self.records().ignores_answers = false;
    }

    pub fn asked(&self) -> Vec<(String, bool)> {
        self.records().asked.clone()
    }

    pub fn let_in(&self) -> Vec<&'static str> {
        self.records().let_in.clone()
    }

    pub(crate) fn feature(&self) -> Option<&'static str> {
        (!self.records().is_missing).then_some(FEATURE)
    }

    pub(crate) fn is_cut_off(&self) {
        let mut records = self.records();
        records.streams.clear();
        records.pushes.clear();
    }

    pub(crate) async fn pushes(&self) -> Vec<Value> {
        self.pushed.notified().await;
        take(&mut self.records().pushes)
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let mut records = self.records();
        let kind = asked["type"].as_str()?;
        let mut answer = match kind {
            "device_approvals.subscribe" => {
                let stream = asked["stream_id"].clone();
                records.streams.push(stream.clone());
                let pending = records.waiting.iter().map(|waiting| waiting.shown.clone());
                json!({"stream_id": stream, "pending": pending.collect::<Vec<_>>()})
            }
            "device_approvals.unsubscribe" => {
                let stream = asked["stream_id"].clone();
                records.streams.retain(|known| *known != stream);
                json!({"stream_id": stream})
            }
            ANSWER if records.ignores_answers => return Some(Vec::new()),
            ANSWER => records.answered(asked)?,
            _ => return None,
        };
        self.pushed.notify_one();
        if answer["type"].is_null() {
            answer["type"] = format!("{kind}.result").into();
        }
        answer["request_id"] = asked["request_id"].clone();
        Some(vec![answer])
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.records.lock().expect("新裝置紀錄")
    }
}

impl Records {
    fn push(&mut self, push: Value) {
        for stream in &self.streams {
            let mut push = push.clone();
            push["stream_id"] = stream.clone();
            self.pushes.push(push);
        }
    }

    fn end(&mut self, id: &str, outcome: &str) {
        self.waiting.retain(|waiting| waiting.id != id);
        self.push(json!({
            "type": "device_approval.closed", "approval_id": id, "outcome": outcome,
        }));
    }

    fn answered(&mut self, asked: &Value) -> Option<Value> {
        let id = asked["approval_id"].as_str()?;
        let allows = asked["approve"].as_bool()?;
        self.asked.push((id.to_owned(), allows));
        let mut waiting = self.waiting.iter_mut();
        let Some(waiting) = waiting.find(|waiting| waiting.id == id) else {
            return Some(refused("device_approval_closed"));
        };
        let (id, code) = (waiting.id, waiting.code);
        if !allows {
            self.end(id, "denied");
            return Some(json!({"approval_id": id, "outcome": "denied"}));
        }
        if asked["verification_code"] != code {
            waiting.wrong_codes += 1;
            if waiting.wrong_codes < MOST_WRONG_CODES {
                return Some(refused("device_approval_code_mismatch"));
            }
            self.end(id, "denied");
            let mut answer = refused("device_approval_closed");
            answer["code_attempts_exceeded"] = true.into();
            return Some(answer);
        }
        self.let_in.push(id);
        self.end(id, "approved");
        Some(json!({"approval_id": id, "outcome": "approved"}))
    }
}

fn refused(code: &str) -> Value {
    json!({"type": "error", "code": code, "message": "?"})
}
