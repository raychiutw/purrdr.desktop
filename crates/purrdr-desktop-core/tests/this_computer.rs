use crate::support;

use purrdr_desktop_core::{
    Action, AddingHost, AddingWay, ConnectionKind, HostServiceId, HostStatus, HostTrouble,
    LeftOnHost, PairingFailure, RequestAct, RowContent, TerminalEnd, TerminalSize, TerminalStatus,
    ThisComputer, Verdict, ViewAct, Viewer,
};
use purrdr_desktop_testing::{
    self as relay, Computer, Error, FakeChat, FakeMessage, FakeReply, approval,
};
use support::Running;
use support::writing::{open, outgoing, send};

const HERE: ConnectionKind = ConnectionKind::ThisComputer;
const RELAY: ConnectionKind = ConnectionKind::Relay;
const REVOKE: &str = "device.revoke_self";

#[test]
fn which_host_service_answered_is_kept_for_the_next_time() {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let mut running = Running::on(computer);
    let host = running.computer.host.clone();
    running.add(&host, "Studio Mac");
    let service = |running: &Running| {
        let service = running.state().hosts[0].service.as_ref();
        service.map(HostServiceId::as_str).map(str::to_owned)
    };
    assert_eq!(service(&running).as_deref(), Some("studio"));
    running.computer.host.goes_offline();
    let running = running.reopen();
    assert_eq!(service(&running).as_deref(), Some("studio"));
}

fn beside_a_host_service() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.here().runs(&computer.host);
    computer
}

fn with_this_computer() -> Running {
    let mut running = Running::on(beside_a_host_service());
    running.apply(Action::AddHost);
    running.apply(Action::JoinThisComputer);
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    assert_eq!(running.names(), ["Studio Mac"]);
    running
}

fn kinds(running: &Running) -> Vec<ConnectionKind> {
    let methods = running.state().hosts[0].connections.all().iter();
    methods.map(|method| method.kind).collect()
}

#[test]
fn a_host_that_says_it_is_another_one_is_let_go_and_never_recorded() {
    let mut running = with_this_computer();
    let host = running.computer.host.clone();
    host.identifies_as("another");
    host.goes_offline();
    running.wait(5);
    host.comes_back();
    running.finish_retries();
    let another = HostStatus::Troubled(HostTrouble::IdentityChanged);
    assert_eq!(running.status(), another);
    assert_eq!(host.lines(), 0);
    running.finish_retries();
    assert_eq!(host.lines(), 0);
    let running = running.reopen();
    assert_eq!(running.status(), another);
    let service = running.state().hosts[0].service.as_ref();
    assert_eq!(service.map(HostServiceId::as_str), Some("studio"));
}

#[test]
fn a_host_that_said_it_is_another_one_can_be_tried_again() {
    for try_again in [Action::TryHostAgain, Action::ReloadHost] {
        let mut running = with_this_computer();
        let host = running.computer.host.clone();
        host.identifies_as("another");
        host.goes_offline();
        running.wait(5);
        host.comes_back();
        running.finish_retries();
        let another = HostStatus::Troubled(HostTrouble::IdentityChanged);
        assert_eq!(running.status(), another);
        host.identifies_as("studio");
        let id = running.state().hosts[0].id.clone();
        running.apply(try_again(id));
        running.settle();
        assert_eq!(running.status(), HostStatus::Connected);
        assert_eq!(running.state().hosts[0].reloading, None);
    }
}

#[test]
fn whether_this_computer_can_be_added_is_looked_up_when_the_guide_opens() {
    for (state, shown) in [
        (
            relay::ThisComputer::NotInstalled,
            ThisComputer::NotInstalled,
        ),
        (relay::ThisComputer::NotRunning, ThisComputer::NotRunning),
        (relay::ThisComputer::Ready, ThisComputer::Ready),
    ] {
        let computer = beside_a_host_service();
        computer.here().is(state);
        let mut running = Running::on(computer);
        assert_eq!(running.computer.here().looks_taken(), 0);
        running.apply(Action::AddHost);
        assert_eq!(running.state().this_computer, shown);
        assert_eq!(running.computer.here().looks_taken(), 1);
    }
}

