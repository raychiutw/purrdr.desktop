use crate::support;

use std::fs::{self, File};
use std::path::PathBuf;

use purrdr_desktop_core::{
    Action, Attaching, Blocked, ConnectionId, ImageKind, NotAttached, NotSent, OutgoingStatus,
    ToAttach, Typed, UploadStatus, UploadTrouble, Viewer, told_file_size,
};
use purrdr_desktop_testing::{Certificate, Computer, FakeChat, FakeMessage};
use support::Running;
use support::writing::{
    id, open, opened, outgoing, send, send_again, talking, talks_in, two_chats, write,
};
use tempfile::TempDir;

use OutgoingStatus::{Delivered, NotSent as WasNotSent, Unknown};
use UploadStatus::{NotUploaded, Uploaded, Uploading, Waiting};

const MEGABYTE: u64 = 1024 * 1024;
const CHUNK: usize = 512 * 1024;
const HOME: &str = "https://192.0.2.20:47821";

struct Files(TempDir);

impl Files {
    fn new() -> Self {
        Self(TempDir::new().expect("資料夾"))
    }

    fn with(&self, name: &str, content: &[u8]) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, content).expect("寫入檔案");
        path
    }

    fn of_size(&self, name: &str, size: u64) -> PathBuf {
        let path = self.0.path().join(name);
        let file = File::create(&path).expect("建立檔案");
        file.set_len(size).expect("調整大小");
        path
    }
}

fn attach(running: &mut Running, paths: impl IntoIterator<Item = PathBuf>) {
    begin_attaching(running, paths);
    finish_reading(running);
}

fn begin_attaching(running: &mut Running, paths: impl IntoIterator<Item = PathBuf>) {
    let files = ToAttach::Files(paths.into_iter().collect());
    let chat = opened(running);
    running.desktop.apply(Action::Attach(chat, files));
}

