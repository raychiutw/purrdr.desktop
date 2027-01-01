use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};

use purrdr_desktop_core::{CloudflareDoor, RelayVersion};
use purrdr_relay_client::test_support::{Web, WebAnswer, WebFailure, WebRequest};
use purrdr_relay_client::{Cloudflare, CloudflareError, relay_service_version};
use serde_json::{Value, json};
use tokio::sync::Notify;

const API: &str = "api.cloudflare.com";
const SCRIPT: &str = "purrdr-relay";
const NOT_VERIFIED: (u16, i64) = (401, 1000);
const NOT_ALLOWED: (u16, i64) = (403, 10000);

pub const CLOUDFLARE_TOKEN: &str = "cf-demo-token";
pub const PERSONAL: &str = "acc0personal";

type Sending<'a> = Pin<Box<dyn Future<Output = Result<WebAnswer, WebFailure>> + Send + 'a>>;

#[derive(Clone, Copy, PartialEq)]
enum TokenIs {
    Working,
    Off,
    Unknown,
}

struct Token {
    secret: String,
    expires_at: Option<String>,
    is: TokenIs,
}

struct Account {
    id: String,
    name: String,
    subdomain: Option<String>,
    relay: Option<Deployed>,
}

#[derive(Clone)]
struct Deployed {
    version: String,
    is_public: bool,
}

#[derive(Default)]
struct Site {
    tokens: Vec<Token>,
    accounts: Vec<Account>,
    is_offline: bool,
    cannot_change: bool,
    refusal: Option<(u16, i64)>,
    lost_answers: usize,
    missed_versions: usize,
    is_cut_off_next: bool,
    held: Option<&'static str>,
    asked: Vec<String>,
    changes: Vec<String>,
}

#[derive(Clone)]
pub struct FakeCloudflare(Arc<Shared>);

struct Shared {
    site: Mutex<Site>,
    released: Notify,
}

impl Default for FakeCloudflare {
    fn default() -> Self {
        let cloudflare = Self(Arc::new(Shared {
            site: Mutex::default(),
            released: Notify::new(),
        }));
        cloudflare.gives(CLOUDFLARE_TOKEN, None);
        cloudflare.has_account(PERSONAL, "Personal");
        cloudflare
    }
}

impl FakeCloudflare {
    pub fn gives(&self, token: &str, expires_at: Option<&str>) {
        let mut site = self.site();
        site.tokens.retain(|kept| kept.secret != token);
        site.tokens.push(Token {
            secret: token.to_owned(),
            expires_at: expires_at.map(str::to_owned),
            is: TokenIs::Working,
        });
    }

    pub fn turns_off(&self, token: &str) {
        self.token_is(token, TokenIs::Off);
    }

    pub fn revokes(&self, token: &str) {
        self.token_is(token, TokenIs::Unknown);
    }

    pub fn has_account(&self, id: &str, name: &str) {
        self.site().accounts.push(Account {
            id: id.to_owned(),
            name: name.to_owned(),
            subdomain: None,
            relay: None,
        });
    }

    pub fn has_no_account(&self) {
        self.site().accounts.clear();
    }

    pub fn has_relay(&self, account: &str, subdomain: &str, version: &str) -> String {
        let mut site = self.site();
        let account = site.account(account).expect("帳號");
        account.subdomain = Some(subdomain.to_owned());
        account.relay = Some(Deployed {
            version: version.to_owned(),
            is_public: true,
        });
        format!("https://{SCRIPT}.{subdomain}.workers.dev")
    }

    pub fn relay_version_in(&self, account: &str) -> Option<String> {
        let mut site = self.site();
        let relay = site.account(account)?.relay.as_ref()?;
        relay.is_public.then(|| relay.version.clone())
    }

    pub fn is_offline(&self, is_offline: bool) {
        self.site().is_offline = is_offline;
    }

    pub fn may_only_look(&self, cannot_change: bool) {
        self.site().cannot_change = cannot_change;
    }

    pub fn refuses_changes(&self, refusal: Option<(u16, i64)>) {
        self.site().refusal = refusal;
    }

    pub fn loses_answers(&self, times: usize) {
        self.site().lost_answers = times;
    }

    pub fn misses_versions(&self, times: usize) {
        self.site().missed_versions = times;
    }

    pub fn is_cut_off_by_the_next_change(&self) {
        self.site().is_cut_off_next = true;
    }

    pub fn holds(&self, part: &'static str) {
        self.site().held = Some(part);
    }

    pub fn goes_on(&self) {
        self.site().held = None;
        self.0.released.notify_waiters();
    }

    pub fn asked(&self) -> Vec<String> {
        self.site().asked.clone()
    }

    pub fn changes(&self) -> Vec<String> {
        self.site().changes.clone()
    }

    fn token_is(&self, token: &str, is: TokenIs) {
        let mut site = self.site();
        let mut tokens = site.tokens.iter_mut();
        tokens.find(|kept| kept.secret == token).expect("權杖").is = is;
    }

    fn site(&self) -> MutexGuard<'_, Site> {
        self.0.site.lock().expect("Cloudflare")
    }

    async fn is_released(&self, asked: &str) {
        loop {
            let released = self.0.released.notified();
            let is_held = self.site().held.is_some_and(|part| asked.contains(part));
            if !is_held {
                return;
            }
            released.await;
        }
    }
}

