use crate::support;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use purrdr_desktop_core::{Action, LogExport, NotSent, OutgoingStatus, ToAttach};
use purrdr_desktop_testing::{Computer, FakeHost, FakeMessage};
use serde_json::{Value, json};
use support::Running;
use support::writing::{id, open, opened, outgoing, send, send_again, talking};

use OutgoingStatus::{CannotTell, Delivered, NotSent as WasNotSent, Unknown};

const DAY: i64 = 24 * 60 * 60;

fn prompts(running: &Running) -> Vec<String> {
    running.computer.host.agent().prompts()
}

fn times_asked(running: &Running) -> usize {
    running.computer.host.agent().times_asked()
}

fn file(computer: &Computer) -> PathBuf {
    let folder = computer.local_folder();
    folder.join("unsent").join("messages.json")
}

fn change_kept(computer: &Computer, change: impl Fn(&mut Value)) {
    let file = file(computer);
    let kept = fs::read(&file).expect("保存的訊息");
    let mut kept: Value = serde_json::from_slice(&kept).expect("JSON");
    kept.as_array_mut()
        .expect("清單")
        .iter_mut()
        .for_each(change);
    fs::write(file, kept.to_string()).expect("改寫");
}

fn sent_a_day_ago(computer: &Computer) {
    change_kept(computer, |kept| {
        let sent = kept["sent"]["message"].as_str().expect("送出過的訊息");
        let mut sent: Value = serde_json::from_str(sent).expect("訊息");
        sent["created_at"] = json!(sent["created_at"].as_i64().expect("時間") - DAY);
        kept["sent"]["message"] = sent.to_string().into();
    });
}

fn is_under_way(running: &mut Running, text: &str) {
    running.wait(6);
    running.computer.host.agent().holds_answers();
    send(running, text);
    assert_eq!(prompts(running), [text]);
}

fn reopened_after(running: Running, prepare: impl FnOnce(&Computer)) -> Running {
    let left = fs::read(file(&running.computer)).expect("保存的訊息");
    let Running {
        computer, desktop, ..
    } = running;
    drop(desktop);
    fs::write(file(&computer), left).expect("當機時的樣子");
    prepare(&computer);
    computer.host.agent().answers_at_once();
    let mut running = Running::on(computer);
    running.wait(20);
    open(&mut running, "Refund retries");
    running
}

fn reopened(running: Running) -> Running {
    reopened_after(running, |_| ())
}

fn pair_again(running: &mut Running) {
    running.pair();
    running.computer.host.approve();
    running.settle();
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    running.wait(20);
}

#[test]
fn a_message_sent_again_after_a_crash_reaches_the_agent_once() {
    let mut running = talking();
    is_under_way(&mut running, "Only once");
    let mut running = reopened(running);
    assert_eq!(outgoing(&running), [("Only once", Unknown)]);
    let asked = times_asked(&running);
    running.wait(600);
    assert_eq!(times_asked(&running), asked);
    send_again(&mut running, "Only once");
    assert_eq!(times_asked(&running), asked + 1);
    assert_eq!(prompts(&running), ["Only once"]);
    assert_eq!(outgoing(&running), [("Only once", Delivered)]);
    assert!(!file(&running.computer).exists());
}

#[test]
fn a_message_already_known_to_be_uncertain_is_still_the_same_after_quitting() {
    let mut running = talking();
    is_under_way(&mut running, "Only once");
    running.wait(60);
    assert_eq!(outgoing(&running), [("Only once", Unknown)]);
    running.computer.host.agent().answers_at_once();
    let mut running = running.reopen();
    open(&mut running, "Refund retries");
    send_again(&mut running, "Only once");
    assert_eq!(prompts(&running), ["Only once"]);
    assert_eq!(outgoing(&running), [("Only once", Delivered)]);
}

#[test]
fn a_message_that_already_shows_in_the_conversation_is_not_shown_twice() {
    let mut running = talking();
    is_under_way(&mut running, "Only once");
    let shows = |host: &FakeHost| {
        host.writes("t1", [FakeMessage::user("u2", "Only once")]);
    };
    let mut running = reopened_after(running, |computer| shows(&computer.host));
    assert_eq!(outgoing(&running), [("Only once", Unknown)]);
    send_again(&mut running, "Only once");
    assert_eq!(prompts(&running), ["Only once"]);
    assert_eq!(outgoing(&running), []);
}

#[test]
fn a_message_sent_again_while_offline_is_still_the_same_one() {
    let mut running = talking();
    is_under_way(&mut running, "Only once");
    let mut running = reopened(running);
    running.computer.host.goes_offline();
    running.settle();
    send_again(&mut running, "Only once");
    assert_eq!(outgoing(&running), [("Only once", OutgoingStatus::Queued)]);
    let mut running = running.reopen();
    running.computer.host.comes_back();
    running.finish_retries();
    open(&mut running, "Refund retries");
    assert_eq!(prompts(&running), ["Only once"]);
    assert_eq!(outgoing(&running), [("Only once", Delivered)]);
}