fn finish_reading(running: &mut Running) {
    for _ in 0..200 {
        running.settle();
        if !attaching(running).is_reading {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("一直沒讀完");
}

fn talking_on(computer: Computer) -> Running {
    let mut running = Running::with_the_host_of(computer);
    running.computer.host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    running
}

fn paste(running: &mut Running, content: &[u8]) {
    let pasted = ToAttach::Pasted {
        name: "Pasted image.png".into(),
        content: content.into(),
    };
    let chat = opened(running);
    running.apply(Action::Attach(chat, pasted));
}

fn attaching(running: &Running) -> &Attaching {
    &running.state().composer().attaching
}

fn attached(running: &Running) -> Vec<(String, UploadStatus)> {
    let items = attaching(running).items.iter();
    items
        .map(|item| (item.name.to_string(), item.status))
        .collect()
}

fn names(running: &Running) -> Vec<String> {
    let attached = attached(running).into_iter();
    attached.map(|(name, _)| name).collect()
}

fn remove(running: &mut Running, name: &str) {
    remove_at_once(running, name);
    running.settle();
}

fn remove_at_once(running: &mut Running, name: &str) {
    let mut items = attaching(running).items.iter();
    let id = items.find(|item| *item.name == *name).expect("附件").id;
    let chat = opened(running);
    running.desktop.apply(Action::RemoveAttachment(chat, id));
}

fn send_it(running: &mut Running) {
    let chat = opened(running);
    running.apply(Action::Send(chat));
}

fn prompts(running: &Running) -> Vec<String> {
    running.computer.host.agent().prompts()
}

#[test]
fn files_are_uploaded_only_when_sent_and_then_go_with_the_message() {
    let (mut running, files) = (talking(), Files::new());
    let picture = files.with("before.PNG", b"picture");
    let spec = files.with("export spec.pdf", b"spec");
    attach(&mut running, [picture, spec]);
    assert_eq!(
        attached(&running),
        [
            ("before.PNG".into(), Waiting),
            ("export spec.pdf".into(), Waiting)
        ]
    );
    let items = &attaching(&running).items;
    assert_eq!(items[0].kind, Some(ImageKind::Png));
    assert_eq!((items[1].kind, items[1].size()), (None, 4));
    let host = running.computer.host.clone();
    assert!(host.uploads().is_empty());

    send(&mut running, "Fix it like this picture");
    let uploads = host.uploads();
    assert_eq!(uploads.len(), 2);
    assert_eq!(uploads[0].content, b"picture");
    assert_eq!(uploads[1].extension.as_deref(), Some("pdf"));
    assert_eq!(
        prompts(&running),
        ["Fix it like this picture\n/tmp/purrdr-uploads/0.PNG\n/tmp/purrdr-uploads/1.pdf"]
    );
    assert!(attaching(&running).items.is_empty());
    assert_eq!(
        outgoing(&running),
        [("Fix it like this picture", Delivered)]
    );
    assert_eq!(running.state().composer().outgoing[0].files.len(), 2);
    assert_eq!(&*running.state().composer().draft, "");
}

#[test]
fn a_file_can_go_without_words() {
    let (mut running, files) = (talking(), Files::new());
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    send_it(&mut running);
    assert_eq!(prompts(&running), ["/tmp/purrdr-uploads/0.txt"]);
}

#[test]
fn a_file_without_words_is_not_shown_twice_once_it_is_in_the_conversation() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    send_it(&mut running);
    assert_eq!(outgoing(&running).len(), 1);
    let sent = [("file", "/tmp/purrdr-uploads/0.txt")];
    host.writes("t1", [FakeMessage::user("u2", "").uploads(0, &sent)]);
    running.settle();
    assert!(outgoing(&running).is_empty());

    send(&mut running, "Read it");
    assert_eq!(outgoing(&running), [("Read it", Delivered)]);
    host.writes("t1", [FakeMessage::user("u3", "Read it")]);
    running.settle();
    assert!(outgoing(&running).is_empty());
}

#[test]
fn at_most_ten_go_with_one_message() {
    let (mut running, files) = (talking(), Files::new());
    let paths = (0..13).map(|place| files.with(&format!("{place}.txt"), b"x"));
    let paths: Vec<_> = paths.collect();
    attach(&mut running, paths);
    assert_eq!(names(&running).len(), 10);
    let too_many = Some(NotAttached::TooMany { left_out: 3 });
    assert!(attaching(&running).not_attached == too_many);
    let chat = opened(&running);
    running.apply(Action::DismissNotAttached(chat));
    assert!(attaching(&running).not_attached.is_none());
    paste(&mut running, b"one more");
    assert_eq!(names(&running).len(), 10);
    let one_more = Some(NotAttached::TooMany { left_out: 1 });
    assert!(attaching(&running).not_attached == one_more);
}

#[test]
fn what_is_too_large_or_cannot_be_read_is_told_at_once() {
    let (mut running, files) = (talking(), Files::new());
    let most = files.of_size("most.png", 20 * MEGABYTE);
    let picture = files.of_size("large.jpg", 20 * MEGABYTE + 1);
    let movie = files.of_size("recording.mov", 64 * MEGABYTE);
    let as_a_file = files.of_size("archive.zip", 25 * MEGABYTE);
    let folder = files.0.path().to_owned();
    attach(&mut running, [most, picture, movie, as_a_file, folder]);
    assert_eq!(names(&running), ["most.png", "archive.zip"]);

    let mut told = Vec::new();
    while let Some(why) = attaching(&running).not_attached.clone() {
        told.push(match why {
            NotAttached::TooLarge { name, size } => format!("{name} {}", told_file_size(size)),
            NotAttached::Unreadable { .. } => "unreadable".into(),
            NotAttached::TooMany { .. } => "too many".into(),
        });
        let chat = opened(&running);
        running.apply(Action::DismissNotAttached(chat));
    }
    told.sort();
    assert_eq!(
        told,
        ["large.jpg 21 MB", "recording.mov 67 MB", "unreadable"]
    );
}

#[test]
fn progress_is_told_and_removing_the_file_sends_the_rest() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    host.takes_only_chunks(1);
    attach(
        &mut running,
        [
            files.with("spec.pdf", &vec![7; CHUNK * 4]),
            files.with("notes.txt", b"notes"),
        ],
    );
    send(&mut running, "Read these");
    assert!(attaching(&running).is_uploading);
    assert_eq!(
        attached(&running),
        [
            ("spec.pdf".into(), Uploading { percent: 25 }),
            ("notes.txt".into(), Uploading { percent: 0 })
        ]
    );
    assert!(prompts(&running).is_empty() && outgoing(&running).is_empty());
    assert_eq!(&*running.state().composer().draft, "Read these");
    send_it(&mut running);
    assert_eq!(host.uploads().len(), 1);

    host.takes_only_chunks(None);
    remove(&mut running, "spec.pdf");
    assert_eq!(prompts(&running), ["Read these\n/tmp/purrdr-uploads/1.txt"]);
    assert!(!attaching(&running).is_uploading);
}

