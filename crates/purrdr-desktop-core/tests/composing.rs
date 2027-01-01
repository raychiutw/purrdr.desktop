use crate::support;

use purrdr_desktop_core::{
    Action, Blocked, NotSent, OutgoingStatus, StopTold, Stopping, TerminalStatus, ViewAct, Viewer,
};
use purrdr_desktop_testing::{FakeChat, FakeMessage, Herdr};
use support::Running;
use support::writing::{id, open, opened, outgoing, send, send_again, talking, two_chats, write};

use OutgoingStatus::{Delivered, Sending, Unknown};

fn draft(running: &Running) -> &str {
    &running.state().composer().draft
}

fn blocked(running: &Running) -> Option<Blocked> {
    running.state().composer().blocked
}

fn stopping(running: &Running) -> Stopping {
    running.state().composer().stopping
}

fn stop(running: &mut Running) {
    let chat = opened(running);
    running.apply(Action::Stop(chat));
}

fn works(running: &mut Running, status: &'static str) {
    let [refunds, notes] = two_chats();
    running.computer.host.shows([refunds.status(status), notes]);
    running.settle();
}

#[test]
fn each_chat_keeps_its_own_draft() {
    let mut running = talking();
    write(&mut running, "Half a thought");
    open(&mut running, "Release notes");
    assert_eq!(draft(&running), "");
    write(&mut running, "Something else");
    open(&mut running, "Refund retries");
    assert_eq!(draft(&running), "Half a thought");
    assert_eq!(running.reopen().state().composer().draft.len(), 0);
}

#[test]
fn a_message_that_is_not_sent_keeps_its_text_and_says_why() {
    for (code, herdr, why) in [
        ("pane_changed", None, NotSent::ChatChanged),
        ("herdr_error", Some("agent_blocked"), NotSent::NeedsAnswer),
        (
            "herdr_error",
            Some("agent_input_pending"),
            NotSent::NeedsAnswer,
        ),
        ("internal_error", None, NotSent::HostBusy),
        ("read_only_device", None, NotSent::ReadOnly),
        ("invalid_message", None, NotSent::HostTooOld),
        ("protocol_version_unsupported", None, NotSent::HostTooOld),
        ("herdr_capability_missing", None, NotSent::HerdrTrouble),
        ("transcript_absent", None, NotSent::Refused),
        ("herdr_error", Some("something"), NotSent::HerdrTrouble),
    ] {
        let mut running = talking();
        let host = running.computer.host.clone();
        host.agent().refuses(code, herdr);
        send(&mut running, "Keep me");
        assert_eq!(
            outgoing(&running),
            [("Keep me", OutgoingStatus::NotSent(why))],
            "{code}"
        );
        host.agent().accepts();
        send_again(&mut running, "Keep me");
        assert_eq!(outgoing(&running), [("Keep me", Delivered)]);
        assert_eq!(host.agent().prompts(), ["Keep me"]);
    }
}

#[test]
fn a_message_that_was_not_sent_can_be_edited() {
    let mut running = talking();
    running.computer.host.agent().refuses("pane_changed", None);
    send(&mut running, "Old words");
    write(&mut running, "New words");
    let edit = Action::EditOutgoing(opened(&running), id(&running, "Old words"));
    running.apply(edit);
    assert!(outgoing(&running).is_empty());
    assert_eq!(draft(&running), "Old words\nNew words");
}

#[test]
fn a_message_that_may_have_arrived_can_be_put_away_but_not_edited() {
    let mut running = talking();
    running.computer.host.agent().holds_answers();
    send(&mut running, "Maybe");
    let (chat, maybe) = (opened(&running), id(&running, "Maybe"));
    running.apply(Action::DismissOutgoing(chat.clone(), maybe));
    assert_eq!(outgoing(&running), [("Maybe", Sending)]);
    running.wait(60);
    running.apply(Action::EditOutgoing(chat.clone(), maybe));
    assert_eq!(outgoing(&running), [("Maybe", Unknown)]);
    assert_eq!(draft(&running), "");
    running.apply(Action::DismissOutgoing(chat, maybe));
    assert!(outgoing(&running).is_empty());
}

