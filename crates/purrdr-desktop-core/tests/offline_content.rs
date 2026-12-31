mod support;

use std::fs;
use std::path::PathBuf;

use purrdr_desktop_core::{
    Action, ConversationPhase, Language, NoOfflineCopy, OfflineNews, Place, RowContent, Typed,
    ViewAct, Viewer, told_size,
};
use purrdr_desktop_testing::{FakeChat, FakeMessage, approval};
use serde_json::json;
use support::Running;
use support::writing::{open, opened, talking, two_chats};

const MIB: u64 = 1024 * 1024;

fn files(running: &Running) -> Vec<PathBuf> {
    let folder = folder(running);
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let files = files.map(|file| file.path());
    let is_a_copy = |file: &PathBuf| file.extension().is_some_and(|it| it == "jsonl");
    files.filter(is_a_copy).collect()
}

fn folder(running: &Running) -> PathBuf {
    running.computer.local_folder().join("offline")
}

fn said(running: &Running) -> Vec<&str> {
    let rows = running.state().conversation().rows.iter();
    let said = rows.filter_map(|row| match &row.content {
        RowContent::User(said) => Some(said.text.as_str()),
        RowContent::Prose(text) => Some(text),
        RowContent::Code(code) => Some(&code.text),
        _ => None,
    });
    said.collect()
}

fn reopened_offline(running: Running) -> Running {
    running.computer.host.goes_offline();
    let mut running = running.reopen();
    running.wait(20);
    running
}

fn comes_back(running: &mut Running) {
    running.computer.host.comes_back();
    running.finish_retries();
}

#[test]
fn a_chat_i_read_is_there_after_reopening_offline() {
    let mut running = talking();
    let host = &running.computer.host;
    host.writes(
        "t1",
        [FakeMessage::agent(
            "a1",
            "Look:\n\n```rust\nlet a = 1;\n```",
        )],
    );
    running.settle();
    let mut running = reopened_offline(running);
    assert_eq!(running.chat_names(), ["Refund retries"]);
    assert_eq!(running.opened(), Some("Refund retries"));
    assert_eq!(
        said(&running),
        ["Why do refunds fail?", "Look:", "let a = 1;"]
    );
    let conversation = running.state().conversation();
    assert!(conversation.is_offline());
    assert!(conversation.read_at().is_some());
    comes_back(&mut running);
    assert_eq!(running.chat_names(), ["Refund retries", "Release notes"]);
}

#[test]
fn the_copy_is_shown_while_the_host_is_still_connecting() {
    let running = talking();
    running.computer.host.falls_silent();
    let running = running.reopen();
    assert_eq!(said(&running), ["Why do refunds fail?"]);
    assert!(running.state().conversation().is_offline());
}

#[test]
fn reconnecting_replaces_the_copy_with_the_latest_and_says_so_for_a_moment() {
    let mut running = reopened_offline(talking());
    let host = &running.computer.host;
    host.writes("t1", [FakeMessage::agent("a1", "The retry was missing.")]);
    comes_back(&mut running);
    assert_eq!(
        said(&running),
        ["Why do refunds fail?", "The retry was missing."]
    );
    let conversation = running.state().conversation();
    assert!(!conversation.is_offline());
    running.wait(3);
    assert!(!running.state().conversation().has_caught_up());
}

#[test]
fn earlier_steps_are_whole_again_after_reconnecting() {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    let step = FakeMessage::agent("m0", "First")
        .calls("c1", "Read", "what it read")
        .returned("c1", "what it found");
    let more = (1..250).map(|number| FakeMessage::agent(&format!("m{number}"), "More"));
    host.writes("t1", std::iter::once(step).chain(more));
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    let older = Action::InView(Viewer::Main, ViewAct::LoadOlderMessages);
    running.apply(older.clone());
    running.wait(6);
    let mut running = reopened_offline(running);
    assert_eq!(said(&running).first(), Some(&"First"));
    comes_back(&mut running);
    running.apply(older);
    let rows = running.state().conversation().rows.iter();
    let mut steps = rows.filter_map(|row| match &row.content {
        RowContent::Steps(steps) => Some(&steps.all[0]),
        _ => None,
    });
    let step = steps.next().expect("步驟");
    assert!(!step.is_left_out());
    assert_eq!(step.input(), "what it read");
    assert_eq!(step.result().expect("結果").text, "what it found");
}