#[test]
fn removing_the_last_file_during_an_upload_stops_and_keeps_the_words() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    host.takes_only_chunks(1);
    let spec = files.with("spec.pdf", &vec![7; CHUNK * 4]);
    attach(&mut running, [spec]);
    send(&mut running, "Read this");
    assert!(attaching(&running).is_uploading);
    remove(&mut running, "spec.pdf");
    assert!(!attaching(&running).is_uploading);
    assert!(prompts(&running).is_empty() && outgoing(&running).is_empty());
    assert_eq!(&*running.state().composer().draft, "Read this");

    host.takes_only_chunks(None);
    running.wait(70);
    assert!(prompts(&running).is_empty());
    send_it(&mut running);
    assert_eq!(prompts(&running), ["Read this"]);
}

#[test]
fn a_failed_upload_sends_nothing_and_only_what_is_left_is_uploaded_again() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    host.takes_only_chunks(1);
    attach(
        &mut running,
        [files.with("one.txt", b"one"), files.with("two.txt", b"two")],
    );
    send(&mut running, "Read these");
    running.wait(70);
    assert_eq!(attaching(&running).trouble, Some(UploadTrouble::Unknown));
    assert_eq!(
        attached(&running),
        [
            ("one.txt".into(), Uploaded),
            ("two.txt".into(), NotUploaded)
        ]
    );
    assert!(!attaching(&running).is_uploading);
    assert!(prompts(&running).is_empty());
    assert_eq!(&*running.state().composer().draft, "Read these");

    host.takes_only_chunks(None);
    send_it(&mut running);
    assert_eq!(host.uploads().len(), 3);
    assert_eq!(
        prompts(&running),
        ["Read these\n/tmp/purrdr-uploads/0.txt\n/tmp/purrdr-uploads/2.txt"]
    );
}

#[test]
fn attachments_stay_with_their_chat() {
    let (mut running, files) = (talking(), Files::new());
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    open(&mut running, "Release notes");
    assert!(names(&running).is_empty());
    open(&mut running, "Refund retries");
    assert_eq!(names(&running), ["notes.txt"]);
    assert!(!running.settings().to_string().contains("notes.txt"));
    assert!(!format!("{:?}", running.state()).contains("notes.txt"));
}

#[test]
fn nothing_with_attachments_is_sent_while_offline() {
    let (mut running, files) = (talking(), Files::new());
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    write(&mut running, "Read this");
    let host = running.computer.host.clone();
    host.goes_offline();
    running.settle();
    assert_eq!(running.state().composer().blocked, Some(Blocked::Offline));
    send_it(&mut running);
    assert_eq!(attached(&running), [("notes.txt".into(), Waiting)]);
    host.comes_back();
    running.wait(30);
    assert!(host.uploads().is_empty() && prompts(&running).is_empty());
    send_it(&mut running);
    assert_eq!(prompts(&running), ["Read this\n/tmp/purrdr-uploads/0.txt"]);
}

#[test]
fn an_older_host_takes_no_files() {
    let files = Files::new();
    let computer = Computer::new();
    computer.host.is_version("0.6.0");
    let mut running = talking_on(computer);
    assert!(attaching(&running).needs_newer_host);
    begin_attaching(&mut running, [files.with("notes.txt", b"notes")]);
    assert!(!attaching(&running).is_reading);
    paste(&mut running, b"picture");
    assert!(names(&running).is_empty());
}

#[test]
fn a_device_that_only_watches_takes_no_files() {
    let files = Files::new();
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let mut running = talking_on(computer);
    assert_eq!(running.state().composer().blocked, Some(Blocked::ReadOnly));
    begin_attaching(&mut running, [files.with("notes.txt", b"notes")]);
    assert!(!attaching(&running).is_reading);
    paste(&mut running, b"picture");
    assert!(names(&running).is_empty());
}

#[test]
fn nothing_is_sent_until_every_file_has_been_read() {
    let (mut running, files) = (talking(), Files::new());
    write(&mut running, "Read this");
    begin_attaching(&mut running, [files.with("notes.txt", b"notes")]);
    assert!(attaching(&running).is_reading);
    let chat = opened(&running);
    running.desktop.apply(Action::Send(chat));
    finish_reading(&mut running);
    assert!(!attaching(&running).is_reading);
    assert_eq!(attached(&running), [("notes.txt".into(), Waiting)]);
    assert!(prompts(&running).is_empty());
    send_it(&mut running);
    assert_eq!(prompts(&running), ["Read this\n/tmp/purrdr-uploads/0.txt"]);
}

