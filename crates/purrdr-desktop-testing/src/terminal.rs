use std::sync::{Mutex, MutexGuard};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use tokio::sync::Notify;

type Size = (u16, u16);

#[derive(Default)]
pub struct FakeTerminal {
    records: Mutex<Records>,
    pushed: Notify,
}

#[derive(Default)]
struct Records {
    read_only: bool,
    in_use: bool,
    remembered: Option<Remembered>,
    stream: Option<Value>,
    size: Size,
    targets: Vec<String>,
    sizes: Vec<Size>,
    taken_over: usize,
    asked_by_user: Vec<bool>,
    typed: Vec<u8>,
    scrolled: Vec<String>,
    pushes: Vec<Value>,
    frames: u64,
    status_bar: Option<(u16, u16)>,
    status_bar_reads: usize,
}

#[derive(Clone)]
struct Remembered {
    size: Size,
    bytes: Vec<u8>,
    full_screen: bool,
}

impl FakeTerminal {
    pub fn is_read_only(&self) {
        self.records().read_only = true;
    }

    pub fn is_in_use(&self) {
        self.records().in_use = true;
    }

    pub fn remembers(&self, size: Size, output: impl AsRef<[u8]>) {
        self.records().remembered = Some(Remembered {
            size,
            bytes: output.as_ref().to_vec(),
            full_screen: false,
        });
    }

    pub fn remembers_full_screen(&self, size: Size, output: impl AsRef<[u8]>) {
        self.remembers(size, output);
        if let Some(remembered) = &mut self.records().remembered {
            remembered.full_screen = true;
        }
    }

    pub fn shows(&self, output: impl AsRef<[u8]>) {
        let size = self.records().size;
        self.shows_at(size, output);
    }

    pub fn shows_at(&self, size: Size, output: impl AsRef<[u8]>) {
        let mut records = self.records();
        records.frames += 1;
        let frame = json!({
            "type": "pane.terminal.frame", "stream_id": records.stream, "seq": records.frames,
            "width": size.0, "height": size.1, "full": false,
            "bytes": STANDARD.encode(output.as_ref()),
        });
        records.pushes.push(frame);
        self.pushed.notify_one();
    }

    pub fn ends(&self, ending: &str, code: Option<&str>) {
        let mut records = self.records();
        let closed = closed(records.stream.take().unwrap_or_default(), ending, code);
        records.pushes.push(closed);
        self.pushed.notify_one();
    }

    pub fn has_status_bar(&self, rows: u16, screen_rows: u16) {
        self.records().status_bar = Some((rows, screen_rows));
    }

    pub fn has_no_status_bar(&self) {
        self.records().status_bar = None;
    }

    pub fn status_bar_reads(&self) -> usize {
        self.records().status_bar_reads
    }

    pub fn is_open(&self) -> bool {
        self.records().stream.is_some()
    }

    pub fn targets(&self) -> Vec<String> {
        self.records().targets.clone()
    }

    pub fn sizes(&self) -> Vec<Size> {
        self.records().sizes.clone()
    }

    pub fn taken_over(&self) -> usize {
        self.records().taken_over
    }

    pub fn asked_by_user(&self) -> Vec<bool> {
        self.records().asked_by_user.clone()
    }

    pub fn typed(&self) -> String {
        String::from_utf8(self.records().typed.clone()).expect("輸入是 UTF-8")
    }

    pub fn take_typed(&self) -> String {
        let typed = self.typed();
        self.records().typed.clear();
        typed
    }

    pub fn scrolled(&self) -> Vec<String> {
        self.records().scrolled.clone()
    }

    pub(crate) fn reads_only(&self) -> bool {
        self.records().read_only
    }

    pub(crate) fn is_cut_off(&self) {
        let mut records = self.records();
        records.stream = None;
        records.pushes.clear();
    }