#[test]
fn reading_earlier_messages_again_leaves_what_i_write_and_send() {
    let mut running = talking();
    let host = running.computer.host.clone();
    let told = |word: &str| -> Vec<_> {
        (0..450)
            .map(|number| match number {
                20 => FakeMessage::user("m20", "Maybe"),
                _ => FakeMessage::agent(&format!("m{number}"), &format!("{word} {number}")),
            })
            .collect()
    };
    host.rewrites("t1", told("Before"));
    running.settle();
    for _ in 0..2 {
        let older = Action::InView(Viewer::Main, ViewAct::LoadOlderMessages);
        running.apply(older);
    }
    host.agent().holds_answers();
    send(&mut running, "Maybe");
    write(&mut running, "Not sent yet");
    host.rewrites("t1", told("Between"));
    running.settle();
    assert_eq!(outgoing(&running), [("Maybe", Sending)]);
    running.wait(60);
    host.rewrites("t1", told("After"));
    running.settle();
    assert_eq!(outgoing(&running), [("Maybe", Unknown)]);
    assert_eq!(draft(&running), "Not sent yet");
    assert_eq!(host.agent().times_asked(), 1);
}

#[test]
fn a_chat_open_from_the_start_keeps_what_was_delivered_in_view() {
    let running = talking();
    let mut running = running.reopen();
    send(&mut running, "Hello again");
    assert_eq!(outgoing(&running), [("Hello again", Delivered)]);
}

#[test]
fn removing_the_host_forgets_everything_about_its_chats() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "On its way");
    running.remove_first();
    host.agent().answers_at_once();
    running.settle();
    assert!(outgoing(&running).is_empty());
    assert_eq!(draft(&running), "");
    assert_eq!(host.lines(), 0);
}

#[test]
fn a_device_that_can_only_look_can_not_write() {
    let running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.terminal().is_read_only();
    host.shows(two_chats());
    let mut running = running.reopen();
    open(&mut running, "Refund retries");
    assert_eq!(blocked(&running), Some(Blocked::ReadOnly));
    send(&mut running, "Not for me");
    stop(&mut running);
    assert!(outgoing(&running).is_empty());
    assert_eq!(draft(&running), "Not for me");
    assert_eq!(host.agent().times_asked(), 0);
    assert_eq!(host.agent().stops(), 0);
    running.settle();
}

#[test]
fn an_offline_host_keeps_the_draft() {
    let mut running = talking();
    let host = running.computer.host.clone();
    assert_eq!(blocked(&running), None);
    write(&mut running, "Later");
    host.goes_offline();
    running.settle();
    assert_eq!(blocked(&running), Some(Blocked::Offline));
    assert_eq!(draft(&running), "Later");
    host.comes_back();
    running.finish_retries();
    assert_eq!(blocked(&running), None);
    assert_eq!(draft(&running), "Later");
}

#[test]
fn a_host_whose_herdr_stopped_blocks_sending() {
    let mut running = talking();
    running.computer.host.herdr(Herdr::NotRunning);
    running.settle();
    assert_eq!(blocked(&running), Some(Blocked::Herdr));
}

#[test]
fn a_closed_chat_stays_in_view_with_its_draft_until_another_is_opened() {
    let mut running = talking();
    write(&mut running, "Too late");
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running
        .computer
        .host
        .shows([FakeChat::new("t2", "Release notes")]);
    running.settle();
    assert_eq!(running.opened(), Some("Refund retries"));
    assert_eq!(running.chat_names(), ["Release notes"]);
    assert_eq!(running.state().terminal(), None::<TerminalStatus>);
    assert_eq!(blocked(&running), Some(Blocked::ChatClosed));
    assert_eq!(draft(&running), "Too late");
    let rows = running.state().conversation().rows.len();
    assert_eq!(rows, 1);

    running.computer.host.shows(two_chats());
    running.settle();
    assert_eq!(blocked(&running), None);
    running
        .computer
        .host
        .shows([FakeChat::new("t2", "Release notes")]);
    running.settle();
    open(&mut running, "Release notes");
    assert_eq!(blocked(&running), None);
    assert_eq!(running.opened(), Some("Release notes"));
}

