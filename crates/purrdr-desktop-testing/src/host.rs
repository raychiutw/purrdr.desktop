use std::collections::BTreeMap;
use std::future::pending;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ml_kem::ml_kem_768::EncapsulationKey;
use purrdr_relay_client::test_support::{
    BoxFuture, Caller, Connector, Deadline, Dial, DialError, HostTask, HttpsAnswer, HttpsFailure,
    HttpsRequest, Incoming, LinkAddress, Place, SshPlace, SshReach, TaskOutput, TrafficCounter,
    Wire,
};
use purrdr_relay_client::{Client, Error, SshDestination, SshHostKey, ThisComputer};
use purrdr_relay_wire::close::UNAUTHORIZED_CLOSE_CODE;
use purrdr_relay_wire::device_link::device_link;
use purrdr_relay_wire::frame::{Frame, FrameDecoder, encode};
use purrdr_relay_wire::negotiation::{SUITE_MLKEM768_NKPSK0, prologue, protocol_name};
use purrdr_relay_wire::pairing_code::{Commitment, Nonce, verification_code};
use purrdr_relay_wire::pairing_wire::{
    FailureReason, PairingReveal, PairingStatus, host_fingerprint,
};
use purrdr_relay_wire::resume::reply_json;
use serde_json::{Value, json};
use snow::{Builder, TransportState};
use tokio::sync::{mpsc, watch};
use tokio::time::sleep;

use crate::conversation::{Conversations, FakeMessage, Reading};
use crate::direct::{DirectLine, HostHere};
use crate::elsewhere::Elsewhere;
use crate::https::Doors;
use crate::ssh::HostsOverSsh;
use crate::workspaces::{Built, HOME, agents, said_beside};
use crate::{
    FakeAgent, FakeChanges, FakeFileManagement, FakeFiles, FakeHostRelay, FakeNewDevices,
    FakeNotes, FakePages, FakeRequests, FakeShells, FakeTerminal, FakeUpkeep, FakeUsage,
};

