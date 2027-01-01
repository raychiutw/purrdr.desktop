use crate::support;

use purrdr_desktop_core::{
    Action, Blocked, ForceQuit, NotForced, StopTold, Stopping, Viewer, WindowEnd,
};
use purrdr_desktop_testing::{FakeChat, FakeHost, FakeOtherChat, FakeSource};
use support::Running;
use support::writing::{open, opened, send, talking, two_chats};

const OFFERED: Option<ForceQuit> = Some(ForceQuit::Offered { can_ask: true });
const OPEN: Option<ForceQuit> = Some(ForceQuit::Quit { tab_is_open: true });

fn force_quit(running: &Running) -> Option<ForceQuit> {
    running.state().composer().force_quit
}

fn is(running: &mut Running, status: &'static str) {
    let [refunds, notes] = two_chats();
    running.computer.host.shows([refunds.status(status), notes]);
    running.settle();
}

fn stop(running: &mut Running) {
    let chat = opened(running);
    running.apply(Action::Stop(chat));
}

fn working() -> (Running, FakeHost) {
    let mut running = talking();
    is(&mut running, "working");
    let host = running.computer.host.clone();
    host.agent().stops_with("not_stopped", None, None);
    (running, host)
}

fn offered() -> (Running, FakeHost) {
    let (mut running, host) = working();
    stop(&mut running);
    assert_eq!(force_quit(&running), OFFERED);
    (running, host)
}

fn confirm(running: &mut Running) {
    let chat = opened(running);
    running.apply(Action::ForceQuit(chat));
}

fn forced() -> (Running, FakeHost) {
    let (mut running, host) = offered();
    confirm(&mut running);
    assert_eq!(force_quit(&running), Some(ForceQuit::UnderWay));
    assert_eq!(host.agent().keys(), ["ctrl+c"]);
    (running, host)
}

#[test]
fn it_is_offered_only_after_the_agent_did_not_stop() {
    let (mut running, host) = working();
    assert_eq!(force_quit(&running), None);
    confirm(&mut running);
    for outcome in ["stopped", "nothing_running", "blocked", "background_only"] {
        host.agent().stops_with(outcome, None, None);
        stop(&mut running);
        assert_eq!(force_quit(&running), None, "{outcome}");
    }
    host.agent().refuses_to_stop("internal_error");
    stop(&mut running);
    assert_eq!(force_quit(&running), None);
    host.agent().stops_with("not_stopped", None, None);
    stop(&mut running);
    assert_eq!(force_quit(&running), OFFERED);
    assert_eq!(running.state().composer().stopping, Stopping::Ready);
    assert_eq!(host.agent().keys(), [""; 0]);
}

#[test]
fn it_is_offered_when_an_agent_keeps_working_after_being_asked_to_stop() {
    let (mut running, host) = working();
    host.agent().stops_with("accepted", None, None);
    stop(&mut running);
    let requested = Stopping::Told(StopTold::Requested);
    running.wait(9);
    assert_eq!(running.state().composer().stopping, requested);
    assert_eq!(force_quit(&running), None);
    running.wait(2);
    assert_eq!(force_quit(&running), OFFERED);

    stop(&mut running);
    is(&mut running, "idle");
    running.wait(11);
    assert_eq!(force_quit(&running), None);
}

#[test]
fn the_offer_stays_until_it_is_dismissed_or_the_agent_stops() {
    let (mut running, _host) = offered();
    send(&mut running, "Are you there?");
    assert_eq!(force_quit(&running), OFFERED);
    open(&mut running, "Release notes");
    assert_eq!(force_quit(&running), None);
    open(&mut running, "Refund retries");
    assert_eq!(force_quit(&running), OFFERED);
    let chat = opened(&running);
    running.apply(Action::DismissForceQuit(chat));
    assert_eq!(force_quit(&running), None);

    let (mut running, _host) = offered();
    is(&mut running, "idle");
    assert_eq!(force_quit(&running), None);
    let (mut running, _host) = offered();
    is(&mut running, "blocked");
    assert_eq!(force_quit(&running), None);
}

