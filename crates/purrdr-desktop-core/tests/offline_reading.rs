use crate::support;

use std::fs;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use purrdr_desktop_core::OfflineNews;
use purrdr_desktop_core::{Action, RowContent};
use purrdr_desktop_testing::{Computer, FakeMessage};
use support::Running;
use support::writing::{open, opened, outgoing, send, talking, two_chats};

fn said(running: &Running) -> Vec<String> {
    let rows = running.state().conversation().rows.iter();
    let said = rows.filter_map(|row| match &row.content {
        RowContent::User(said) => Some(said.text.clone()),
        RowContent::Prose(text) => Some(text.clone()),
        _ => None,
    });
    said.collect()
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let entries = entries.map(|entry| entry.expect("檔案").path());
    entries
        .flat_map(|path| {
            if path.is_dir() {
                files_in(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

fn kept_files(running: &Running) -> Vec<PathBuf> {
    files_in(&running.computer.local_folder())
}

fn file_with(running: &Running, words: &str) -> PathBuf {
    let mut files = kept_files(running).into_iter();
    let found = files.find(|file| {
        let content = fs::read(file).expect("讀得到");
        String::from_utf8_lossy(&content).contains(words)
    });
    found.expect("存著的檔案")
}

fn goes_offline(running: &mut Running) {
    running.settle();
    running.computer.host.goes_offline();
    running.settle();
}

fn comes_back(running: &mut Running) {
    running.computer.host.comes_back();
    running.finish_retries();
}

#[test]
fn what_was_read_stays_with_its_time_and_is_replaced_without_repeats_every_time_the_host_returns() {
    let mut running = talking();
    goes_offline(&mut running);
    let conversation = running.state().conversation();
    assert!(conversation.is_offline());
    assert!(conversation.read_at().is_some());
    assert_eq!(said(&running), ["Why do refunds fail?"]);

    for time in 0..3 {
        let host = &running.computer.host;
        let id = format!("a{time}");
        host.writes("t1", [FakeMessage::agent(&id, &format!("Answer {time}"))]);
        comes_back(&mut running);
        assert!(!running.state().conversation().is_offline());
        assert!(running.state().conversation().has_caught_up());
        assert_eq!(said(&running).len(), time + 2);
        goes_offline(&mut running);
        assert_eq!(said(&running).len(), time + 2);
    }
    let latest = ["Why do refunds fail?", "Answer 0", "Answer 1", "Answer 2"];
    assert_eq!(said(&running), latest);
}

#[test]
fn a_damaged_file_counts_as_missing_leaves_the_others_and_is_made_again() {
    let mut running = talking();
    open(&mut running, "Release notes");
    goes_offline(&mut running);
    running.wait(6);
    let damaged = file_with(&running, "Why do refunds fail?");
    fs::write(&damaged, b"\0\0 not a chat").expect("弄壞");

    let mut running = running.reopen();
    open(&mut running, "Release notes");
    assert_eq!(said(&running), ["Notes"]);
    comes_back(&mut running);
    open(&mut running, "Refund retries");
    assert_eq!(said(&running), ["Why do refunds fail?"]);
    running.wait(6);
    goes_offline(&mut running);
    let mut running = running.reopen();
    open(&mut running, "Refund retries");
    assert_eq!(said(&running), ["Why do refunds fail?"]);
}

#[cfg(unix)]
#[test]
fn what_cannot_be_deleted_is_counted_and_can_be_tried_again() {
    use std::os::unix::fs::PermissionsExt;
    let mut running = talking();
    running.wait(6);
    let file = file_with(&running, "Why do refunds fail?");
    let folder = file.parent().expect("資料夾").to_owned();
    let allow = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode));
    allow(0o500).expect("鎖住");
    running.apply(Action::ClearOfflineContent);
    running.wait(6);
    let news = running.state().offline_content.news;
    allow(0o700).expect("解開");
    assert!(
        matches!(news, Some(OfflineNews::NotCleared { left: 1 })),
        "{news:?}"
    );

    running.apply(Action::ClearOfflineContent);
    running.wait(6);
    let news = running.state().offline_content.news;
    assert!(
        matches!(news, Some(OfflineNews::Cleared { .. })),
        "{news:?}"
    );
    assert!(!file.exists());
}

#[test]
fn a_read_only_device_reads_offline_as_well() {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let mut running = Running::with_the_host_of(computer);
    let host = &running.computer.host;
    host.writes("t1", [FakeMessage::agent("a", "Seen by a viewer")]);
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    goes_offline(&mut running);
    let mut running = running.reopen();
    open(&mut running, "Refund retries");
    assert_eq!(said(&running), ["Seen by a viewer"]);
}

#[test]
fn clearing_offline_leaves_the_queued_words_in_the_open_chat() {
    let mut running = talking();
    goes_offline(&mut running);
    send(&mut running, "Keep me");
    running.apply(Action::ClearOfflineContent);
    running.wait(6);
    assert_eq!(outgoing(&running)[0].0, "Keep me");
    assert_eq!(opened(&running), running.key("Refund retries"));
}