#[test]
fn earlier_messages_stay_in_place_while_they_are_read_again() {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    let numbered = |numbers: std::ops::Range<usize>| {
        numbers.map(|number| FakeMessage::agent(&format!("m{number}"), &format!("Said {number}")))
    };
    host.writes("t1", numbered(0..900));
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    for _ in 0..4 {
        let older = Action::InView(Viewer::Main, ViewAct::LoadOlderMessages);
        running.apply(older);
    }
    running.wait(6);
    let mut running = reopened_offline(running);
    assert_eq!(said(&running).len(), 900);
    running.computer.host.writes("t1", numbered(900..910));
    comes_back(&mut running);
    let expected: Vec<_> = (0..910).map(|number| format!("Said {number}")).collect();
    assert_eq!(said(&running), expected);
    assert!(!running.state().conversation().loading_older);
}

#[test]
fn what_the_host_told_before_does_not_come_back_offline() {
    let mut running = Running::with_a_host();
    let told = |word: &'static str| {
        (0..450).map(move |number| {
            FakeMessage::agent(&format!("m{number}"), &format!("{word} {number}"))
        })
    };
    running.computer.host.writes("t1", told("Before"));
    running.computer.host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    for _ in 0..2 {
        let older = Action::InView(Viewer::Main, ViewAct::LoadOlderMessages);
        running.apply(older);
    }
    running.wait(6);
    running.computer.host.rewrites("t1", told("After"));
    running.settle();
    running.wait(6);
    let running = reopened_offline(running);
    let expected: Vec<_> = (0..450).map(|number| format!("After {number}")).collect();
    assert_eq!(said(&running), expected);
}

#[test]
fn a_place_is_found_again_after_many_new_messages() {
    let mut running = Running::with_a_host();
    let numbered = |numbers: std::ops::Range<usize>| {
        numbers.map(|number| FakeMessage::agent(&format!("m{number}"), "Said"))
    };
    running.computer.host.writes("t1", numbered(0..50));
    running.computer.host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    let place = Place {
        row: running.state().conversation().rows[10].id.clone(),
        offset: 0.,
    };
    let left = ViewAct::LeaveAt(running.key("Refund retries"), Some(place.clone()));
    running.apply(Action::InView(Viewer::Main, left));
    running.wait(6);
    let mut running = reopened_offline(running);
    running.computer.host.writes("t1", numbered(50..650));
    comes_back(&mut running);
    let conversation = running.state().conversation();
    assert_eq!(conversation.phase, ConversationPhase::Open);
    assert_eq!(conversation.position(&place.row), Some(10));
    assert_eq!(conversation.place, Some(place));
}

#[test]
fn i_am_told_when_the_latest_is_shown() {
    let mut running = talking();
    running.computer.host.goes_offline();
    running.wait(20);
    assert!(running.state().conversation().is_offline());
    running.computer.host.comes_back();
    let mut was_told = false;
    for _ in 0..60 {
        running.wait(1);
        was_told |= running.state().conversation().has_caught_up();
    }
    assert!(was_told);
    assert!(!running.state().conversation().is_offline());
    assert!(!running.state().conversation().has_caught_up());
}

#[test]
fn what_cannot_be_updated_stays_and_says_it_is_behind() {
    let mut running = reopened_offline(talking());
    running.computer.host.cannot_read_conversations();
    comes_back(&mut running);
    let conversation = running.state().conversation();
    assert!(conversation.is_offline());
    assert!(conversation.is_behind);
    assert_eq!(said(&running), ["Why do refunds fail?"]);
}