impl Site {
    fn account(&mut self, id: &str) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|account| account.id == id)
    }

    fn version_at(&self, host: &str) -> Option<String> {
        let account = self.accounts.iter().find(|account| {
            let subdomain = account.subdomain.as_ref();
            subdomain.is_some_and(|name| host == format!("{SCRIPT}.{name}.workers.dev"))
        })?;
        let relay = account.relay.as_ref().filter(|relay| relay.is_public)?;
        Some(relay.version.clone())
    }

    fn answer(&mut self, request: &WebRequest) -> WebAnswer {
        if request.host != API {
            assert_eq!(request.token, None, "權杖只能送給 Cloudflare");
            if self.missed_versions > 0 {
                self.missed_versions -= 1;
                return said(503, &Value::Null);
            }
            return match self.version_at(&request.host) {
                Some(version) => said(200, &json!({"version": version})),
                None => said(404, &Value::Null),
            };
        }
        let sent = request.token.as_deref();
        let token = self.tokens.iter();
        let token = token
            .filter(|token| token.is != TokenIs::Unknown)
            .find(|token| Some(token.secret.as_str()) == sent);
        let Some(token) = token else {
            return refused(NOT_VERIFIED);
        };
        let path = request.path.strip_prefix("/client/v4").expect("API 路徑");
        if path == "/user/tokens/verify" {
            let status = match token.is {
                TokenIs::Working => "active",
                _ => "disabled",
            };
            return result(
                json!({"id": "tokenid", "status": status, "expires_on": token.expires_at}),
            );
        }
        if path.starts_with("/accounts?") {
            let accounts = self.accounts.iter();
            let accounts: Vec<_> = accounts
                .map(|account| json!({"id": account.id, "name": account.name}))
                .collect();
            return result(accounts.into());
        }
        if request.method != "GET" {
            self.changes.push(format!("{} {path}", request.method));
            if self.cannot_change {
                return refused(NOT_ALLOWED);
            }
            if let Some(refusal) = self.refusal {
                return refused(refusal);
            }
        }
        let (id, part) = path
            .strip_prefix("/accounts/")
            .and_then(|path| path.split_once('/'))
            .expect("帳號路徑");
        let body = request.body.as_ref();
        let body = body.map(|body| body.content.clone()).unwrap_or_default();
        let account = self.account(id).expect("帳號");
        let script = format!("workers/scripts/{SCRIPT}");
        match (request.method, part.split('?').next().unwrap_or(part)) {
            ("GET", "workers/scripts") => {
                let scripts = account.relay.iter().map(|_| json!({"id": SCRIPT}));
                result(scripts.collect())
            }
            ("GET", "workers/subdomain") => match &account.subdomain {
                Some(name) => result(json!({"subdomain": name})),
                None => refused((404, 10007)),
            },
            ("PUT", "workers/subdomain") => {
                let asked: Value = serde_json::from_slice(&body).expect("子網域");
                account.subdomain = asked["subdomain"].as_str().map(str::to_owned);
                result(asked)
            }
            ("PUT", put) if put == script => {
                let is_public = account.relay.as_ref().is_some_and(|relay| relay.is_public);
                account.relay = Some(Deployed {
                    version: relay_service_version().to_owned(),
                    is_public,
                });
                result(Value::Null)
            }
            ("DELETE", deleted) if deleted == script => match account.relay.take() {
                Some(_) => result(Value::Null),
                None => refused((404, 10007)),
            },
            ("POST", _) => {
                account.relay.as_mut().expect("中繼").is_public = true;
                result(Value::Null)
            }
            (method, part) => panic!("沒準備好回答 {method} {part}"),
        }
    }
}

impl Web for FakeCloudflare {
    fn send(&self, request: WebRequest) -> Sending<'_> {
        Box::pin(async move {
            let asked = format!("{} {}{}", request.method, request.host, request.path);
            self.site().asked.push(asked.clone());
            self.is_released(&asked).await;
            let mut site = self.site();
            if site.is_offline {
                return Err(WebFailure::NotSent);
            }
            let answer = site.answer(&request);
            if request.method != "GET" && site.is_cut_off_next {
                site.is_cut_off_next = false;
                site.is_offline = true;
                return Err(WebFailure::NoAnswer);
            }
            if request.method != "GET" && site.lost_answers > 0 {
                site.lost_answers -= 1;
                return Err(WebFailure::NoAnswer);
            }
            Ok(answer)
        })
    }
}

impl CloudflareDoor for FakeCloudflare {
    fn with_token(&self, token: &str) -> Result<Cloudflare, CloudflareError> {
        Cloudflare::with_web(token, Arc::new(self.clone()))
    }

    fn relay_version(&self, address: &str) -> RelayVersion {
        let host = address.strip_prefix("https://").unwrap_or(address);
        let site = self.site();
        let version = site.version_at(host).filter(|_| !site.is_offline);
        Box::pin(async move { version })
    }
}

fn said(status: u16, body: &Value) -> WebAnswer {
    WebAnswer {
        status,
        body: body.to_string().into_bytes(),
    }
}

fn result(result: Value) -> WebAnswer {
    said(
        200,
        &json!({"success": true, "errors": [], "result": result}),
    )
}

fn refused((status, code): (u16, i64)) -> WebAnswer {
    let errors = json!([{"code": code, "message": "No"}]);
    said(
        status,
        &json!({"success": false, "errors": errors, "result": null}),
    )
}