#[test]
fn a_file_still_being_read_can_be_removed_and_does_not_come_back() {
    let (mut running, files) = (talking(), Files::new());
    write(&mut running, "Read this");
    let (slow, notes) = (
        files.with("slow.txt", b"slow"),
        files.with("notes.txt", b"n"),
    );
    begin_attaching(&mut running, [slow.clone(), notes]);
    assert_eq!(names(&running), ["slow.txt", "notes.txt"]);
    remove_at_once(&mut running, "slow.txt");
    assert!(attaching(&running).is_reading);
    finish_reading(&mut running);
    assert_eq!(attached(&running), [("notes.txt".into(), Waiting)]);

    remove(&mut running, "notes.txt");
    begin_attaching(&mut running, [slow]);
    remove_at_once(&mut running, "slow.txt");
    assert!(!attaching(&running).is_reading);
    send_it(&mut running);
    assert_eq!(prompts(&running), ["Read this"]);
    std::thread::sleep(std::time::Duration::from_millis(50));
    running.settle();
    assert!(names(&running).is_empty());
}

#[test]
fn what_cannot_be_added_leaves_its_place_to_the_next_file() {
    let (mut running, files) = (talking(), Files::new());
    let large = files.of_size("large.zip", 25 * MEGABYTE + 1);
    let more = (0..12).map(|place| files.with(&format!("{place}.txt"), b"x"));
    let paths: Vec<_> = std::iter::once(large).chain(more).collect();
    attach(&mut running, paths);
    let added: Vec<_> = (0..10).map(|place| format!("{place}.txt")).collect();
    assert_eq!(names(&running), added);
    let chat = opened(&running);
    running.apply(Action::DismissNotAttached(chat));
    let too_many = Some(NotAttached::TooMany { left_out: 2 });
    assert!(attaching(&running).not_attached == too_many);
}

#[test]
fn an_earlier_message_is_not_mixed_into_the_one_being_uploaded() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    host.agent().refuses("pane_changed", None);
    send(&mut running, "Earlier");
    host.agent().accepts();
    host.takes_only_chunks(0);
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    send(&mut running, "Now");
    assert!(attaching(&running).is_uploading);
    let edit = Action::EditOutgoing(opened(&running), id(&running, "Earlier"));
    running.apply(edit);
    assert_eq!(&*running.state().composer().draft, "Now");
    assert_eq!(outgoing(&running).len(), 1);
}

#[test]
fn an_upload_the_relay_stopped_is_only_cut_off_once_the_direct_line_is_back() {
    let (mut running, _files, [_, home]) = the_relay_takes_over_an_upload();
    let studio = running.state().hosts[0].id.clone();
    running.apply(Action::UseConnection(studio, home));
    running.wait(30);
    let trouble = attaching(&running).trouble;
    assert_eq!(trouble, Some(UploadTrouble::Disconnected));
}

fn the_relay_takes_over_an_upload() -> (Running, Files, [ConnectionId; 2]) {
    let files = Files::new();
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let mut running = talking_on(computer);
    let host = running.computer.host.clone();
    host.answers_at(HOME, Certificate::Trusted);
    let studio = running.state().hosts[0].id.clone();
    running.apply(Action::AddConnectionTo(studio.clone()));
    running.apply(Action::EnterAddress);
    running.apply(Action::PairAt {
        address: Typed::new(HOME),
        code: Typed::new("K7QM-2XPA"),
    });
    host.approve();
    running.wait(3);
    running.apply(Action::AddAsConnectionMethod);
    running.apply(Action::CancelAddingHost);
    let methods = running.state().hosts[0].connections.all();
    let [relay, home] = [methods[0].id.clone(), methods[1].id.clone()];
    running.apply(Action::UseConnection(studio.clone(), home.clone()));
    running.wait(30);
    open(&mut running, "Refund retries");
    attach(
        &mut running,
        [
            files.with("notes.txt", b"notes"),
            files.of_size("spec.pdf", 18 * MEGABYTE),
        ],
    );
    let chat = opened(&running);
    running.desktop.apply(Action::Send(chat));
    running.computer.settle();
    assert_eq!(host.uploads().len(), 1);
    assert!(attaching(&running).is_uploading);

    running
        .desktop
        .apply(Action::UseConnection(studio, relay.clone()));
    running.wait(30);
    assert_eq!(
        attached(&running),
        [
            ("notes.txt".into(), Uploaded),
            ("spec.pdf".into(), NotUploaded)
        ]
    );
    assert_eq!(host.uploads().len(), 1);
    assert_eq!(attaching(&running).trouble, Some(UploadTrouble::UsesQuota));
    (running, files, [relay, home])
}

#[test]
fn quota_is_asked_about_when_the_relay_takes_over_during_an_upload() {
    let (mut running, _files, _) = the_relay_takes_over_an_upload();
    assert!(prompts(&running).is_empty());
    send_it(&mut running);
    assert!(running.state().quota_to_use().is_some());
}

