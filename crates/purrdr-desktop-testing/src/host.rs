use std::sync::{Arc, Mutex, MutexGuard};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ml_kem::ml_kem_768::EncapsulationKey;
use purrdr_relay_client::Client;
use purrdr_relay_client::test_support::{BoxFuture, Connector, Dial, DialError, Incoming, Wire};
use purrdr_relay_wire::frame::{Frame, FrameDecoder, encode};
use purrdr_relay_wire::negotiation::{SUITE_MLKEM768_NKPSK0, prologue, protocol_name};
use purrdr_relay_wire::pairing_code::{Commitment, Nonce, verification_code};
use purrdr_relay_wire::pairing_wire::{
    FailureReason, PairingReveal, PairingStatus, host_fingerprint, pair_link,
};
use purrdr_relay_wire::resume::reply_json;
use serde_json::{Value, json};
use snow::{Builder, TransportState};
use tokio::sync::{mpsc, watch};

pub const PAIRING_KEY: &str = "a0a1a2a3a4a5a6a7a8a9aaabacadaeaf202122232425262728292a2b2c2d2e2f";
pub const APP_KEY: &str = "b0a1a2a3a4a5a6a7a8a9aaabacadaeaf202122232425262728292a2b2c2d2e2f";
pub const TOKEN: &str = "made-up-device-token";
const ROOM: &str = "630dcd2966c4336691125448bbb25b4ff412a49c732db2c8abc1b8581bd710dd";
const QUEUE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    AskForApproval,
    ApproveWhileCancelling,
    Refuse(FailureReason),
    OldVersion,
    Offline,
    Unreachable(DialError),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Decision {
    None,
    Approve,
    Deny,
    Expire,
}

struct Records {
    reply: Reply,
    code: Option<String>,
    device_name: Option<String>,
    devices: usize,
    requests: usize,
    waiting: bool,
    dials: usize,
}

#[derive(Clone)]
pub struct FakeHost(Arc<Shared>);

struct Shared {
    private_key: Vec<u8>,
    public_key: [u8; 32],
    records: Mutex<Records>,
    decision: watch::Sender<Decision>,
}

impl Default for FakeHost {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeHost {
    pub fn new() -> Self {
        let keys = noise().generate_keypair().expect("主機金鑰");
        Self(Arc::new(Shared {
            private_key: keys.private,
            public_key: keys.public.try_into().expect("公鑰長度"),
            records: Mutex::new(Records {
                reply: Reply::AskForApproval,
                code: None,
                device_name: None,
                devices: 0,
                requests: 0,
                waiting: false,
                dials: 0,
            }),
            decision: watch::channel(Decision::None).0,
        }))
    }

    pub fn client(&self) -> Client {
        Client::with_connector(Arc::new(self.clone()))
    }

    pub fn link(&self) -> String {
        link(&host_fingerprint(&self.0.public_key))
    }

    pub fn link_to_another_host(&self) -> String {
        link(&host_fingerprint(&[9; 32]))
    }

    pub fn replies(&self, reply: Reply) {
        self.records().reply = reply;
    }

    pub fn code(&self) -> Option<String> {
        self.records().code.clone()
    }

    pub fn device_name(&self) -> Option<String> {
        self.records().device_name.clone()
    }

    pub fn devices(&self) -> usize {
        self.records().devices
    }

    pub fn requests(&self) -> usize {
        self.records().requests
    }

    pub fn is_waiting(&self) -> bool {
        self.records().waiting
    }

    pub fn dials(&self) -> usize {
        self.records().dials
    }

    pub fn approve(&self) {
        self.0.decision.send_replace(Decision::Approve);
    }

    pub fn deny(&self) {
        self.0.decision.send_replace(Decision::Deny);
    }

    pub fn expire(&self) {
        self.0.decision.send_replace(Decision::Expire);
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.0.records.lock().expect("主機紀錄")
    }