pub const PAIRING_KEY: &str = "a0a1a2a3a4a5a6a7a8a9aaabacadaeaf202122232425262728292a2b2c2d2e2f";
pub const APP_KEY: &str = "b0a1a2a3a4a5a6a7a8a9aaabacadaeaf202122232425262728292a2b2c2d2e2f";
pub const TOKEN: &str = "made-up-device-token";
pub(crate) const CODE: &str = "K7QM-2XPA";
pub(crate) const VERSION: &str = "0.30.0";
const PINGS_EVERY: Duration = Duration::from_secs(15);
const FIRST_ROOM: &str = "630dcd2966c4336691125448bbb25b4ff412a49c732db2c8abc1b8581bd710dd";
const QUEUE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    AskForApproval,
    ApproveWhileCancelling,
    LoseTheLineWhileCancelling,
    Refuse(FailureReason),
    OldVersion,
    Offline,
    Silent,
    Unreachable(DialError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Herdr {
    Running,
    NotInstalled,
    NotRunning,
}

#[derive(Clone, Debug)]
pub struct FakeChat {
    pub tab: String,
    pub pane: String,
    pub name: String,
    pub workspace: String,
    pub agent: String,
    pub status: &'static str,
    pub conversation: String,
    pub last: Option<(String, String)>,
    pub last_is_mine: bool,
    pub may_contain_secret: Option<bool>,
}

impl FakeChat {
    pub fn new(tab: &str, name: &str) -> Self {
        Self {
            tab: tab.into(),
            pane: format!("{tab}-pane"),
            name: name.into(),
            workspace: "payments".into(),
            agent: "claude".into(),
            status: "idle",
            conversation: conversation(tab),
            last: None,
            last_is_mine: false,
            may_contain_secret: None,
        }
    }

    pub fn workspace(mut self, workspace: &str) -> Self {
        self.workspace = workspace.into();
        self
    }

    pub fn status(mut self, status: &'static str) -> Self {
        self.status = status;
        self
    }

    pub fn said(mut self, text: &str, at: &str) -> Self {
        self.last = Some((text.into(), at.into()));
        self
    }

    pub fn may_contain_secret(mut self, may_contain_secret: bool) -> Self {
        self.may_contain_secret = Some(may_contain_secret);
        self
    }

    pub fn i_said(mut self, text: &str, at: &str) -> Self {
        self.last_is_mine = true;
        self.said(text, at)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Decision {
    None,
    Approve,
    Deny,
    Expire,
    HangUp,
}

pub(crate) struct Records {
    reply: Reply,
    pub code: Option<String>,
    pub device_name: Option<String>,
    pub tokens: Vec<String>,
    approved: usize,
    pub herdr: Herdr,
    pub version: &'static str,
    os: Option<&'static str>,
    pub chats: Vec<FakeChat>,
    pub built: Built,
    pub elsewhere: Elsewhere,
    pub conversations: Conversations,
    reads_conversations: bool,
    reading_now: usize,
    times_read: usize,
    times_listed: usize,
    asked: BTreeMap<String, usize>,
    held: Vec<&'static str>,
    takes_lines_back: bool,
    heard: u64,
    lines: usize,
    stays_in_touch: bool,
    pub requests: usize,
    pub waiting: bool,
    dials: usize,
    pub meters: Vec<TrafficCounter>,
    refusals: Vec<(&'static str, &'static str)>,
    service: Option<String>,
    pub doors: Doors,
}

impl Records {
    fn holds_back(&self, asked: &Value) -> bool {
        self.held.iter().any(|held| asked["type"] == *held)
    }

    pub fn new_token(&mut self) -> String {
        self.approved += 1;
        match self.approved {
            1 => TOKEN.to_owned(),
            number => format!("{TOKEN}-{number}"),
        }
    }

    fn approved(&mut self) -> String {
        let token = self.new_token();
        self.tokens.push(token.clone());
        token
    }
}

#[derive(Clone)]
pub struct FakeHost(Arc<Shared>);

struct Shared {
    room: String,
    private_key: Vec<u8>,
    public_key: [u8; 32],
    records: Mutex<Records>,
    decision: watch::Sender<Decision>,
    changed: watch::Sender<()>,
    newest_relayed: watch::Sender<usize>,
    terminal: FakeTerminal,
    requests: FakeRequests,
    agent: FakeAgent,
    notes: FakeNotes,
    files: FakeFiles,
    changes: FakeChanges,
    pages: FakePages,
    upkeep: FakeUpkeep,
    usage: FakeUsage,
    relay: FakeHostRelay,
    new_devices: FakeNewDevices,
    managed_files: FakeFileManagement,
    shells: FakeShells,
}

#[derive(Clone, Default)]
pub struct Relay {
    hosts: Arc<Mutex<Vec<FakeHost>>>,
    here: HostHere,
    ssh: HostsOverSsh,
}

impl Relay {
    pub fn add_host(&self) -> FakeHost {
        let mut hosts = self.hosts.lock().expect("主機");
        let room = match hosts.len() {
            0 => FIRST_ROOM.to_owned(),
            number => format!("{number:064x}"),
        };
        let host = FakeHost::new(room);
        hosts.push(host.clone());
        host
    }

    pub fn asked(&self) -> BTreeMap<String, usize> {
        let mut all = BTreeMap::new();
        for host in self.hosts.lock().expect("主機").iter() {
            for (kind, times) in &host.records().asked {
                *all.entry(kind.clone()).or_default() += times;
            }
        }
        all
    }

    pub fn here(&self) -> &HostHere {
        &self.here
    }

    pub fn ssh(&self) -> &HostsOverSsh {
        &self.ssh
    }

    fn host_at(&self, server: &LinkAddress) -> Option<FakeHost> {
        let hosts = self.hosts.lock().expect("主機");
        let mut hosts = hosts.iter();
        let host = hosts.find(|host| host.records().doors.is_at(&server.address))?;
        Some(host.clone())
    }

    pub fn client(&self) -> Client {
        Client::with_connector(Arc::new(self.clone()))
    }
}

impl FakeHost {
    fn new(room: String) -> Self {
        let keys = noise().generate_keypair().expect("主機金鑰");
        let public_key: [u8; 32] = keys.public.try_into().expect("公鑰長度");
        Self(Arc::new(Shared {
            room,
            private_key: keys.private,
            public_key,
            records: Mutex::new(Records {
                reply: Reply::AskForApproval,
                code: None,
                device_name: None,
                tokens: Vec::new(),
                approved: 0,
                herdr: Herdr::Running,
                version: VERSION,
                os: None,
                chats: Vec::new(),
                built: Built::default(),
                elsewhere: Elsewhere::default(),
                conversations: Conversations::default(),
                reads_conversations: true,
                reading_now: 0,
                times_read: 0,
                times_listed: 0,
                asked: BTreeMap::new(),
                held: Vec::new(),
                takes_lines_back: false,
                heard: 0,
                lines: 0,
                stays_in_touch: false,
                requests: 0,
                waiting: false,
                dials: 0,
                meters: Vec::new(),
                refusals: Vec::new(),
                service: None,
                doors: Doors::new(public_key),
            }),
            decision: watch::channel(Decision::None).0,
            changed: watch::channel(()).0,
            newest_relayed: watch::channel(0).0,
            terminal: FakeTerminal::default(),
            requests: FakeRequests::default(),
            agent: FakeAgent::default(),
            notes: FakeNotes::default(),
            files: FakeFiles::default(),
            changes: FakeChanges::default(),
            pages: FakePages::default(),
            upkeep: FakeUpkeep::default(),
            usage: FakeUsage::default(),
            relay: FakeHostRelay::default(),
            new_devices: FakeNewDevices::default(),
            managed_files: FakeFileManagement::default(),
            shells: FakeShells::default(),
        }))
    }

    pub fn terminal(&self) -> &FakeTerminal {
        &self.0.terminal
    }

    pub fn agent_requests(&self) -> &FakeRequests {
        &self.0.requests
    }

    pub fn notes(&self) -> &FakeNotes {
        &self.0.notes
    }

    pub fn files(&self) -> &FakeFiles {
        &self.0.files
    }

    pub fn pages(&self) -> &FakePages {
        &self.0.pages
    }

    pub fn changes(&self) -> &FakeChanges {
        &self.0.changes
    }

    pub fn agent(&self) -> &FakeAgent {
        &self.0.agent
    }

    pub fn upkeep(&self) -> &FakeUpkeep {
        &self.0.upkeep
    }

    pub fn usage(&self) -> &FakeUsage {
        &self.0.usage
    }

    pub fn relay(&self) -> &FakeHostRelay {
        &self.0.relay
    }

    pub fn new_devices(&self) -> &FakeNewDevices {
        &self.0.new_devices
    }

    pub fn managed_files(&self) -> &FakeFileManagement {
        &self.0.managed_files
    }

    pub fn shells(&self) -> &FakeShells {
        &self.0.shells
    }

    pub fn link(&self) -> String {
        let addresses = self.records().doors.listed();
        let fingerprint = host_fingerprint(&self.0.public_key);
        link(
            &addresses,
            Some((&self.0.room, &fingerprint, &self.relay().address())),
        )
    }

    pub fn link_without_a_relay(&self) -> String {
        link(&self.records().doors.listed(), None)
    }

    pub fn link_to_another_host(&self) -> String {
        let fingerprint = host_fingerprint(&[9; 32]);
        link(
            &[],
            Some((&self.0.room, &fingerprint, &self.relay().address())),
        )
    }

    pub fn credentials_kept_by_0_1_0(&self) -> String {
        let token = format!("{TOKEN}-from-0.1.0-{}", self.0.room);
        self.records().tokens.push(token.clone());
        json!({
            "app_key": APP_KEY,
            "device_token": token,
            "host_fingerprint": host_fingerprint(&self.0.public_key),
            "relay_url": self.relay().address(),
            "room": self.0.room,
            "version": 1,
        })
        .to_string()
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
        self.records().tokens.len()
    }

    pub fn tokens(&self) -> Vec<String> {
        self.records().tokens.clone()
    }

    pub fn shows(&self, chats: impl IntoIterator<Item = FakeChat>) {
        self.records().chats = chats.into_iter().collect();
        self.0.changed.send_replace(());
    }

    pub fn times_listed(&self) -> usize {
        self.records().times_listed
    }

    pub fn holds(&self, asked: &'static str) {
        self.records().held.push(asked);
    }

    pub fn answers_again(&self, asked: &str) {
        self.records().held.retain(|held| *held != asked);
        self.0.changed.send_replace(());
    }

    pub fn takes_lines_back(&self) {
        self.records().takes_lines_back = true;
    }

    pub fn holds_lists(&self) {
        self.holds("agents.list");
    }

    pub fn answers_lists(&self) {
        self.answers_again("agents.list");
    }

    pub fn writes(&self, tab: &str, messages: impl IntoIterator<Item = FakeMessage>) {
        let conversation = conversation(tab);
        self.records().conversations.write(&conversation, messages);
        self.0.changed.send_replace(());
    }

    pub fn lists_todos<'a>(&self, tab: &str, todos: impl IntoIterator<Item = (&'a str, &'a str)>) {
        let todos = todos.into_iter();
        let todos = todos.map(|(text, status)| json!({"text": text, "status": status}));
        let todos: Vec<_> = todos.collect();
        self.progresses(tab, json!({"todos": todos, "todos_known": true}));
    }

    pub fn sees_no_todos_yet(&self, tab: &str) {
        self.progresses(tab, json!({"todos_known": true}));
    }

    pub(crate) fn tells_news(&self) {
        self.0.changed.send_replace(());
    }

    pub(crate) fn progresses(&self, tab: &str, progress: Value) {
        let conversation = conversation(tab);
        self.records()
            .conversations
            .progresses(&conversation, progress);
        self.0.changed.send_replace(());
    }

    pub fn writes_agent(
        &self,
        tab: &str,
        call: &str,
        messages: impl IntoIterator<Item = FakeMessage>,
    ) {
        let conversation = agent_conversation(&json!(conversation(tab)), &json!(call));
        self.records().conversations.write(&conversation, messages);
        self.0.changed.send_replace(());
    }

    pub fn rewrites(&self, tab: &str, messages: impl IntoIterator<Item = FakeMessage>) {
        let conversation = conversation(tab);
        self.records()
            .conversations
            .rewrite(&conversation, messages);
        self.0.changed.send_replace(());
    }

    pub fn cannot_read_conversations(&self) {
        self.records().reads_conversations = false;
    }

    pub fn reads_conversations(&self) {
        self.records().reads_conversations = true;
    }

    pub fn moves(&self, received: usize, sent: usize) {
        let records = self.records();
        let meter = records.meters.last().expect("連線");
        meter.received(received);
        meter.sent(sent);
    }

    pub fn open_conversations(&self) -> usize {
        self.records().reading_now
    }

    pub fn times_read(&self) -> usize {
        self.records().times_read
    }

    pub fn identifies_as(&self, service: &str) {
        self.records().service = Some(service.into());
    }

    pub(crate) fn starts_over(&self) {
        let mut records = self.records();
        records.tokens.clear();
        records.service = records
            .service
            .take()
            .map(|service| format!("{service} again"));
        drop(records);
        self.comes_back();
    }

    pub fn does_not_say_which_it_is(&self) {
        self.records().service = None;
    }

    pub fn herdr(&self, herdr: Herdr) {
        self.records().herdr = herdr;
        self.0.changed.send_replace(());
    }

    pub fn refuses(&self, asked: &'static str, code: &'static str) {
        self.records().refusals.push((asked, code));
    }

    pub fn accepts(&self, asked: &'static str) {
        self.records().refusals.retain(|(kind, _)| *kind != asked);
    }

    pub fn is_version(&self, version: &'static str) {
        self.records().version = version;
    }

    pub fn runs(&self, os: &'static str) {
        self.records().os = Some(os);
    }

    pub(crate) fn tells_what_changed(&self) {
        self.0.changed.send_replace(());
    }

    pub fn goes_offline(&self) {
        self.replies(Reply::Offline);
        self.0.changed.send_replace(());
    }

    pub fn falls_silent(&self) {
        self.replies(Reply::Silent);
        self.0.changed.send_replace(());
    }

    pub fn stays_in_touch(&self) {
        self.records().stays_in_touch = true;
        self.tells_what_changed();
    }

    pub fn comes_back(&self) {
        self.replies(Reply::AskForApproval);
    }

    pub fn removes_every_device(&self) {
        self.records().tokens.clear();
        self.0.changed.send_replace(());
    }

    pub fn lines(&self) -> usize {
        self.records().lines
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
        {
            let mut records = self.records();
            let token = records.doors.approve();
            records.tokens.extend(token);
        }
        self.0.decision.send_replace(Decision::Approve);
    }

    pub fn deny(&self) {
        self.0.decision.send_replace(Decision::Deny);
    }

    pub fn expire(&self) {
        self.0.decision.send_replace(Decision::Expire);
    }

    pub fn hangs_up_while_waiting(&self) {
        self.0.decision.send_replace(Decision::HangUp);
    }

    pub(crate) fn nobody_decided_yet(&self) {
        self.0.decision.send_replace(Decision::None);
    }

    pub(crate) fn refused_or_pending(&self) -> &'static str {
        match *self.0.decision.borrow() {
            Decision::Deny => "denied",
            Decision::Expire => "expired",
            Decision::None | Decision::Approve | Decision::HangUp => "pending",
        }
    }

    pub(crate) fn records(&self) -> MutexGuard<'_, Records> {
        self.0.records.lock().expect("主機紀錄")
    }

    async fn serve(self, mut line: Line, reply: Reply) -> Option<()> {
        if reply == Reply::Offline {
            line.notice(r#"{"type":"peer","state":"down"}"#).await?;
            return None;
        }
        line.notice(r#"{"type":"peer","state":"up"}"#).await?;
        if reply == Reply::Silent {
            pending::<()>().await;
        }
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
                let Frame::Resume(asked) = app.receive().await? else {
                    return None;
                };
                {
                    let records = self.records();
                    if records.takes_lines_back && asked.last_received_seq > 0 {
                        app.said = asked.last_received_seq;
                        app.heard = records.heard;
                        app.goes_on = true;
                    }
                }
                self.answers(Talking::Relayed(Box::new(app)), &token).await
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
        self.nobody_decided_yet();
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
            Decision::None if reply == Reply::LoseTheLineWhileCancelling => None,
            Decision::None => {
                while app.receive().await.is_some() {}
                None
            }
            Decision::HangUp => None,
            Decision::Deny => app.status(PairingStatus::Denied).await,
            Decision::Expire => app.status(PairingStatus::Expired).await,
            Decision::Approve => {
                let device_token = self.records().approved();
                app.status(PairingStatus::ApprovedWithToken {
                    device_token,
                    app_key: Some(APP_KEY.into()),
                })
                .await?;
                app.receive().await.map(|_| ())
            }
        }
    }

    pub(crate) fn is_offline(&self) -> bool {
        self.records().reply == Reply::Offline
    }

    pub(crate) fn joins(&self, device_name: String) -> String {
        let mut records = self.records();
        records.device_name = Some(device_name);
        records.approved()
    }

    pub(crate) async fn answers(&self, app: Talking, token: &str) -> Option<()> {
        {
            let mut records = self.records();
            records.lines += 1;
            records.elsewhere.starts_a_line();
        }
        let ended = self.talk(app, token).await;
        self.records().lines -= 1;
        self.terminal().is_cut_off();
        if !self.records().takes_lines_back {
            self.agent_requests().is_cut_off();
        }
        self.agent().is_cut_off();
        self.upkeep().is_cut_off();
        self.usage().is_cut_off();
        self.new_devices().is_cut_off();
        self.managed_files().is_cut_off();
        self.shells().is_cut_off();
        ended
    }

    async fn talk(&self, mut app: Talking, token: &str) -> Option<()> {
        let mut changed = self.0.changed.subscribe();
        if !self.knows(token) {
            return app.close().await;
        }
        app.starts().await?;
        let mut newest = self.0.newest_relayed.subscribe();
        let mine = matches!(app, Talking::Relayed(_)).then(|| {
            self.0.newest_relayed.send_modify(|line| *line += 1);
            *self.0.newest_relayed.borrow()
        });
        let mut streams = Vec::new();
        let mut readings: Vec<Reading> = Vec::new();
        let mut held: Vec<Value> = Vec::new();
        loop {
            let stays_in_touch = {
                let mut records = self.records();
                records.reading_now = readings.len();
                records.stays_in_touch
            };
            if let Talking::Relayed(app) = &app {
                self.records().heard = app.heard;
            }
            let messages = tokio::select! {
                heard = app.hears() => match heard? {
                    Some(text) => {
                        let asked: Value = serde_json::from_str(&text).ok()?;
                        let kind = asked["type"].as_str().unwrap_or_default().to_owned();
                        *self.records().asked.entry(kind).or_default() += 1;
                        if asked["type"] == "events.subscribe" {
                            streams.push((asked["stream_id"].clone(), None));
                            let named = asked["subscriptions"].as_array().into_iter().flatten();
                            let named = named.filter(|_| self.agent().reads_screens());
                            let panes = named.filter_map(|named| named["pane_id"].as_str());
                            streams.extend(
                                panes.map(|pane| (asked["stream_id"].clone(), Some(pane.to_owned()))),
                            );
                        }
                        readings.retain(|reading| {
                            asked["type"] != "conversation.close" || !reading.is_closed_by(&asked)
                        });
                        if self.records().holds_back(&asked) {
                            held.push(asked);
                            continue;
                        }
                        let answers = self.answers_to(&asked, token, &mut readings);
                        if self.is_cut_off_after(&asked) {
                            return None;
                        }
                        answers
                    }
                    None => vec![],
                },
                () = is_replaced(&mut newest, mine) => return None,
                () = sleep(PINGS_EVERY), if stays_in_touch => {
                    app.ping().await?;
                    vec![]
                }
                pushes = self.terminal().pushes() => pushes,
                pushes = self.shells().pushes() => pushes,
                pushes = self.agent_requests().pushes() => pushes,
                answers = self.agent().released() => answers,
                answers = self.upkeep().released() => answers,
                answers = self.usage().released() => answers,
                pushes = self.new_devices().pushes() => pushes,
                _ = changed.changed() => {
                    if matches!(self.records().reply, Reply::Offline | Reply::Silent) {
                        return None;
                    }
                    if !self.knows(token) {
                        return app.close().await;
                    }
                    let (still, late): (Vec<_>, Vec<_>) = {
                        let records = self.records();
                        let waiting = std::mem::take(&mut held).into_iter();
                        waiting.partition(|asked| records.holds_back(asked))
                    };
                    held = still;
                    let late: Vec<_> = late
                        .iter()
                        .flat_map(|asked| self.answers_to(asked, token, &mut readings))
                        .collect();
                    let conversations = &self.records().conversations;
                    let events = streams.iter().map(|(stream, pane)| {
                        let mut event = json!({
                            "type": "events.event", "stream_id": stream,
                            "event": "pane_agent_status_changed", "data": "{}",
                        });
                        if let Some(pane) = pane {
                            event["pane_id"] = pane.as_str().into();
                        }
                        event
                    });
                    let read = readings.iter_mut();
                    let news = read.filter_map(|reading| conversations.news(reading));
                    late.into_iter().chain(events).chain(news).collect()
                }
            };
            for message in messages {
                app.say(message).await?;
            }
        }
    }

    pub(crate) fn knows(&self, token: &str) -> bool {
        self.records().tokens.iter().any(|known| known == token)
    }

    fn keeps_up(&self, asked: &Value) -> Option<Vec<Value>> {
        let (version, herdr) = {
            let records = self.records();
            (records.version, records.herdr)
        };
        self.upkeep().answer(asked, version, herdr)
    }

    fn refusal(&self, asked: &Value) -> Option<Vec<Value>> {
        let records = self.records();
        let mut refusals = records.refusals.iter().rev();
        let (_, code) = refusals.find(|(kind, _)| asked["type"] == *kind)?;
        Some(vec![json!({
            "type": "error", "request_id": asked["request_id"], "code": code, "message": "?",
        })])
    }

    fn answers_to(&self, asked: &Value, token: &str, readings: &mut Vec<Reading>) -> Vec<Value> {
        self.upkeep().is_asked(asked);
        let answers = self.refusal(asked);
        let answers = answers.or_else(|| self.terminal().answer(asked));
        let answers = answers.or_else(|| self.agent_requests().answer(asked));
        let answers = answers.or_else(|| self.agent().answer(asked, token));
        let answers = answers.or_else(|| self.notes().answer(asked));
        let answers = answers.or_else(|| self.files().answer(asked));
        let answers = answers.or_else(|| self.changes().answer(asked));
        let answers = answers.or_else(|| self.pages().answer(asked));
        let answers = answers.or_else(|| self.new_devices().answer(asked));
        let answers = answers.or_else(|| self.managed_files().answer(asked));
        let answers = answers.or_else(|| self.shells().answer(asked));
        let answers = answers.or_else(|| self.keeps_up(asked));
        let answers = answers.or_else(|| self.usage().answer(asked));
        let answers = answers.or_else(|| self.relay().answer(asked, &self.0.room, APP_KEY));
        let answers = answers.or_else(|| self.builds(asked));
        answers.unwrap_or_else(|| vec![self.answer(asked, token, readings)])
    }

    fn answer(&self, asked: &Value, token: &str, readings: &mut Vec<Reading>) -> Value {
        let mut records = self.records();
        let mut features = self.agent_requests().features();
        features.push("terminal_replay");
        features.push("relay_access");
        features.extend(records.built.features());
        let takes_others = asked["accepts_agent_sources"] == true;
        features.extend(records.elsewhere.features().iter().filter(|_| takes_others));
        if takes_others {
            features.extend(records.elsewhere.talking.features(asked));
        }
        features.extend(self.upkeep().features());
        features.extend(self.new_devices().feature());
        features.extend(self.managed_files().features());
        features.extend(self.shells().feature());
        if records.reads_conversations {
            features.push("conversation_channel");
        }
        features.extend(self.notes().feature());
        if self.agent().can_stop() {
            features.push("agent_stop");
        }
        if self.agent().reads_screens() {
            features.push("pane_screen_state");
        }
        features.extend(self.agent().feature());
        features.extend(self.pages().features());
        let mut answer = match asked["type"].as_str().unwrap_or_default() {
            "conversation.open" => {
                records.times_read += 1;
                let named = records.elsewhere.conversation(asked);
                let (answer, reading) = records.conversations.open(asked, named);
                readings.extend(reading);
                answer
            }
            "conversation.older" => {
                let named = records.elsewhere.conversation(asked);
                records.conversations.older(asked, named)
            }
            "conversation.close" => json!({"type": "conversation.close.result"}),
            "hello" => {
                let mut welcome = json!({
                    "type": "welcome", "protocol_version": 1, "host_service_version": records.version,
                    "read_only": self.terminal().reads_only(), "features": features,
                    "herdr": {"version": "0.9.5", "protocol": 1, "capabilities": []},
                    "home_directory": HOME,
                    "host_identity": {
                        "noise_public_key": hex(&self.0.public_key),
                        "signing_public_key": hex(&self.0.public_key),
                    },
                });
                if let Some(os) = records.os {
                    welcome["host_os"] = os.into();
                }
                if let Some(service) = &records.service {
                    welcome["host_id"] = service.as_str().into();
                }
                welcome
            }
            "device.revoke_self" => {
                records.tokens.retain(|known| known != token);
                json!({"type": "device.revoke_self.result", "device_id": "d"})
            }
            "agents.list" => {
                records.times_listed += 1;
                agents(&records)
            }
            "events.subscribe" => {
                json!({"type": "events.subscribe.result", "stream_id": asked["stream_id"]})
            }
            "transcript.locate" => json!({
                "type": "transcript.locate.result", "path": asked["session"]["value"], "size": 1,
            }),
            "conversation.subagent" => {
                let path = agent_conversation(&asked["path"], &asked["call_id"]);
                let is_known = records.conversations.has(&path);
                json!({
                    "type": "conversation.subagent.result", "checksum": path,
                    "subagent_path": is_known.then_some(path),
                })
            }
            "conversation.previews" => {
                let entries = asked["entries"].as_array().into_iter().flatten();
                let previews: Vec<Value> = entries
                    .filter_map(|entry| preview(&records, entry))
                    .collect();
                json!({"type": "conversation.previews.result", "previews": previews})
            }
            _ => json!({"type": "error", "code": "invalid_message", "message": "?"}),
        };
        answer["request_id"] = asked["request_id"].clone();
        answer
    }
}

async fn is_replaced(newest: &mut watch::Receiver<usize>, mine: Option<usize>) {
    match mine {
        Some(mine) => drop(newest.wait_for(|line| *line > mine).await),
        None => pending().await,
    }
}

pub(crate) fn conversation(tab: &str) -> String {
    format!("{tab}-conversation")
}

fn agent_conversation(path: &Value, call: &Value) -> String {
    let [path, call] = [path, call].map(|part| part.as_str().unwrap_or_default());
    format!("{path}/{call}")
}

fn preview(records: &Records, entry: &Value) -> Option<Value> {
    if entry["conversation"].is_string() {
        return records.elsewhere.preview(entry);
    }
    if let Some(text) = said_beside(records, &entry["path"]) {
        return Some(json!({
            "key": entry["key"], "change": "whole", "version": text, "text": text,
            "date": null, "is_from_user": false,
        }));
    }
    let chat = records
        .chats
        .iter()
        .find(|chat| chat.conversation == entry["path"])?;
    let (text, at) = chat.last.as_ref()?;
    Some(json!({
        "key": entry["key"], "change": "whole", "version": format!("{text}{at}"),
        "text": text, "date": at, "is_from_user": chat.last_is_mine,
        "may_contain_secret": chat.may_contain_secret,
    }))
}

impl Connector for Relay {
    fn connect(&self, dial: Dial) -> BoxFuture<'_, Result<Wire, DialError>> {
        let hosts = self.hosts.lock().expect("主機");
        let host = hosts.iter().find(|host| host.0.room == dial.room);
        let host = host.expect("房間裡有主機").clone();
        assert_eq!(dial.relay_url, host.relay().address());
        assert!([PAIRING_KEY, APP_KEY].contains(&dial.app_key.as_str()));
        let reply = {
            let mut records = host.records();
            records.dials += 1;
            records.meters.push(dial.traffic);
            records.reply
        };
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

    fn this_computer(&self) -> BoxFuture<'_, ThisComputer> {
        Box::pin(self.here.looks())
    }

    fn reach_ssh(&self, destination: SshDestination) -> BoxFuture<'_, Result<SshReach, Error>> {
        Box::pin(async move { self.ssh.reach(destination).await })
    }

    fn trust_ssh(&self, host_key: SshHostKey) -> BoxFuture<'_, Result<(), Error>> {
        Box::pin(async move { self.ssh.trust(&host_key) })
    }

    fn run_on_host(
        &self,
        place: SshPlace,
        task: HostTask,
    ) -> BoxFuture<'_, Result<TaskOutput, Error>> {
        Box::pin(async move { self.ssh.runs(&place, task).await })
    }

    fn runs_on_host(&self, place: SshPlace) -> BoxFuture<'_, Result<bool, Error>> {
        Box::pin(async move { self.ssh.is_running(&place) })
    }

    fn join(
        &self,
        place: Place,
        device_name: String,
        _: Caller,
    ) -> BoxFuture<'_, Result<String, Error>> {
        Box::pin(async move {
            match place {
                Place::Ssh(place) => self.ssh.joins(&place, device_name).await,
                _ => self.here.joins(device_name).await,
            }
        })
    }

    fn open(
        &self,
        place: Place,
        token: String,
        _: Deadline,
        traffic: TrafficCounter,
    ) -> BoxFuture<'_, Result<Wire<String>, Error>> {
        Box::pin(async move {
            match place {
                Place::Https(server) => {
                    let host = self.host_at(&server).ok_or(Error::HostUnreachable)?;
                    if host.says_nothing_at(&server) {
                        return pending().await;
                    }
                    host.opens_over_https(&server, token, traffic)
                }
                Place::Ssh(place) => self.ssh.opens(&place, token, traffic).await,
                _ => self.here.opens(token, traffic),
            }
        })
    }

    fn https(
        &self,
        server: LinkAddress,
        request: HttpsRequest,
    ) -> BoxFuture<'_, Result<HttpsAnswer, HttpsFailure>> {
        Box::pin(async move {
            let host = self.host_at(&server).ok_or(HttpsFailure::Unreachable)?;
            host.hears_https(&server, &request)
        })
    }
}