#[test]
fn a_large_upload_through_the_relay_is_asked_about_first() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    attach(
        &mut running,
        [files.of_size("export spec.pdf", 18 * MEGABYTE)],
    );
    send(&mut running, "Read this");
    let quota = running.state().quota_to_use().expect("詢問").clone();
    assert_eq!(quota.name.as_deref(), Some("export spec.pdf"));
    assert_eq!((quota.count, quota.size), (1, 18 * MEGABYTE));
    assert!(host.uploads().is_empty());

    let chat = opened(&running);
    running.apply(Action::UseQuota(Viewer::Main, chat.clone(), false));
    assert!(running.state().quota_to_use().is_none());
    assert_eq!(attached(&running), [("export spec.pdf".into(), Waiting)]);
    running.apply(Action::UseQuota(Viewer::Main, chat.clone(), true));
    assert!(host.uploads().is_empty());

    send_it(&mut running);
    paste(&mut running, &vec![7; 2 * MEGABYTE as usize]);
    assert!(running.state().quota_to_use().is_none());
    running.apply(Action::UseQuota(Viewer::Main, chat.clone(), true));
    let quota = running.state().quota_to_use().expect("再問一次");
    assert_eq!((quota.count, quota.size), (2, 20 * MEGABYTE));
    assert!(host.uploads().is_empty());

    running.apply(Action::UseQuota(Viewer::Main, chat, true));
    assert_eq!(
        prompts(&running),
        ["Read this\n/tmp/purrdr-uploads/0.pdf\n/tmp/purrdr-uploads/1.png"]
    );
}

#[test]
fn a_direct_connection_uses_no_quota() {
    let files = Files::new();
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    let mut running = Running::on(computer);
    running.pair();
    running.computer.host.approve();
    running.wait(3);
    let name = "Studio Mac".into();
    running.apply(Action::FinishAddingHost { name });
    running.computer.host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    attach(&mut running, [files.of_size("spec.pdf", 18 * MEGABYTE)]);
    send_it(&mut running);
    assert!(running.state().quota_to_use().is_none());
    assert_eq!(prompts(&running), ["/tmp/purrdr-uploads/0.pdf"]);
}

#[test]
fn an_uncertain_message_is_not_sent_or_uploaded_again_by_itself() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    send(&mut running, "Only once");
    running.wait(120);
    assert_eq!(outgoing(&running), [("Only once", Unknown)]);
    let asked = host.agent().times_asked();
    running.wait(120);
    assert_eq!(host.agent().times_asked(), asked);
    assert_eq!(host.uploads().len(), 1);
    assert!(names(&running).is_empty());
}

#[test]
fn a_message_that_was_not_sent_gives_its_files_back() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    host.agent().refuses("pane_changed", None);
    send(&mut running, "Read this");
    let status = outgoing(&running)[0].1;
    assert_eq!(status, WasNotSent(NotSent::ChatChanged));

    host.agent().accepts();
    send_again(&mut running, "Read this");
    assert_eq!(prompts(&running), ["Read this\n/tmp/purrdr-uploads/0.txt"]);

    attach(&mut running, [files.with("more.txt", b"more")]);
    host.agent().refuses("pane_changed", None);
    send(&mut running, "And this");
    let edit = Action::EditOutgoing(opened(&running), id(&running, "And this"));
    running.apply(edit);
    assert_eq!(attached(&running), [("more.txt".into(), Uploaded)]);
    assert_eq!(&*running.state().composer().draft, "And this");
    host.agent().accepts();
    send_it(&mut running);
    assert_eq!(host.uploads().len(), 2);
    assert_eq!(
        prompts(&running).last().map(String::as_str),
        Some("And this\n/tmp/purrdr-uploads/1.txt")
    );
}

fn in_two_windows(running: &mut Running) -> Viewer {
    let chat = opened(running);
    running.apply(Action::OpenChatWindow(chat.clone()));
    Viewer::Window(chat)
}

fn quota_in(running: &Running, viewer: &Viewer) -> Option<u64> {
    let view = running.state().view(viewer).expect("視窗");
    view.quota_to_use.as_ref().map(|quota| quota.size)
}

