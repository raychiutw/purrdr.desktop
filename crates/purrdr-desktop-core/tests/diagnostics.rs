mod support;

use std::fs;
use std::panic::{catch_unwind, set_hook, take_hook};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use purrdr_desktop_core::{Action, LogExport, diagnostic_log_name};
use purrdr_desktop_testing::{Computer, FakeMessage};
use serde_json::Value;
use support::Running;
use support::writing::{send, talking};

const MOST_BYTES: u64 = 256 * 1024;

fn folder(computer: &Computer) -> PathBuf {
    let settings = computer.settings_file();
    settings.parent().expect("設定的資料夾").to_owned()
}

fn exported(running: &mut Running) -> String {
    let file = running.computer.folder().join("exported.jsonl");
    running.apply(Action::ExportDiagnosticLog(file.clone()));
    let export = running.state().diagnostics.export.clone();
    assert_eq!(export, Some(LogExport::Saved(file.clone())));
    fs::read_to_string(file).expect("存好的記錄")
}

fn events(log: &str, wanted: &str) -> Vec<Value> {
    let lines = log.lines().map(serde_json::from_str);
    let lines = lines.map(|line| line.expect("一行一則"));
    lines
        .filter(|line: &Value| line["event"] == wanted)
        .collect()
}

fn closed_unexpectedly(running: &Running) -> bool {
    running.state().diagnostics.closed_unexpectedly
}

#[test]
fn closing_it_myself_is_not_unexpected() {
    let running = Running::new();
    assert!(!closed_unexpectedly(&running));
    let running = running.reopen();
    assert!(!closed_unexpectedly(&running));
    running.desktop.ends();
    let running = Running::on(running.crashes());
    assert!(!closed_unexpectedly(&running));
}

#[test]
fn an_unexpected_close_is_told_once() {
    let running = Running::on(Running::new().crashes());
    assert!(closed_unexpectedly(&running));
    let mut running = running.reopen();
    assert!(!closed_unexpectedly(&running));
    let log = exported(&mut running);
    let closed = events(&log, "closed_unexpectedly");
    assert_eq!(closed.len(), 1);
    assert!(closed[0]["last_known"].is_string());
}

#[test]
fn dismissing_it_hides_it() {
    let mut running = Running::on(Running::new().crashes());
    running.apply(Action::DismissUnexpectedClose);
    assert!(!closed_unexpectedly(&running));
}

#[test]
fn saving_the_log_answers_the_offer() {
    let mut running = Running::on(Running::new().crashes());
    exported(&mut running);
    assert!(!closed_unexpectedly(&running));
    running.apply(Action::CloseLogExport);
    assert_eq!(running.state().diagnostics.export, None);
}

#[test]
fn being_replaced_by_a_new_version_is_not_unexpected() {
    let mut computer = Running::new().crashes();
    computer.version = "0.2.0";
    assert!(!closed_unexpectedly(&Running::on(computer)));
}

#[test]
fn where_it_failed_is_kept_without_what_it_said() {
    let running = Running::new();
    let was_told = Arc::new(AtomicBool::new(false));
    let telling = was_told.clone();
    set_hook(Box::new(move |_| telling.store(true, Ordering::SeqCst)));
    running.desktop.note_panics(false);
    let failed = catch_unwind(|| panic!("secret words"));
    drop(take_hook());
    assert!(failed.is_err());
    assert!(!was_told.load(Ordering::SeqCst));
    let mut computer = running.crashes();
    computer.version = "0.2.0";
    let mut running = Running::on(computer);
    assert!(closed_unexpectedly(&running));
    let log = exported(&mut running);
    let closed = events(&log, "closed_unexpectedly");
    let place = closed[0]["place"].as_str().expect("位置");
    assert!(
        place.starts_with("purrdr-desktop-core/tests/diagnostics.rs:"),
        "{place}"
    );
    assert!(!log.contains("secret words"));
}