    async fn serve(self, mut line: Line, reply: Reply) -> Option<()> {
        if reply == Reply::Offline {
            line.notice(r#"{"type":"peer","state":"down"}"#).await?;
            return None;
        }
        line.notice(r#"{"type":"peer","state":"up"}"#).await?;
        let mut app = line.accept(&self.0).await?;
        match app.receive().await? {
            Frame::PairingRequest(request) => {
                {
                    let mut records = self.records();
                    records.requests += 1;
                    records.device_name = Some(request.device_name);
                }
                self.pair(app, request.commitment?, reply).await
            }
            Frame::Auth(token) => {
                assert_eq!(token, TOKEN);
                self.revoke(app).await
            }
            _ => None,
        }
    }

    async fn pair(self, mut app: App, commitment: Commitment, reply: Reply) -> Option<()> {
        let expires_at = "2026-12-24T10:10:00Z".to_owned();
        match reply {
            Reply::Refuse(reason) => {
                let retry_after_ms = None;
                return app
                    .status(PairingStatus::Failed {
                        reason,
                        retry_after_ms,
                    })
                    .await;
            }
            Reply::OldVersion => {
                return app
                    .status(PairingStatus::Pending {
                        verification_code: "111111".into(),
                        expires_at,
                        approval_id: None,
                    })
                    .await;
            }
            _ => {}
        }
        let mut nonce = [0x21; 32];
        nonce[0] = u8::try_from(self.requests()).ok()?;
        app.status(PairingStatus::AwaitingReveal {
            host_nonce: Nonce::from_bytes(nonce),
            expires_at,
            approval_id: None,
        })
        .await?;
        let Frame::PairingReveal(PairingReveal { device_nonce }) = app.receive().await? else {
            return None;
        };
        assert!(commitment.matches(&app.handshake_hash, &device_nonce));
        let host_nonce = Nonce::from_bytes(nonce);
        let code = verification_code(&app.handshake_hash, &device_nonce, &host_nonce);
        self.0.decision.send_replace(Decision::None);
        {
            let mut records = self.records();
            records.code = Some(code);
            records.waiting = true;
        }
        let mut decided = self.0.decision.subscribe();
        let decision = tokio::select! {
            frame = app.receive() => match frame {
                Some(Frame::Close { .. }) if reply == Reply::ApproveWhileCancelling => Decision::Approve,
                _ => Decision::None,
            },
            decision = decided.wait_for(|decision| *decision != Decision::None) => *decision.ok()?,
        };
        self.records().waiting = false;
        match decision {
            Decision::None => None,
            Decision::Deny => app.status(PairingStatus::Denied).await,
            Decision::Expire => app.status(PairingStatus::Expired).await,
            Decision::Approve => {
                self.records().devices += 1;
                app.status(PairingStatus::ApprovedWithToken {
                    device_token: TOKEN.into(),
                    app_key: Some(APP_KEY.into()),
                })
                .await
            }
        }
    }

    async fn revoke(self, mut app: App) -> Option<()> {
        let Frame::Resume(_) = app.receive().await? else {
            return None;
        };
        app.send(Frame::ResumeReply(reply_json(false, 0))).await?;
        let hello = app.request().await?;
        app.say(
            1,
            json!({
                "type": "welcome", "request_id": hello["request_id"], "protocol_version": 1,
                "host_service_version": "0.30.0", "read_only": false, "features": [],
                "herdr": {"version": "0.9.5", "protocol": 1, "capabilities": []},
            }),
        )
        .await?;
        let asked = app.request().await?;
        assert_eq!(asked["type"], "device.revoke_self");
        self.records().devices -= 1;
        let id = &asked["request_id"];
        app.say(
            2,
            json!({"type": "device.revoke_self.result", "request_id": id, "device_id": "d"}),
        )
        .await?;
        while app.receive().await.is_some() {}
        None
    }
}

impl Connector for FakeHost {
    fn connect(&self, dial: Dial) -> BoxFuture<'_, Result<Wire, DialError>> {
        assert_eq!(
            (dial.relay_url.as_str(), dial.room.as_str()),
            ("https://relay.example", ROOM)
        );
        assert!([PAIRING_KEY, APP_KEY].contains(&dial.app_key.as_str()));
        let reply = {
            let mut records = self.records();
            records.dials += 1;
            records.reply
        };
        let host = self.clone();
        Box::pin(async move {
            if let Reply::Unreachable(error) = reply {
                return Err(error);
            }
            let (to_app, incoming) = mpsc::channel(QUEUE);
            let (outgoing, from_app) = mpsc::channel(QUEUE);
            tokio::spawn(host.serve(Line { to_app, from_app }, reply));
            Ok(Wire { incoming, outgoing })
        })
    }
}

struct Line {
    to_app: mpsc::Sender<Incoming>,
    from_app: mpsc::Receiver<Vec<u8>>,
}

impl Line {
    async fn notice(&mut self, text: &str) -> Option<()> {
        self.to_app.send(Incoming::Text(text.into())).await.ok()
    }