#[test]
fn what_i_changed_in_another_window_is_checked_before_using_quota() {
    let (mut running, files) = (talking(), Files::new());
    let window = in_two_windows(&mut running);
    let chat = opened(&running);
    running.apply(Action::LookAtChatWindow(None));
    attach(&mut running, [files.of_size("spec.pdf", 18 * MEGABYTE)]);
    send(&mut running, "Read this");
    assert_eq!(quota_in(&running, &Viewer::Main), Some(18 * MEGABYTE));
    assert_eq!(quota_in(&running, &window), None);

    let token = ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat();
    write(&mut running, &token);
    let use_quota = Action::UseQuota(Viewer::Main, chat, true);
    running.apply(use_quota.clone());
    assert!(running.state().found_secrets().is_some());
    assert!(running.computer.host.uploads().is_empty());

    running.apply(Action::BackToEditing(Viewer::Main));
    write(&mut running, "Read this");
    send_it(&mut running);
    running.apply(use_quota);
    assert_eq!(prompts(&running), ["Read this\n/tmp/purrdr-uploads/0.pdf"]);
}

#[test]
fn a_secret_found_when_using_quota_is_told_in_the_window_that_asked() {
    let (mut running, files) = (talking(), Files::new());
    let window = in_two_windows(&mut running);
    let chat = opened(&running);
    attach(&mut running, [files.of_size("spec.pdf", 18 * MEGABYTE)]);
    running.apply(Action::LookAtChatWindow(Some(chat.clone())));
    send(&mut running, "Read this");
    running.apply(Action::LookAtChatWindow(None));
    let token = ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat();
    write(&mut running, &token);
    running.apply(Action::UseQuota(window.clone(), chat, true));
    let has_findings = |running: &Running, viewer: &Viewer| {
        let view = running.state().view(viewer).expect("視窗");
        view.findings.is_some()
    };
    assert!(has_findings(&running, &window));
    assert!(!has_findings(&running, &Viewer::Main));

    running.apply(Action::SendAnyway(window.clone()));
    assert_eq!(quota_in(&running, &window), Some(18 * MEGABYTE));
    assert_eq!(quota_in(&running, &Viewer::Main), None);
    assert!(running.computer.host.uploads().is_empty());
}

#[test]
fn a_file_brought_back_in_another_window_takes_the_question_about_quota_away() {
    let (mut running, files) = (talking(), Files::new());
    let window = in_two_windows(&mut running);
    let chat = opened(&running);
    let host = running.computer.host.clone();
    host.agent().refuses("pane_changed", None);
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    running.apply(Action::LookAtChatWindow(None));
    send_it(&mut running);
    host.agent().accepts();
    let not_sent = running.state().composer().outgoing[0].id;
    attach(&mut running, [files.of_size("spec.pdf", 18 * MEGABYTE)]);
    send_it(&mut running);
    assert_eq!(quota_in(&running, &Viewer::Main), Some(18 * MEGABYTE));

    running.apply(Action::LookAtChatWindow(Some(chat.clone())));
    running.apply(Action::EditOutgoing(chat.clone(), not_sent));
    assert_eq!(names(&running).len(), 2);
    assert_eq!(quota_in(&running, &Viewer::Main), None);
    assert_eq!(quota_in(&running, &window), None);
    let before = prompts(&running).len();
    running.apply(Action::UseQuota(Viewer::Main, chat, true));
    assert_eq!(prompts(&running).len(), before);
    assert_eq!(host.uploads().len(), 1);
}

#[test]
fn an_old_question_about_quota_does_not_send_the_next_message() {
    let (mut running, files) = (talking(), Files::new());
    let window = in_two_windows(&mut running);
    let chat = opened(&running);
    attach(&mut running, [files.of_size("spec.pdf", 18 * MEGABYTE)]);
    running.apply(Action::LookAtChatWindow(None));
    send(&mut running, "Read this");
    running.apply(Action::LookAtChatWindow(Some(chat.clone())));
    send_it(&mut running);
    assert_eq!(quota_in(&running, &Viewer::Main), Some(18 * MEGABYTE));
    assert_eq!(quota_in(&running, &window), Some(18 * MEGABYTE));

    running.apply(Action::UseQuota(window.clone(), chat.clone(), true));
    assert_eq!(prompts(&running).len(), 1);
    assert_eq!(quota_in(&running, &Viewer::Main), None);
    write(&mut running, "Half wri");
    running.apply(Action::UseQuota(Viewer::Main, chat, true));
    assert_eq!(prompts(&running).len(), 1);
    assert_eq!(&*running.state().composer().draft, "Half wri");
}

