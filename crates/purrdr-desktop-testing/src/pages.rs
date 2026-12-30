use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

#[derive(Default)]
pub struct FakePages(Mutex<Records>);

#[derive(Default)]
struct Records {
    outputs: HashMap<String, String>,
    pages_asked: usize,
    workflows: HashMap<String, Value>,
    are_unknown: bool,
}

impl FakePages {
    pub fn keeps_output(&self, source: &str, text: &str) {
        self.records().outputs.insert(source.into(), text.into());
    }

    pub fn loses_outputs(&self) {
        self.records().outputs.clear();
    }

    pub fn pages_asked(&self) -> usize {
        self.records().pages_asked
    }

    pub fn workflow_is(&self, run: &str, workflow: Value) {
        self.records()
            .workflows
            .insert(run.into(), json!({"run": workflow}));
    }

    pub fn workflow_is_unreadable(&self, run: &str, raw: &str) {
        self.records()
            .workflows
            .insert(run.into(), json!({"content": raw}));
    }

    pub fn are_unknown_to_the_host(&self) {
        self.records().are_unknown = true;
    }

    pub(crate) fn features(&self) -> Vec<&'static str> {
        match self.records().are_unknown {
            true => Vec::new(),
            false => vec!["workflow_parsed", "paged_tool_output"],
        }
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let mut records = self.records();
        let mut answer = match asked["type"].as_str()? {
            "conversation.tool_output" => {
                records.pages_asked += 1;
                let source = asked["source"].as_str()?;
                let from = usize::try_from(asked["offset"].as_u64()?).ok()?;
                let most = usize::try_from(asked["max_bytes"].as_u64()?).ok()?;
                match records.outputs.get(source) {
                    Some(text) if text.is_char_boundary(from) => page(text, from, most),
                    Some(_) => json!({"type": "error", "code": "invalid_message", "message": "?"}),
                    None => json!({"type": "error", "code": "transcript_absent", "message": "?"}),
                }
            }
            "transcript.workflow_run" => match records.workflows.get(asked["run_id"].as_str()?) {
                Some(known) => {
                    let checksum = known.to_string();
                    let mut answer = json!({
                        "type": "transcript.workflow_run.result", "kind": "run",
                        "checksum": checksum,
                    });
                    if asked["known_checksum"] != json!(checksum) {
                        let known = known.as_object()?.clone();
                        answer.as_object_mut()?.extend(known);
                    }
                    answer
                }
                None => json!({"type": "error", "code": "transcript_absent", "message": "?"}),
            },
            _ => return None,
        };
        answer["request_id"] = asked["request_id"].clone();
        Some(vec![answer])
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.0.lock().expect("頁面")
    }
}

fn page(text: &str, from: usize, most: usize) -> Value {
    let until = text.floor_char_boundary(from + most);
    let mut page = json!({
        "type": "conversation.tool_output.result", "text": &text[from..until],
        "offset": from, "total_bytes": text.len(),
    });
    if until < text.len() {
        page["next_offset"] = until.into();
    }
    page
}
