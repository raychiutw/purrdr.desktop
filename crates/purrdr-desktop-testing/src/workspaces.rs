use std::collections::{HashMap, VecDeque};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::host::{FakeChat, FakeHost, Herdr, Records, conversation};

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
    folders: HashMap<String, Vec<String>>,
    is_shortened: bool,
    alone: Vec<String>,
    offers: HashMap<String, Value>,
    lacks: Vec<&'static str>,
    beside: Vec<Beside>,
    titles: HashMap<String, String>,
    said: HashMap<String, String>,
    arranged: HashMap<String, Vec<(String, [u32; 4])>>,
    says_no_layouts: bool,
    modes: VecDeque<Option<&'static str>>,
    controls: Option<Value>,
    pub switch_refusal: Option<(&'static str, Option<&'static str>)>,
    sessions: Vec<FakeSession>,
    commands: Vec<Value>,
    lists_only_some_commands: bool,
    cannot_tell_what_runs: bool,
    not_in_git: Vec<String>,
    labels: HashMap<String, String>,
    uploads: Vec<FakeUpload>,
    chunks_to_take: Option<usize>,
}

#[derive(Clone, Default)]
pub struct FakeUpload {
    pub extension: Option<String>,
    pub content: Vec<u8>,
    pub is_whole: bool,
}

impl FakeUpload {
    fn path(&self, place: usize) -> String {
        let extension = self.extension.as_deref().unwrap_or("bin");
        format!("/tmp/purrdr-uploads/{place}.{extension}")
    }
}

#[derive(Clone)]
pub struct FakeSession {
    id: String,
    agent: &'static str,
    said: Option<String>,
    folder: String,
    modified: String,
}

impl FakeSession {
    pub fn new(id: &str, said: &str) -> Self {
        Self {
            id: id.into(),
            agent: "claude",
            said: (!said.is_empty()).then(|| said.into()),
            folder: format!("{HOME}/payments"),
            modified: "2026-12-20T08:00:00Z".into(),
        }
    }

    pub fn of_the_agent_beside(place: usize, said: &str) -> Self {
        Self::new(&conversation(&format!("beside-{place}")), said)
    }

    pub fn agent(mut self, agent: &'static str) -> Self {
        self.agent = agent;
        self
    }

    pub fn folder(mut self, folder: &str) -> Self {
        self.folder = folder.into();
        self
    }

    pub fn modified(mut self, at: &str) -> Self {
        self.modified = at.into();
        self
    }
}

struct Beside {
    tab: String,
    agent: Option<(&'static str, &'static str)>,
}

