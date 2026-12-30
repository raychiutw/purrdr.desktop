mod support;

use std::path::PathBuf;

use purrdr_desktop_core::{Action, Blocked, CannotQueue, NotSent, OutgoingStatus, ToAttach, Typed};
use support::Running;
use support::writing::{id, open, opened, outgoing, send, send_again, talking, two_chats, write};

use OutgoingStatus::{Delivered, NotSent as WasNotSent, Queued, Unknown};

const NOTHING: [(&str, OutgoingStatus); 0] = [];

fn offline() -> Running {
    let mut running = talking();
    goes_offline(&mut running);
    running
}

fn goes_offline(running: &mut Running) {
    running.computer.host.goes_offline();
    running.settle();
    assert_eq!(running.state().composer().blocked, Some(Blocked::Offline));
}

fn comes_back(running: &mut Running) {
    running.computer.host.comes_back();
    running.finish_retries();
}

fn prompts(running: &Running) -> Vec<String> {
    running.computer.host.agent().prompts()
}

fn file(running: &Running) -> PathBuf {
    let settings = running.computer.settings_file();
    let folder = settings.parent().expect("設定的資料夾");
    folder.join("unsent").join("messages.json")
}

fn dismiss(running: &mut Running, text: &str) {
    let dismiss = Action::DismissOutgoing(opened(running), id(running, text));
    running.apply(dismiss);
}

fn cannot_queue(running: &Running) -> Option<CannotQueue> {
    running.state().composer().cannot_queue
}

#[test]
fn what_i_send_offline_goes_out_in_order_when_reconnected() {
    let mut running = offline();
    send(&mut running, "First");
    send(&mut running, "Second");
    assert_eq!(outgoing(&running), [("First", Queued), ("Second", Queued)]);
    assert_eq!(&*running.state().composer().draft, "");
    assert!(prompts(&running).is_empty());
    comes_back(&mut running);
    assert_eq!(prompts(&running), ["First", "Second"]);
    assert_eq!(
        outgoing(&running),
        [("First", Delivered), ("Second", Delivered)]
    );
}

#[test]
fn a_message_that_may_have_gone_out_is_not_left_in_line_when_the_disk_fails() {
    let mut running = offline();
    send(&mut running, "Only once");
    let file = file(&running);
    assert!(file.exists());
    let in_the_way = file.with_extension("tmp");
    std::fs::create_dir(&in_the_way).expect("擋住寫入");
    running.computer.host.agent().holds_answers();
    comes_back(&mut running);
    assert!(!file.exists());
    std::fs::remove_dir(in_the_way).expect("讓開");
    let running = running.reopen();
    assert_eq!(prompts(&running), ["Only once"]);
}

#[test]
fn a_message_in_line_can_be_canceled() {
    let mut running = offline();
    send(&mut running, "First");
    send(&mut running, "Second");
    dismiss(&mut running, "First");
    assert_eq!(outgoing(&running), [("Second", Queued)]);
    comes_back(&mut running);
    assert_eq!(prompts(&running), ["Second"]);
}

#[test]
fn a_message_that_waited_over_ten_minutes_is_not_sent() {
    let mut running = offline();
    send(&mut running, "Old");
    running.wait(9 * 60);
    send(&mut running, "New");
    running.wait(61);
    comes_back(&mut running);
    let too_long = WasNotSent(NotSent::WaitedTooLong);
    assert_eq!(outgoing(&running), [("Old", too_long), ("New", Delivered)]);
    assert_eq!(prompts(&running), ["New"]);
    send_again(&mut running, "Old");
    assert_eq!(prompts(&running), ["New", "Old"]);
}

#[test]
fn nothing_goes_to_another_conversation() {
    let mut running = offline();
    send(&mut running, "For this one");
    let [mut refunds, notes] = two_chats();
    refunds.conversation = "another-conversation".into();
    running.computer.host.shows([refunds, notes]);
    comes_back(&mut running);
    let changed = WasNotSent(NotSent::ConversationChanged);
    assert_eq!(outgoing(&running), [("For this one", changed)]);
    assert!(prompts(&running).is_empty());
}

#[test]
fn nothing_goes_when_the_conversation_is_gone() {
    let mut running = offline();
    send(&mut running, "For this one");
    let [mut refunds, notes] = two_chats();
    refunds.conversation = String::new();
    running.computer.host.shows([refunds, notes]);
    comes_back(&mut running);
    let changed = WasNotSent(NotSent::ConversationChanged);
    assert_eq!(outgoing(&running), [("For this one", changed)]);
    assert!(prompts(&running).is_empty());
}

#[test]
fn a_chat_without_a_conversation_is_not_taken_for_one_that_changed() {
    let mut running = talking();
    running.wait(6);
    let [mut refunds, notes] = two_chats();
    refunds.conversation = String::new();
    running.computer.host.shows([refunds, notes]);
    running.settle();
    goes_offline(&mut running);
    send(&mut running, "First words");
    comes_back(&mut running);
    assert_eq!(prompts(&running), ["First words"]);
}

