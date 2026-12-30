use std::collections::HashMap;

use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct FakeMessage(Value);

impl FakeMessage {
    pub fn user(id: &str, text: &str) -> Self {
        Self::new(id, "user").part(json!({"type": "text", "text": text}))
    }

    pub fn agent(id: &str, text: &str) -> Self {
        Self::new(id, "assistant").part(json!({"type": "text", "text": text}))
    }

    pub fn new(id: &str, role: &str) -> Self {
        Self(json!({"id": id, "role": role, "isSidechain": false, "parts": []}))
    }

    pub fn at(mut self, time: &str) -> Self {
        self.0["date"] = json!(time);
        self
    }

    pub fn calls(self, call: &str, tool: &str, input: &str) -> Self {
        self.part(json!({
            "type": "toolCall", "id": call, "name": format!("raw_{tool}"),
            "displayName": tool, "input": input,
        }))
    }

    pub fn returned(self, call: &str, text: &str) -> Self {
        self.part(json!({
            "type": "toolResult", "callId": call, "text": text,
            "isError": false, "truncated": false,
        }))
    }

    pub fn letters(id: &str, direction: &str, letters: &[(&str, &str, &str)]) -> Self {
        let letters = letters.iter().map(|(name, subject, body)| {
            let known = |text: &str| (!text.is_empty()).then(|| text.to_owned());
            json!({"name": known(name), "subject": known(subject), "body": body})
        });
        let letters: Vec<_> = letters.collect();
        Self::new(id, "system").part(json!({
            "type": "agentMessages", "direction": direction, "items": letters,
        }))
    }

    pub fn quiet(id: &str) -> Self {
        Self::new(id, "assistant").part(json!({"type": "quiet"}))
    }

    pub fn uploads(mut self, pictures: u64, uploads: &[(&str, &str)]) -> Self {
        let text = self.0["parts"][0]["text"].clone();
        let items = uploads
            .iter()
            .map(|(kind, path)| json!({"kind": kind, "path": path}));
        self.0["uploads"] = json!({
            "state": "found", "text": text, "image_count": pictures,
            "items": items.collect::<Vec<_>>(),
        });
        self
    }

    pub fn part(mut self, part: Value) -> Self {
        self.0["parts"].as_array_mut().expect("片段").push(part);
        self
    }
}

#[derive(Default)]
pub(crate) struct Conversations {
    written: HashMap<String, Written>,
}

#[derive(Default)]
struct Written {
    rewrites: usize,
    messages: Vec<FakeMessage>,
    progress: Option<Value>,
    suggestion: Option<Value>,
}

pub(crate) struct Reading {
    stream: Value,
    conversation: String,
    cursor: String,
    progress: Option<Value>,
    suggestion: Option<Value>,
    limit: usize,
}

impl Conversations {
    pub fn write(&mut self, conversation: &str, messages: impl IntoIterator<Item = FakeMessage>) {
        let written = self.written.entry(conversation.into()).or_default();
        written.messages.extend(messages);
    }

    pub fn rewrite(&mut self, conversation: &str, messages: impl IntoIterator<Item = FakeMessage>) {
        let written = self.written.entry(conversation.into()).or_default();
        written.rewrites += 1;
        written.suggestion = None;
        written.messages = messages.into_iter().collect();
    }

    pub fn progresses(&mut self, conversation: &str, progress: Value) {
        let written = self.written.entry(conversation.into()).or_default();
        written.progress = Some(progress);
    }

    pub fn suggests(&mut self, conversation: &str, text: Option<&str>) {
        let written = self.written.entry(conversation.into()).or_default();
        written.suggestion = Some(text.map_or_else(|| json!({}), |text| json!({"text": text})));
    }

    pub fn has(&self, conversation: &str) -> bool {
        self.written.contains_key(conversation)
    }

    pub fn open(&self, asked: &Value, named: Option<String>) -> (Value, Option<Reading>) {
        let conversation = named.unwrap_or_else(|| path(asked));
        let Some(written) = self.written.get(&conversation) else {
            let error = json!({"type": "error", "code": "transcript_absent", "message": "?"});
            return (error, None);
        };
        let page = written.since(asked["cursor"].as_str(), limit(asked));
        let reading = Reading {
            stream: asked["stream_id"].clone(),
            conversation,
            cursor: written.end(),
            progress: written.progress.clone(),
            suggestion: written.suggestion.clone(),
            limit: limit(asked),
        };
        let opened = json!({
            "type": "conversation.open.result", "stream_id": asked["stream_id"], "page": page,
        });
        (opened, Some(reading))
    }

    pub fn older(&self, asked: &Value, named: Option<String>) -> Value {
        let written = &self.written[&named.unwrap_or_else(|| path(asked))];
        let until = asked["cursor"].as_str().and_then(|at| written.place(at));
        let page = match until {
            Some(until) => {
                let from = until.saturating_sub(limit(asked));
                written.page(false, from, until, from)
            }
            None => json!({"reset": true, "messages": [], "cursor": written.end()}),
        };
        json!({"type": "conversation.older.result", "page": page})
    }

    pub fn news(&self, reading: &mut Reading) -> Option<Value> {
        let written = &self.written[&reading.conversation];
        let cursor = std::mem::replace(&mut reading.cursor, written.end());
        let progress = std::mem::replace(&mut reading.progress, written.progress.clone());
        let suggestion = std::mem::replace(&mut reading.suggestion, written.suggestion.clone());
        let is_suggesting = suggestion != reading.suggestion;
        let is_new = cursor != reading.cursor || progress != reading.progress || is_suggesting;
        is_new.then(|| {
            let mut page = written.since(Some(&cursor), reading.limit);
            if !is_suggesting && page["reset"] != true {
                page.as_object_mut().expect("一頁").remove("suggestion");
            }
            json!({"type": "conversation.update", "stream_id": reading.stream, "page": page})
        })
    }
}

impl Reading {
    pub fn is_closed_by(&self, asked: &Value) -> bool {
        self.stream == asked["stream_id"]
    }
}

impl Written {
    fn cursor(&self, place: usize) -> String {
        format!("{}:{place}", self.rewrites)
    }

    fn end(&self) -> String {
        self.cursor(self.messages.len())
    }

    fn place(&self, cursor: &str) -> Option<usize> {
        let (rewrites, place) = cursor.split_once(':')?;
        (rewrites == self.rewrites.to_string()).then(|| place.parse().ok())?
    }

    fn since(&self, cursor: Option<&str>, limit: usize) -> Value {
        let end = self.messages.len();
        let mut page = match cursor.and_then(|cursor| self.place(cursor)) {
            Some(from) => self.page(false, from, end, 0),
            None => {
                let from = end.saturating_sub(limit);
                self.page(true, from, end, from)
            }
        };
        if let Some(suggestion) = &self.suggestion {
            page["suggestion"] = suggestion.clone();
        }
        page
    }

    fn page(&self, reset: bool, from: usize, until: usize, older: usize) -> Value {
        let messages: Vec<String> = self.messages[from..until]
            .iter()
            .map(|message| message.0.to_string())
            .collect();
        let mut page = json!({"reset": reset, "messages": messages, "cursor": self.end()});
        if let Some(progress) = &self.progress {
            page["progress"] = progress.clone();
        }
        if older > 0 {
            page["older_cursor"] = json!(self.cursor(older));
        }
        page
    }
}

fn limit(asked: &Value) -> usize {
    let limit = asked["limit"].as_u64().expect("一頁幾則");
    usize::try_from(limit).expect("一頁幾則")
}

fn path(asked: &Value) -> String {
    asked["path"].as_str().unwrap_or_default().to_owned()
}