#[test]
fn two_chats_can_ask_about_quota_at_once() {
    let (mut running, files) = (talking(), Files::new());
    let window = in_two_windows(&mut running);
    let refunds = opened(&running);
    attach(&mut running, [files.of_size("one.pdf", 18 * MEGABYTE)]);
    running.apply(Action::LookAtChatWindow(Some(refunds.clone())));
    send(&mut running, "One");
    open(&mut running, "Release notes");
    let notes = opened(&running);
    attach(&mut running, [files.of_size("two.pdf", 20 * MEGABYTE)]);
    running.apply(Action::LookAtChatWindow(None));
    send(&mut running, "Two");
    assert_eq!(quota_in(&running, &window), Some(18 * MEGABYTE));
    assert_eq!(quota_in(&running, &Viewer::Main), Some(20 * MEGABYTE));

    running.apply(Action::UseQuota(window, refunds, true));
    running.apply(Action::UseQuota(Viewer::Main, notes, true));
    let sent = prompts(&running);
    assert!(sent[0].starts_with("One\n"), "{sent:?}");
    assert!(sent[1].starts_with("Two\n"), "{sent:?}");
}

#[test]
fn words_changed_in_another_window_do_not_ask_about_quota_twice() {
    let (mut running, files) = (talking(), Files::new());
    let window = in_two_windows(&mut running);
    let chat = opened(&running);
    attach(&mut running, [files.of_size("spec.pdf", 18 * MEGABYTE)]);
    running.apply(Action::LookAtChatWindow(Some(chat.clone())));
    send(&mut running, "Read this");
    write(&mut running, "Read this first");
    running.apply(Action::LookAtChatWindow(None));
    running.apply(Action::UseQuota(window, chat, true));
    assert_eq!(
        prompts(&running),
        ["Read this first\n/tmp/purrdr-uploads/0.pdf"]
    );
}

fn kept_after(running: &mut Running, change: impl FnOnce(&mut FakeChat)) {
    let host = running.computer.host.clone();
    let [mut refunds, notes] = two_chats();
    change(&mut refunds);
    host.shows([refunds, notes]);
    running.settle();
    assert_eq!(attaching(running).trouble, Some(UploadTrouble::ChatChanged));
    assert!(!attaching(running).is_uploading);
    assert_eq!(names(running), ["one.txt", "two.txt"]);
    assert_eq!(&*running.state().composer().draft, "For this one");
    assert!(prompts(running).is_empty() && outgoing(running).is_empty());
    host.takes_only_chunks(None);
    running.wait(70);
    assert!(prompts(running).is_empty());
    send_it(running);
    assert_eq!(
        prompts(running),
        ["For this one\n/tmp/purrdr-uploads/0.txt\n/tmp/purrdr-uploads/2.txt"]
    );
}

fn uploads_two(running: &mut Running, files: &Files) {
    running.computer.host.takes_only_chunks(1);
    let two = [files.with("one.txt", b"one"), files.with("two.txt", b"two")];
    attach(running, two);
    send(running, "For this one");
    assert!(attaching(running).is_uploading);
}

#[test]
fn an_upload_stops_when_the_chat_becomes_another_conversation() {
    let (mut running, files) = (talking(), Files::new());
    uploads_two(&mut running, &files);
    kept_after(&mut running, |chat| {
        chat.conversation = "another-conversation".into();
    });
}

#[test]
fn an_upload_stops_when_another_agent_takes_over_a_chat_without_a_conversation() {
    let (mut running, files) = (talking(), Files::new());
    let [mut refunds, notes] = two_chats();
    refunds.conversation = String::new();
    running.computer.host.shows([refunds, notes]);
    running.settle();
    uploads_two(&mut running, &files);
    kept_after(&mut running, |chat| {
        chat.conversation = String::new();
        chat.agent = "codex".into();
    });
}

#[test]
fn an_upload_that_was_refused_says_why() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    host.refuses("file.upload.start", "read_only_device");
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    send(&mut running, "Read this");
    assert_eq!(attaching(&running).trouble, Some(UploadTrouble::ReadOnly));
    assert_eq!(&*running.state().composer().draft, "Read this");
}

#[test]
fn an_upload_to_a_busy_host_can_be_tried_again() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    host.refuses("file.upload.start", "internal_error");
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    send(&mut running, "Read this");
    assert_eq!(attaching(&running).trouble, Some(UploadTrouble::HostBusy));
    assert_eq!(&*running.state().composer().draft, "Read this");
    assert!(prompts(&running).is_empty());
    host.accepts("file.upload.start");
    send_it(&mut running);
    assert_eq!(attaching(&running).trouble, None);
    assert_eq!(prompts(&running), ["Read this\n/tmp/purrdr-uploads/0.txt"]);
}

