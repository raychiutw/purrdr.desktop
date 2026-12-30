use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use purrdr_relay_client::Error;
use purrdr_relay_client::test_support::{
    HttpsAnswer, HttpsFailure, HttpsRequest, LinkAddress, TrafficCounter, Wire,
};
use purrdr_relay_wire::https_pairing::{AddressBinding, canonical_address};
use purrdr_relay_wire::pairing_code::{Commitment, Nonce};
use serde_json::{Value, json};

use crate::direct;
use crate::host::{CODE, FakeHost};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Certificate {
    Trusted,
    SelfSigned,
}

#[derive(Clone)]
pub(crate) struct Door {
    server: LinkAddress,
    trusted: bool,
    is_open: bool,
    is_silent: bool,
}

#[derive(Default)]
pub(crate) struct Doors {
    doors: Vec<Door>,
    key: [u8; 32],
    commitment: Option<Commitment>,
    unapproved: Option<String>,
    refusal: Option<(u16, &'static str)>,
    asked: Vec<(String, String)>,
    knocks: usize,
}

impl Doors {
    pub fn new(key: [u8; 32]) -> Self {
        Self {
            key,
            ..Self::default()
        }
    }

    pub fn listed(&self) -> Vec<LinkAddress> {
        self.doors.iter().map(|door| door.server.clone()).collect()
    }

    pub fn approve(&mut self) -> Option<String> {
        self.unapproved.take()
    }

    pub fn is_at(&self, address: &str) -> bool {
        let address = canonical_address(address);
        let mut doors = self.doors.iter();
        doors.any(|door| canonical_address(&door.server.address) == address)
    }

    fn at(&mut self, address: &str) -> Option<&mut Door> {
        let address = canonical_address(address);
        let mut doors = self.doors.iter_mut();
        doors.find(|door| canonical_address(&door.server.address) == address)
    }

    fn greets(&mut self, server: &LinkAddress) -> Result<(), HttpsFailure> {
        let key = self.key;
        let door = self.at(&server.address).filter(|door| door.is_open);
        let door = door.ok_or(HttpsFailure::Unreachable)?;
        match server.tls_fingerprint {
            Some(pinned) if pinned == key => Ok(()),
            Some(_) => Err(HttpsFailure::Changed),
            None if door.trusted => Ok(()),
            None => Err(HttpsFailure::Untrusted(key)),
        }
    }
}

impl FakeHost {
    pub fn answers_at(&self, address: &str, certificate: Certificate) {
        let mut records = self.records();
        let trusted = certificate == Certificate::Trusted;
        let key = records.doors.key;
        records.doors.doors.push(Door {
            server: LinkAddress {
                address: address.into(),
                tls_fingerprint: (!trusted).then_some(key),
            },
            trusted,
            is_open: true,
            is_silent: false,
        });
    }

    pub fn is_reachable_at(&self, address: &str, is_open: bool) {
        let mut records = self.records();
        records.doors.at(address).expect("主機的位址").is_open = is_open;
    }

    pub fn is_silent_at(&self, address: &str, is_silent: bool) {
        let mut records = self.records();
        records.doors.at(address).expect("主機的位址").is_silent = is_silent;
    }

    pub fn certificate_changes(&self) {
        self.records().doors.key = [0x5a; 32];
    }

    pub fn times_opened_over_https(&self) -> usize {
        self.records().doors.knocks
    }

    pub(crate) fn says_nothing_at(&self, server: &LinkAddress) -> bool {
        let mut records = self.records();
        records.doors.knocks += 1;
        let door = records.doors.at(&server.address);
        door.is_some_and(|door| door.is_silent)
    }

    pub fn is_no_longer_trusted_at(&self, address: &str) {
        let mut records = self.records();
        records.doors.at(address).expect("主機的位址").trusted = false;
    }

    pub fn answers_again_at(&self, address: &str) {
        let mut records = self.records();
        let key = records.doors.key;
        let door = records.doors.at(address).expect("主機的位址");
        door.is_open = true;
        door.server.tls_fingerprint = (!door.trusted).then_some(key);
    }

    pub fn changes_its_key(&self) {
        self.records().doors.key[0] ^= 0xff;
    }

    pub fn fingerprint(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.records().doors.key)
    }

