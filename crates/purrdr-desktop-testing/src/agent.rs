use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};
use tokio::sync::Notify;

#[derive(Default)]
pub struct FakeAgent {
    records: Mutex<Records>,
    released: Notify,
}

#[derive(Default)]
struct Records {
    prompts: Vec<(String, String)>,
    times_asked: usize,
    known: HashMap<String, Value>,
    prompt_refusal: Option<Value>,
    stop_outcome: Option<Value>,
    stops: usize,
    keys: Vec<String>,
    holding: bool,
    held: Vec<Value>,
    too_old_to_stop: bool,
    suggestion: Option<Value>,
    screens_read: usize,
}

impl FakeAgent {
    pub fn prompts(&self) -> Vec<String> {
        let records = self.records();
        let prompts = records.prompts.iter();
        prompts.map(|(_, text)| text.clone()).collect()
    }

    pub fn prompted(&self) -> Vec<(String, String)> {
        self.records().prompts.clone()
    }

    pub fn times_asked(&self) -> usize {
        self.records().times_asked
    }

    pub fn refuses(&self, code: &str, herdr_code: Option<&str>) {
        self.records().prompt_refusal = Some(refusal(code, herdr_code));
    }

    pub fn accepts(&self) {
        self.records().prompt_refusal = None;
    }

    pub fn holds_answers(&self) {
        self.records().holding = true;
    }

    pub fn answers(&self) {
        self.released.notify_one();
    }

    pub fn answers_at_once(&self) {
        self.records().holding = false;
        self.answers();
    }

    pub fn stops_with(&self, outcome: &str, agents: Option<u64>, commands: Option<u64>) {
        self.records().stop_outcome = Some(json!({
            "type": "agent.stop.result", "target": "turn", "outcome": outcome,
            "background_agents": agents, "background_shells": commands,
        }));
    }

    pub fn refuses_to_stop(&self, code: &str) {
        self.records().stop_outcome = Some(refusal(code, None));
    }

    pub fn is_too_old_to_stop(&self) {
        self.records().too_old_to_stop = true;
    }

    pub fn stops(&self) -> usize {
        self.records().stops
    }

    pub fn keys(&self) -> Vec<String> {
        self.records().keys.clone()
    }

    pub fn suggests(&self, text: Option<&str>) {
        self.records().suggestion = Some(match text {
            Some(text) => json!({"state": "text", "text": text}),
            None => json!({"state": "none"}),
        });
    }

    pub fn screens_read(&self) -> usize {
        self.records().screens_read
    }

    pub(crate) fn reads_screens(&self) -> bool {
        self.records().suggestion.is_some()
    }

    pub(crate) fn can_stop(&self) -> bool {
        !self.records().too_old_to_stop
    }

    pub(crate) fn is_cut_off(&self) {
        self.records().held.clear();
    }

    pub(crate) async fn released(&self) -> Vec<Value> {
        self.released.notified().await;
        std::mem::take(&mut self.records().held)
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let mut records = self.records();
        let mut answer = match asked["type"].as_str()? {
            "agent.prompt" => {
                records.times_asked += 1;
                let key = asked["idempotency_key"].as_str()?.to_owned();
                match records.known.get(&key) {
                    Some(known) => known.clone(),
                    None => {
                        let answer = records.prompt_refusal.clone().unwrap_or_else(|| {
                            json!({
                                "type": "agent.prompt.result", "delivery": "written_to_pty",
                                "submit_confirmed": true, "enter_sent": false,
                            })
                        });
                        if answer["type"] != "error" {
                            let pane = asked["pane_id"].as_str()?.to_owned();
                            let text = asked["text"].as_str()?.to_owned();
                            records.prompts.push((pane, text));
                        }
                        records.known.insert(key, answer.clone());
                        answer
                    }
                }
            }
            "agent.stop" => {
                records.stops += 1;
                records.stop_outcome.clone().unwrap_or_else(
                    || json!({"type": "agent.stop.result", "target": "turn", "outcome": "stopped"}),
                )
            }
            "pane.screen_state" => {
                let suggestion = records.suggestion.clone()?;
                records.screens_read += 1;
                let request_id = &asked["request_id"];
                return Some(vec![json!({
                    "type": "pane.screen_state.result", "request_id": request_id,
                    "agent": "claude", "suggestion": suggestion,
                })]);
            }
            "pane.send_keys" => {
                let keys = asked["keys"].as_array()?.iter();
                let keys: Vec<_> = keys.filter_map(|key| Some(key.as_str()?.into())).collect();
                records.keys.extend(keys);
                json!({"type": "pane.send_keys.result"})
            }
            _ => return None,
        };
        answer["request_id"] = asked["request_id"].clone();
        if records.holding {
            records.held.push(answer);
            return Some(vec![]);
        }
        Some(vec![answer])
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.records.lock().expect("Agent 紀錄")
    }
}

fn refusal(code: &str, herdr_code: Option<&str>) -> Value {
    let mut refusal = json!({"type": "error", "code": code, "message": "?"});
    if let Some(herdr_code) = herdr_code {
        refusal["herdr_code"] = herdr_code.into();
    }
    refusal
}
