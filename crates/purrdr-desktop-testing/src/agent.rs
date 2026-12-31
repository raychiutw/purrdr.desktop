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
    known: HashMap<(String, String), Value>,
    outcomes: HashMap<&'static str, &'static str>,
    prompt_refusal: Option<Value>,
    stop_outcome: Option<Value>,
    stops: usize,
    keys: Vec<String>,
    holding: bool,
    held: Vec<Value>,
    too_old_to_stop: bool,
    suggestion: Option<Value>,
    screens_read: usize,
    background: Option<Value>,
    background_stop: Option<Value>,
    background_stops: Vec<Option<String>>,
    workflow_stops: Vec<String>,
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

    pub fn ends_elsewhere_with(&self, asked: &'static str, outcome: &'static str) {
        self.records().outcomes.insert(asked, outcome);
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

    pub fn stops_elsewhere_with(&self, outcome: &str, also: Option<(i64, i64, i64)>) {
        let mut stopped = json!({
            "type": "agent.stop.result", "target": "turn", "outcome": outcome,
        });
        if let Some((agents, commands, others)) = also {
            stopped["stopped_background"] =
                json!({"agents": agents, "shells": commands, "others": others});
        }
        self.records().stop_outcome = Some(stopped);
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

    pub fn has_in_background(&self, agents: &[(Option<&str>, &str)]) {
        let agents = agents.iter();
        let agents: Vec<_> = agents
            .map(|(id, name)| json!({"agent_id": id, "name": name, "kind": "general-purpose"}))
            .collect();
        self.records().background = Some(json!({
            "type": "agent.background.result", "can_stop_one": true, "agents": agents,
        }));
    }

    pub fn only_stops_every_background_agent(&self) {
        self.records().background = Some(json!({
            "type": "agent.background.result", "can_stop_one": false, "agents": [],
        }));
    }

    pub fn stops_background_with(&self, outcome: &str, more: Value) {
        let mut stopped = json!({"type": "agent.stop.result", "outcome": outcome});
        let more = more.as_object().expect("結果").clone();
        stopped.as_object_mut().expect("結果").extend(more);
        self.records().background_stop = Some(stopped);
    }

    pub fn refuses_to_stop_background(&self, code: &str) {
        self.records().background_stop = Some(refusal(code, None));
    }

    pub fn background_stops(&self) -> Vec<Option<String>> {
        self.records().background_stops.clone()
    }

    pub fn workflow_stops(&self) -> Vec<String> {
        self.records().workflow_stops.clone()
    }

    pub(crate) fn feature(&self) -> Option<&'static str> {
        let can_stop_one = self.records().background.is_some();
        can_stop_one.then_some("agent_stop_one")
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

    pub(crate) fn answer(&self, asked: &Value, device: &str) -> Option<Vec<Value>> {
        let mut records = self.records();
        let mut answer = match asked["type"].as_str()? {
            "agent.prompt" => {
                records.times_asked += 1;
                let key = asked["idempotency_key"].as_str()?;
                let key = (device.to_owned(), key.to_owned());
                match records.known.get(&key) {
                    Some(known) => known.clone(),
                    None => {
                        let answer = records.prompt_refusal.clone().unwrap_or_else(|| {
                            json!({
                                "type": "agent.prompt.result", "delivery": "written_to_pty",
                                "submit_confirmed": true, "enter_sent": false,
                                "outcome": records.outcomes.get("send").unwrap_or(&"confirmed"),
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
            "agent.background" => records.background.clone()?,
            "agent.stop" if asked["target"] != "turn" => {
                match asked["run_id"].as_str() {
                    Some(run) => records.workflow_stops.push(run.into()),
                    None => {
                        let agent = asked["agent_id"].as_str().map(str::to_owned);
                        records.background_stops.push(agent);
                    }
                }
                let stopped = json!({"type": "agent.stop.result", "outcome": "stopped"});
                let mut stopped = records.background_stop.clone().unwrap_or(stopped);
                if stopped["type"] != "error" {
                    stopped["target"] = asked["target"].clone();
                }
                stopped
            }
            "agent.stop" => {
                records.stops += 1;
                let outcome = *records.outcomes.get("stop").unwrap_or(&"stopped");
                records.stop_outcome.clone().unwrap_or_else(
                    || json!({"type": "agent.stop.result", "target": "turn", "outcome": outcome}),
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
