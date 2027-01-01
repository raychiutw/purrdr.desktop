use crate::support;

use std::path::PathBuf;

use purrdr_desktop_core::{Action, Blocked, CannotQueue, NotSent, OutgoingStatus, ToAttach, Typed};
use purrdr_desktop_testing::FakeChat;
use support::Running;
use support::writing::{
    id, open, opened, outgoing, send, send_again, talking, talks_in, two_chats, write,
};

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
    let folder = running.computer.local_folder();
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
    assert_eq!(cannot_queue(&running), None);
    send(&mut running, "Look");
    assert_eq!(cannot_queue(&running), Some(CannotQueue::HasAttachments));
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

fn queued_without_a_conversation() -> Running {
    let mut running = talking();
    running.wait(6);
    let [mut refunds, notes] = two_chats();
    refunds.conversation = String::new();
    running.computer.host.shows([refunds, notes]);
    running.settle();
    goes_offline(&mut running);
    send(&mut running, "For this one");
    running
}

#[test]
fn nothing_goes_to_another_agent_in_a_chat_without_a_conversation() {
    for crashes in [false, true] {
        let mut running = queued_without_a_conversation();
        let [mut refunds, notes] = two_chats();
        refunds.conversation = String::new();
        refunds.agent = "codex".into();
        running.computer.host.shows([refunds, notes]);
        if crashes {
            running = Running::on(running.crashes());
        }
        comes_back(&mut running);
        let changed = WasNotSent(NotSent::ConversationChanged);
        assert_eq!(outgoing(&running), [("For this one", changed)]);
        assert!(prompts(&running).is_empty());
    }
}

#[test]
fn a_chat_that_got_a_conversation_meanwhile_is_left_for_me_to_check() {
    let mut running = queued_without_a_conversation();
    running.computer.host.shows(two_chats());
    comes_back(&mut running);
    let changed = WasNotSent(NotSent::MayHaveChanged);
    assert_eq!(outgoing(&running), [("For this one", changed)]);
    assert!(prompts(&running).is_empty());
    send_again(&mut running, "For this one");
    assert_eq!(prompts(&running), ["For this one"]);
}

fn first_of_two_is_under_way(mut running: Running) -> Running {
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    host.shows(without_a_conversation());
    host.comes_back();
    for _ in 0..60 {
        if !prompts(&running).is_empty() {
            break;
        }
        running.wait(1);
    }
    assert_eq!(prompts(&running), ["For this one"]);
    running
}

fn without_a_conversation() -> [FakeChat; 2] {
    let [mut refunds, notes] = two_chats();
    refunds.conversation = String::new();
    [refunds, notes]
}

fn second_is_left_for_me_to_check(mut running: Running) {
    running.computer.host.agent().answers_at_once();
    running.settle();
    assert_eq!(prompts(&running), ["For this one"]);
    let changed = WasNotSent(NotSent::MayHaveChanged);
    assert_eq!(outgoing(&running)[1], ("And this", changed));
}

#[test]
fn messages_behind_the_one_that_began_the_conversation_still_go_out() {
    let mut running = queued_without_a_conversation();
    send(&mut running, "And this");
    let mut running = first_of_two_is_under_way(running);
    running.computer.host.shows(two_chats());
    running.settle();
    assert_eq!(
        outgoing(&running)[0],
        ("For this one", OutgoingStatus::Sending)
    );
    running.computer.host.agent().answers_at_once();
    running.settle();
    assert_eq!(prompts(&running), ["For this one", "And this"]);
}

#[test]
fn messages_behind_do_not_follow_into_yet_another_conversation() {
    for next in ["another-conversation", ""] {
        let mut running = queued_without_a_conversation();
        send(&mut running, "And this");
        let mut running = first_of_two_is_under_way(running);
        running.computer.host.shows(two_chats());
        running.settle();
        let [mut refunds, notes] = two_chats();
        refunds.conversation = next.into();
        running.computer.host.shows([refunds, notes]);
        running.settle();
        second_is_left_for_me_to_check(running);
    }
}