#[test]
fn another_conversation_in_the_same_tab_does_not_show_the_old_copy() {
    let mut running = reopened_offline(talking());
    let mut chats = two_chats();
    chats[0].conversation = "another".into();
    running.computer.host.shows(chats);
    comes_back(&mut running);
    assert_eq!(said(&running), <[&str; 0]>::default());
}

#[test]
fn a_chat_i_never_read_says_it_has_no_copy() {
    let mut running = talking();
    running.computer.host.goes_offline();
    running.wait(20);
    open(&mut running, "Release notes");
    let conversation = running.state().conversation();
    assert_ne!(conversation.phase, ConversationPhase::Open);
    assert_eq!(conversation.no_offline_copy, Some(NoOfflineCopy::NotRead));
    open(&mut running, "Refund retries");
    let conversation = running.state().conversation();
    assert_eq!(conversation.no_offline_copy, None);
    assert_eq!(said(&running), ["Why do refunds fail?"]);
}

#[test]
fn turning_it_off_deletes_what_was_kept_and_keeps_nothing_more() {
    let mut running = talking();
    running.wait(6);
    assert_eq!(files(&running).len(), 1);
    assert_eq!(running.state().offline_content.chats, 1);
    running.apply(Action::KeepOfflineContent(false));
    assert_eq!(files(&running), <[PathBuf; 0]>::default());
    open(&mut running, "Release notes");
    running.wait(6);
    assert_eq!(files(&running), <[PathBuf; 0]>::default());
    let running = reopened_offline(running);
    assert!(!running.state().offline_content.is_on);
    assert_eq!(running.chat_names(), <[&str; 0]>::default());
    let conversation = running.state().conversation();
    assert_eq!(conversation.no_offline_copy, Some(NoOfflineCopy::TurnedOff));
}

#[test]
fn turning_it_on_again_keeps_the_chat_i_am_reading() {
    let mut running = talking();
    running.apply(Action::KeepOfflineContent(false));
    running.apply(Action::KeepOfflineContent(true));
    running.wait(6);
    assert_eq!(files(&running).len(), 1);
}

#[test]
fn clearing_deletes_the_files_and_says_how_much_was_freed() {
    let mut running = talking();
    running.wait(6);
    let bytes = running.state().offline_content.bytes;
    let on_disk = fs::metadata(&files(&running)[0]).expect("檔案").len();
    assert_eq!(bytes, on_disk);
    running.apply(Action::Write(opened(&running), Typed::new("Not yet sent")));
    running.apply(Action::ClearOfflineContent);
    assert_eq!(files(&running), <[PathBuf; 0]>::default());
    let kept = &running.state().offline_content;
    assert_eq!(kept.news, Some(OfflineNews::Cleared { freed: bytes }));
    assert_eq!((kept.chats, kept.bytes, kept.is_on), (0, 0, true));
    assert_eq!(&*running.state().composer().draft, "Not yet sent");
}

#[test]
fn removing_a_host_deletes_its_chats_but_not_those_of_others() {
    let mut running = talking();
    let office = running.computer.another_host();
    running.add(&office, "Office PC");
    office.writes("t9", [FakeMessage::agent("o1", "Office words")]);
    office.shows([FakeChat::new("t9", "Office chat")]);
    running.settle();
    open(&mut running, "Office chat");
    running.wait(6);
    assert_eq!(files(&running).len(), 2);
    running.remove_first();
    running.settle();
    let left = files(&running);
    assert_eq!(left.len(), 1);
    let left = fs::read_to_string(&left[0]).expect("離線內容");
    assert!(left.contains("Office words"));
}

#[test]
fn a_chat_closed_on_the_host_is_not_kept() {
    let mut running = talking();
    open(&mut running, "Release notes");
    running.wait(6);
    assert_eq!(files(&running).len(), 2);
    running.computer.host.shows([two_chats()[1].clone()]);
    running.settle();
    assert_eq!(files(&running).len(), 1);
}