#[test]
fn what_was_uploaded_and_waits_its_turn_does_not_go_to_another_conversation() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "Earlier");
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    send(&mut running, "For this one");
    assert_eq!(host.uploads().len(), 1);
    let [mut refunds, notes] = two_chats();
    refunds.conversation = "another-conversation".into();
    host.shows([refunds, notes]);
    running.settle();
    host.agent().answers_at_once();
    running.settle();
    assert_eq!(prompts(&running), ["Earlier"]);
    let told = outgoing(&running);
    let changed = WasNotSent(NotSent::ChatChanged);
    assert!(told.contains(&("For this one", changed)), "{told:?}");
    send_again(&mut running, "For this one");
    assert_eq!(prompts(&running).len(), 2);
}

#[test]
fn a_question_about_quota_goes_away_when_the_chat_becomes_another_conversation() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    attach(&mut running, [files.of_size("spec.pdf", 18 * MEGABYTE)]);
    send(&mut running, "Read this");
    assert!(running.state().quota_to_use().is_some());
    let [mut refunds, notes] = two_chats();
    refunds.conversation = "another-conversation".into();
    host.shows([refunds, notes]);
    running.settle();
    assert!(running.state().quota_to_use().is_none());
    assert_eq!(names(&running), ["spec.pdf"]);
    assert_eq!(&*running.state().composer().draft, "Read this");
    assert!(host.uploads().is_empty() && prompts(&running).is_empty());
}

#[test]
fn an_upload_stays_with_the_conversation_that_began_meanwhile() {
    let (mut running, files) = (talking(), Files::new());
    talks_in(&mut running, "claude", "");
    uploads_two(&mut running, &files);
    talks_in(&mut running, "claude", "begun-meanwhile");
    assert!(attaching(&running).is_uploading);
    kept_after(&mut running, |chat| {
        chat.conversation = "another-conversation".into();
    });
}

#[test]
fn what_was_uploaded_stays_with_the_conversation_that_began_meanwhile() {
    let (mut running, files) = (talking(), Files::new());
    talks_in(&mut running, "claude", "");
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "Earlier");
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    send(&mut running, "For this one");
    assert_eq!(host.uploads().len(), 1);
    talks_in(&mut running, "claude", "begun-meanwhile");
    talks_in(&mut running, "claude", "another-conversation");
    host.agent().answers_at_once();
    running.settle();
    assert_eq!(prompts(&running), ["Earlier"]);
}

#[test]
fn a_question_about_quota_stays_with_the_conversation_that_began_meanwhile() {
    let (mut running, files) = (talking(), Files::new());
    talks_in(&mut running, "claude", "");
    attach(&mut running, [files.of_size("spec.pdf", 18 * MEGABYTE)]);
    send(&mut running, "Read this");
    talks_in(&mut running, "claude", "begun-meanwhile");
    assert!(running.state().quota_to_use().is_some());
    talks_in(&mut running, "claude", "another-conversation");
    assert!(running.state().quota_to_use().is_none());
}

#[test]
fn files_sent_again_behind_another_message_do_not_go_to_another_conversation() {
    let (mut running, files) = (talking(), Files::new());
    let host = running.computer.host.clone();
    let agent = host.agent();
    agent.refuses("pane_changed", None);
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    send(&mut running, "For this one");
    agent.accepts();
    agent.holds_answers();
    send(&mut running, "Earlier");
    send_again(&mut running, "For this one");
    talks_in(&mut running, "claude", "another-conversation");
    agent.answers_at_once();
    running.settle();
    assert_eq!(prompts(&running), ["Earlier"]);
}

#[test]
fn files_that_may_have_arrived_do_not_go_to_another_conversation_when_sent_again() {
    let (mut running, files) = (talking(), Files::new());
    talks_in(&mut running, "claude", "");
    let host = running.computer.host.clone();
    let agent = host.agent();
    agent.refuses("request_interrupted", None);
    attach(&mut running, [files.with("notes.txt", b"notes")]);
    send(&mut running, "For this one");
    assert_eq!(outgoing(&running)[0].1, OutgoingStatus::Unknown);
    agent.accepts();
    talks_in(&mut running, "claude", "begun-meanwhile");
    agent.holds_answers();
    send(&mut running, "Earlier");
    send_again(&mut running, "For this one");
    talks_in(&mut running, "claude", "another-conversation");
    agent.answers_at_once();
    running.settle();
    let changed = ("For this one", WasNotSent(NotSent::ChatChanged));
    let told = outgoing(&running);
    assert!(told.contains(&changed), "{told:?}");
    assert_eq!(agent.times_asked(), 2);
    send_again(&mut running, "For this one");
    assert_eq!(agent.times_asked(), 3);
    assert_eq!(prompts(&running), ["Earlier"]);
}