#[test]
fn looking_again_notices_that_the_host_service_was_started() {
    let mut running = Running::on(beside_a_host_service());
    running.computer.here().is(relay::ThisComputer::NotRunning);
    running.apply(Action::AddHost);
    running.computer.here().is(relay::ThisComputer::Ready);
    running.computer.here().answers(false);
    running.apply(Action::LookForThisComputer);
    running.apply(Action::LookForThisComputer);
    assert_eq!(running.state().this_computer, ThisComputer::NotRunning);
    assert!(running.state().looking_for_this_computer);
    assert_eq!(running.computer.here().looks_taken(), 2);

    running.computer.here().answers(true);
    running.settle();
    assert_eq!(running.state().this_computer, ThisComputer::Ready);
    assert!(!running.state().looking_for_this_computer);
}

#[test]
fn this_computer_is_added_without_a_link_or_a_code() {
    let mut running = Running::on(beside_a_host_service());
    running.apply(Action::AddHost);
    running.computer.here().answers(false);
    running.apply(Action::JoinThisComputer);
    assert_eq!(
        running.adding(),
        Some(&AddingHost::Connecting(AddingWay::ThisComputer))
    );
    running.computer.here().answers(true);
    running.settle();
    let id = running.state().hosts[0].id.clone();
    assert_eq!(running.adding(), Some(&AddingHost::Added(id)));
    assert_eq!(running.names(), ["This Computer"]);
    assert_eq!(kinds(&running), [HERE]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.requests(), 0);
    assert_eq!(running.computer.host.dials(), 0);
    let device = running.computer.host.device_name();
    assert_eq!(device.as_deref(), Some("Test Laptop"));

    let running = running.reopen();
    assert_eq!(kinds(&running), [HERE]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.devices(), 1);
}

fn join_here(running: &mut Running) {
    running.apply(Action::AddHost);
    running.apply(Action::JoinThisComputer);
}

fn added_by_link() -> Running {
    let mut running = Running::on(beside_a_host_service());
    let host = running.computer.host.clone();
    running.add(&host, "Studio Mac");
    running
}

fn same_host(running: &Running, kind: ConnectionKind) -> AddingHost {
    let host = running.state().hosts[0].id.clone();
    AddingHost::SameHost { host, kind }
}

#[test]
fn the_host_that_was_added_by_link_gets_this_computer_as_another_way() {
    let mut running = added_by_link();
    let current = running.state().hosts[0].connections.current().id.clone();
    join_here(&mut running);
    assert_eq!(running.adding(), Some(&same_host(&running, HERE)));
    assert_eq!(kinds(&running), [RELAY]);
    assert_eq!(running.computer.secrets.count(), 1);

    running.apply(Action::AddAsConnectionMethod);
    let host = running.state().hosts[0].clone();
    let added = AddingHost::MethodAdded(host.id.clone());
    assert_eq!(running.adding(), Some(&added));
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(kinds(&running), [RELAY, HERE]);
    assert_eq!(host.connections.current().id, current);
    assert_eq!(running.computer.host.devices(), 2);
    let here = &host.connections.all()[1].id;
    let second = format!("{}:{}", host.id.as_str(), here.as_str());
    assert_eq!(
        running.computer.secrets.names(),
        [host.id.as_str(), &second]
    );

    let mut running = running.reopen();
    assert_eq!(kinds(&running), [RELAY, HERE]);
    running.apply(Action::RemoveConnection(host.id, current));
    assert_eq!(kinds(&running), [HERE]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.devices(), 1);
}

#[test]
fn a_link_to_this_computer_is_added_as_another_way_too() {
    let mut running = with_this_computer();
    running.pair();
    running.computer.host.approve();
    running.settle();
    assert_eq!(running.adding(), Some(&same_host(&running, RELAY)));
    running.apply(Action::AddAsConnectionMethod);
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(kinds(&running), [HERE, RELAY]);
}

