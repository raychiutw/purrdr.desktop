use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

#[derive(Default)]
pub struct FakePages(Mutex<Records>);

#[derive(Default)]
struct Records {
    outputs: HashMap<String, String>,
    pages_asked: usize,
    workflows: HashMap<String, Value>,
    stoppable: HashSet<String>,
    stops_workflows: bool,
    running: HashMap<String, Value>,
    tells_running_output: bool,
    running_asked: usize,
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

    pub fn stops_workflows(&self) {
        self.records().stops_workflows = true;
    }

    pub fn workflow_can_be_stopped(&self, run: &str, can_be: bool) {
        let mut records = self.records();
        match can_be {
            true => records.stoppable.insert(run.into()),
            false => records.stoppable.remove(run),
        };
    }

    pub fn tells_running_output(&self) {
        self.records().tells_running_output = true;
    }

    pub fn prints(&self, call: &str, text: &str, lines: Option<u64>) {
        let output = json!({
            "state": "running", "text": text, "line_count": lines, "total_bytes": text.len(),
        });
        self.records().running.insert(call.into(), output);
    }

    pub fn prints_only_the_end_of(&self, call: &str, text: &str, lines: u64) {
        let output = json!({
            "state": "running", "text": text, "line_count": lines, "total_bytes": 9_000_000,
            "is_partial": true,
        });
        self.records().running.insert(call.into(), output);
    }

    pub fn ends(&self, call: &str, kept: Option<&str>) {
        let output = match kept {
            Some(text) => json!({
                "state": "finished", "text": text, "line_count": text.lines().count(),
                "total_bytes": text.len(),
            }),
            None => json!({"state": "finished"}),
        };
        self.records().running.insert(call.into(), output);
    }

    pub fn cannot_tell_what_is_printed(&self, call: &str) {
        self.records().running.remove(call);
    }

    pub fn running_asked(&self) -> usize {
        self.records().running_asked
    }

    pub fn are_unknown_to_the_host(&self) {
        self.records().are_unknown = true;
    }

    pub(crate) fn features(&self) -> Vec<&'static str> {
        let records = self.records();
        if records.are_unknown {
            return Vec::new();
        }
        let stops = records.stops_workflows.then_some("workflow_stop");
        let running = records
            .tells_running_output
            .then_some("running_tool_output");
        let known = ["workflow_parsed", "paged_tool_output"];
        known.into_iter().chain(stops).chain(running).collect()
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
            "conversation.running_output" => {
                records.running_asked += 1;
                let known = records.running.get(asked["call_id"].as_str()?);
                let mut answer = known.cloned().unwrap_or(json!({"state": "unsupported"}));
                answer["type"] = "conversation.running_output.result".into();
                if answer["text"].is_string() {
                    let version = answer["text"].clone();
                    if asked["known_version"] == version {
                        let kept = json!({
                            "type": answer["type"], "state": answer["state"], "version": version,
                        });
                        answer = kept;
                    } else {
                        answer["version"] = version;
                    }
                }
                answer
            }
            "transcript.workflow_run" => match records.workflows.get(asked["run_id"].as_str()?) {
                Some(known) => {
                    let checksum = known.to_string();
                    let mut answer = json!({
                        "type": "transcript.workflow_run.result", "kind": "run",
                        "checksum": checksum,
                    });
                    let run = asked["run_id"].as_str()?;
                    if records.stops_workflows {
                        answer["can_stop"] = records.stoppable.contains(run).into();
                    }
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