#[test]
fn stopping_says_how_it_went() {
    for (outcome, agents, commands, told) in [
        (
            "stopped",
            None,
            None,
            StopTold::Stopped { still_running: 0 },
        ),
        (
            "stopped",
            Some(2),
            Some(1),
            StopTold::Stopped { still_running: 3 },
        ),
        ("accepted", None, None, StopTold::Requested),
        ("nothing_running", None, None, StopTold::NothingRunning),
        ("background_only", Some(2), None, StopTold::OnlyBackground),
        ("blocked", None, None, StopTold::NeedsAnswer),
    ] {
        let mut running = talking();
        works(&mut running, "working");
        let host = running.computer.host.clone();
        host.agent().stops_with(outcome, agents, commands);
        host.agent().holds_answers();
        stop(&mut running);
        assert_eq!(stopping(&running), Stopping::Asking);
        stop(&mut running);
        assert_eq!(host.agent().stops(), 1);
        host.agent().answers();
        running.settle();
        assert_eq!(stopping(&running), Stopping::Told(told), "{outcome}");
    }
}

#[test]
fn a_stop_that_goes_wrong_says_what_to_do() {
    for (code, told) in [
        ("pane_changed", StopTold::ChatChanged),
        ("internal_error", StopTold::NotStopped),
        ("request_interrupted", StopTold::Unknown),
        ("read_only_device", StopTold::ReadOnly),
        ("invalid_message", StopTold::HostTooOld),
        ("protocol_version_unsupported", StopTold::HostTooOld),
        ("herdr_error", StopTold::NotStopped),
    ] {
        let mut running = talking();
        works(&mut running, "working");
        running.computer.host.agent().refuses_to_stop(code);
        stop(&mut running);
        assert_eq!(stopping(&running), Stopping::Told(told), "{code}");
    }
    let running = Running::with_a_host();
    running.computer.host.agent().is_too_old_to_stop();
    running.computer.host.shows(two_chats());
    let mut running = running.reopen();
    open(&mut running, "Refund retries");
    works(&mut running, "working");
    stop(&mut running);
    assert_eq!(stopping(&running), Stopping::Told(StopTold::HostTooOld));
}

#[test]
fn only_an_agent_at_work_is_stopped() {
    let mut running = talking();
    stop(&mut running);
    assert_eq!(running.computer.host.agent().stops(), 0);
    assert_eq!(stopping(&running), Stopping::Ready);
}

#[test]
fn stopping_and_sending_leave_each_other_alone() {
    let mut running = talking();
    works(&mut running, "working");
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    send(&mut running, "One more thing");
    stop(&mut running);
    assert_eq!(outgoing(&running), [("One more thing", Sending)]);
    assert_eq!(stopping(&running), Stopping::Asking);
    host.agent().answers();
    running.settle();
    assert_eq!(outgoing(&running), [("One more thing", Delivered)]);
    let stopped = Stopping::Told(StopTold::Stopped { still_running: 0 });
    assert_eq!(stopping(&running), stopped);
    assert_eq!(host.agent().prompts(), ["One more thing"]);
    assert_eq!(host.agent().stops(), 1);
}

#[test]
fn what_stopping_did_is_told_until_something_new_happens() {
    let mut running = talking();
    let stopped = Stopping::Told(StopTold::Stopped { still_running: 0 });
    works(&mut running, "working");
    stop(&mut running);
    works(&mut running, "idle");
    assert_eq!(stopping(&running), stopped);
    works(&mut running, "working");
    assert_eq!(stopping(&running), Stopping::Ready);

    stop(&mut running);
    works(&mut running, "idle");
    assert_eq!(stopping(&running), stopped);
    send(&mut running, "Go on");
    assert_eq!(stopping(&running), Stopping::Ready);
}

#[test]
fn what_is_written_never_leaves_memory() {
    let mut running = talking();
    running.computer.host.agent().refuses("pane_changed", None);
    send(&mut running, "top-secret");
    write(&mut running, "pass-phrase");
    running.apply(Action::ToggleSidebar(purrdr_desktop_core::Columns::Two));
    let chat = opened(&running);
    let action = Action::Write(chat, purrdr_desktop_core::Typed::new("pass-phrase"));
    let written = format!("{:?} {action:?} {}", running.state(), running.settings());
    for secret in ["top-secret", "pass-phrase"] {
        assert!(!written.contains(secret), "{written}");
    }
}
