#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use purrdr_desktop_core::{
    Action, AddingHost, Desktop, PairingFailure, Services, SshTrouble, Typed, Updates,
};
use purrdr_desktop_testing::{FakeGitHub, MemorySecrets};
use tokio::runtime::Runtime;
use tokio::time::timeout;

const FOLDER: &str = "PURRDR_TEST_FOLDER";
const PATIENCE: Duration = Duration::from_secs(30);
const FINGERPRINT: &str = "SHA256:t10N2SG18Zfy+Gs64GmYImqgvput+6RGeimy1XPmwIU";
const RECORD: &str =
    "studio ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIp/vG2s3eo061GPoanCYj1EsvY9O3WNZlIMUyg2/jLZ";
const SETTINGS: &str = r#"{"hosts": [{
  "id": "3f0c2c0e-3d0a-4a39-9a3e-1f1d2b7c5a10",
  "name": "Studio Mac",
  "connections": [{
    "id": "3f0c2c0e-3d0a-4a39-9a3e-1f1d2b7c5a10",
    "kind": "ssh",
    "address": "me@studio"
  }],
  "current_connection": "3f0c2c0e-3d0a-4a39-9a3e-1f1d2b7c5a10"
}]}"#;
const SSH: &str = r#"#!/bin/sh
while [ "$1" != -- ]; do
  case $1 in
    -G) echo 'hostname studio'; echo 'port 22'; exit 0 ;;
    -E) log=$2; shift ;;
    -p) shift ;;
    -o) case $2 in
          StrictHostKeyChecking=accept-new) learns=yes ;;
          UserKnownHostsFile=*) known=${2#*=} ;;
        esac; shift ;;
  esac
  shift
done
echo 'debug1: Server host key: ssh-ed25519 {fingerprint}' >> "$log"
recorded=
[ -z "$known" ] || read -r recorded < "$known"
if [ -n "$learns" ]; then
  echo '{record}' >> "$known"
elif [ "$recorded" != '{record}' ]; then
  echo 'Host key verification failed.' >> "$log"
  exit 255
fi
echo 'studio: Permission denied (publickey,password).' >> "$log"
exit 255
"#;

#[test]
fn the_system_ssh_is_used_with_a_record_of_host_keys_of_its_own() {
    let folder = tempfile::TempDir::new().expect("暫存資料夾");
    let folder = folder.path();
    in_a_made_up_home(folder, "with_only_a_made_up_ssh");
    let home = folder.join("home");
    let kept = folder.join("purrdr-desktop").join("ssh_known_hosts");
    let kept = fs::read_to_string(kept).expect("記下的金鑰");
    assert_eq!(kept.trim(), RECORD);
    assert!(!home.join(".ssh").exists());
}

#[test]
fn removing_a_host_changes_only_the_record_of_its_own() {
    let folder = tempfile::TempDir::new().expect("暫存資料夾");
    let folder = folder.path();
    let kept = folder.join("purrdr-desktop");
    let users = folder.join("home").join(".ssh");
    fs::create_dir_all(&kept).expect("資料夾");
    fs::create_dir_all(&users).expect("資料夾");
    let another = RECORD.replace("studio", "office");
    let records = format!("{RECORD}\n{another}\n");
    fs::write(kept.join("ssh_known_hosts"), &records).expect("記下的金鑰");
    fs::write(users.join("known_hosts"), &records).expect("使用者的金鑰");
    fs::write(kept.join("settings.json"), SETTINGS).expect("設定");
    in_a_made_up_home(folder, "removing_with_only_a_made_up_ssh");
    let left = fs::read_to_string(kept.join("ssh_known_hosts")).expect("記下的金鑰");
    assert_eq!(left.trim(), another);
    let left = fs::read_to_string(users.join("known_hosts")).expect("使用者的金鑰");
    assert_eq!(left, records);
}

#[test]
#[ignore = "由上面的測試在只有假 ssh 的環境執行"]
fn removing_with_only_a_made_up_ssh() {
    let folder = std::env::var_os(FOLDER).expect("由上面的測試執行");
    let folder = Path::new(&folder).join("purrdr-desktop");
    let runtime = Runtime::new().expect("測試用 runtime");
    let settings = Some(folder.join("settings.json"));
    let mut desktop = Desktop::open(settings, vec!["en-US".into()], services(&runtime, &folder));
    let mut updates = desktop.take_updates().expect("更新");
    let host = desktop.state().hosts[0].id.clone();
    desktop.apply(Action::RemoveHost(host));
    while !desktop.state().hosts.is_empty() {
        let update = runtime.block_on(async { timeout(PATIENCE, updates.next()).await });
        desktop.receive(update.expect("沒有等到結果").expect("更新"));
    }
    let ended = desktop.withdraw();
    let ended = runtime.block_on(async { timeout(PATIENCE, ended).await });
    assert!(ended.is_ok());
    assert!(desktop.state().host_keys_left.is_empty());
}

#[test]
#[ignore = "由上面的測試在只有假 ssh 的環境執行"]
fn with_only_a_made_up_ssh() {
    let folder = std::env::var_os(FOLDER).expect("由上面的測試執行");
    let folder = Path::new(&folder).join("purrdr-desktop");
    let runtime = Runtime::new().expect("測試用 runtime");
    let mut desktop = Desktop::open(None, vec!["en-US".into()], services(&runtime, &folder));
    let mut updates = desktop.take_updates().expect("更新");
    desktop.apply(Action::AddHost);
    desktop.apply(Action::JoinOverSsh(Typed::new("studio")));
    match step(&runtime, &mut desktop, &mut updates) {
        AddingHost::ConfirmHostKey(key) => assert_eq!(key.fingerprint, FINGERPRINT),
        other => panic!("應該先核對金鑰:{other:?}"),
    }
    desktop.apply(Action::ConfirmHostKey);
    match step(&runtime, &mut desktop, &mut updates) {
        AddingHost::Failed { failure, .. } => {
            let password = PairingFailure::Ssh(SshTrouble::PasswordRequired);
            assert_eq!(failure, password);
        }
        other => panic!("應該說明要密碼:{other:?}"),
    }
}

fn in_a_made_up_home(folder: &Path, test: &str) {
    let programs = folder.join("bin");
    let home = folder.join("home");
    fs::create_dir_all(&programs).expect("資料夾");
    fs::create_dir_all(&home).expect("資料夾");
    let ssh = programs.join("ssh");
    let script = SSH.replace("{fingerprint}", FINGERPRINT);
    let written = Command::new("sh")
        .args(["-c", r#"printf %s "$2" > "$1" && chmod 755 "$1""#, "sh"])
        .arg(&ssh)
        .arg(script.replace("{record}", RECORD))
        .status()
        .expect("假的 ssh");
    assert!(written.success());
    let output = Command::new(std::env::current_exe().expect("測試執行檔"))
        .args(["--exact", &format!("system_ssh::{test}"), "--ignored"])
        .env("PATH", &programs)
        .env("HOME", &home)
        .env(FOLDER, folder)
        .output()
        .expect("執行測試");
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("1 passed"), "{said}");
}

fn services(runtime: &Runtime, folder: &Path) -> Services {
    let (client, _sign_ins) = Services::client(Some(folder), runtime.handle());
    Services::new(
        runtime.handle().clone(),
        client,
        Arc::<MemorySecrets>::default(),
        Arc::new(FakeGitHub::default()),
        "Test Laptop",
    )
    .with_host_keys_in(Some(folder))
}

fn step(runtime: &Runtime, desktop: &mut Desktop, updates: &mut Updates) -> AddingHost {
    loop {
        let update = runtime.block_on(async { timeout(PATIENCE, updates.next()).await });
        desktop.receive(update.expect("沒有等到結果").expect("更新"));
        match &desktop.state().adding_host {
            Some(AddingHost::Connecting(_)) => {}
            Some(step) => return step.clone(),
            None => panic!("不該關閉"),
        }
    }
}
