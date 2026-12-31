use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};
use tokio::sync::Notify;

use crate::host::conversation;

#[derive(Default)]
pub struct FakeUsage {
    records: Mutex<Records>,
    released: Notify,
}

#[derive(Default)]
struct Records {
    plans: BTreeMap<&'static str, Result<Value, &'static str>>,
    asked: Vec<(String, bool)>,
    contexts: BTreeMap<String, Result<Value, &'static str>>,
    contexts_asked: usize,
    is_holding: bool,
    held: Vec<Value>,
}

#[derive(Clone)]
pub struct FakePlan(Value);

impl FakePlan {
    pub fn of(email: &str, read_at: &str) -> Self {
        Self(json!({
            "installed": true, "account_email": email, "captured_at": read_at, "periods": [],
        }))
    }

    pub fn of_antigravity(read_at: Option<&str>, is_on: bool) -> Self {
        Self(json!({
            "antigravity_found": true, "wrapper_active": is_on, "captured_at": read_at,
            "periods": [],
        }))
    }

    pub fn without_an_account(read_at: &str) -> Self {
        Self(json!({"installed": true, "captured_at": read_at, "periods": []}))
    }

    pub fn in_workspace(mut self, workspace: &str) -> Self {
        self.0["account_workspace"] = workspace.into();
        self
    }

    pub fn from_last_time(mut self) -> Self {
        self.0["stale"] = true.into();
        self
    }

    pub fn used(self, period: &str, percentage: f64, resets_at: &str) -> Self {
        self.period(json!({
            "kind": period, "used_percentage": percentage, "resets_at": resets_at,
        }))
    }

    pub fn used_by(self, group: &str, period: &str, percentage: f64) -> Self {
        self.period(json!({"group": group, "kind": period, "used_percentage": percentage}))
    }

    pub(crate) fn into_answer(self) -> Value {
        self.0
    }

    fn period(mut self, period: Value) -> Self {
        let periods = self.0["periods"].as_array_mut();
        periods.expect("週期").push(period);
        self
    }
}

impl FakeUsage {
    pub fn is(&self, agent: &'static str, plan: FakePlan) {
        self.records().plans.insert(agent, Ok(plan.0));
    }

    pub fn fails(&self, agent: &'static str, code: &'static str) {
        self.records().plans.insert(agent, Err(code));
    }

    pub fn context_is(&self, tab: &str, tokens: u64, limit: Option<u64>) {
        let context = json!({"tokens": tokens, "limit": limit});
        self.records()
            .contexts
            .insert(conversation(tab), Ok(context));
    }

    pub fn context_fails(&self, tab: &str, code: &'static str) {
        self.records().contexts.insert(conversation(tab), Err(code));
    }

    pub fn times_context_asked(&self) -> usize {
        self.records().contexts_asked
    }

    pub fn holds(&self) {
        self.records().is_holding = true;
    }

    pub fn answers(&self) {
        self.records().is_holding = false;
        self.released.notify_one();
    }

    pub fn asked(&self, agent: &str) -> Vec<bool> {
        let records = self.records();
        let asked = records.asked.iter().filter(|(asked, _)| asked == agent);
        asked.map(|(_, anew)| *anew).collect()
    }

    pub(crate) fn is_cut_off(&self) {
        self.records().held.clear();
    }

    pub(crate) async fn released(&self) -> Vec<Value> {
        self.released.notified().await;
        std::mem::take(&mut self.records().held)
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let kind = asked["type"].as_str()?;
        if kind == "transcript.follow" {
            return Some(vec![self.context(asked)]);
        }
        if asked["pane_id"].is_string() {
            return None;
        }
        let agent = kind.strip_prefix("usage.")?;
        let not_here = match agent {
            "claude" => Err("claude_cli_not_found"),
            "codex" => Err("codex_not_found"),
            "antigravity" => Ok(json!({
                "antigravity_found": false, "wrapper_active": false, "periods": [],
            })),
            _ => return None,
        };
        let mut records = self.records();
        let anew = asked["refresh"] == true;
        records.asked.push((agent.to_owned(), anew));
        let plan = records.plans.get(agent).cloned().unwrap_or(not_here);
        let mut answer =
            plan.unwrap_or_else(|code| json!({"type": "error", "code": code, "message": "?"}));
        if answer["type"].is_null() {
            answer["type"] = format!("{kind}.result").into();
        }
        answer["request_id"] = asked["request_id"].clone();
        if records.is_holding {
            records.held.push(answer);
            return Some(Vec::new());
        }
        Some(vec![answer])
    }

    fn context(&self, asked: &Value) -> Value {
        let mut records = self.records();
        records.contexts_asked += 1;
        let path = asked["path"].as_str().unwrap_or_default();
        let mut answer = match records.contexts.get(path) {
            Some(Err(code)) => json!({"type": "error", "code": code, "message": "?"}),
            known => json!({
                "type": "transcript.follow.result", "stream_id": asked["stream_id"],
                "size": 1, "start": 1, "records": [],
                "context": known.and_then(|known| known.as_ref().ok()),
            }),
        };
        answer["request_id"] = asked["request_id"].clone();
        answer
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.records.lock().expect("用量紀錄")
    }
}
