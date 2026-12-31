use serde_json::{Map, Value, json};

use crate::FakeHost;
use crate::creating::Creating;
use crate::host::conversation;
use crate::talking_elsewhere::Talking;

#[derive(Clone, Debug)]
pub struct FakeSource {
    pub id: String,
    pub name: String,
    pub state: &'static str,
}

impl FakeSource {
    pub fn new(id: &str, name: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            state: "available",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FakeOtherChat {
    pub id: String,
    pub source: String,
    pub name: String,
    pub agent: String,
    pub status: &'static str,
    pub can: Vec<&'static str>,
    pub group: Option<String>,
    pub folder: Option<String>,
    more: Map<String, Value>,
    last: Option<Value>,
}

impl FakeOtherChat {
    pub fn new(source: &str, id: &str, name: &str) -> Self {
        Self {
            id: format!("{source}:{id}"),
            source: source.into(),
            name: name.into(),
            agent: "claude".into(),
            status: "idle",
            can: vec!["read"],
            group: None,
            folder: None,
            more: Map::new(),
            last: None,
        }
    }

    pub fn status(mut self, status: &'static str) -> Self {
        self.status = status;
        self
    }

    pub fn can(mut self, abilities: &[&'static str]) -> Self {
        self.can = abilities.to_vec();
        self
    }

    pub fn folder(mut self, path: &str) -> Self {
        self.folder = Some(path.into());
        self
    }

    pub fn in_background(self, agents: i64, commands: i64, others: i64) -> Self {
        let work = json!({"agents": agents, "shells": commands, "others": others});
        self.more("background_work", work)
    }

    pub fn using(self, tool: &str, detail: Option<&str>) -> Self {
        self.more("activity", json!({"tool": tool, "detail": detail}))
    }

    pub fn members(self, count: i64) -> Self {
        self.more("group_member_count", count.into())
    }

    fn more(mut self, name: &str, value: Value) -> Self {
        self.more.insert(name.into(), value);
        self
    }

    pub fn said(mut self, text: &str, at: &str) -> Self {
        self.last = Some(json!({"text": text, "date": at, "is_from_user": false}));
        self
    }

    pub fn said_sometime(mut self, text: &str) -> Self {
        self.last = Some(json!({"text": text, "is_from_user": false}));
        self
    }

    pub fn i_said(self, text: &str, at: &str) -> Self {
        self.said(text, at).last_with("is_from_user", true)
    }

    pub fn may_contain_secret(self, may_contain_secret: bool) -> Self {
        self.last_with("may_contain_secret", may_contain_secret)
    }

    fn last_with(mut self, name: &str, value: bool) -> Self {
        self.last.as_mut().expect("先說一句")[name] = value.into();
        self
    }

    pub fn group(mut self, name: &str) -> Self {
        self.group = Some(name.into());
        self
    }
}

#[derive(Default)]
pub(crate) struct Elsewhere {
    sources: Vec<FakeSource>,
    chats: Vec<FakeOtherChat>,
    lines: usize,
    keeps_sizes: bool,
    pub creating: Creating,
    pub talking: Talking,
    is_too_old: bool,
}

impl Elsewhere {
    pub fn features(&self) -> &'static [&'static str] {
        if self.is_too_old {
            &[]
        } else if self.keeps_sizes {
            &["agent_sources"]
        } else {
            &["agent_sources", "agent_terminal_fit"]
        }
    }

    pub fn is_set_up(&self) -> bool {
        !self.sources.is_empty()
    }

    pub fn has(&self, chat: &str) -> bool {
        self.chats.iter().any(|known| known.id == chat)
    }

    pub fn starts(&mut self, chat: FakeOtherChat) {
        self.chats.push(chat);
    }

    pub fn starts_a_line(&mut self) {
        self.lines += 1;
    }

    pub fn conversation(&self, asked: &Value) -> Option<String> {
        let (conversation, line) = asked["conversation"].as_str()?.rsplit_once('@')?;
        (line == self.lines.to_string()).then(|| conversation.to_owned())
    }

    pub fn preview(&self, asked: &Value) -> Option<Value> {
        let named = self.conversation(asked)?;
        let mut chats = self.chats.iter();
        let chat = chats.find(|chat| conversation(&chat.id) == named)?;
        let mut preview = chat.last.clone()?;
        preview["version"] = preview.to_string().into();
        preview["key"] = asked["key"].clone();
        preview["change"] = "whole".into();
        Some(preview)
    }

    pub fn sources(&self) -> Vec<Value> {
        let sources = self.sources.iter();
        sources
            .map(|source| json!({"id": source.id, "name": source.name, "state": source.state}))
            .collect()
    }

    pub fn agents(&self) -> Vec<Value> {
        let sources = self.sources.iter();
        let listed = sources.flat_map(|source| {
            let chats = self.chats.iter();
            let chats = chats.filter(|chat| chat.source == source.id);
            chats.map(|chat| self.agent(source, chat))
        });
        listed.collect()
    }

    fn agent(&self, source: &FakeSource, chat: &FakeOtherChat) -> Value {
        let is_available = source.state == "available";
        let mut agent = json!({
            "pane_id": chat.id, "workspace_id": "", "tab_id": "", "agent": chat.agent,
            "session_title": chat.name, "source": source.id, "source_name": source.name,
            "status": if is_available { chat.status } else { "unknown" },
            "capabilities": if is_available { &chat.can[..] } else { &[] },
        });
        if is_available {
            let more = chat.more.clone();
            agent.as_object_mut().expect("Agent").extend(more);
        }
        if let Some(group) = &chat.group {
            agent["group_name"] = group.as_str().into();
        }
        if let Some(folder) = &chat.folder {
            agent["cwd"] = folder.as_str().into();
        }
        if is_available && chat.can.contains(&"read") {
            let reference = format!("{}@{}", conversation(&chat.id), self.lines);
            agent["conversation"] = reference.into();
        }
        agent
    }
}

impl FakeHost {
    pub fn has_sources(&self, sources: impl IntoIterator<Item = FakeSource>) {
        self.records().elsewhere.sources = sources.into_iter().collect();
        self.tells_what_changed();
    }

    pub fn is_too_old_for_sources(&self) {
        self.records().elsewhere.is_too_old = true;
    }

    pub fn keeps_terminal_sizes(&self) {
        self.records().elsewhere.keeps_sizes = true;
    }

    pub fn shows_elsewhere(&self, chats: impl IntoIterator<Item = FakeOtherChat>) {
        self.records().elsewhere.chats = chats.into_iter().collect();
        self.tells_what_changed();
    }

    pub fn source_is(&self, id: &str, state: &'static str) {
        {
            let mut records = self.records();
            let mut sources = records.elsewhere.sources.iter_mut();
            let source = sources.find(|source| source.id == id);
            source.expect("有這個來源").state = state;
        }
        self.tells_what_changed();
    }
}