#[test]
fn the_log_has_versions_connections_and_the_number_of_hosts() {
    let mut running = talking();
    running.computer.host.goes_offline();
    running.finish_retries();
    let log = exported(&mut running);
    let started = &events(&log, "started")[0];
    assert_eq!(started["version"], "0.1.0");
    assert_eq!(started["system"], std::env::consts::OS);
    assert_eq!(events(&log, "hosts").last().expect("主機數量")["count"], 1);
    let connections = events(&log, "connection");
    let told = |status: &str| connections.iter().any(|line| line["status"] == status);
    assert!(told("Connected"), "{log}");
    assert!(told("Reconnecting") || told("Troubled(Offline)"), "{log}");
}

#[test]
fn the_log_has_nothing_i_said_and_nowhere_i_connect_to() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a1", "The key is hunter2.")]);
    running.settle();
    send(&mut running, "My words are private");
    host.goes_offline();
    running.finish_retries();
    let link = host.link();
    let secrets = [
        "Studio Mac",
        "Refund",
        "refunds",
        "hunter2",
        "private",
        "Test Laptop",
        "127.0.0.1",
        "://",
        &link,
    ];
    let log = exported(&mut running);
    for secret in secrets {
        assert!(!log.contains(secret), "{secret}:{log}");
    }
    let state = running.state();
    assert!(!log.contains(state.hosts[0].id.as_str()));
}

#[test]
fn the_log_does_not_grow_without_end() {
    let running = Running::new();
    let file = running
        .computer
        .local_folder()
        .join("diagnostics/log.jsonl");
    let line = fs::read_to_string(&file).expect("記錄");
    let line = line.lines().next().expect("第一行").to_owned() + "\n";
    let computer = running.crashes();
    let lines = usize::try_from(MOST_BYTES).expect("大小") / line.len();
    fs::write(&file, line.repeat(lines)).expect("寫得進去");
    let mut running = Running::on(computer);
    let size = fs::metadata(&file).expect("記錄").len();
    assert!(size <= MOST_BYTES, "{size}");
    let log = exported(&mut running);
    assert_eq!(events(&log, "closed_unexpectedly").len(), 1);
    assert!(events(&log, "started").len() > 100);
}

#[test]
fn a_folder_that_cannot_be_written_is_told() {
    let mut running = Running::on(Running::new().crashes());
    let nowhere = folder(&running.computer).join("missing/log.jsonl");
    running.apply(Action::ExportDiagnosticLog(nowhere));
    let diagnostics = &running.state().diagnostics;
    assert_eq!(diagnostics.export, Some(LogExport::NotSaved));
    assert!(diagnostics.closed_unexpectedly);
}

#[cfg(unix)]
#[test]
fn only_my_user_account_can_read_the_log() {
    use std::os::unix::fs::PermissionsExt as _;

    let running = Running::new();
    let kept = running.computer.local_folder().join("diagnostics");
    let mode = |file: PathBuf| fs::metadata(file).expect("檔案").permissions().mode() & 0o777;
    assert_eq!(mode(kept.clone()), 0o700);
    assert_eq!(mode(kept.join("log.jsonl")), 0o600);
}

#[test]
fn the_file_is_named_after_the_time_in_utc() {
    let now = "2026-12-29T14:32:10+08:00".parse().expect("時間");
    assert_eq!(
        diagnostic_log_name(now),
        "purrdr-diagnostic-log-20261229-0632Z.jsonl"
    );
}

#[test]
fn what_stays_on_this_computer_is_not_beside_the_settings() {
    let mut running = talking();
    running.wait(6);
    running.computer.host.goes_offline();
    running.settle();
    send(&mut running, "Later");
    running.wait(6);
    let kept = |folder: PathBuf| {
        let names = ["diagnostics", "offline", "unsent"];
        names.map(|name| folder.join(name).is_dir())
    };
    assert_eq!(kept(running.computer.local_folder()), [true; 3]);
    assert_eq!(kept(folder(&running.computer)), [false; 3]);
}
