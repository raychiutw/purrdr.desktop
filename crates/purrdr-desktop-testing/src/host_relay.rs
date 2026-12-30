use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

const ADDRESS: &str = "https://relay.example";

pub struct FakeHostRelay(Mutex<Records>);

struct Records {
    address: String,
    state: &'static str,
    trouble: Option<&'static str>,
    used: Option<(String, u64, u64)>,
    is_silent: bool,
    fails: bool,
}

impl Default for FakeHostRelay {
    fn default() -> Self {
        Self(Mutex::new(Records {
            address: ADDRESS.to_owned(),
            state: "connected",
            trouble: None,
            used: None,
            is_silent: false,
            fails: false,
        }))
    }
}

impl FakeHostRelay {
    pub fn moves_to(&self, address: &str) {
        self.records().address = address.to_owned();
    }

    pub fn is(&self, state: &'static str) {
        self.records().state = state;
    }

    pub fn used(&self, date: &str, received: u64, sent: u64) {
        self.records().used = Some((date.to_owned(), received, sent));
    }

    pub fn is_silent(&self) {
        self.records().is_silent = true;
    }

    pub fn fails(&self, fails: bool) {
        self.records().fails = fails;
    }

    pub fn is_out_of_quota(&self) {
        let mut records = self.records();
        records.state = "waiting";
        records.trouble = Some("relay_quota_exhausted");
    }

    pub fn address(&self) -> String {
        self.records().address.clone()
    }

    pub(crate) fn answer(&self, asked: &Value, room: &str, app_key: &str) -> Option<Vec<Value>> {
        if asked["type"] == "relay.access" {
            let records = self.records();
            let mut answer = json!({
                "type": "relay.access.result", "request_id": asked["request_id"],
                "paired": records.state != "not_configured",
            });
            if records.state != "not_configured" {
                answer["relay_url"] = records.address.as_str().into();
                answer["room_id"] = room.into();
                answer["app_key"] = app_key.into();
            }
            return Some(vec![answer]);
        }
        if asked["type"] != "relay.status" {
            return None;
        }
        let records = self.records();
        if records.is_silent {
            return Some(Vec::new());
        }
        if records.fails {
            return Some(vec![json!({
                "type": "error", "request_id": asked["request_id"],
                "code": "internal_error", "message": "?",
            })]);
        }
        let mut answer = json!({
            "type": "relay.status.result", "request_id": asked["request_id"],
            "paired": records.state != "not_configured", "state": records.state, "apps": 0,
            "last_error": records.trouble,
        });
        if let Some((date, received, sent)) = &records.used {
            answer["usage_date"] = date.as_str().into();
            answer["messages_received_today"] = (*received).into();
            answer["messages_sent_today"] = (*sent).into();
        }
        Some(vec![answer])
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.0.lock().expect("主機的中繼")
    }
}