#[test]
fn nothing_waits_in_line_while_a_file_is_being_read() {
    let mut running = talking();
    let folder = tempfile::tempdir().expect("資料夾");
    let file = folder.path().join("notes.txt");
    std::fs::write(&file, "notes").expect("檔案");
    let token = ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat();
    write(&mut running, &token);
    running.computer.host.goes_offline();
    running.computer.settle();
    let chat = opened(&running);
    let files = ToAttach::Files(vec![file]);
    running.desktop.apply(Action::Attach(chat.clone(), files));
    while running.state().composer().blocked != Some(Blocked::Offline) {
        assert_eq!(running.take_in_one(), 1);
    }
    assert!(running.state().composer().attaching.is_reading);
    running.desktop.apply(Action::Send(chat));
    assert_eq!(outgoing(&running), NOTHING);
}

#[test]
fn nothing_goes_to_an_agent_that_waits_for_an_answer() {
    let mut running = offline();
    send(&mut running, "Go on");
    let [refunds, notes] = two_chats();
    running
        .computer
        .host
        .shows([refunds.status("blocked"), notes]);
    comes_back(&mut running);
    let asks = WasNotSent(NotSent::AgentAsks);
    assert_eq!(outgoing(&running), [("Go on", asks)]);
    assert!(prompts(&running).is_empty());
}

#[test]
fn a_refused_message_holds_back_those_after_it() {
    let mut running = offline();
    send(&mut running, "First");
    send(&mut running, "Second");
    let host = running.computer.host.clone();
    let agent = host.agent();
    agent.refuses("pane_changed", None);
    comes_back(&mut running);
    let refused = running.state().composer().outgoing[0].status;
    assert!(matches!(refused, WasNotSent(_)), "{refused:?}");
    let earlier = WasNotSent(NotSent::EarlierNotSent);
    assert_eq!(outgoing(&running)[1], ("Second", earlier));
    assert_eq!(agent.times_asked(), 1);
}

#[test]
fn a_message_that_may_have_arrived_is_not_sent_again_by_itself() {
    let mut running = offline();
    send(&mut running, "Maybe");
    let host = running.computer.host.clone();
    let agent = host.agent();
    agent.refuses("request_interrupted", None);
    comes_back(&mut running);
    assert_eq!(outgoing(&running), [("Maybe", Unknown)]);
    agent.accepts();
    goes_offline(&mut running);
    comes_back(&mut running);
    assert_eq!(outgoing(&running), [("Maybe", Unknown)]);
    assert_eq!(agent.times_asked(), 1);
}

#[test]
fn each_host_keeps_at_most_thirty_in_line() {
    let mut running = offline();
    for count in 0..15 {
        send(&mut running, &format!("Refunds {count}"));
    }
    open(&mut running, "Release notes");
    for count in 0..15 {
        send(&mut running, &format!("Notes {count}"));
    }
    assert_eq!(cannot_queue(&running), None);
    send(&mut running, "One too many");
    assert_eq!(cannot_queue(&running), Some(CannotQueue::LineIsFull));
    assert_eq!(&*running.state().composer().draft, "One too many");
    assert_eq!(outgoing(&running).len(), 15);

    let notes = opened(&running);
    open(&mut running, "Refund retries");
    dismiss(&mut running, "Refunds 3");
    running.apply(Action::OpenChat(notes));
    assert_eq!(cannot_queue(&running), None);
    send(&mut running, "One too many");
    assert_eq!(outgoing(&running)[15], ("One too many", Queued));
}

#[test]
fn a_message_with_attachments_does_not_wait_in_line() {
    let mut running = talking();
    let pasted = ToAttach::Pasted {
        name: "Pasted image.png".into(),
        content: b"picture".to_vec(),
    };
    running.apply(Action::Attach(opened(&running), pasted));
    goes_offline(&mut running);
    assert_eq!(cannot_queue(&running), Some(CannotQueue::HasAttachments));
    send(&mut running, "Look");
    assert_eq!(outgoing(&running), NOTHING);
    assert_eq!(&*running.state().composer().draft, "Look");

    let attached = running.state().composer().attaching.items[0].id;
    running.apply(Action::RemoveAttachment(opened(&running), attached));
    assert_eq!(cannot_queue(&running), None);
    let chat = opened(&running);
    running.apply(Action::Send(chat));
    assert_eq!(outgoing(&running), [("Look", Queued)]);
}

#[test]
fn a_failed_message_can_wait_in_line_again() {
    let mut running = talking();
    let host = running.computer.host.clone();
    let agent = host.agent();
    agent.refuses("pane_changed", None);
    send(&mut running, "Again");
    agent.accepts();
    goes_offline(&mut running);
    send_again(&mut running, "Again");
    assert_eq!(outgoing(&running), [("Again", Queued)]);
    comes_back(&mut running);
    assert_eq!(prompts(&running), ["Again"]);
}

#[test]
fn a_quote_can_go_with_a_message_in_line() {
    let mut running = offline();
    let chat = opened(&running);
    running.apply(Action::Quote(chat, Typed::new("About refunds")));
    send(&mut running, "Why?");
    let running = running.reopen();
    assert_eq!(outgoing(&running), [("> About refunds\n\nWhy?", Queued)]);
}