#[test]
fn a_message_the_host_no_longer_remembers_is_left_for_me_to_check() {
    let mut running = talking();
    is_under_way(&mut running, "Old");
    let mut running = reopened_after(running, sent_a_day_ago);
    let asked = times_asked(&running);
    send_again(&mut running, "Old");
    assert_eq!(outgoing(&running), [("Old", CannotTell)]);
    running.wait(600);
    assert_eq!(times_asked(&running), asked);
    let mut running = running.reopen();
    open(&mut running, "Refund retries");
    assert_eq!(outgoing(&running), [("Old", CannotTell)]);
    assert_eq!(times_asked(&running), asked);
    send_again(&mut running, "Old");
    assert_eq!(prompts(&running), ["Old", "Old"]);
    assert_eq!(outgoing(&running), [("Old", Delivered)]);
}

#[test]
fn an_uncertain_message_that_waited_too_long_is_still_uncertain() {
    let mut running = talking();
    is_under_way(&mut running, "Only once");
    let mut running = reopened(running);
    running.computer.host.goes_offline();
    running.settle();
    send_again(&mut running, "Only once");
    running.wait(20 * 60);
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(outgoing(&running), [("Only once", Unknown)]);
    assert_eq!(prompts(&running), ["Only once"]);
    send_again(&mut running, "Only once");
    assert_eq!(prompts(&running), ["Only once"]);
    assert_eq!(outgoing(&running), [("Only once", Delivered)]);
}

#[test]
fn a_kept_message_the_host_refuses_is_still_there_after_quitting() {
    let mut running = talking();
    is_under_way(&mut running, "Before");
    let mut running = reopened(running);
    pair_again(&mut running);
    open(&mut running, "Refund retries");
    send_again(&mut running, "Before");
    running.computer.host.agent().refuses("agent_blocked", None);
    send_again(&mut running, "Before");
    let refused = outgoing(&running)[0].1;
    assert!(matches!(refused, WasNotSent(_)));
    let mut running = running.reopen();
    open(&mut running, "Refund retries");
    assert_eq!(outgoing(&running), [("Before", refused)]);
}

#[test]
fn what_i_wrote_behind_it_does_not_go_out_either() {
    let mut running = talking();
    is_under_way(&mut running, "Old");
    let mut running = reopened_after(running, sent_a_day_ago);
    running.computer.host.goes_offline();
    running.settle();
    send_again(&mut running, "Old");
    send(&mut running, "Next");
    running.computer.host.comes_back();
    running.finish_retries();
    let earlier = WasNotSent(NotSent::EarlierNotSent);
    assert_eq!(outgoing(&running), [("Old", CannotTell), ("Next", earlier)]);
    assert_eq!(prompts(&running), ["Old"]);
}

#[test]
fn a_message_from_before_pairing_again_is_never_sent_with_its_old_key() {
    let mut running = talking();
    is_under_way(&mut running, "Before");
    let mut running = reopened(running);
    pair_again(&mut running);
    open(&mut running, "Refund retries");
    let asked = times_asked(&running);
    send_again(&mut running, "Before");
    assert_eq!(outgoing(&running), [("Before", CannotTell)]);
    assert_eq!(times_asked(&running), asked);
    assert_eq!(prompts(&running), ["Before"]);
    send_again(&mut running, "Before");
    assert_eq!(outgoing(&running), [("Before", Delivered)]);
    assert_eq!(prompts(&running), ["Before", "Before"]);
}

#[test]
fn pairing_again_without_closing_leaves_an_uncertain_message_for_me_too() {
    let mut running = talking();
    is_under_way(&mut running, "Before");
    running.wait(60);
    running.computer.host.agent().answers_at_once();
    pair_again(&mut running);
    open(&mut running, "Refund retries");
    let asked = times_asked(&running);
    send_again(&mut running, "Before");
    assert_eq!(outgoing(&running), [("Before", CannotTell)]);
    assert_eq!(times_asked(&running), asked);
}

#[test]
fn a_message_kept_by_an_older_version_cannot_be_told_apart() {
    let mut running = talking();
    running.wait(6);
    running.computer.host.goes_offline();
    running.settle();
    send(&mut running, "Old file");
    running.computer.host.agent().holds_answers();
    running.computer.host.comes_back();
    running.finish_retries();
    let mut running = reopened_after(running, |computer| {
        change_kept(computer, |kept| {
            kept.as_object_mut().expect("訊息").remove("sent");
        });
    });
    assert_eq!(outgoing(&running), [("Old file", CannotTell)]);
    assert_eq!(prompts(&running), ["Old file"]);
    send_again(&mut running, "Old file");
    assert_eq!(prompts(&running), ["Old file", "Old file"]);
}