#[test]
fn messages_behind_do_not_follow_when_their_agent_is_not_known() {
    let mut running = queued_without_a_conversation();
    send(&mut running, "And this");
    let file = file(&running);
    let computer = running.crashes();
    let kept = std::fs::read_to_string(&file).expect("排隊的訊息");
    let mut kept: serde_json::Value = serde_json::from_str(&kept).expect("JSON");
    assert!(forget_agents(&mut kept) > 0);
    std::fs::write(&file, kept.to_string()).expect("寫回");
    let mut running = first_of_two_is_under_way(Running::on(computer));
    running.computer.host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    second_is_left_for_me_to_check(running);
}

fn forget_agents(kept: &mut serde_json::Value) -> usize {
    match kept {
        serde_json::Value::Object(fields) => {
            let own = usize::from(fields.remove("agent").is_some());
            own + fields.values_mut().map(forget_agents).sum::<usize>()
        }
        serde_json::Value::Array(items) => items.iter_mut().map(forget_agents).sum(),
        _ => 0,
    }
}

#[test]
fn a_message_that_may_have_arrived_reaches_the_agent_once_when_sent_again() {
    let mut running = offline();
    send(&mut running, "Maybe");
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    comes_back(&mut running);
    running.wait(60);
    assert_eq!(outgoing(&running), [("Maybe", Unknown)]);
    assert_eq!(prompts(&running), ["Maybe"]);
    host.agent().answers_at_once();
    goes_offline(&mut running);
    comes_back(&mut running);
    host.goes_offline();
    running.computer.settle();
    let again = Action::SendAgain(opened(&running), id(&running, "Maybe"));
    running.desktop.apply(again);
    assert_eq!(outgoing(&running), [("Maybe", OutgoingStatus::Sending)]);
    running.wait(60);
    assert_eq!(outgoing(&running), [("Maybe", Queued)]);
    comes_back(&mut running);
    assert_eq!(outgoing(&running), [("Maybe", Delivered)]);
    assert_eq!(prompts(&running), ["Maybe"]);
}

fn two_in_a_row(agent: &str, first: &str, then: &[&str]) -> Running {
    let mut running = talking();
    talks_in(&mut running, agent, "at-first");
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, first);
    send(&mut running, "For this one");
    for conversation in then {
        talks_in(&mut running, agent, conversation);
    }
    host.agent().answers_at_once();
    running.settle();
    running
}

#[test]
fn what_i_send_behind_another_message_does_not_go_to_another_conversation() {
    for first in ["Earlier", "/cost", "Try /clear", "/clearly"] {
        let mut running = two_in_a_row("claude", first, &["another-conversation"]);
        assert_eq!(prompts(&running), [first]);
        let changed = WasNotSent(NotSent::ChatChanged);
        let told = outgoing(&running);
        assert!(told.contains(&("For this one", changed)), "{told:?}");
        send_again(&mut running, "For this one");
        assert_eq!(prompts(&running), [first, "For this one"]);
    }
}

#[test]
fn what_i_send_behind_another_message_goes_out_when_the_conversation_is_the_same() {
    for then in [&["at-first"][..], &["another-conversation", "at-first"]] {
        let running = two_in_a_row("claude", "Earlier", then);
        assert_eq!(prompts(&running), ["Earlier", "For this one"]);
    }
}

#[test]
fn what_i_send_behind_a_command_that_changes_the_conversation_follows_it() {
    let commands = [
        ("claude", "/clear"),
        ("claude", "/resume"),
        ("codex", "/new"),
    ];
    for (agent, command) in commands {
        for then in [&["begun-by-it"][..], &["", "begun-by-it"]] {
            let running = two_in_a_row(agent, command, then);
            assert_eq!(prompts(&running), [command, "For this one"], "{then:?}");
        }
    }
}

#[test]
fn what_i_send_behind_such_a_command_follows_only_the_change_it_made() {
    for then in [
        &["begun-by-it", "another-conversation"][..],
        &["", "begun-by-it", "another-conversation"],
    ] {
        let running = two_in_a_row("claude", "/clear", then);
        assert_eq!(prompts(&running), ["/clear"], "{then:?}");
    }
}