    async fn accept(mut self, keys: &Shared) -> Option<App> {
        let hello: Value = serde_json::from_slice(&self.from_app.recv().await?).ok()?;
        let offered: Vec<String> = serde_json::from_value(hello["suites"].clone()).ok()?;
        let kem_public = STANDARD.decode(hello["kem_public_key"].as_str()?).ok()?;
        let key = EncapsulationKey::new(&kem_public.as_slice().try_into().ok()?).ok()?;
        let (ciphertext, shared) = key.encapsulate_deterministic(&[7; 32].into());
        let reply = json!({
            "v": 1, "suite": SUITE_MLKEM768_NKPSK0,
            "kem_ciphertext": STANDARD.encode(ciphertext),
            "host_public_key": hex(&keys.public_key),
        });
        let reply = Incoming::Binary(reply.to_string().into_bytes());
        self.to_app.send(reply).await.ok()?;
        let psk: [u8; 32] = shared.as_slice().try_into().ok()?;
        let bound = prologue(1, &offered, SUITE_MLKEM768_NKPSK0, &kem_public, &ciphertext);
        let mut handshake = noise()
            .local_private_key(&keys.private_key)
            .and_then(|builder| builder.psk(0, &psk))
            .and_then(|builder| builder.prologue(&bound))
            .and_then(|builder| builder.build_responder())
            .ok()?;
        let mut buffer = [0; 256];
        let message = self.from_app.recv().await?;
        handshake.read_message(&message, &mut buffer).ok()?;
        let length = handshake.write_message(&[], &mut buffer).ok()?;
        let answer = Incoming::Binary(buffer[..length].to_vec());
        self.to_app.send(answer).await.ok()?;
        Some(App {
            line: self,
            handshake_hash: handshake.get_handshake_hash().try_into().ok()?,
            transport: handshake.into_transport_mode().ok()?,
            decoder: FrameDecoder::default(),
        })
    }
}

struct App {
    line: Line,
    handshake_hash: [u8; 32],
    transport: TransportState,
    decoder: FrameDecoder,
}

impl App {
    async fn send(&mut self, frame: Frame) -> Option<()> {
        for plaintext in encode(&frame) {
            let mut ciphertext = vec![0; plaintext.len() + 16];
            self.transport
                .write_message(&plaintext, &mut ciphertext)
                .ok()?;
            let message = Incoming::Binary(ciphertext);
            self.line.to_app.send(message).await.ok()?;
        }
        Some(())
    }

    async fn status(&mut self, status: PairingStatus) -> Option<()> {
        self.send(Frame::PairingStatus(status)).await
    }

    async fn say(&mut self, seq: u64, message: Value) -> Option<()> {
        let text = message.to_string();
        self.send(Frame::Sequenced { seq, text }).await
    }

    async fn receive(&mut self) -> Option<Frame> {
        loop {
            let ciphertext = self.line.from_app.recv().await?;
            let mut plaintext = vec![0; ciphertext.len()];
            let length = self
                .transport
                .read_message(&ciphertext, &mut plaintext)
                .ok()?;
            match self.decoder.decode(&plaintext[..length]).ok()? {
                Some(Frame::Ping) => self.send(Frame::Pong).await?,
                Some(Frame::Pong | Frame::Ack(_)) | None => {}
                Some(frame) => return Some(frame),
            }
        }
    }

    async fn request(&mut self) -> Option<Value> {
        match self.receive().await? {
            Frame::Sequenced { text, .. } => serde_json::from_str(&text).ok(),
            _ => None,
        }
    }
}

fn noise() -> Builder<'static> {
    let name = protocol_name(SUITE_MLKEM768_NKPSK0).expect("協定名稱");
    Builder::new(name.parse().expect("協定參數"))
}

fn link(fingerprint: &str) -> String {
    let relay = (ROOM, fingerprint, "https://relay.example", PAIRING_KEY);
    pair_link("purrdr", "", "K7QM-2XPA", Some(relay))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
