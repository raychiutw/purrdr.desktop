use std::collections::HashMap;

use serde_json::{Value, json};

use crate::host::Records;
use crate::{FakeHost, FakeOtherChat};

#[derive(Clone, Debug)]
pub struct FakeProject {
    id: String,
    name: String,
    path: String,
    can_add_workspace: bool,
    workspaces: Vec<(String, String)>,
}

impl FakeProject {
    pub fn new(id: &str, name: &str, path: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            path: path.into(),
            can_add_workspace: true,
            workspaces: Vec::new(),
        }
    }

    pub fn workspace(mut self, id: &str, name: &str) -> Self {
        self.workspaces.push((id.into(), name.into()));
        self
    }

    pub fn only_as_it_is(mut self) -> Self {
        self.can_add_workspace = false;
        self
    }

    fn listed(&self) -> Value {
        let workspaces = self.workspaces.iter().map(
            |(id, name)| json!({"id": id, "name": name, "path": format!("{}/{name}", self.path)}),
        );
        json!({
            "id": self.id, "name": self.name, "path": self.path,
            "can_add_workspace": self.can_add_workspace,
            "workspaces": workspaces.collect::<Vec<_>>(),
        })
    }
}

pub(crate) struct Creating {
    projects: Vec<FakeProject>,
    agents: Vec<(&'static str, &'static [&'static str])>,
    default: Option<&'static str>,
    choices: Value,
    bots: Vec<Value>,
    outcomes: Vec<Value>,
    lists_nothing_new: bool,
    known: HashMap<String, Value>,
    loses_answers: usize,
    fields: Value,
    count: usize,
}

impl Default for Creating {
    fn default() -> Self {
        Self {
            projects: Vec::new(),
            agents: vec![
                ("claude", &["chat", "terminal"]),
                ("codex", &["chat", "terminal"]),
                ("agy", &["terminal"]),
            ],
            default: Some("claude"),
            choices: source_choices(),
            bots: Vec::new(),
            outcomes: Vec::new(),
            lists_nothing_new: false,
            known: HashMap::new(),
            loses_answers: 0,
            fields: chat_fields(&[]),
            count: 0,
        }
    }
}

impl Records {
    pub(crate) fn creates_elsewhere(&mut self, kind: &str, asked: &Value) -> Option<Value> {
        let creating = &mut self.elsewhere.creating;
        let mut answer = match kind {
            "agent_source.projects" => {
                let projects = creating.projects.iter().map(FakeProject::listed);
                json!({"projects": projects.collect::<Vec<_>>()})
            }
            "agent_source.create_options" => creating.options(asked),
            "agent_source.add_project" => creating.adds(asked["path"].as_str()?),
            "agent_source.create" => {
                let outcome = match creating.outcomes.is_empty() {
                    true => None,
                    false => Some(creating.outcomes.remove(0)),
                };
                match outcome {
                    Some(outcome) => outcome,
                    None => self.answers_creating(asked),
                }
            }
            _ => return None,
        };
        if answer["type"].is_null() {
            answer["type"] = format!("{kind}.result").into();
        }
        Some(answer)
    }

    fn answers_creating(&mut self, asked: &Value) -> Value {
        let key = asked["idempotency_key"].to_string();
        let known = self.elsewhere.creating.known.get(&key).cloned();
        let answer = known.unwrap_or_else(|| self.starts_elsewhere(asked));
        let creating = &mut self.elsewhere.creating;
        creating.known.insert(key, answer.clone());
        if creating.loses_answers > 0 {
            creating.loses_answers -= 1;
            return json!({"outcome": "unconfirmed"});
        }
        answer
    }

    fn starts_elsewhere(&mut self, asked: &Value) -> Value {
        let source = asked["source"].as_str().unwrap_or_default();
        let creating = &mut self.elsewhere.creating;
        creating.count += 1;
        let id = format!("made-{}", creating.count);
        let mut answer = json!({"outcome": "created", "conversation": format!("{source}:{id}")});
        let chat = if let Some(project) = asked["project"].as_object() {
            let mut projects = creating.projects.iter();
            let named = projects.find(|known| project["project_id"] == *known.id);
            let named = named.map_or("?", |known| &known.name);
            let made = json!(format!("w-{}", creating.count));
            let kept = project.get("workspace_id").unwrap_or(&made);
            answer["workspace_id"] = kept.clone();
            if project.contains_key("first_message") {
                answer["first_message"] = "delivered".into();
            }
            FakeOtherChat::new(source, &id, named)
        } else if let Some(chat) = asked["chat"].as_object() {
            if chat.get("first_message").is_some_and(Value::is_string) {
                answer["first_message"] = "delivered".into();
            }
            FakeOtherChat::new(source, &id, "Quick question")
        } else if let Some(name) = asked["bot"]["name"].as_str() {
            FakeOtherChat::new(source, &id, name)
        } else {
            let name = asked["bot_group"]["name"].as_str().unwrap_or("?");
            FakeOtherChat::new(source, &id, name).group(name)
        };
        if !self.elsewhere.creating.lists_nothing_new {
            let chat = chat.can(&["read", "send", "stop"]);
            self.elsewhere.starts(chat);
        }
        answer
    }
}

impl Creating {
    fn options(&self, asked: &Value) -> Value {
        if asked["kind"] == "bot_group" {
            return json!({"bots": self.bots});
        }
        let agents = self.agents.iter();
        let agents = agents.map(|(agent, opens)| json!({"agent": agent, "opens": opens}));
        let mut answer = json!({"agents": agents.collect::<Vec<_>>()});
        if let Some(default) = self.default {
            answer["default_agent"] = default.into();
        }
        if asked["kind"] == "chat" {
            answer["fields"] = self.fields.clone();
        }
        if !asked["agent"].is_null() {
            answer["choices"] = self.choices.clone();
        }
        answer
    }

    fn adds(&mut self, path: &str) -> Value {
        let mut known = self.projects.iter();
        let id = match known.find(|project| project.path == path) {
            Some(project) => project.id.clone(),
            None => {
                let name = path.rsplit('/').next().unwrap_or(path);
                let project = FakeProject::new(&format!("p-{name}"), name, path);
                self.projects.push(project.clone());
                project.id
            }
        };
        json!({"outcome": "created", "project_id": id})
    }
}

impl FakeHost {
    pub fn has_projects(&self, projects: impl IntoIterator<Item = FakeProject>) {
        self.records().elsewhere.creating.projects = projects.into_iter().collect();
    }

    pub fn runs_elsewhere(
        &self,
        agents: impl IntoIterator<Item = (&'static str, &'static [&'static str])>,
        default: Option<&'static str>,
    ) {
        let creating = &mut self.records().elsewhere.creating;
        creating.agents = agents.into_iter().collect();
        creating.default = default;
    }

    pub fn offers_elsewhere(&self, choices: Value) {
        self.records().elsewhere.creating.choices = choices;
    }

    pub fn has_bots(&self, bots: impl IntoIterator<Item = (&'static str, &'static str)>) {
        let bots = bots.into_iter();
        let bots = bots.map(|(id, name)| json!({"id": id, "name": name, "agent": "claude"}));
        self.records().elsewhere.creating.bots = bots.collect();
    }

    pub fn lists_bots(&self, bots: Value) {
        let bots = bots.as_array().expect("Bot 清單").clone();
        self.records().elsewhere.creating.bots = bots;
    }

    pub fn answers_new_with(&self, outcome: Value) {
        self.records().elsewhere.creating.outcomes.push(outcome);
    }

    pub fn loses_answers_to_new(&self, times: usize) {
        self.records().elsewhere.creating.loses_answers = times;
    }

    pub fn asks_for_a_chat(&self, fields: Value) {
        self.records().elsewhere.creating.fields = fields;
    }

    pub fn does_not_list_what_is_new(&self) {
        self.records().elsewhere.creating.lists_nothing_new = true;
    }
}

pub fn chat_fields(required: &[&str]) -> Value {
    let fields = ["agent", "opening", "model", "effort", "first_message"];
    let fields = fields.map(|name| {
        let is_required = matches!(name, "agent" | "opening") || required.contains(&name);
        json!({"name": name, "is_required": is_required})
    });
    Value::from(fields.to_vec())
}

pub fn source_choices() -> Value {
    json!({
        "models": [
            {
                "value": "opus", "display": "Opus", "is_default": true, "default_effort": "high",
                "effort_options": ["low", "high"], "chat_effort_options": ["max"],
            },
            {
                "value": "haiku", "display": "Haiku", "is_default": false, "effort_options": [],
                "unavailable_permission_modes": ["auto"],
            },
        ],
        "permission_modes": ["normal", "acceptEdits", "auto", "bypassPermissions"],
    })
}

pub fn refused(reason: &str) -> Value {
    json!({"outcome": "refused", "reason": reason})
}