#[test]
fn a_chat_closed_right_after_a_message_is_not_kept() {
    let mut running = talking();
    running.computer.host.shows([two_chats()[1].clone()]);
    running.settle();
    running.wait(6);
    assert_eq!(files(&running), <[PathBuf; 0]>::default());
}

#[test]
fn a_chat_closed_while_purrdr_was_not_open_does_not_keep_connecting() {
    let mut running = reopened_offline(talking());
    assert!(running.state().conversation().is_offline());
    running.computer.host.shows([two_chats()[1].clone()]);
    comes_back(&mut running);
    assert!(!running.state().conversation().is_offline());
}

#[test]
fn a_copy_of_an_earlier_conversation_is_not_shown() {
    let mut running = talking();
    running.wait(6);
    open(&mut running, "Release notes");
    let mut chats = two_chats();
    chats[0].conversation = "another".into();
    running.computer.host.shows(chats);
    running.settle();
    running.computer.host.goes_offline();
    running.wait(20);
    open(&mut running, "Refund retries");
    assert_eq!(said(&running), <[&str; 0]>::default());
    let conversation = running.state().conversation();
    assert_eq!(conversation.no_offline_copy, Some(NoOfflineCopy::NotRead));
}

#[test]
fn a_damaged_copy_counts_as_none() {
    let mut running = talking();
    running.wait(6);
    let file = files(&running).remove(0);
    let whole = fs::read_to_string(&file).expect("離線內容");
    let half = &whole[..whole.len() - 20];
    fs::write(&file, half).expect("寫壞檔案");
    let running = reopened_offline(running);
    assert_eq!(said(&running), <[&str; 0]>::default());
    assert_eq!(files(&running), <[PathBuf; 0]>::default());

    fs::write(folder(&running).join("0000000000000000.jsonl"), "not json").expect("寫入");
    let running = running.reopen();
    assert_eq!(running.state().offline_content.chats, 0);
    assert_eq!(files(&running), <[PathBuf; 0]>::default());
}

#[test]
fn only_the_words_of_the_chat_are_kept() {
    let mut running = talking();
    let host = &running.computer.host;
    host.agent_requests()
        .opens(approval("a", "t1", "command", "drop-the-table"));
    running.settle();
    running.wait(6);
    let tokens = running.computer.host.tokens();
    let kept = files(&running);
    let kept = fs::read_to_string(&kept[0]).expect("離線內容");
    assert!(kept.contains("Why do refunds fail?"));
    assert!(!kept.contains("drop-the-table"));
    assert!(!tokens.is_empty());
    assert!(tokens.iter().all(|token| !kept.contains(token)));
}

#[test]
fn what_the_steps_read_and_printed_is_not_kept() {
    let mut running = talking();
    let ran = |id: &str, part: serde_json::Value| FakeMessage::new(id, "user").part(part);
    let command = json!({"type": "shellInput", "command": "cat notes", "createdAt": ""});
    let output = json!({"type": "shellOutput", "stdout": "printed-secret", "stderr": "",
        "isTruncated": false});
    running.computer.host.writes(
        "t1",
        [
            FakeMessage::agent("a1", "Done.")
                .calls("c1", "Read", "asked-secret")
                .returned("c1", "returned-secret"),
            FakeMessage::agent("a2", "Handed off.").part(json!({
                "type": "delegation", "kind": "subagent", "callId": "d1", "title": "Review",
                "detail": "delegated-secret",
            })),
            ran("s1", command),
            ran("s2", output),
        ],
    );
    running.settle();
    running.wait(6);
    let kept = fs::read_to_string(&files(&running)[0]).expect("離線內容");
    assert!(kept.contains("Done.") && kept.contains("Read"));
    assert!(!kept.contains("-secret"), "{kept}");

    let running = reopened_offline(running);
    let rows = &running.state().conversation().rows;
    let steps = rows.iter().find_map(|row| match &row.content {
        RowContent::Steps(steps) => Some(&steps.all[0]),
        _ => None,
    });
    let step = steps.expect("步驟");
    assert_eq!(step.title(Language::English), "Read");
    assert!(step.is_left_out());
    let printed = rows.iter().find_map(|row| match &row.content {
        RowContent::HostCommand(ran) => ran.output.as_ref(),
        _ => None,
    });
    assert!(printed.expect("指令的結果").is_left_out);
}