#[test]
fn stopping_again_takes_the_offer_back() {
    let (mut running, host) = offered();
    host.agent().stops_with("stopped", None, None);
    stop(&mut running);
    assert_eq!(force_quit(&running), None);
    let stopped = Stopping::Told(StopTold::Stopped { still_running: 0 });
    assert_eq!(running.state().composer().stopping, stopped);
}

#[test]
fn an_agent_that_quit_leaves_its_tab() {
    let (mut running, host) = forced();
    host.loses_the_agent_in("t1");
    running.settle();
    assert_eq!(force_quit(&running), OPEN);
    assert_eq!(
        running.state().composer().blocked,
        Some(Blocked::ChatClosed)
    );
    running.wait(11);
    assert_eq!(force_quit(&running), OPEN);
    assert_eq!(host.agent().keys(), ["ctrl+c"]);
}

#[test]
fn an_agent_that_took_its_tab_along_says_so() {
    let (mut running, host) = forced();
    host.shows([FakeChat::new("t2", "Release notes")]);
    running.settle();
    let quit = Some(ForceQuit::Quit { tab_is_open: false });
    assert_eq!(force_quit(&running), quit);
}

#[test]
fn an_agent_that_only_stopped_says_so() {
    let (mut running, _host) = forced();
    is(&mut running, "idle");
    assert_eq!(force_quit(&running), None);
    let stopped = Stopping::Told(StopTold::Stopped { still_running: 0 });
    assert_eq!(running.state().composer().stopping, stopped);
}

#[test]
fn an_agent_that_is_still_running_is_left_to_the_terminal() {
    let (mut running, host) = forced();
    running.wait(9);
    assert_eq!(force_quit(&running), Some(ForceQuit::UnderWay));
    running.wait(2);
    assert_eq!(force_quit(&running), Some(ForceQuit::StillRunning));
    confirm(&mut running);
    assert_eq!(host.agent().keys(), ["ctrl+c"]);
    host.loses_the_agent_in("t1");
    running.settle();
    assert_eq!(force_quit(&running), OPEN);
}

#[test]
fn an_agent_that_no_longer_needs_it_is_left_alone() {
    for (status, why) in [
        ("blocked", NotForced::NeedsAnswer),
        ("idle", NotForced::AlreadyStopped),
        ("done", NotForced::AlreadyStopped),
    ] {
        let (mut running, host) = offered();
        let [refunds, notes] = two_chats();
        host.shows([refunds.status(status), notes]);
        confirm(&mut running);
        let not_sent = Some(ForceQuit::NotSent(why));
        assert_eq!(force_quit(&running), not_sent, "{status}");
        assert_eq!(host.agent().keys(), [""; 0]);
        let chat = opened(&running);
        running.apply(Action::DismissForceQuit(chat));
        assert_eq!(force_quit(&running), None);
    }
}

#[test]
fn it_says_why_when_the_list_was_first_to_notice() {
    for (status, why) in [
        ("blocked", NotForced::NeedsAnswer),
        ("idle", NotForced::AlreadyStopped),
    ] {
        let (mut running, host) = offered();
        is(&mut running, status);
        assert_eq!(force_quit(&running), None);
        confirm(&mut running);
        assert_eq!(force_quit(&running), Some(ForceQuit::NotSent(why)));
        assert_eq!(host.agent().keys(), [""; 0]);
    }
}

#[test]
fn a_short_break_while_waiting_still_ends_with_the_offer() {
    let mut running = talking();
    is(&mut running, "working");
    let host = running.computer.host.clone();
    host.agent().stops_with("accepted", None, None);
    stop(&mut running);
    running.wait(9);
    host.goes_offline();
    running.wait(2);
    assert_eq!(force_quit(&running), None);
    host.comes_back();
    running.finish_retries();
    running.wait(20);
    assert_eq!(force_quit(&running), OFFERED);
}

#[test]
fn another_conversation_in_the_same_tab_is_left_alone() {
    let (mut running, host) = offered();
    host.starts_another_conversation("t1");
    confirm(&mut running);
    let changed = Some(ForceQuit::NotSent(NotForced::ChatChanged));
    assert_eq!(force_quit(&running), changed);
    assert_eq!(host.agent().keys(), [""; 0]);
}

