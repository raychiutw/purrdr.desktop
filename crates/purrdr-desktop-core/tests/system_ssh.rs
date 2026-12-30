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
const SSH: &str = r#"#!/bin/sh
while [ "$1" != -- ]; do
  case $1 in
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
    let programs = folder.join("bin");
    let home = folder.join("home");
    fs::create_dir(&programs).expect("資料夾");
    fs::create_dir(&home).expect("資料夾");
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
        .args(["--exact", "with_only_a_made_up_ssh", "--ignored"])
        .env("PATH", &programs)
        .env("HOME", &home)
        .env(FOLDER, folder)
        .output()
        .expect("執行測試");
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("1 passed"), "{said}");
    let kept = folder.join("purrdr-desktop").join("ssh_known_hosts");
    let kept = fs::read_to_string(kept).expect("記下的金鑰");
    assert_eq!(kept.trim(), RECORD);
    assert!(!home.join(".ssh").exists());
}

#[test]
#[ignore = "由上面的測試在只有假 ssh 的環境執行"]
fn with_only_a_made_up_ssh() {
    let folder = std::env::var_os(FOLDER).expect("由上面的測試執行");
    let folder = Path::new(&folder).join("purrdr-desktop");
    let runtime = Runtime::new().expect("測試用 runtime");
    let (client, _sign_ins) = Services::client(Some(&folder), runtime.handle());
    let services = Services::new(
        runtime.handle().clone(),
        client,
        Arc::<MemorySecrets>::default(),
        Arc::new(FakeGitHub::default()),
        "Test Laptop",
    );
    let mut desktop = Desktop::open(None, vec!["en-US".into()], services);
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
