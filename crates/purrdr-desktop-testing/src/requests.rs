use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};
use tokio::sync::Notify;

pub const REQUEST_FEATURES: [&str; 5] = [
    "agent_requests",
    "agent_questions",
    "deny_reason",
    "screen_requests",
    "approval_completeness",
];

pub struct FakeRequests {
    records: Mutex<Records>,
    pushed: Notify,
}

struct Records {
    features: Vec<&'static str>,
    pending: Vec<Value>,
    streams: Vec<Value>,
    pushes: Vec<Value>,
    answers: Vec<Value>,
    replies: VecDeque<FakeReply>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FakeReply {
    Outcome(&'static str),
    TextNotDelivered,
    Refused(&'static str),
    Silence,
}

impl Default for FakeRequests {
    fn default() -> Self {
        Self {
            records: Mutex::new(Records {
                features: REQUEST_FEATURES.to_vec(),
                pending: Vec::new(),
                streams: Vec::new(),
                pushes: Vec::new(),
                answers: Vec::new(),
                replies: VecDeque::new(),
            }),
            pushed: Notify::new(),
        }
    }
}

impl FakeRequests {
    pub fn can_only(&self, features: &[&'static str]) {
        self.records().features = features.to_vec();
    }

    pub fn opens(&self, request: Value) {
        let mut records = self.records();
        let id = &request["agent_request_id"];
        let known = records.pending.iter_mut();
        let mut known = known.filter(|known| known["agent_request_id"] == *id);
        match known.next() {
            Some(known) => *known = request.clone(),
            None => records.pending.push(request.clone()),
        }
        records.push(json!({"type": "agent_request.opened", "agent_request": request}));
        self.pushed.notify_one();
    }

    pub fn closes(&self, id: &str, outcome: &str) {
        self.records().close(id, outcome);
        self.pushed.notify_one();
    }

    pub fn forgets(&self, id: &str) {
        let mut records = self.records();
        records
            .pending
            .retain(|known| known["agent_request_id"] != id);
    }

    pub fn replies(&self, reply: FakeReply) {
        self.records().replies.push_back(reply);
    }

    pub fn answers(&self) -> Vec<Value> {
        self.records().answers.clone()
    }

    pub(crate) fn features(&self) -> Vec<&'static str> {
        self.records().features.clone()
    }

    pub(crate) fn is_cut_off(&self) {
        let mut records = self.records();
        records.streams.clear();
        records.pushes.clear();
    }

    pub(crate) async fn pushes(&self) -> Vec<Value> {
        self.pushed.notified().await;
        std::mem::take(&mut self.records().pushes)
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let mut records = self.records();
        let request = asked["request_id"].clone();
        match asked["type"].as_str()? {
            "agent_requests.subscribe" => {
                let stream = asked["stream_id"].clone();
                records.streams.push(stream.clone());
                Some(vec![json!({
                    "type": "agent_requests.subscribe.result", "request_id": request,
                    "stream_id": stream, "pending": records.pending,
                })])
            }
            "agent_requests.unsubscribe" => {
                let stream = asked["stream_id"].clone();
                records.streams.retain(|known| *known != stream);
                Some(vec![json!({
                    "type": "agent_requests.unsubscribe.result", "request_id": request,
                    "stream_id": stream,
                })])
            }
            "permission.answer" => Some(records.answered(asked, "permission.answer.result", None)),
            "question.answer" => {
                Some(records.answered(asked, "question.answer.result", Some("adopted")))
            }
            _ => None,
        }
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.records.lock().expect("請求紀錄")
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

    fn close(&mut self, id: &str, outcome: &str) {
        self.pending.retain(|known| known["agent_request_id"] != id);
        self.push(json!({
            "type": "agent_request.closed", "agent_request_id": id, "outcome": outcome,
        }));
    }

    fn answered(&mut self, asked: &Value, kind: &str, usual: Option<&str>) -> Vec<Value> {
        self.answers.push(asked.clone());
        let id = asked["agent_request_id"].clone();
        let mut result = json!({
            "type": kind, "request_id": asked["request_id"], "agent_request_id": id,
        });
        if let Some(usual) = usual {
            result["outcome"] = usual.into();
        }
        match self.replies.pop_front() {
            None => {}
            Some(FakeReply::Outcome(outcome)) => result["outcome"] = outcome.into(),
            Some(FakeReply::TextNotDelivered) => result["message_delivered"] = false.into(),
            Some(FakeReply::Refused(code)) => {
                return vec![json!({
                    "type": "error", "request_id": asked["request_id"], "code": code,
                    "message": "?",
                })];
            }
            Some(FakeReply::Silence) => return vec![],
        }
        self.close(id.as_str().unwrap_or_default(), "answered");
        let mut told = std::mem::take(&mut self.pushes);
        told.push(result);
        told
    }
}

pub fn approval(id: &str, tab: &str, kind: &str, text: &str) -> Value {
    json!({
        "agent_request_id": id, "kind": "permission", "pane_id": format!("{tab}-pane"),
        "session_id": "s", "opened_at": 1_796_169_600,
        "permission": {
            "tool_name": "Bash", "tool_input_json": "{}", "options": [],
            "completeness": "complete",
            "preview": {"state": "found", "kind": kind, "text": text},
        },
    })
}

pub fn screen_approval(id: &str, tab: &str, tool: &str, says: &Value) -> Value {
    json!({
        "agent_request_id": id, "kind": "permission", "pane_id": format!("{tab}-pane"),
        "session_id": "s", "opened_at": 1_796_169_600, "source": "screen",
        "permission": {
            "tool_name": tool, "tool_input_json": says.to_string(),
            "completeness": "complete",
            "options": [
                {"index": 0, "suggestion_json": "{}", "label": "Yes", "semantic": "allow"},
                {"index": 1, "suggestion_json": "{}",
                 "label": "Yes, and don't ask again for ls commands",
                 "semantic": "allow", "persistent": true},
                {"index": 2, "suggestion_json": "{}",
                 "label": "No, and tell Claude what to do differently",
                 "semantic": "deny", "accepts_text": true},
            ],
        },
    })
}

pub fn questions(id: &str, tab: &str, questions: Value) -> Value {
    json!({
        "agent_request_id": id, "kind": "question", "pane_id": format!("{tab}-pane"),
        "session_id": "s", "opened_at": 1_796_169_600,
        "question": {"questions": questions},
    })
}

pub fn asked_elsewhere(mut request: Value, chat: &str) -> Value {
    request["pane_id"] = chat.into();
    request["source"] = "agent_source".into();
    request
}
