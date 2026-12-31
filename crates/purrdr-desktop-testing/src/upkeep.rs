use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};
use tokio::sync::Notify;

use crate::Herdr;

const UPDATE_CHANNEL: &str = "update_channel";
const HERDR_SETUP: &str = "herdr_setup";
const HERDR_UPDATE: &str = "herdr_update";
const ADE_STATUS: &str = "ade_status";
const AGENT_ACTIVATION: &str = "agent_activation";
const PAIRED_DEVICE_DETAILS: &str = "paired_device_details";
const FEATURES: [&str; 6] = [
    UPDATE_CHANNEL,
    HERDR_SETUP,
    HERDR_UPDATE,
    ADE_STATUS,
    AGENT_ACTIVATION,
    PAIRED_DEVICE_DETAILS,
];
const THIS_DEVICE: &str = "d-this";
const AGENTS: [&str; 3] = ["claude", "codex", "agy"];

#[derive(Default)]
pub struct FakeUpkeep {
    records: Mutex<Records>,
    released: Notify,
}

struct Activation {
    agent: &'static str,
    is_on: bool,
    others: u64,
    items: Value,
    needs_restart: bool,
}

struct Device {
    id: &'static str,
    name: &'static str,
    is_read_only: bool,
    paired_at: &'static str,
    connected_by: Vec<&'static str>,
    last_connected: Option<&'static str>,
    stays: bool,
}

impl Device {
    fn new(id: &'static str, name: &'static str, paired_at: &'static str) -> Self {
        Self {
            id,
            name,
            is_read_only: false,
            paired_at,
            connected_by: Vec::new(),
            last_connected: None,
            stays: false,
        }
    }

    fn known() -> Vec<Self> {
        let mut iphone = Self::new("d-iphone", "iPhone · Purrdr", "2025-11-20T12:00:00Z");
        iphone.connected_by = vec!["relay"];
        iphone.last_connected = Some("2025-12-01T12:00:00Z");
        let mut ipad = Self::new("d-ipad", "iPad · Purrdr", "2025-09-08T12:00:00Z");
        ipad.is_read_only = true;
        ipad.last_connected = Some("2025-10-03T13:40:00Z");
        let mut this = Self::new(THIS_DEVICE, "MacBook Air · Purrdr", "2025-12-02T12:00:00Z");
        this.connected_by = vec!["https"];
        this.last_connected = Some("2025-12-03T12:00:00Z");
        vec![iphone, ipad, this]
    }
}

#[derive(Clone, Copy)]
pub struct FakeTool {
    id: &'static str,
    name: &'static str,
    state: &'static str,
    version: Option<&'static str>,
    creates: &'static [&'static str],
    cannot_create: &'static [(&'static str, &'static str)],
    setup: &'static str,
    pairing_commands: Option<(&'static str, &'static str)>,
}

impl FakeTool {
    pub const HERDR: Self = Self {
        creates: &["chat"],
        setup: "by_purrdr",
        ..Self::new("herdr", "herdr")
    };

    pub const fn new(id: &'static str, name: &'static str) -> Self {
        Self {
            id,
            name,
            state: "available",
            version: None,
            creates: &["project", "bot", "bot_group"],
            cannot_create: &[],
            setup: "manual",
            pairing_commands: None,
        }
    }

    pub const fn creates(self, creates: &'static [&'static str]) -> Self {
        Self { creates, ..self }
    }

    pub const fn cannot_create(
        self,
        cannot_create: &'static [(&'static str, &'static str)],
    ) -> Self {
        Self {
            cannot_create,
            ..self
        }
    }

    pub const fn state(self, state: &'static str) -> Self {
        Self { state, ..self }
    }

    pub const fn pairs_with(self, create_link: &'static str, connect: &'static str) -> Self {
        Self {
            pairing_commands: Some((create_link, connect)),
            ..self
        }
    }

    pub const fn version(self, version: &'static str) -> Self {
        Self {
            version: Some(version),
            ..self
        }
    }
}

struct Records {
    tells_creations: bool,
    asked: Vec<String>,
    lacks: Vec<&'static str>,
    held_kinds: Vec<&'static str>,
    held: Vec<Value>,
    latest: Result<&'static str, &'static str>,
    auto_update: bool,
    channel: &'static str,
    last_update: Option<(&'static str, &'static str)>,
    recorded: Value,
    rolled_back: Option<&'static str>,
    agents_working: Option<bool>,
    is_updating: Option<bool>,
    setup: Value,
    herdr_version: Option<&'static str>,
    herdr_is_too_old: bool,
    running_herdr: Option<&'static str>,
    newest_herdr: Option<&'static str>,
    herdr_way: Value,
    herdr_update: Value,
    tools: Vec<FakeTool>,
    activations: Vec<Activation>,
    devices: Vec<Device>,
}

