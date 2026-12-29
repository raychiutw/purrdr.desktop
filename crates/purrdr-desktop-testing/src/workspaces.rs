use std::collections::HashMap;

use serde_json::{Value, json};

use crate::host::{FakeChat, FakeHost, Herdr, Records};

#[derive(Default)]
pub(crate) struct Built {
    workspaces: Vec<(String, String)>,
    installed: Option<Vec<&'static str>>,
    tabs: Vec<(String, String)>,
    count: usize,
    asked: Vec<Value>,
    starts: HashMap<String, Value>,
    closed: Vec<String>,
    refusals: Vec<(&'static str, Value)>,
    silent_on: Option<&'static str>,
    cut_off_after: Option<&'static str>,
    leaves_agents_waiting: bool,
    agents_end_at_once: bool,
}

impl FakeHost {
    pub fn has_workspace(&self, name: &str, folder: &str) {
        let workspace = (name.into(), folder.into());
        self.records().built.workspaces.push(workspace);
        self.tells_what_changed();
    }

    pub fn loses_workspace(&self, name: &str) {
        let mut records = self.records();
        records.built.workspaces.retain(|(kept, _)| kept != name);
    }

    pub fn has_agents(&self, agents: impl IntoIterator<Item = &'static str>) {
        self.records().built.installed = Some(agents.into_iter().collect());
    }

    pub fn refuses_to(&self, asked: &'static str, refusal: Option<Value>) {
        let refusals = &mut self.records().built.refusals;
        refusals.retain(|(kind, _)| *kind != asked);
        refusals.extend(refusal.map(|refusal| (asked, refusal)));
    }

    pub fn does_not_answer(&self, asked: &'static str) {
        self.records().built.silent_on = Some(asked);
    }

    pub fn is_cut_off_answering(&self, asked: &'static str) {
        self.records().built.cut_off_after = Some(asked);
    }

    pub fn leaves_new_agents_waiting(&self) {
        self.records().built.leaves_agents_waiting = true;
    }

    pub fn new_agents_end_at_once(&self, they_do: bool) {
        self.records().built.agents_end_at_once = they_do;
    }

    pub fn asked_to(&self, kind: &str) -> Vec<Value> {
        let records = self.records();
        let asked = records.built.asked.iter();
        asked
            .filter(|asked| asked["type"] == kind)
            .cloned()
            .collect()
    }

    pub fn empty_tabs(&self) -> usize {
        self.records().built.tabs.len()
    }

    pub fn closed_tabs(&self) -> Vec<String> {
        self.records().built.closed.clone()
    }

    pub(crate) fn is_cut_off_after(&self, asked: &Value) -> bool {
        let mut records = self.records();
        let cut_off = &mut records.built.cut_off_after;
        cut_off.take_if(|kind| asked["type"] == *kind).is_some()
    }

    pub(crate) fn builds(&self, asked: &Value) -> Option<Vec<Value>> {
        let kind = asked["type"].as_str()?;
        let mut records = self.records();
        records.built.asked.push(asked.clone());
        if records.built.silent_on == Some(kind) {
            return Some(Vec::new());
        }
        let mut refusals = records.built.refusals.iter();
        let refusal = refusals.find(|(refused, _)| *refused == kind);
        let mut answer = match refusal {
            Some((_, refusal)) => refusal.clone(),
            None => records.builds(kind, asked)?,
        };
        drop(records);
        if matches!(kind, "tab.create" | "agent.start" | "tab.close") {
            self.tells_what_changed();
        }
        answer["request_id"] = asked["request_id"].clone();
        Some(vec![answer])
    }
}

impl Records {
    fn builds(&mut self, kind: &str, asked: &Value) -> Option<Value> {
        Some(match kind {
            "agents.installed" => {
                let installed = self.built.installed.clone();
                let installed = installed.unwrap_or_else(|| vec!["claude", "codex"]);
                let agents = ["claude", "codex", "agy"]
                    .map(|agent| json!({"agent": agent, "installed": installed.contains(&agent)}));
                json!({"type": "agents.installed.result", "agents": agents})
            }
            "directory.list" => {
                json!({
                    "type": "directory.list.result", "path": asked["path"],
                    "directories": [], "truncated": false,
                })
            }
            "tab.create" => {
                let workspace = asked["workspace_id"].as_str()?;
                if !self.workspaces().iter().any(|(kept, _)| kept == workspace) {
                    return Some(herdr_error("workspace_not_found"));
                }
                self.built.count += 1;
                let tab = format!("made-{}", self.built.count);
                self.built.tabs.push((tab.clone(), workspace.into()));
                json!({
                    "type": "tab.create.result", "tab_id": tab, "root_pane_id": pane_of(&tab),
                })
            }
            "agent.start" => {
                let key = asked["idempotency_key"].as_str()?.to_owned();
                if let Some(known) = self.built.starts.get(&key) {
                    return Some(known.clone());
                }
                let pane = asked["pane_id"].as_str()?;
                let tabs = &mut self.built.tabs;
                let Some(place) = tabs.iter().position(|(tab, _)| pane_of(tab) == pane) else {
                    return Some(herdr_error("agent_pane_not_found"));
                };
                if !self.built.agents_end_at_once {
                    let (tab, workspace) = tabs.remove(place);
                    let mut chat = FakeChat::new(&tab, &tab).workspace(&workspace);
                    chat.agent = asked["kind"].as_str()?.into();
                    self.chats.push(chat);
                }
                let answer = json!({
                    "type": "agent.start.result",
                    "launch_pending": self.built.leaves_agents_waiting,
                });
                self.built.starts.insert(key, answer.clone());
                answer
            }
            "tab.close" => {
                let tab = asked["tab_id"].as_str()?;
                self.built.tabs.retain(|(kept, _)| kept != tab);
                self.chats.retain(|chat| chat.tab != tab);
                self.built.closed.push(tab.into());
                json!({"type": "tab.close.result"})
            }
            _ => return None,
        })
    }