    pub(crate) async fn pushes(&self) -> Vec<Value> {
        self.pushed.notified().await;
        std::mem::take(&mut self.records().pushes)
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let mut records = self.records();
        let size = || Some((number(&asked["columns"])?, number(&asked["rows"])?));
        match asked["type"].as_str()? {
            "pane.terminal.open" => {
                let stream = asked["request_id"].clone();
                let takeover = asked["takeover"] == true;
                let refused = records.in_use && !takeover;
                records.size = size()?;
                let size = records.size;
                records.sizes.push(size);
                records.targets.push(asked["target"].as_str()?.into());
                records.taken_over += usize::from(takeover);
                records.asked_by_user.push(asked["user_opened"] == true);
                let mut answers = vec![json!({
                    "type": "pane.terminal.open.result", "request_id": stream,
                    "stream_id": stream, "read_only": records.read_only,
                })];
                if refused {
                    answers.push(closed(stream, "closed", Some("already_attached")));
                } else {
                    records.stream = Some(stream);
                }
                Some(answers)
            }
            "pane.screen_state" if asks_about_status_bar(asked) => {
                records.status_bar_reads += 1;
                let status_bar = match records.status_bar {
                    Some((rows, screen_rows)) => json!({
                        "state": "found", "bottom_rows": rows, "screen_rows": screen_rows,
                        "whole_screen": true,
                    }),
                    None => json!({"state": "unknown"}),
                };
                Some(vec![json!({
                    "type": "pane.screen_state.result", "request_id": asked["request_id"],
                    "status_bar": status_bar,
                })])
            }
            "pane.terminal.replay" => Some(replay(&asked["request_id"], &records)),
            "pane.terminal.input" => {
                assert!(!records.read_only, "唯讀裝置不該送輸入");
                records
                    .typed
                    .extend(STANDARD.decode(asked["bytes"].as_str()?).ok()?);
                Some(vec![])
            }
            "pane.terminal.resize" => {
                assert!(!records.read_only, "唯讀裝置不該改大小");
                records.size = size()?;
                let size = records.size;
                records.sizes.push(size);
                Some(vec![])
            }
            "pane.terminal.scroll" => {
                records.scrolled.push(format!(
                    "{} {} {} {},{}",
                    asked["source"].as_str()?,
                    asked["direction"].as_str()?,
                    asked["lines"],
                    asked["column"],
                    asked["row"],
                ));
                Some(vec![])
            }
            "pane.terminal.close" => {
                if records.stream.as_ref() == Some(&asked["stream_id"]) {
                    records.stream = None;
                }
                Some(vec![])
            }
            _ => None,
        }
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.records.lock().expect("終端機紀錄")
    }
}

fn number(value: &Value) -> Option<u16> {
    value.as_u64()?.try_into().ok()
}

fn closed(stream: Value, ending: &str, code: Option<&str>) -> Value {
    let mut closed = json!({"type": "pane.terminal.closed", "stream_id": stream, "ending": ending});
    if let Some(code) = code {
        closed["code"] = code.into();
    }
    closed
}

fn asks_about_status_bar(asked: &Value) -> bool {
    let wanted = asked["want"].as_array();
    wanted.is_some_and(|wanted| wanted.iter().any(|item| item == "status_bar"))
}

fn replay(request: &Value, records: &Records) -> Vec<Value> {
    let Some(remembered) = &records.remembered else {
        return vec![json!({
            "type": "error", "request_id": request, "code": "invalid_message", "message": "?",
        })];
    };
    let (width, height) = remembered.size;
    vec![
        json!({
            "type": "pane.terminal.replay.chunk", "request_id": request, "index": 0,
            "width": width, "height": height, "bytes": STANDARD.encode(&remembered.bytes),
        }),
        json!({
            "type": "pane.terminal.replay.end", "request_id": request, "chunks": 1,
            "width": width, "height": height, "history_lines": 0,
            "cursor_row": 0, "cursor_column": 0, "cursor_visible": true,
            "alt_screen": remembered.full_screen, "mouse_mode": "none",
            "mouse_encoding": "default", "application_cursor": false,
            "application_keypad": false, "bracketed_paste": false,
            "focus_reporting": false, "alternate_scroll": false, "kitty_keyboard_flags": 0,
        }),
    ]
}