#[cfg(unix)]
#[test]
fn only_my_user_account_can_read_the_files() {
    use std::os::unix::fs::PermissionsExt as _;
    let mut running = talking();
    running.wait(6);
    let mode = |path: &PathBuf| {
        let about = fs::metadata(path).expect("檔案");
        about.permissions().mode() & 0o777
    };
    assert_eq!(mode(&folder(&running)), 0o700);
    assert_eq!(mode(&files(&running)[0]), 0o600);
}

#[cfg(target_os = "macos")]
#[test]
fn the_folder_is_left_out_of_backups() {
    let mut running = talking();
    running.wait(6);
    let asked = std::process::Command::new("/usr/bin/tmutil")
        .arg("isexcluded")
        .arg(folder(&running))
        .output()
        .expect("tmutil");
    let told = String::from_utf8_lossy(&asked.stdout).into_owned();
    assert!(told.contains("[Excluded]"), "{told}");
}

fn long_words(chat: usize) -> Vec<FakeMessage> {
    let words = "w".repeat(900 * 1024);
    let message = |number| FakeMessage::agent(&format!("c{chat}-m{number}"), &words);
    (0..6).map(message).collect()
}

#[test]
fn the_newest_part_of_a_long_chat_and_the_chats_i_used_last_are_kept() {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    let tabs: Vec<_> = (0..10).map(|chat| format!("t{chat}")).collect();
    for (chat, tab) in tabs.iter().enumerate() {
        host.writes(tab, long_words(chat));
    }
    host.shows(
        tabs.iter()
            .map(|tab| FakeChat::new(tab, &format!("Chat {tab}"))),
    );
    running.settle();
    for tab in &tabs {
        open(&mut running, &format!("Chat {tab}"));
        running.wait(6);
    }
    let kept = &running.state().offline_content;
    assert!(kept.bytes <= 32 * MIB, "{}", kept.bytes);
    assert_eq!(kept.chats, 9);
    for file in files(&running) {
        assert!(fs::metadata(file).expect("檔案").len() <= 4 * MIB);
    }
    let mut running = reopened_offline(running);
    let mut names = running.chat_names();
    names.sort_unstable();
    assert_eq!(
        names,
        (1..10)
            .map(|chat| format!("Chat t{chat}"))
            .collect::<Vec<_>>()
    );
    assert!(running.state().conversation().lacks_earlier());
    comes_back(&mut running);
    assert!(!running.state().conversation().lacks_earlier());
}

#[test]
fn no_more_than_two_hundred_chats_are_kept() {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    let tabs: Vec<_> = (0..202).map(|chat| format!("t{chat}")).collect();
    for tab in &tabs {
        host.writes(tab, [FakeMessage::agent("m", tab)]);
    }
    host.shows(
        tabs.iter()
            .map(|tab| FakeChat::new(tab, &format!("Chat {tab}"))),
    );
    running.settle();
    let keys: Vec<_> = tabs
        .iter()
        .map(|tab| running.key(&format!("Chat {tab}")))
        .collect();
    for key in keys {
        running.apply(Action::OpenChat(key));
    }
    running.wait(6);
    assert_eq!(running.state().offline_content.chats, 200);
    assert_eq!(files(&running).len(), 200);
    let running = reopened_offline(running);
    let names = running.chat_names();
    assert!(!names.contains(&"Chat t0") && !names.contains(&"Chat t1"));
    assert!(names.contains(&"Chat t2") && names.contains(&"Chat t201"));
}

#[test]
fn the_space_used_is_short() {
    let sizes = [1, 300 * 1024, MIB, 1_258_291, 32 * MIB];
    assert_eq!(
        sizes.map(told_size),
        ["1 KB", "300 KB", "1 MB", "1.2 MB", "32 MB"]
    );
}