fn with_a_file_under_way() -> Running {
    let mut running = talking();
    running.wait(6);
    let notes = ToAttach::Pasted {
        name: "notes.txt".into(),
        content: b"notes".to_vec(),
    };
    running.computer.host.agent().holds_answers();
    running.apply(Action::Attach(opened(&running), notes));
    while running.state().composer().attaching.is_reading {
        std::thread::sleep(Duration::from_millis(1));
        running.settle();
    }
    send(&mut running, "Read this");
    for _ in 0..1000 {
        if !prompts(&running).is_empty() {
            return running;
        }
        std::thread::sleep(Duration::from_millis(1));
        running.settle();
    }
    panic!("一直沒有送出");
}

fn lost_files(running: &Running) -> Vec<String> {
    let sent = &running.state().composer().outgoing[0];
    sent.lost_files.iter().map(ToString::to_string).collect()
}

#[test]
fn a_message_with_a_file_is_also_sent_again_as_the_same_one() {
    let mut running = reopened(with_a_file_under_way());
    assert_eq!(outgoing(&running), [("Read this", Unknown)]);
    assert_eq!(lost_files(&running), ["notes.txt"]);
    assert!(running.state().composer().outgoing[0].can_send_again);
    send_again(&mut running, "Read this");
    assert_eq!(prompts(&running), ["Read this\n/tmp/purrdr-uploads/0.txt"]);
    assert_eq!(outgoing(&running), [("Read this", Delivered)]);
}

#[test]
fn a_message_whose_files_are_gone_can_only_be_put_back() {
    let mut running = reopened_after(with_a_file_under_way(), sent_a_day_ago);
    send_again(&mut running, "Read this");
    assert_eq!(outgoing(&running), [("Read this", CannotTell)]);
    assert!(!running.state().composer().outgoing[0].can_send_again);
    send_again(&mut running, "Read this");
    assert_eq!(outgoing(&running), [("Read this", CannotTell)]);
    assert_eq!(prompts(&running).len(), 1);
    let back = Action::EditOutgoing(opened(&running), id(&running, "Read this"));
    running.apply(back);
    assert_eq!(&*running.state().composer().draft, "Read this");
    assert_eq!(outgoing(&running), []);
}

#[test]
fn quitting_is_not_warned_about_what_already_went_out() {
    let mut running = talking();
    is_under_way(&mut running, "Only once");
    running.wait(60);
    assert_eq!(running.state().unsent.count, 0);
    assert!(file(&running.computer).exists());
    running.apply(Action::KeepOfflineContent(false));
    assert!(!file(&running.computer).exists());
    assert!(!running.state().unsent.are_lost_by_quitting());
}

#[test]
fn hiding_an_uncertain_message_forgets_it() {
    let mut running = talking();
    is_under_way(&mut running, "Only once");
    let mut running = reopened(running);
    let hide = Action::DismissOutgoing(opened(&running), id(&running, "Only once"));
    running.apply(hide);
    assert!(!file(&running.computer).exists());
    assert_eq!(outgoing(&running), []);
}

#[test]
fn what_was_said_and_its_key_never_reach_the_log() {
    let mut running = talking();
    is_under_way(&mut running, "Refund only order 4411");
    let mut running = reopened_after(running, |computer| {
        let kept = fs::read_to_string(file(computer)).expect("保存的訊息");
        assert!(kept.contains("order 4411"));
    });
    let kept = fs::read(file(&running.computer)).expect("保存的訊息");
    let kept: Value = serde_json::from_slice(&kept).expect("JSON");
    let sent = kept[0]["sent"]["message"].as_str().expect("送出過的訊息");
    let sent: Value = serde_json::from_str(sent).expect("訊息");
    let key = sent["key"].as_str().expect("識別碼").to_owned();
    send_again(&mut running, "Refund only order 4411");
    let log = running.computer.folder().join("exported.jsonl");
    running.apply(Action::ExportDiagnosticLog(log.clone()));
    let export = running.state().diagnostics.export.clone();
    assert_eq!(export, Some(LogExport::Saved(log.clone())));
    let log = fs::read_to_string(log).expect("紀錄");
    let settings = running.settings();
    for private in ["order 4411", &key] {
        assert!(!log.contains(private));
        assert!(!settings.contains(private));
    }
}

#[cfg(unix)]
#[test]
fn only_i_can_read_what_went_out() {
    use std::os::unix::fs::PermissionsExt as _;

    let mut running = talking();
    is_under_way(&mut running, "Private");
    let mode = |path: PathBuf| fs::metadata(path).expect("檔案").permissions().mode() & 0o777;
    let file = file(&running.computer);
    assert_eq!(mode(file.parent().expect("資料夾").to_owned()), 0o700);
    assert_eq!(mode(file), 0o600);
}