    fn workspaces(&self) -> Vec<(String, String)> {
        let mut workspaces = self.built.workspaces.clone();
        for chat in &self.chats {
            if workspaces.iter().all(|(name, _)| *name != chat.workspace) {
                let folder = format!("{HOME}/{}", chat.workspace);
                workspaces.push((chat.workspace.clone(), folder));
            }
        }
        workspaces
    }
}

pub(crate) const HOME: &str = "/home/ada";

fn pane_of(tab: &str) -> String {
    format!("{tab}-pane")
}

pub fn herdr_error(code: &str) -> Value {
    json!({"type": "error", "code": "herdr_error", "herdr_code": code, "message": "?"})
}

pub fn may_have_reached_herdr() -> Value {
    json!({
        "type": "error", "code": "herdr_error", "herdr_code": "timeout", "message": "?",
        "may_have_reached_herdr": true,
    })
}

pub(crate) fn agents(records: &Records) -> Value {
    let state = match records.herdr {
        Herdr::Running => None,
        Herdr::NotInstalled => Some("not_installed"),
        Herdr::NotRunning => Some("not_running"),
    };
    if let Some(state) = state {
        return json!({
            "type": "error", "code": "herdr_unavailable", "message": "?", "herdr_state": state,
        });
    }
    let chats = &records.chats;
    let places = records.workspaces();
    let folder = |workspace: &str| {
        let mut places = places.iter();
        let place = places.find(|(name, _)| name == workspace);
        place.map(|(_, folder)| folder.clone())
    };
    let workspaces: Vec<Value> = places
        .iter()
        .map(|(name, _)| json!({"workspace_id": name, "label": name}))
        .collect();
    let first_tabs = places.iter().filter(|(name, _)| {
        let mut chats = chats.iter();
        chats.all(|chat| chat.workspace != *name)
    });
    let shells = first_tabs.map(|(name, _)| (format!("{name}-shell"), name.clone()));
    let shells: Vec<_> = shells.chain(records.built.tabs.iter().cloned()).collect();
    let tabs = chats.iter().map(
        |chat| json!({"tab_id": chat.tab, "workspace_id": chat.workspace, "label": chat.name}),
    );
    let empty_tabs = shells
        .iter()
        .map(|(tab, workspace)| json!({"tab_id": tab, "workspace_id": workspace, "label": tab}));
    let tabs: Vec<Value> = tabs.chain(empty_tabs).collect();
    let panes = chats.iter().map(|chat| {
        json!({
            "pane_id": chat.pane, "terminal_id": format!("{}-terminal", chat.pane),
            "workspace_id": chat.workspace, "tab_id": chat.tab, "focused": false,
            "cwd": folder(&chat.workspace), "agent": chat.agent, "agent_status": chat.status,
        })
    });
    let shells = shells.iter().map(|(tab, workspace)| {
        json!({
            "pane_id": pane_of(tab), "terminal_id": format!("{tab}-terminal"),
            "workspace_id": workspace, "tab_id": tab, "focused": false,
            "cwd": folder(workspace), "agent_status": "unknown",
        })
    });
    let panes: Vec<Value> = panes.chain(shells).collect();
    let agents: Vec<Value> = chats
        .iter()
        .map(|chat| {
            json!({
                "pane_id": chat.pane, "workspace_id": chat.workspace, "tab_id": chat.tab,
                "status": chat.status, "agent": chat.agent,
                "session": {
                    "source": format!("herdr:{}", chat.agent), "agent": chat.agent,
                    "kind": "id", "value": chat.conversation,
                },
            })
        })
        .collect();
    json!({
        "type": "agents.list.result", "workspaces": workspaces, "tabs": tabs, "agents": agents,
        "panes": panes,
    })
}
