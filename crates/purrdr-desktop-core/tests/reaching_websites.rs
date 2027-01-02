use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use purrdr_desktop_core::{Action, CheckFailure, Desktop, Services, VersionCheck};
use purrdr_desktop_testing::FakeRelease;
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair, date_time_ymd};
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use tokio::runtime::Runtime;
use tokio::time::timeout;

const WEBSITE: &str = "api.github.com";
const PATIENCE: Duration = Duration::from_secs(30);

type Authority = CertifiedIssuer<'static, KeyPair>;

/// 網站實際出示的憑證與私鑰。
struct Shown(CertificateDer<'static>, PrivateKeyDer<'static>);

/// 一次檢查更新之後，代理看到的。
struct Seen {
    asked_for: String,
    /// 憑證通過之後才會送出的請求。
    request: Option<String>,
}

#[test]
fn a_website_the_computer_trusts_is_reached_through_the_proxy() {
    let trusted = authority();
    let seen = check_for_updates(&trusted, signed(&trusted, WEBSITE, |_| {}), "found");
    assert_eq!(seen.asked_for, format!("CONNECT {WEBSITE}:443 HTTP/1.1"));
    let request = seen.request.expect("通過驗證後要送出請求");
    assert!(request.starts_with("GET /repos/"), "{request}");
}

#[test]
fn a_website_the_computer_does_not_trust_is_not_asked() {
    let trusted = authority();
    let expired = |params: &mut CertificateParams| {
        params.not_before = date_time_ymd(2001, 1, 1);
        params.not_after = date_time_ymd(2002, 1, 1);
    };
    for (why, shown) in [
        ("自簽憑證", self_signed()),
        ("不認得的憑證機構", signed(&authority(), WEBSITE, |_| {})),
        (
            "別的網站的憑證",
            signed(&trusted, "elsewhere.example", |_| {}),
        ),
        ("過期的憑證", signed(&trusted, WEBSITE, expired)),
    ] {
        let seen = check_for_updates(&trusted, shown, "unreachable");
        assert_eq!(seen.asked_for, format!("CONNECT {WEBSITE}:443 HTTP/1.1"));
        assert_eq!(seen.request, None, "{why}");
    }
}

#[test]
#[ignore = "由上面的測試在只信任假憑證機構、只有假代理的環境執行"]
fn found() {
    assert_eq!(checked(), VersionCheck::Found);
}

#[test]
#[ignore = "由上面的測試在只信任假憑證機構、只有假代理的環境執行"]
fn unreachable() {
    let failed = VersionCheck::Failed(CheckFailure::Unreachable);
    assert_eq!(checked(), failed);
}

fn checked() -> VersionCheck {
    let runtime = Runtime::new().expect("測試用 runtime");
    let services = Services::system(None).expect("系統的服務");
    let mut desktop = Desktop::open(None, vec!["en-US".into()], services);
    let mut updates = desktop.take_updates().expect("更新");
    desktop.apply(Action::CheckForNewVersion);
    while desktop.state().version_check == VersionCheck::Checking {
        let update = runtime.block_on(async { timeout(PATIENCE, updates.next()).await });
        desktop.receive(update.expect("沒有等到結果").expect("更新"));
    }
    desktop.state().version_check
}

/// 在另一個行程真的檢查一次更新:它只信任 `trusted`，對外只有一個假代理，代理後面的網站出示 `shown`。
fn check_for_updates(trusted: &Authority, shown: Shown, expected: &str) -> Seen {
    let folder = tempfile::TempDir::new().expect("暫存資料夾");
    let roots = folder.path().join("roots.pem");
    fs::write(&roots, trusted.pem()).expect("信任的憑證");
    let proxy = TcpListener::bind("127.0.0.1:0").expect("假代理");
    let address = proxy.local_addr().expect("假代理的位址");
    let website = thread::spawn(move || answer(&proxy, shown));
    run(expected, &roots, &format!("http://{address}"));
    // 檢查時沒有經過代理的話，代理還在等;自己連一次讓它結束，才會失敗而不是卡住。
    drop(TcpStream::connect(address));
    website.join().expect("假代理")
}

fn run(test: &str, roots: &Path, proxy: &str) {
    let mut checking = Command::new(std::env::current_exe().expect("測試執行檔"));
    checking.args([
        "--exact",
        &format!("reaching_websites::{test}"),
        "--ignored",
    ]);
    for name in ["ALL_PROXY", "HTTPS_PROXY", "NO_PROXY"] {
        checking.env_remove(name);
        checking.env_remove(name.to_lowercase());
    }
    let output = checking
        .env("HTTPS_PROXY", proxy)
        .env("SSL_CERT_FILE", roots)
        .env_remove("SSL_CERT_DIR")
        .output()
        .expect("執行測試");
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("1 passed"), "{said}");
}

fn answer(proxy: &TcpListener, Shown(certificate, key): Shown) -> Seen {
    let (stream, _) = proxy.accept().expect("連到代理");
    stream.set_read_timeout(Some(PATIENCE)).expect("等候上限");
    let asked_for = head(&stream);
    if asked_for.is_empty() {
        return Seen {
            asked_for,
            request: None,
        };
    }
    (&stream)
        .write_all(b"HTTP/1.1 200 OK\r\n\r\n")
        .expect("代理的回答");
    let settings = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("TLS 版本")
        .with_no_client_auth()
        .with_single_cert(vec![certificate], key)
        .expect("網站的憑證");
    let session = ServerConnection::new(Arc::new(settings)).expect("網站");
    let mut website = StreamOwned::new(session, stream);
    let request = head(&mut website);
    if !request.is_empty() {
        let releases = releases();
        let length = releases.len();
        write!(
            website,
            "HTTP/1.1 200 OK\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{releases}"
        )
        .expect("網站的回答");
    }
    Seen {
        asked_for: first_line(&asked_for),
        request: (!request.is_empty()).then(|| first_line(&request)),
    }
}

/// 讀到標頭結束。對方不接受憑證就會斷線，讀不到任何內容。
fn head(stream: impl Read) -> String {
    let mut lines = BufReader::with_capacity(1, stream).lines();
    let lines = lines.by_ref().map_while(Result::ok);
    lines
        .take_while(|line| !line.is_empty())
        .fold(String::new(), |head, line| head + &line + "\n")
}

fn first_line(head: &str) -> String {
    head.lines().next().unwrap_or_default().to_owned()
}

fn releases() -> String {
    serde_json::json!([FakeRelease::new("999.0.0").told()]).to_string()
}

fn authority() -> Authority {
    let mut params = CertificateParams::new(Vec::new()).expect("憑證機構");
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    CertifiedIssuer::self_signed(params, KeyPair::generate().expect("金鑰")).expect("憑證機構")
}

fn signed(by: &Authority, name: &str, change: impl FnOnce(&mut CertificateParams)) -> Shown {
    let key = KeyPair::generate().expect("金鑰");
    let mut params = CertificateParams::new(vec![name.to_owned()]).expect("網站名稱");
    change(&mut params);
    let certificate = params.signed_by(&key, by).expect("憑證");
    Shown(certificate.into(), key.into())
}

fn self_signed() -> Shown {
    let key = KeyPair::generate().expect("金鑰");
    let params = CertificateParams::new(vec![WEBSITE.to_owned()]).expect("網站名稱");
    Shown(params.self_signed(&key).expect("憑證").into(), key.into())
}