const FEATURES: [&str; 8] = [
    "agent_controls",
    "agent_controls_switch",
    "agent_controls_switch_working",
    "agent_controls_ultracode",
    "agent_launch_options",
    "launch_permission_modes",
    "sessions_list_all",
    "slash_list_agents",
];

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

    pub fn has_folders(&self, inside: &str, names: impl IntoIterator<Item = &'static str>) {
        let names = names.into_iter().map(str::to_owned).collect();
        self.records().built.folders.insert(inside.into(), names);
    }

    pub fn has_a_terminal_beside(&self, tab: &str) {
        self.adds_beside(tab, None);
    }

    pub fn has_an_agent_beside(&self, tab: &str, agent: &'static str, status: &'static str) {
        self.adds_beside(tab, Some((agent, status)));
    }

    pub fn titles_the_terminal(&self, pane: &str, title: &str) {
        let mut records = self.records();
        records
            .built
            .titles
            .insert(pane.to_owned(), title.to_owned());
        drop(records);
        self.tells_what_changed();
    }

    pub fn says_beside(&self, pane: &str, text: &str) {
        let mut records = self.records();
        records
            .built
            .said
            .insert(conversation(pane), text.to_owned());
        drop(records);
        self.tells_what_changed();
    }

    pub fn loses_the_agent_in(&self, tab: &str) {
        let mut records = self.records();
        let gone = records.chats.iter().position(|chat| chat.tab == tab);
        let gone = records.chats.remove(gone.expect("Tab 裡的 Agent"));
        records.built.tabs.push((gone.tab, gone.workspace));
        drop(records);
        self.tells_what_changed();
    }

    pub fn loses_the_tab(&self, tab: &str) {
        let mut records = self.records();
        records.built.tabs.retain(|(kept, _)| kept != tab);
        drop(records);
        self.tells_what_changed();
    }

    pub fn starts_another_conversation(&self, tab: &str) {
        let mut records = self.records();
        let mut chats = records.chats.iter_mut();
        let chat = chats.find(|chat| chat.tab == tab).expect("聊天");
        chat.conversation.push_str("-again");
        drop(records);
        self.tells_what_changed();
    }

    pub fn arranges(&self, tab: &str, panes: &[(&str, [u32; 4])]) {
        let panes = panes.iter().map(|(pane, area)| ((*pane).to_owned(), *area));
        let arranged = &mut self.records().built.arranged;
        arranged.insert(tab.to_owned(), panes.collect());
        self.tells_what_changed();
    }

    pub fn does_not_say_layouts(&self) {
        self.records().built.says_no_layouts = true;
        self.tells_what_changed();
    }

    pub fn starts_working_beside(&self, tab: &str) {
        let mut records = self.records();
        let beside = records.built.beside.iter_mut();
        for (_, status) in beside
            .filter(|kept| kept.tab == tab)
            .filter_map(|kept| kept.agent.as_mut())
        {
            *status = "working";
        }
        drop(records);
        self.tells_what_changed();
    }

    pub fn leaves_only_the_agent_beside(&self, tab: &str, said: &str) {
        let mut records = self.records();
        let mut beside = records.built.beside.iter().enumerate();
        let beside = beside.find_map(|(place, kept)| {
            let (agent, _) = kept.agent.filter(|_| kept.tab == tab)?;
            Some((place, agent))
        });
        if let Some((place, _)) = beside {
            records.built.beside.truncate(place);
        }
        let mut chats = records.chats.iter_mut();
        let chat = chats.find(|chat| chat.tab == tab).expect("聊天");
        if let Some((place, agent)) = beside {
            chat.pane = format!("beside-{place}");
            chat.conversation = conversation(&chat.pane);
            chat.agent = agent.into();
        }
        let year = if beside.is_some() { 2098 } else { 2099 };
        chat.last = Some((said.into(), format!("{year}-01-01T01:00:00.000Z")));
        chat.status = "done";
        drop(records);
        self.tells_what_changed();
    }

    fn adds_beside(&self, tab: &str, agent: Option<(&'static str, &'static str)>) {
        let tab = tab.to_owned();
        self.records().built.beside.push(Beside { tab, agent });
        self.tells_what_changed();
    }

    pub fn shortens_folders(&self) {
        self.records().built.is_shortened = true;
    }

    pub fn offers_for(&self, agent: &str, offers: Value) {
        self.records().built.offers.insert(agent.into(), offers);
    }

    pub fn lacks(&self, feature: &'static str) {
        assert!(FEATURES.contains(&feature), "不認得的功能");
        self.records().built.lacks.push(feature);
    }

    pub fn reads_modes(&self, modes: impl IntoIterator<Item = Option<&'static str>>) {
        self.records().built.modes = modes.into_iter().collect();
    }

    pub fn is_set_to(&self, controls: Value) {
        self.records().built.controls = Some(controls);
    }

    pub fn switches_with(&self, outcome: &'static str, reason: Option<&'static str>) {
        self.records().built.switch_refusal = Some((outcome, reason));
    }

    pub fn switches_when_asked(&self) {
        self.records().built.switch_refusal = None;
    }

    pub fn has_commands(&self, commands: impl IntoIterator<Item = Value>) {
        self.records().built.commands = commands.into_iter().collect();
    }

    pub fn lists_only_some_commands(&self, only_some: bool) {
        self.records().built.lists_only_some_commands = only_some;
    }

    pub fn has_agents(&self, agents: impl IntoIterator<Item = &'static str>) {
        self.records().built.installed = Some(agents.into_iter().collect());
    }

    pub fn has_sessions(&self, sessions: impl IntoIterator<Item = FakeSession>) {
        self.records().built.sessions = sessions.into_iter().collect();
    }

    pub fn cannot_tell_what_runs(&self, it_cannot: bool) {
        self.records().built.cannot_tell_what_runs = it_cannot;
    }

    pub fn is_not_in_git(&self, workspace: &str) {
        self.records().built.not_in_git.push(workspace.into());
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

    pub fn uploads(&self) -> Vec<FakeUpload> {
        self.records().built.uploads.clone()
    }

    pub fn takes_only_chunks(&self, chunks: impl Into<Option<usize>>) {
        self.records().built.chunks_to_take = chunks.into();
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
        if kind == "file.upload.chunk"
            && let Some(left) = &mut records.built.chunks_to_take
        {
            if *left == 0 {
                return Some(Vec::new());
            }
            *left -= 1;
        }
        let mut refusals = records.built.refusals.iter();
        let refusal = refusals.find(|(refused, _)| *refused == kind);
        let mut answer = match refusal {
            Some((_, refusal)) => refusal.clone(),
            None => records.builds(kind, asked)?,
        };
        drop(records);
        if matches!(
            kind,
            "tab.create"
                | "workspace.create"
                | "worktree.create"
                | "agent.start"
                | "tab.rename"
                | "tab.close"
                | "workspace.close"
                | "workspace.rename"
                | "agent_source.create"
        ) {
            self.tells_what_changed();
        }
        answer["request_id"] = asked["request_id"].clone();
        Some(vec![answer])
    }
}