#[test]
fn saying_no_to_another_way_leaves_nothing_behind() {
    let mut running = added_by_link();
    join_here(&mut running);
    assert_eq!(running.computer.host.devices(), 2);
    running.apply(Action::CancelAddingHost);
    assert_eq!(running.adding(), None);
    assert_eq!(kinds(&running), [RELAY]);
    assert_eq!(running.computer.host.devices(), 1);
    assert_eq!(running.computer.secrets.count(), 1);
    assert_eq!(running.state().left_on_host, None);

    join_here(&mut running);
    running.computer.host.refuses(REVOKE, "internal_error");
    running.apply(Action::CancelAddingHost);
    let left = running.state().left_on_host.clone();
    assert_eq!(left, Some(LeftOnHost { name: None }));
}

#[test]
fn another_way_that_cannot_be_saved_is_taken_back() {
    let mut running = added_by_link();
    join_here(&mut running);
    let secrets = running.computer.secrets.clone();
    secrets
        .cannot_save
        .store(true, std::sync::atomic::Ordering::SeqCst);
    running.apply(Action::AddAsConnectionMethod);
    let left_on_host = false;
    assert_eq!(running.failure(), PairingFailure::NotSaved { left_on_host });
    assert_eq!(kinds(&running), [RELAY]);
    assert_eq!(running.computer.host.devices(), 1);
}

#[test]
fn agreeing_after_the_host_was_removed_adds_it_as_a_new_one() {
    let mut running = added_by_link();
    join_here(&mut running);
    running.remove_first();
    assert!(running.names().is_empty());
    running.apply(Action::AddAsConnectionMethod);
    assert_eq!(running.names(), ["This Computer"]);
    assert_eq!(kinds(&running), [HERE]);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_host_that_never_said_which_one_it_is_stays_apart() {
    let computer = Computer::new();
    computer.here().runs(&computer.host);
    let mut running = Running::on(computer);
    let host = running.computer.host.clone();
    running.add(&host, "Studio Mac");
    running.computer.host.identifies_as("studio");
    join_here(&mut running);
    assert_eq!(running.names(), ["Studio Mac", "This Computer"]);
    assert_eq!(kinds(&running), [RELAY]);
}

#[test]
fn joining_this_computer_again_renews_its_sign_in() {
    let mut running = with_this_computer();
    let old = running.computer.host.tokens();
    let id = running.state().hosts[0].id.clone();
    join_here(&mut running);
    assert_eq!(running.adding(), Some(&AddingHost::AlreadyHere(id.clone())));
    assert_eq!(kinds(&running), [HERE]);
    assert_eq!(running.computer.host.devices(), 1);
    assert_ne!(running.computer.host.tokens(), old);

    running.computer.secrets.forget_all();
    let mut running = running.reopen();
    assert_eq!(running.status(), HostStatus::CredentialsMissing);
    join_here(&mut running);
    assert_eq!(running.adding(), Some(&AddingHost::AlreadyHere(id)));
    assert_eq!(kinds(&running), [HERE]);
    assert_eq!(running.status(), HostStatus::Connected);
    let name = Some("Studio Mac".into());
    assert_eq!(running.state().left_on_host, Some(LeftOnHost { name }));
}

#[test]
fn a_host_service_that_stopped_meanwhile_goes_back_to_how_to_start_it() {
    let mut running = Running::on(beside_a_host_service());
    running.apply(Action::AddHost);
    running.computer.here().is(relay::ThisComputer::NotRunning);
    running.apply(Action::JoinThisComputer);
    let start = AddingHost::PasteLink { problem: None };
    assert_eq!(running.adding(), Some(&start));
    assert_eq!(running.state().this_computer, ThisComputer::NotRunning);
}

#[test]
fn joining_that_fails_can_be_tried_again_from_there() {
    let mut running = Running::on(beside_a_host_service());
    running.computer.here().refuses_to_join(Error::HostBusy);
    join_here(&mut running);
    let failure = PairingFailure::HostBusy;
    let failed = AddingHost::Failed {
        way: AddingWay::ThisComputer,
        failure,
        left_on_host: false,
    };
    assert_eq!(running.adding(), Some(&failed));
    running.computer.here().refuses_to_join(None);
    running.apply(Action::JoinThisComputer);
    assert_eq!(running.names(), ["This Computer"]);
}

#[test]
fn cancelling_while_joining_adds_nothing() {
    let mut running = Running::on(beside_a_host_service());
    running.apply(Action::AddHost);
    running.computer.here().answers(false);
    running.apply(Action::JoinThisComputer);
    running.apply(Action::CancelAddingHost);
    running.computer.here().answers(true);
    running.settle();
    assert_eq!(running.adding(), None);
    assert!(running.names().is_empty());
    assert_eq!(running.computer.host.devices(), 0);
    assert_eq!(running.computer.secrets.count(), 0);
}

fn chatting() -> Running {
    let mut running = with_this_computer();
    let host = &running.computer.host;
    host.writes("t1", [FakeMessage::agent("a1", "Refunds fail at night")]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    open(&mut running, "Refund retries");
    running
}

fn in_terminal() -> Running {
    let mut running = chatting();
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    let (columns, rows) = (80, 24);
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::FitTerminal(TerminalSize { columns, rows }),
    ));
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
    running
}