    pub fn refuses_the_code(&self, refusal: impl Into<Option<(u16, &'static str)>>) {
        self.records().doors.refusal = refusal.into();
    }

    pub fn asked_over_https(&self) -> Vec<(String, String)> {
        let mut asked = self.records().doors.asked.clone();
        asked.dedup();
        asked
    }

    pub(crate) fn hears_https(
        &self,
        server: &LinkAddress,
        request: &HttpsRequest,
    ) -> Result<HttpsAnswer, HttpsFailure> {
        if self.is_offline() {
            return Err(HttpsFailure::Unreachable);
        }
        self.records().doors.greets(server)?;
        let asked = format!("{} {}", request.method, request.path);
        let place = (server.address.clone(), asked.clone());
        self.records().doors.asked.push(place);
        let body = request.body.as_deref().unwrap_or("null");
        let body: Value = serde_json::from_str(body).expect("JSON");
        let token = request.device_token.as_deref().unwrap_or_default();
        Ok(match asked.as_str() {
            "GET /v1/pair" => answer(405, Value::Null),
            "POST /v1/pair" => self.issues_a_token(&body),
            "POST /v1/pair/reveal" => self.computes_the_code(server, &body),
            "GET /v1/pair/status" => self.tells_the_decision(token),
            "POST /v1/revoke" => {
                self.forgets(token);
                answer(204, Value::Null)
            }
            _ => panic!("沒預期的請求:{asked}"),
        })
    }

    fn issues_a_token(&self, body: &Value) -> HttpsAnswer {
        let refusal = self.records().doors.refusal;
        let refusal =
            refusal.or((body["pairing_code"] != CODE).then_some((401, "pairing_code_invalid")));
        if let Some((status, code)) = refusal {
            return answer(
                status,
                json!({"type": "error", "code": code, "message": "?"}),
            );
        }
        self.nobody_decided_yet();
        let mut records = self.records();
        records.requests += 1;
        records.device_name = body["device_name"].as_str().map(str::to_owned);
        records.doors.commitment = serde_json::from_value(body["commitment"].clone()).ok();
        let token = records.new_token();
        records.doors.unapproved = Some(token.clone());
        let approval = json!({"status": "pending", "host_nonce": nonce().to_hex()});
        answer(
            200,
            json!({
                "device_id": "d", "device_token": token, "read_only": false, "approval": approval,
            }),
        )
    }

    fn computes_the_code(&self, server: &LinkAddress, body: &Value) -> HttpsAnswer {
        let binding = AddressBinding::new(&server.address, server.tls_fingerprint.as_ref());
        let binding = binding.expect("位址");
        let device_nonce = body["device_nonce"].as_str().and_then(Nonce::from_hex);
        let device_nonce = device_nonce.expect("亂數");
        let mut records = self.records();
        let commitment = records.doors.commitment.as_ref().expect("承諾");
        assert!(commitment.equals(&binding.commitment(&device_nonce)));
        records.code = Some(binding.verification_code(&device_nonce, &nonce()));
        records.waiting = true;
        answer(200, json!({"status": "pending"}))
    }

    fn tells_the_decision(&self, token: &str) -> HttpsAnswer {
        let status = if self.knows(token) {
            "approved"
        } else {
            self.refused_or_pending()
        };
        if status != "pending" {
            self.records().waiting = false;
        }
        answer(200, json!({"status": status}))
    }

    fn forgets(&self, token: &str) {
        let mut records = self.records();
        records.waiting = false;
        records.doors.unapproved = None;
        records.tokens.retain(|known| known != token);
    }

    pub(crate) fn opens_over_https(
        &self,
        server: &LinkAddress,
        token: String,
        traffic: TrafficCounter,
    ) -> Result<Wire<String>, Error> {
        if self.is_offline() {
            return Err(Error::HostUnreachable);
        }
        self.records().doors.greets(server)?;
        Ok(direct::line_to(self.clone(), token, traffic))
    }
}

fn nonce() -> Nonce {
    Nonce::from_bytes([0x21; 32])
}

fn answer(status: u16, body: Value) -> HttpsAnswer {
    HttpsAnswer {
        status,
        body: body.to_string(),
        retry_after: None,
    }
}