pub(crate) enum Talking {
    Relayed(Box<App>),
    Direct(DirectLine),
}

impl Talking {
    async fn starts(&mut self) -> Option<()> {
        match self {
            Self::Relayed(app) => {
                let reply = reply_json(app.goes_on, app.heard);
                app.send(Frame::ResumeReply(reply)).await
            }
            Self::Direct(_) => Some(()),
        }
    }

    async fn hears(&mut self) -> Option<Option<String>> {
        match self {
            Self::Relayed(app) => match app.receive().await? {
                Frame::Sequenced { seq, text } => {
                    app.heard = seq;
                    Some(Some(text))
                }
                Frame::Close { .. } => None,
                _ => Some(None),
            },
            Self::Direct(line) => line.hears().await.map(Some),
        }
    }

    async fn say(&mut self, message: Value) -> Option<()> {
        match self {
            Self::Relayed(app) => app.say(message).await,
            Self::Direct(line) => line.say(message).await,
        }
    }

    async fn ping(&mut self) -> Option<()> {
        match self {
            Self::Relayed(app) => app.send(Frame::Ping).await,
            Self::Direct(_) => Some(()),
        }
    }

    async fn close(&mut self) -> Option<()> {
        match self {
            Self::Relayed(app) => app.close().await,
            Self::Direct(line) => line.close().await,
        }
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
            said: 0,
            heard: 0,
            goes_on: false,
            line: self,
            handshake_hash: handshake.get_handshake_hash().try_into().ok()?,
            transport: handshake.into_transport_mode().ok()?,
            decoder: FrameDecoder::default(),
        })
    }
}

pub(crate) struct App {
    said: u64,
    heard: u64,
    goes_on: bool,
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

    async fn say(&mut self, message: Value) -> Option<()> {
        self.said += 1;
        let (seq, text) = (self.said, message.to_string());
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

    async fn close(&mut self) -> Option<()> {
        let reason = String::new();
        self.send(Frame::Close {
            code: UNAUTHORIZED_CLOSE_CODE,
            reason,
        })
        .await
    }
}

fn noise() -> Builder<'static> {
    let name = protocol_name(SUITE_MLKEM768_NKPSK0).expect("協定名稱");
    Builder::new(name.parse().expect("協定參數"))
}

fn link(addresses: &[LinkAddress], relay: Option<(&str, &str, &str)>) -> String {
    let relay = relay.map(|(room, fingerprint, address)| (room, fingerprint, address, PAIRING_KEY));
    device_link("purrdr", addresses, CODE, relay)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