fn service_restarts(running: &mut Running) {
    running.computer.host.goes_offline();
    running.wait(5);
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn chats_conversations_and_the_terminal_work_on_this_computer() {
    let mut running = in_terminal();
    running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .type_text("ls");
    running.settle();
    assert_eq!(running.computer.host.terminal().typed(), "ls");

    running.apply(Action::InView(Viewer::Main, ViewAct::ShowConversation));
    let rows = &running.state().conversation().rows;
    let said = rows.iter().filter_map(|row| match &row.content {
        RowContent::Prose(text) => Some(text.to_string()),
        _ => None,
    });
    assert_eq!(said.collect::<Vec<_>>(), ["Refunds fail at night"]);
    send(&mut running, "Check the logs");
    let sent = outgoing(&running)[0];
    assert_eq!(sent.0, "Check the logs");
    assert_eq!(running.computer.host.dials(), 0);
}

#[test]
fn a_restarted_host_service_ends_the_terminal_which_can_be_opened_again() {
    let mut running = in_terminal();
    service_restarts(&mut running);
    let interrupted = TerminalStatus::Ended(TerminalEnd::Interrupted);
    assert_eq!(running.state().terminal(), Some(interrupted));
    running.apply(Action::InView(Viewer::Main, ViewAct::OpenTerminalAgain));
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
}

#[test]
fn requests_told_again_after_a_restart_stay_as_they_were_and_can_be_answered() {
    let mut running = chatting();
    let host = running.computer.host.clone();
    let requests = host.agent_requests();
    requests.opens(approval("a", "t1", "command", "cargo test"));
    requests.opens(approval("b", "t1", "command", "cargo doc"));
    running.settle();
    running.wait(1);
    let card = running.state().request().expect("有請求").clone();
    let note = RequestAct::StartNote(Verdict::Deny);
    running.apply(Action::OnRequest(card.key, note));
    let card = running.state().request().expect("有請求").clone();

    service_restarts(&mut running);
    assert_eq!(running.state().request(), Some(&card));
    assert!(running.state().request_notices().is_empty());

    requests.replies(FakeReply::Silence);
    let allow = RequestAct::Answer(Verdict::AllowOnce);
    running.apply(Action::OnRequest(card.key, allow.clone()));
    service_restarts(&mut running);
    let again = running.state().request().expect("還在等").clone();
    assert_eq!(again.key, card.key);
    assert!(!again.is_sending());
    running.wait(1);
    running.apply(Action::OnRequest(card.key, allow));
    let answered = requests.answers().len();
    assert_eq!(answered, 2);
    assert_ne!(
        running.state().request().map(|card| card.key),
        Some(card.key)
    );
}

#[test]
fn a_stopped_host_service_is_named_as_the_reason() {
    let mut running = with_this_computer();
    running.computer.here().is(relay::ThisComputer::NotRunning);
    running.computer.host.goes_offline();
    running.wait(30);
    let stopped = HostStatus::Troubled(HostTrouble::NotRunning);
    assert_eq!(running.status(), stopped);
    let mut running = running.reopen();
    assert_eq!(running.status(), stopped);
    running.computer.here().is(relay::ThisComputer::Ready);
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn this_computer_has_nothing_to_edit() {
    let mut running = with_this_computer();
    let host = running.state().hosts[0].id.clone();
    let here = running.state().hosts[0].connections.current().clone();
    assert!(!here.may_be_edited());
    running.apply(Action::EditConnection(host, here.id));
    assert_eq!(running.state().editing_connection, None);
}