impl Default for Records {
    fn default() -> Self {
        Self {
            tells_creations: false,
            asked: Vec::new(),
            lacks: Vec::new(),
            held_kinds: Vec::new(),
            held: Vec::new(),
            latest: Ok("0.30.0"),
            auto_update: true,
            channel: "stable",
            last_update: None,
            recorded: Value::Null,
            rolled_back: None,
            agents_working: Some(false),
            is_updating: Some(false),
            setup: json!({"phase": "idle"}),
            herdr_version: Some("0.9.5"),
            herdr_is_too_old: false,
            running_herdr: None,
            newest_herdr: Some("0.9.5"),
            herdr_way: json!({"method": "by_purrdr"}),
            herdr_update: json!({"phase": "idle"}),
            tools: vec![FakeTool::HERDR],
            activations: AGENTS
                .map(|agent| Activation {
                    agent,
                    is_on: false,
                    others: 0,
                    items: json!([{"item": "agent_integration", "state": "installed"}]),
                    needs_restart: false,
                })
                .into(),
            devices: Device::known(),
        }
    }
}

impl FakeUpkeep {
    pub fn latest_is(&self, version: &'static str) {
        self.records().latest = Ok(version);
    }

    pub fn cannot_look_up_latest(&self, reason: &'static str) {
        self.records().latest = Err(reason);
    }

    pub fn last_update_was(&self, at: &'static str, result: &'static str) {
        self.records().last_update = Some((at, result));
    }

    pub fn update_failed(&self, id: &str, step: Option<&str>, to: Option<&str>) {
        self.records().recorded = json!({
            "checked_at": "2026-01-05T01:00:00Z", "result": "?", "id": id,
            "outcome": "failed", "failure": step, "to_version": to,
        });
    }

    pub fn update_ended(&self, id: &str, outcome: &str) {
        self.records().recorded = json!({
            "checked_at": "2026-01-05T02:00:00Z", "result": "?", "id": id, "outcome": outcome,
        });
    }

    pub fn rolled_back(&self, version: &'static str) {
        self.records().rolled_back = Some(version);
    }

    pub fn agents_are_working(&self, are_working: Option<bool>) {
        self.records().agents_working = are_working;
    }

    pub fn is_updating(&self, is_updating: Option<bool>) {
        self.records().is_updating = is_updating;
    }

    pub fn updates_by_itself(&self, does: bool) {
        self.records().auto_update = does;
    }

    pub fn updates_itself(&self) -> bool {
        self.records().auto_update
    }