#[test]
fn an_unknown_result_is_told_and_never_sent_again() {
    let (mut running, host) = offered();
    host.refuses("pane.send_keys", "request_interrupted");
    confirm(&mut running);
    assert_eq!(force_quit(&running), Some(ForceQuit::Unsure));
    confirm(&mut running);
    assert_eq!(running.computer.asked()["pane.send_keys"], 1);
    host.loses_the_agent_in("t1");
    running.settle();
    assert_eq!(force_quit(&running), OPEN);
}

#[test]
fn a_line_that_broke_first_shows_what_happened_once_it_is_back() {
    for quits in [true, false] {
        let (mut running, host) = forced();
        host.goes_offline();
        running.settle();
        running.wait(11);
        assert_eq!(force_quit(&running), Some(ForceQuit::Unsure));
        if quits {
            host.loses_the_agent_in("t1");
        }
        host.comes_back();
        running.finish_retries();
        let now = match quits {
            true => OPEN,
            false => Some(ForceQuit::StillRunning),
        };
        assert_eq!(force_quit(&running), now);
        assert_eq!(host.agent().keys(), ["ctrl+c"]);
    }
}

#[test]
fn it_can_not_be_used_while_the_host_is_away() {
    let (mut running, host) = offered();
    host.goes_offline();
    running.settle();
    let away = Some(ForceQuit::Offered { can_ask: false });
    assert_eq!(force_quit(&running), away);
    confirm(&mut running);
    host.comes_back();
    running.finish_retries();
    assert_eq!(force_quit(&running), OFFERED);
    assert_eq!(host.agent().keys(), [""; 0]);
}

#[test]
fn a_computer_that_can_only_watch_and_a_host_that_is_too_old_say_why() {
    let (mut running, host) = offered();
    host.goes_offline();
    running.settle();
    host.terminal().is_read_only();
    host.comes_back();
    running.finish_retries();
    assert_eq!(force_quit(&running), Some(ForceQuit::ReadOnly));
    confirm(&mut running);
    assert_eq!(host.agent().keys(), [""; 0]);

    let (mut running, host) = offered();
    host.goes_offline();
    running.settle();
    host.is_version("0.6.9");
    host.comes_back();
    running.finish_retries();
    assert_eq!(force_quit(&running), Some(ForceQuit::HostTooOld));
    confirm(&mut running);
    assert_eq!(host.agent().keys(), [""; 0]);
}

#[test]
fn a_chat_window_says_the_agent_quit_instead_of_the_tab_being_closed() {
    let (mut running, host) = offered();
    let chat = opened(&running);
    running.apply(Action::OpenChatWindow(chat.clone()));
    running.apply(Action::ForceQuit(chat.clone()));
    host.loses_the_agent_in("t1");
    running.settle();
    let state = running.state();
    let window = state.window(&chat).expect("視窗");
    assert_eq!(window.ended, None);
    let view = state.view(&Viewer::Window(chat.clone())).expect("視窗");
    assert_eq!(view.composer.force_quit, OPEN);

    host.shows([FakeChat::new("t2", "Release notes")]);
    host.loses_the_tab("t1");
    running.settle();
    let ended = running.state().window(&chat).expect("視窗").ended;
    assert_eq!(ended, Some(WindowEnd::TabClosed));
}

#[test]
fn a_new_turn_does_not_bring_the_old_offer_back() {
    let (mut running, _host) = offered();
    is(&mut running, "idle");
    is(&mut running, "working");
    running.wait(30);
    assert_eq!(force_quit(&running), None);
}

#[test]
fn a_chat_in_another_tool_never_offers_it() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.has_sources([FakeSource::new("nestor", "Nestor")]);
    let chat = FakeOtherChat::new("nestor", "n1", "Elsewhere");
    host.shows_elsewhere([chat.status("working").can(&["read", "send", "stop"])]);
    running.wait(5);
    open(&mut running, "Elsewhere");
    stop(&mut running);
    running.wait(60);
    assert_eq!(force_quit(&running), None);
    confirm(&mut running);
    assert_eq!(host.agent().keys(), [""; 0]);
}