impl Records {
    fn builds(&mut self, kind: &str, asked: &Value) -> Option<Value> {
        if let Some(answer) = self.talks_elsewhere(kind, asked) {
            return Some(answer);
        }
        Some(match kind {
            "agents.installed" => {
                let installed = self.built.installed.clone();
                let installed = installed.unwrap_or_else(|| vec!["claude", "codex"]);
                let agents = ["claude", "codex", "agy"]
                    .map(|agent| json!({"agent": agent, "installed": installed.contains(&agent)}));
                json!({"type": "agents.installed.result", "agents": agents})
            }
            "directory.list" => {
                let path = asked["path"].as_str()?;
                let Some(folders) = self.built.folders_in(path) else {
                    return Some(json!({
                        "type": "error", "code": "directory_not_found", "message": "?",
                    }));
                };
                json!({
                    "type": "directory.list.result", "path": path,
                    "directories": folders, "truncated": self.built.is_shortened,
                })
            }
            "file.upload.start" => {
                let place = self.built.uploads.len();
                self.built.uploads.push(FakeUpload {
                    extension: asked["extension"].as_str().map(str::to_owned),
                    ..FakeUpload::default()
                });
                json!({"type": "file.upload.start.result", "upload_id": place.to_string()})
            }
            "file.upload.chunk" => {
                let place: usize = asked["upload_id"].as_str()?.parse().ok()?;
                let starts = self.built.asked.iter();
                let mut starts = starts.filter(|asked| asked["type"] == "file.upload.start");
                let size = starts.nth(place)?["size"].as_u64()?;
                let upload = self.built.uploads.get_mut(place)?;
                let bytes = STANDARD.decode(asked["bytes"].as_str()?).ok()?;
                upload.content.extend(bytes);
                let received = upload.content.len() as u64;
                upload.is_whole = received == size;
                let mut answer = json!({
                    "type": "file.upload.chunk.result", "upload_id": asked["upload_id"],
                    "received": received,
                });
                if upload.is_whole {
                    answer["path"] = upload.path(place).into();
                }
                answer
            }
            "agent.launch_options" => self.built.offered(asked["kind"].as_str()?),
            "slash.list" => {
                let mut chats = self.chats.iter();
                let chat = chats.find(|chat| asked["pane_id"] == *pane_of(&chat.tab));
                let agent = match chat.map(|chat| &*chat.agent) {
                    Some("codex") => "codex",
                    Some("agy") => "antigravity",
                    _ => "claude_code",
                };
                json!({
                    "type": "slash.list.result", "agent": agent,
                    "commands": self.built.commands, "disabled_plugins": [],
                    "truncated": self.built.lists_only_some_commands,
                })
            }
            "sessions.list" => {
                let sessions = self.built.sessions.iter().map(|session| {
                    let mut listed = json!({
                        "id": session.id, "modified": session.modified,
                        "agent_kind": session.agent, "cwd": session.folder,
                    });
                    if let Some(said) = &session.said {
                        listed["summary"] = said.as_str().into();
                    }
                    listed
                });
                let mut listed = json!({
                    "type": "sessions.list.result", "sessions": sessions.collect::<Vec<_>>(),
                });
                if self.built.cannot_tell_what_runs {
                    listed["running_unknown"] = true.into();
                }
                listed
            }
            "workspace.create" => self.opens_workspace(kind, asked["cwd"].as_str()?),
            "worktree.create" => {
                let from = asked["workspace_id"].as_str()?;
                if self.built.not_in_git.iter().any(|kept| kept == from) {
                    return Some(herdr_error("not_git_worktree"));
                }
                let places = self.workspaces();
                let Some((_, folder)) = places.iter().find(|(name, _)| name == from) else {
                    return Some(herdr_error("workspace_not_found"));
                };
                let branch = asked["branch"].as_str()?.replace('/', "-");
                self.opens_workspace(kind, &format!("{folder}-{branch}"))
            }
            "git.status" => {
                let folder = asked["cwd"].as_str()?;
                let mut places = self.workspaces().into_iter();
                let place = places.find(|(_, kept)| kept == folder);
                let not_in_git = &self.built.not_in_git;
                if place.is_some_and(|(name, _)| not_in_git.contains(&name)) {
                    return Some(json!({
                        "type": "error", "code": "not_git_repository", "message": "?",
                    }));
                }
                json!({"type": "git.status.result", "branch": "main", "files": []})
            }
            "workspace.close" => {
                let workspace = asked["workspace_id"].as_str()?;
                self.built.workspaces.retain(|(kept, _)| kept != workspace);
                self.built.tabs.retain(|(_, kept)| kept != workspace);
                self.chats.retain(|chat| chat.workspace != workspace);
                self.built.closed.push(workspace.into());
                json!({"type": "workspace.close.result"})
            }
            "workspace.rename" => {
                let workspace = asked["workspace_id"].as_str()?;
                let label = asked["label"].as_str()?;
                let labels = &mut self.built.labels;
                labels.insert(workspace.into(), label.into());
                json!({"type": "workspace.rename.result", "label": label})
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
            "agent.controls" => {
                let modes = &mut self.built.modes;
                let mode = if modes.len() > 1 {
                    modes.pop_front()
                } else {
                    modes.front().copied()
                };
                let mode = match mode.flatten() {
                    Some(mode) => json!({"state": "known", "value": mode}),
                    None => json!({"state": "unknown"}),
                };
                let mut controls = self.built.controls.clone().unwrap_or_else(|| {
                    json!({
                        "agent": "claude",
                        "model": {"state": "unknown"}, "effort": {"state": "unknown"},
                        "permission_mode": mode,
                        "permission_mode_options": [], "effort_options": [],
                    })
                });
                controls["type"] = "agent.controls.result".into();
                controls
            }
            "agent.controls.switch" => {
                let (control, value) = (asked["control"].as_str()?, asked["value"].clone());
                let mut controls = self.built.controls.clone()?;
                let (outcome, reason) = self.built.switch_refusal.unwrap_or_else(|| {
                    controls[control] = json!({"state": "known", "value": value});
                    ("switched", None)
                });
                self.built.controls = Some(controls.clone());
                json!({
                    "type": "agent.controls.switch.result", "control": control,
                    "requested": value, "outcome": outcome, "reason": reason,
                    "controls": controls,
                })
            }
            "tab.rename" => {
                let mut chats = self.chats.iter_mut();
                let Some(chat) = chats.find(|chat| asked["tab_id"] == *chat.tab) else {
                    return Some(herdr_error("tab_not_found"));
                };
                chat.name = asked["label"].as_str()?.into();
                json!({"type": "tab.rename.result"})
            }
            "tab.close" => {
                let tab = asked["tab_id"].as_str()?;
                let mut tabs = self.built.tabs.iter().map(|(kept, _)| kept);
                let is_built = tabs.any(|kept| kept == tab);
                if !is_built && self.chats.iter().all(|chat| chat.tab != tab) {
                    return Some(herdr_error("tab_not_found"));
                }
                self.built.tabs.retain(|(kept, _)| kept != tab);
                self.chats.retain(|chat| chat.tab != tab);
                self.built.closed.push(tab.into());
                json!({"type": "tab.close.result"})
            }
            _ => return self.creates_elsewhere(kind, asked),
        })
    }

    fn opens_workspace(&mut self, asked: &str, folder: &str) -> Value {
        let name = folder.rsplit('/').next().unwrap_or(folder).to_owned();
        self.built.count += 1;
        let tab = format!("made-{}", self.built.count);
        let pane = pane_of(&tab);
        self.built.workspaces.push((name.clone(), folder.into()));
        self.built.alone.push(name.clone());
        self.built.tabs.push((tab, name.clone()));
        json!({"type": format!("{asked}.result"), "workspace_id": name, "root_pane_id": pane})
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

impl Built {
    pub(crate) fn features(&self) -> impl Iterator<Item = &'static str> {
        let features = FEATURES.into_iter();
        features.filter(|feature| !self.lacks.contains(feature))
    }

    fn folders_in(&self, path: &str) -> Option<Vec<String>> {
        if let Some(folders) = self.folders.get(path) {
            return Some(folders.clone());
        }
        let is_listed = path.rsplit_once('/').is_some_and(|(above, name)| {
            let above = if above.is_empty() { "/" } else { above };
            let folders = self.folders.get(above);
            folders.is_some_and(|folders| folders.iter().any(|kept| kept == name))
        });
        (is_listed || path == HOME).then(Vec::new)
    }

    fn offered(&self, agent: &str) -> Value {
        let mut offered = self.offers.get(agent).cloned().unwrap_or(json!({}));
        offered["type"] = "agent.launch_options.result".into();
        offered["kind"] = agent.into();
        let models = offered["models"].is_array();
        offered["support"] = if models { "supported" } else { "unsupported" }.into();
        if !models {
            offered["models"] = json!([]);
        }
        if offered["resume"].is_null() {
            offered["resume"] = json!({"model": true, "effort": true});
        }
        if offered["effort_may_be_ignored"].is_null() {
            offered["effort_may_be_ignored"] = false.into();
        }
        offered
    }
}

pub(crate) const HOME: &str = "/home/ada";

fn pane_of(tab: &str) -> String {
    format!("{tab}-pane")
}

pub fn herdr_error(code: &str) -> Value {
    json!({"type": "error", "code": "herdr_error", "herdr_code": code, "message": "?"})
}

pub fn worktrees_open(names: &[&str]) -> Value {
    let mut refusal = herdr_error("workspace_group_close_required");
    let open = names.iter().enumerate();
    let open =
        open.map(|(place, name)| json!({"workspace_id": format!("w{place}"), "label": name}));
    refusal["open_worktrees"] = open.collect();
    refusal
}

pub fn git_refused(why: &str) -> Value {
    json!({
        "type": "error", "code": "herdr_error", "herdr_code": "worktree_create_failed",
        "message": why,
    })
}

pub fn git_not_installed() -> Value {
    let mut refusal = git_refused("failed to run git: No such file or directory");
    refusal["reason"] = "git_not_installed".into();
    refusal
}

pub fn may_have_reached_herdr() -> Value {
    json!({
        "type": "error", "code": "herdr_error", "herdr_code": "timeout", "message": "?",
        "may_have_reached_herdr": true,
    })
}

fn layout(records: &Records, tab: &Value, panes: &[Value]) -> Value {
    let arranged = tab["tab_id"].as_str();
    let arranged = arranged.and_then(|tab| records.built.arranged.get(tab));
    let arranged = arranged.cloned().unwrap_or_else(|| {
        let panes = panes.iter().filter(|pane| pane["tab_id"] == tab["tab_id"]);
        let panes = panes.filter_map(|pane| pane["pane_id"].as_str());
        let places = (0..).step_by(40);
        let panes = panes.zip(places);
        panes
            .map(|(pane, left)| (pane.to_owned(), [left, 0, 40, 40]))
            .collect()
    });
    let width = arranged.iter().map(|(_, area)| area[0] + area[2]).max();
    let height = arranged.iter().map(|(_, area)| area[1] + area[3]).max();
    let rect =
        |[x, y, width, height]: [u32; 4]| json!({"x": x, "y": y, "width": width, "height": height});
    let placed = arranged
        .iter()
        .map(|(pane, area)| json!({"pane_id": pane, "focused": false, "rect": rect(*area)}));
    json!({
        "workspace_id": tab["workspace_id"], "tab_id": tab["tab_id"], "zoomed": false,
        "area": rect([0, 0, width.unwrap_or(1), height.unwrap_or(1)]),
        "panes": placed.collect::<Vec<_>>(), "splits": [],
    })
}

pub(crate) fn said_beside(records: &Records, conversation: &Value) -> Option<String> {
    let said = &records.built.said;
    said.get(conversation.as_str()?).cloned()
}

pub(crate) fn agents(records: &Records) -> Value {
    let state = match records.herdr {
        Herdr::Running => None,
        Herdr::NotInstalled => Some("not_installed"),
        Herdr::NotRunning => Some("not_running"),
    };
    if let Some(state) = state {
        if records.elsewhere.is_set_up() {
            return json!({
                "type": "agents.list.result", "workspaces": [], "tabs": [], "panes": [],
                "agents": records.elsewhere.agents(),
                "agent_sources": records.elsewhere.sources(), "herdr_state": state,
            });
        }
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
        .map(|(name, _)| {
            let label = records.built.labels.get(name).unwrap_or(name);
            json!({"workspace_id": name, "label": label})
        })
        .collect();
    let first_tabs = places.iter().filter(|(name, _)| {
        let mut chats = chats.iter();
        !records.built.alone.contains(name) && chats.all(|chat| chat.workspace != *name)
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
    let beside = records.built.beside.iter().enumerate();
    let beside = beside.filter_map(|(place, beside)| {
        let mut chats = chats.iter();
        let chat = chats.find(|chat| chat.tab == beside.tab)?;
        let mut pane = json!({
            "pane_id": format!("beside-{place}"), "terminal_id": format!("beside-{place}-terminal"),
            "workspace_id": chat.workspace, "tab_id": chat.tab, "focused": false,
            "agent_status": "unknown",
        });
        if let Some((agent, status)) = beside.agent {
            pane["agent"] = agent.into();
            pane["agent_status"] = status.into();
            pane["agent_session"] = json!({
                "source": format!("herdr:{agent}"), "agent": agent, "kind": "id",
                "value": conversation(&format!("beside-{place}")),
            });
        }
        let title = records.built.titles.get(&format!("beside-{place}"));
        if let Some(title) = title {
            pane["terminal_title_stripped"] = title.as_str().into();
        }
        Some(pane)
    });
    let panes: Vec<Value> = panes.chain(shells).chain(beside).collect();
    let layouts: Vec<Value> = tabs
        .iter()
        .map(|tab| layout(records, tab, &panes))
        .collect();
    let agents: Vec<Value> = chats
        .iter()
        .map(|chat| {
            let mut agent = json!({
                "pane_id": chat.pane, "workspace_id": chat.workspace, "tab_id": chat.tab,
                "status": chat.status, "agent": chat.agent,
                "cwd": folder(&chat.workspace),
            });
            if !chat.conversation.is_empty() {
                agent["session"] = json!({
                    "source": format!("herdr:{}", chat.agent), "agent": chat.agent,
                    "kind": "id", "value": chat.conversation,
                });
            }
            agent
        })
        .chain(records.elsewhere.agents())
        .collect();
    let mut listed = json!({
        "type": "agents.list.result", "workspaces": workspaces, "tabs": tabs, "agents": agents,
        "panes": panes,
    });
    if records.elsewhere.is_set_up() {
        listed["agent_sources"] = records.elsewhere.sources().into();
    }
    if !records.built.says_no_layouts {
        listed["layouts"] = layouts.into();
    }
    listed
}

pub fn command(name: &str, source: &str, summary: &str) -> Value {
    json!({"name": name, "source": source, "summary": summary, "prefix": "/"})
}

pub fn claude_controls() -> Value {
    let known = |value: &str| json!({"state": "known", "value": value});
    json!({
        "agent": "claude", "model": {"state": "known", "value": "opus", "display": "Opus"},
        "effort": known("high"), "permission_mode": known("normal"), "ultracode": known("off"),
        "permission_mode_options": ["normal", "acceptEdits", "plan", "auto"],
        "effort_options": ["low", "medium", "high", "xhigh", "max"],
        "effort_options_source": "catalog",
    })
}

pub fn claude_offers() -> Value {
    json!({
        "models": [
            {
                "value": "sonnet", "display": "Sonnet", "default_effort": "medium",
                "effort_options": [
                    {"value": "low", "display": "Low"},
                    {"value": "medium", "display": "Medium", "badge": "Recommended"},
                    {"value": "high", "display": "High"},
                ],
            },
            {
                "value": "opus", "display": "Opus", "default_effort": "high",
                "effort_options": [
                    {"value": "high", "display": "High"},
                    {"value": "max", "display": "Max"},
                ],
            },
            {"value": "haiku", "display": "Haiku", "effort_options": []},
        ],
        "default_model": "sonnet",
        "permission_modes": ["manual", "acceptEdits", "plan", "auto"],
        "default_permission_mode": "manual",
    })
}
