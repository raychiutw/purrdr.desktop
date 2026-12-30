use std::collections::HashMap;

use serde_json::{Value, json};

use crate::host::{Records, conversation};
use crate::{FakeHost, FakePlan};

#[derive(Default)]
pub(crate) struct Talking {
    controls: HashMap<String, Value>,
    switches: bool,
    commands: Option<HashMap<String, Vec<Value>>>,
    usage: Option<HashMap<String, Value>>,
    suggests: bool,
}

impl Talking {
    pub fn features(&self, hello: &Value) -> Vec<&'static str> {
        let takes_controls = hello["accepts_agent_source_controls"] == true;
        let offered = [
            (self.switches && takes_controls, "agent_source_controls"),
            (self.commands.is_some(), "slash_list_sources"),
            (self.usage.is_some(), "agent_source_usage"),
            (self.suggests, "conversation_suggestion"),
        ];
        let offered = offered.into_iter().filter(|(is_offered, _)| *is_offered);
        offered.map(|(_, feature)| feature).collect()
    }
}

fn not_offered() -> Value {
    json!({"type": "error", "code": "agent_action_unsupported", "message": "?"})
}

impl Records {
    pub(crate) fn talks_elsewhere(&mut self, kind: &str, asked: &Value) -> Option<Value> {
        let chat = asked["pane_id"].as_str()?;
        if !self.elsewhere.has(chat) {
            return None;
        }
        let refusal = self.built.switch_refusal;
        let talking = &mut self.elsewhere.talking;
        let mut answer = match kind {
            "agent.controls" => match talking.controls.get(chat) {
                Some(controls) => controls.clone(),
                None => return Some(not_offered()),
            },
            "agent.controls.switch" => {
                let Some(controls) = talking.controls.get_mut(chat) else {
                    return Some(not_offered());
                };
                let (control, value) = (asked["control"].as_str()?, asked["value"].clone());
                let (outcome, reason) = refusal.unwrap_or_else(|| {
                    controls[control] = json!({"state": "known", "value": value});
                    ("switched", None)
                });
                json!({
                    "control": control, "requested": value, "outcome": outcome,
                    "reason": reason, "controls": controls,
                })
            }
            "slash.list" => match talking.commands.as_ref()?.get(chat) {
                Some(commands) => json!({
                    "commands": commands, "disabled_plugins": [], "truncated": false,
                }),
                None => return Some(not_offered()),
            },
            "usage.claude" | "usage.codex" => {
                let unknown = json!({
                    "installed": true, "captured_at": "2025-12-05T01:00:00Z", "periods": [],
                    "unavailable_reason": "account_unknown",
                });
                let plan = talking.usage.as_ref()?.get(chat);
                plan.cloned().unwrap_or(unknown)
            }
            _ => return None,
        };
        answer["type"] = format!("{kind}.result").into();
        Some(answer)
    }
}

impl FakeHost {
    pub fn switches_elsewhere(&self) {
        self.records().elsewhere.talking.switches = true;
    }

    pub fn is_set_elsewhere(&self, chat: &str, controls: Value) {
        let talking = &mut self.records().elsewhere.talking;
        talking.switches = true;
        talking.controls.insert(chat.into(), controls);
    }

    pub fn lists_commands_elsewhere(&self) {
        let talking = &mut self.records().elsewhere.talking;
        talking.commands.get_or_insert_default();
    }

    pub fn has_commands_elsewhere(&self, chat: &str, commands: impl IntoIterator<Item = Value>) {
        let commands = commands.into_iter().collect();
        let talking = &mut self.records().elsewhere.talking;
        let known = talking.commands.get_or_insert_default();
        known.insert(chat.into(), commands);
    }

    pub fn tells_usage_elsewhere(&self) {
        self.records()
            .elsewhere
            .talking
            .usage
            .get_or_insert_default();
    }

    pub fn has_plan_elsewhere(&self, chat: &str, plan: FakePlan) {
        let talking = &mut self.records().elsewhere.talking;
        let known = talking.usage.get_or_insert_default();
        known.insert(chat.into(), plan.into_answer());
    }

    pub fn has_context_elsewhere(&self, chat: &str, tokens: u64, limit: Option<u64>) {
        self.tells_usage_elsewhere();
        self.progresses(
            chat,
            json!({"context": {"tokens": tokens, "limit": limit}, "todos_known": false}),
        );
    }

    pub fn suggests_elsewhere(&self, chat: &str, text: Option<&str>) {
        {
            let mut records = self.records();
            records.elsewhere.talking.suggests = true;
            records.conversations.suggests(&conversation(chat), text);
        }
        self.tells_news();
    }
}