#[test]
fn a_key_is_noticed_before_it_waits_in_line() {
    let mut running = offline();
    let token = ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat();
    send(&mut running, &token);
    assert!(running.state().found_secrets().is_some());
    assert_eq!(outgoing(&running), NOTHING);
}

#[test]
fn messages_in_line_are_there_after_a_crash_and_still_go_out() {
    let mut running = talking();
    running.wait(6);
    goes_offline(&mut running);
    send(&mut running, "Still here");
    let mut running = Running::on(running.crashes());
    assert_eq!(outgoing(&running), [("Still here", Queued)]);
    comes_back(&mut running);
    assert_eq!(prompts(&running), ["Still here"]);
    assert!(!file(&running).exists());
}

#[test]
fn a_message_under_way_during_a_crash_is_not_sent_again() {
    let mut running = talking();
    running.wait(6);
    goes_offline(&mut running);
    send(&mut running, "Once");
    let host = running.computer.host.clone();
    let agent = host.agent();
    agent.holds_answers();
    comes_back(&mut running);
    assert_eq!(prompts(&running), ["Once"]);
    let mut running = Running::on(running.crashes());
    running.wait(20);
    assert_eq!(outgoing(&running), [("Once", Unknown)]);
    assert_eq!(prompts(&running), ["Once"]);
}

#[test]
fn messages_behind_one_that_was_cut_off_wait_for_me() {
    let mut running = offline();
    send(&mut running, "First");
    send(&mut running, "Second");
    let host = running.computer.host.clone();
    let agent = host.agent();
    agent.holds_answers();
    comes_back(&mut running);
    let mut running = Running::on(running.crashes());
    running.wait(20);
    let earlier = WasNotSent(NotSent::EarlierNotSent);
    assert_eq!(
        outgoing(&running),
        [("First", Unknown), ("Second", earlier)]
    );
    assert_eq!(prompts(&running), ["First"]);
}

#[test]
fn a_message_sent_again_is_still_kept_until_it_arrives() {
    let mut running = offline();
    send(&mut running, "Old");
    running.wait(10 * 60);
    comes_back(&mut running);
    let agent = running.computer.host.agent();
    agent.refuses("pane_changed", None);
    send_again(&mut running, "Old");
    let status = outgoing(&running)[0].1;
    assert!(matches!(status, WasNotSent(_)), "{status:?}");
    let running = running.reopen();
    assert_eq!(outgoing(&running), [("Old", status)]);
}

#[test]
fn without_offline_content_messages_wait_only_in_memory() {
    let mut running = talking();
    running.wait(6);
    goes_offline(&mut running);
    send(&mut running, "Only here");
    assert!(file(&running).exists());
    assert!(!running.state().unsent.are_lost_by_quitting());
    running.apply(Action::KeepOfflineContent(false));
    assert!(!file(&running).exists());
    assert_eq!(outgoing(&running), [("Only here", Queued)]);
    assert!(running.state().unsent.are_lost_by_quitting());
    running.apply(Action::KeepOfflineContent(true));
    assert!(file(&running).exists());
    assert!(!running.state().unsent.are_lost_by_quitting());
}

#[test]
fn clearing_offline_content_keeps_what_has_not_been_sent() {
    let mut running = talking();
    running.wait(6);
    goes_offline(&mut running);
    send(&mut running, "Keep me");
    assert_eq!(running.state().unsent.count, 1);
    running.apply(Action::ClearOfflineContent);
    running.settle();
    assert_eq!(outgoing(&running), [("Keep me", Queued)]);
    assert!(file(&running).exists());
}

#[test]
fn removing_a_host_deletes_what_waits_for_it() {
    let mut running = offline();
    send(&mut running, "Gone");
    running.remove_first();
    running.finish_retries();
    assert!(!file(&running).exists());
    assert_eq!(running.state().unsent.count, 0);
}

#[test]
fn a_message_waits_for_the_chat_it_was_written_in() {
    let mut running = offline();
    send(&mut running, "About refunds");
    open(&mut running, "Release notes");
    send(&mut running, "About notes");
    assert_eq!(outgoing(&running), [("About notes", Queued)]);
    comes_back(&mut running);
    let mut prompted = running.computer.host.agent().prompted();
    prompted.sort_by(|one, other| one.1.cmp(&other.1));
    let texts: Vec<_> = prompted.iter().map(|(_, text)| text).collect();
    assert_eq!(texts, ["About notes", "About refunds"]);
    assert_ne!(prompted[0].0, prompted[1].0);
}

#[cfg(unix)]
#[test]
fn only_i_can_read_what_waits() {
    use std::os::unix::fs::PermissionsExt as _;

    let mut running = offline();
    send(&mut running, "Private");
    let mode = |path: PathBuf| std::fs::metadata(path).expect("檔案").permissions().mode() & 0o777;
    let file = file(&running);
    assert_eq!(mode(file.parent().expect("資料夾").to_owned()), 0o700);
    assert_eq!(mode(file), 0o600);
}