    pub fn channel(&self) -> &'static str {
        self.records().channel
    }

    pub fn setup_is(&self, setup: Value) {
        self.records().setup = setup;
    }

    pub fn herdr_is_too_old(&self, version: &'static str) {
        let mut records = self.records();
        records.herdr_version = Some(version);
        records.herdr_is_too_old = true;
    }

    pub fn newest_herdr_is(&self, version: Option<&'static str>) {
        self.records().newest_herdr = version;
    }

    pub fn updates_herdr_by(&self, way: Value) {
        self.records().herdr_way = way;
    }

    pub fn herdr_update_is(&self, update: Value) {
        self.records().herdr_update = update;
    }

    pub fn herdr_was_updated(&self, version: &'static str) {
        let mut records = self.records();
        records.running_herdr = records.herdr_version;
        records.herdr_version = Some(version);
        records.herdr_update = json!({"phase": "done", "to_version": version});
    }

    pub fn herdr_restarts(&self) {
        self.records().running_herdr = None;
    }

    pub fn agent_is_on(&self, agent: &str) -> bool {
        self.change_agent(agent, |agent| agent.is_on)
    }

    pub fn turns_agent(&self, agent: &str, on: bool) {
        self.change_agent(agent, |agent| agent.is_on = on);
    }

    pub fn others_use(&self, agent: &str, others: u64) {
        self.change_agent(agent, |agent| agent.others = others);
    }

    pub fn sets_agent_up_as(&self, agent: &str, items: Value) {
        self.change_agent(agent, |agent| agent.items = items);
    }

    pub fn needs_agent_restarted(&self, agent: &str) {
        self.change_agent(agent, |agent| agent.needs_restart = true);
    }

    fn change_agent<T>(&self, agent: &str, change: impl FnOnce(&mut Activation) -> T) -> T {
        change(self.records().activation(agent).expect("認得的 Agent"))
    }

    pub fn pairs(&self, id: &'static str, name: &'static str, paired_at: &'static str) {
        let device = Device::new(id, name, paired_at);
        self.records().devices.push(device);
    }

    pub fn paired(&self) -> Vec<&'static str> {
        self.records()
            .devices
            .iter()
            .map(|known| known.id)
            .collect()
    }

    pub fn does_not_clear(&self, device: &str, stays: bool) {
        let mut records = self.records();
        let mut known = records.devices.iter_mut();
        known
            .find(|known| known.id == device)
            .expect("配對過")
            .stays = stays;
    }

    pub fn device_connects(&self, device: &str) {
        let mut records = self.records();
        let mut known = records.devices.iter_mut();
        let known = known.find(|known| known.id == device).expect("配對過");
        known.connected_by = vec!["ssh"];
    }

    pub fn lacks(&self, features: impl IntoIterator<Item = &'static str>) {
        self.records().lacks.extend(features);
    }

    pub fn has_tools(&self, tools: impl IntoIterator<Item = FakeTool>) {
        self.records().tools = tools.into_iter().collect();
    }

    pub fn tells_what_can_be_created(&self) {
        self.records().tells_creations = true;
    }

    pub fn holds(&self, kind: &'static str) {
        self.records().held_kinds.push(kind);
    }

    pub fn answers(&self) {
        self.records().held_kinds.clear();
        self.released.notify_one();
    }

    pub fn times_asked(&self, kind: &str) -> usize {
        let records = self.records();
        records.asked.iter().filter(|asked| *asked == kind).count()
    }

    pub(crate) fn is_asked(&self, asked: &Value) {
        let kind = asked["type"].as_str().unwrap_or_default();
        self.records().asked.push(kind.into());
    }

    pub(crate) fn features(&self) -> Vec<&'static str> {
        let records = self.records();
        let creations = [
            "ade_creates",
            "agent_source_create",
            "agent_source_create_chat",
        ];
        let creations = creations.into_iter().filter(|_| records.tells_creations);
        let features = FEATURES.into_iter().chain(creations);
        features
            .filter(|feature| !records.lacks.contains(feature))
            .collect()
    }

    pub(crate) fn is_cut_off(&self) {
        self.records().held.clear();
    }

    pub(crate) async fn released(&self) -> Vec<Value> {
        self.released.notified().await;
        std::mem::take(&mut self.records().held)
    }

    pub(crate) fn answer(&self, asked: &Value, version: &str, herdr: Herdr) -> Option<Vec<Value>> {
        let mut records = self.records();
        let kind = asked["type"].as_str()?;
        let mut answer = match kind {
            "host_service.status" => records.status(version),
            "host_service.update" => records.update(version),
            "host_service.set_auto_update" => {
                records.auto_update = asked["enabled"].as_bool()?;
                json!({"auto_update": records.auto_update})
            }
            "host_service.set_channel" => {
                records.channel = match asked["channel"].as_str()? {
                    "beta" => "beta",
                    _ => "stable",
                };
                json!({"channel": records.channel})
            }
            "herdr.setup" => {
                records.setup = match herdr {
                    Herdr::NotInstalled => json!({"phase": "installing"}),
                    Herdr::NotRunning => json!({"phase": "starting"}),
                    Herdr::Running => json!({"phase": "done"}),
                };
                records.setup_status(herdr)
            }
            "herdr.setup.status" => records.setup_status(herdr),
            "herdr.update.check" => records.herdr_versions(herdr),
            "herdr.update.status" => records.herdr_update.clone(),
            "herdr.update" => {
                records.herdr_update = json!({"phase": "updating"});
                records.herdr_update.clone()
            }
            "ade.status" => records.ades(herdr),
            "agent_activation.status" => records.activations(None),
            "devices.list" => records.paired(),
            "devices.revoke" => records.clears(asked["device_id"].as_str()?),
            "agent_activation.enable" | "agent_activation.disable" => {
                let agent = records.activation(asked["agent"].as_str()?)?;
                let turns_on = kind == "agent_activation.enable";
                agent.is_on = turns_on;
                let agent = agent.agent;
                records.activations(turns_on.then_some(agent))
            }
            _ => return None,
        };
        if answer["type"].is_null() {
            answer["type"] = format!("{kind}.result").into();
        }
        answer["request_id"] = asked["request_id"].clone();
        if records.held_kinds.contains(&kind) {
            records.held.push(answer);
            return Some(Vec::new());
        }
        Some(vec![answer])
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.records.lock().expect("主機管理紀錄")
    }
}

impl Records {
    fn status(&self, version: &str) -> Value {
        let last = self
            .last_update
            .map(|(at, result)| json!({"checked_at": at, "result": result}));
        let last = last.unwrap_or_else(|| self.recorded.clone());
        json!({
            "installed_version": version,
            "latest_version": self.latest.ok(),
            "latest_error": self.latest.err(),
            "update_available": self.latest.is_ok_and(|latest| latest != version),
            "auto_update": self.auto_update,
            "channel": self.channel,
            "last_update": last,
            "rolled_back": self.rolled_back,
            "agents_working": self.agents_working,
            "updating": self.is_updating,
        })
    }