#[test]
fn each_command_ahead_may_change_the_conversation_once() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    for text in ["/clear", "/resume", "For this one"] {
        send(&mut running, text);
    }
    talks_in(&mut running, "claude", "begun-by-the-first");
    host.agent().answers();
    running.settle();
    assert_eq!(prompts(&running), ["/clear", "/resume"]);
    talks_in(&mut running, "claude", "begun-by-the-second");
    host.agent().answers_at_once();
    running.settle();
    assert_eq!(prompts(&running), ["/clear", "/resume", "For this one"]);
}

fn sends_before_the_new_list(agent: &str) -> Running {
    let mut running = talking();
    talks_in(&mut running, "claude", "");
    running.wait(6);
    goes_offline(&mut running);
    let host = running.computer.host.clone();
    let [mut refunds, notes] = two_chats();
    refunds.agent = agent.into();
    refunds.conversation = String::new();
    host.shows([refunds, notes]);
    host.holds_lists();
    host.comes_back();
    for _ in 0..60 {
        if running.state().hosts[0].is_reached {
            break;
        }
        running.wait(1);
    }
    assert!(running.state().hosts[0].is_reached);
    send(&mut running, "For this one");
    assert_eq!(outgoing(&running), [("For this one", Queued)]);
    running
}

fn sent_before_the_new_list(agent: &str) -> Running {
    let mut running = sends_before_the_new_list(agent);
    running.computer.host.answers_lists();
    running.wait(20);
    running
}

#[test]
fn what_i_send_before_a_list_that_never_comes_stops_waiting() {
    let mut running = sends_before_the_new_list("claude");
    for _ in 0..70 {
        running.wait(10);
    }
    let too_long = WasNotSent(NotSent::WaitedTooLong);
    assert_eq!(outgoing(&running), [("For this one", too_long)]);
    assert!(prompts(&running).is_empty());
}

#[test]
fn what_i_send_before_the_new_list_does_not_go_to_another_agent() {
    let running = sent_before_the_new_list("codex");
    let changed = WasNotSent(NotSent::ConversationChanged);
    assert_eq!(outgoing(&running), [("For this one", changed)]);
    assert!(prompts(&running).is_empty());
}

#[test]
fn what_i_send_before_the_new_list_goes_out_when_the_agent_is_the_same() {
    let running = sent_before_the_new_list("claude");
    assert_eq!(outgoing(&running), [("For this one", Delivered)]);
    assert_eq!(prompts(&running), ["For this one"]);
}

fn after_a_command(agent: &str, command: &str) -> Running {
    let mut running = talking();
    talks_in(&mut running, agent, "at-first");
    running.computer.host.agent().holds_answers();
    send(&mut running, command);
    running
}

fn answers_one(running: &mut Running) {
    running.computer.host.agent().answers();
    running.settle();
}

fn answers_the_rest(running: &mut Running) {
    running.computer.host.agent().answers_at_once();
    running.settle();
}

#[test]
fn what_i_send_after_the_change_a_command_made_does_not_follow_another_one() {
    let mut running = after_a_command("claude", "/clear");
    talks_in(&mut running, "claude", "begun-by-it");
    send(&mut running, "Next");
    send(&mut running, "For this one");
    answers_one(&mut running);
    talks_in(&mut running, "claude", "another-conversation");
    answers_the_rest(&mut running);
    assert_eq!(prompts(&running), ["/clear", "Next"]);
}

#[test]
fn a_change_that_shows_late_is_still_the_one_the_command_made() {
    let mut running = after_a_command("codex", "/new");
    answers_one(&mut running);
    send(&mut running, "Next");
    send(&mut running, "For this one");
    talks_in(&mut running, "codex", "begun-by-it");
    answers_the_rest(&mut running);
    assert_eq!(prompts(&running), ["/new", "Next", "For this one"]);
}

#[test]
fn a_command_that_changed_nothing_does_not_explain_a_later_change() {
    let mut running = after_a_command("claude", "/resume");
    answers_one(&mut running);
    send(&mut running, "Next");
    answers_one(&mut running);
    send(&mut running, "Later");
    send(&mut running, "For this one");
    talks_in(&mut running, "claude", "another-conversation");
    answers_the_rest(&mut running);
    assert_eq!(prompts(&running), ["/resume", "Next", "Later"]);
}