    fn update(&mut self, version: &str) -> Value {
        let latest = self.latest.unwrap_or(crate::host::VERSION);
        let is_new = latest != version;
        if is_new {
            self.is_updating = self.is_updating.map(|_| true);
        }
        json!({
            "outcome": if is_new { "started" } else { "up_to_date" },
            "from_version": version,
            "to_version": latest,
            "agents_working": self.agents_working,
        })
    }

    fn setup_status(&self, herdr: Herdr) -> Value {
        let mut setup = self.setup.clone();
        setup["herdr_state"] = match herdr {
            Herdr::Running => "ready",
            Herdr::NotInstalled => "not_installed",
            Herdr::NotRunning => "not_running",
        }
        .into();
        setup
    }

    fn herdr_versions(&self, herdr: Herdr) -> Value {
        let mut answer = self.herdr_way.clone();
        let installed = self.herdr_version.filter(|_| herdr != Herdr::NotInstalled);
        let running = self.running_herdr.or(installed);
        answer["installed_version"] = installed.into();
        answer["running_version"] = running.filter(|_| herdr == Herdr::Running).into();
        if let Some(newest) = self.newest_herdr {
            answer["latest_version"] = newest.into();
            answer["update_available"] = (installed != Some(newest)).into();
        }
        answer
    }

    fn paired(&self) -> Value {
        let tells_more = !self.lacks.contains(&PAIRED_DEVICE_DETAILS);
        let devices = self.devices.iter().map(|known| {
            let mut device = json!({
                "device_id": known.id,
                "name": known.name,
                "read_only": known.is_read_only,
                "paired_at": known.paired_at,
                "current": known.id == THIS_DEVICE,
                "connected_transports": known.connected_by,
            });
            if let Some(at) = known.last_connected.filter(|_| tells_more) {
                device["last_connected_at"] = at.into();
            }
            device
        });
        json!({"devices": devices.collect::<Vec<_>>()})
    }

    fn clears(&mut self, device: &str) -> Value {
        if self
            .devices
            .iter()
            .any(|known| known.id == device && known.stays)
        {
            return json!({"type": "error", "code": "host_write_failed", "message": "?"});
        }
        self.devices.retain(|known| known.id != device);
        json!({"device_id": device})
    }

    fn activation(&mut self, agent: &str) -> Option<&mut Activation> {
        self.activations
            .iter_mut()
            .find(|known| known.agent == agent)
    }

    fn activations(&self, just_on: Option<&str>) -> Value {
        let agents = self.activations.iter().map(|known| {
            let is_new = just_on == Some(known.agent);
            json!({
                "agent": known.agent,
                "enabled": known.is_on,
                "device_count": known.others + u64::from(known.is_on),
                "items": if is_new { known.items.clone() } else { left_of(&known.items) },
                "restart_required": is_new && known.needs_restart,
            })
        });
        json!({"agents": agents.collect::<Vec<_>>()})
    }

    fn ades(&self, herdr: Herdr) -> Value {
        let state = match herdr {
            Herdr::Running if self.herdr_is_too_old => "unsupported_version",
            Herdr::Running => "available",
            Herdr::NotInstalled => "not_installed",
            Herdr::NotRunning => "not_running",
        };
        let version = self.herdr_version.filter(|_| herdr != Herdr::NotInstalled);
        let tools = self.tools.iter().map(|tool| {
            let (state, version) = match tool.id {
                "herdr" => (state, version),
                _ => (tool.state, tool.version),
            };
            let mut ade = json!({"id": tool.id, "name": tool.name, "state": state});
            if let Some(version) = version {
                ade["version"] = version.into();
            }
            let is_to_pair = matches!(state, "not_paired" | "reconnect_required");
            if let Some((create_link, connect)) = tool.pairing_commands.filter(|_| is_to_pair) {
                ade["pairing_commands"] = json!({"create_link": create_link, "connect": connect});
            }
            if self.tells_creations {
                Self::creations(tool, state, &mut ade);
            }
            ade
        });
        json!({"ades": tools.collect::<Vec<_>>()})
    }

    fn creations(tool: &FakeTool, state: &str, ade: &mut Value) {
        if state != "available" {
            ade["setup"] = tool.setup.into();
            return;
        }
        let refused = tool.cannot_create.iter();
        let refused = refused.map(|(kind, reason)| json!({"kind": kind, "reason": reason}));
        ade["creates"] = tool.creates.into();
        ade["cannot_create"] = refused.collect();
        ade["setup"] = "not_needed".into();
    }
}

fn left_of(items: &Value) -> Value {
    let items = items.as_array().into_iter().flatten();
    let items = items.map(|item| match item["state"].as_str() {
        Some("failed") => json!({"item": item["item"], "state": "not_installed"}),
        _ => item.clone(),
    });
    items.collect()
}
