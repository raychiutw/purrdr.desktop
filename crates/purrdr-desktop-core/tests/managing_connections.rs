use crate::support;

use std::fs;

use purrdr_desktop_core::{
    Action, AddingHost, ConnectionId, ConnectionKind, HostId, HostStatus, HostTrouble,
    OutgoingStatus, Removal, SettingsPage, TerminalSize, TerminalStatus, Typed, ViewAct, Viewer,
};
use purrdr_desktop_testing::{Certificate, Computer};
use support::Running;
use support::writing::{open, opened, outgoing, send, two_chats, write};

const HOME: &str = "https://192.0.2.20:47821";
const AWAY: &str = "https://studio.example";
const STUDIO: &str = "me@studio.example";
const CODE: &str = "K7QM-2XPA";

const RELAY: usize = 0;
const AT_HOME: usize = 1;
const OUTSIDE: usize = 2;
const SSH: usize = 3;

fn host(running: &Running) -> HostId {
    running.state().hosts[0].id.clone()
}

fn id(running: &Running, method: usize) -> ConnectionId {
    let connections = &running.state().hosts[0].connections;
    connections.all()[method].id.clone()
}

fn ids(running: &Running) -> Vec<ConnectionId> {
    let methods = running.state().hosts[0].connections.all().iter();
    methods.map(|method| method.id.clone()).collect()
}

fn current(running: &Running) -> ConnectionId {
    let connections = &running.state().hosts[0].connections;
    connections.current().id.clone()
}

fn choose(running: &mut Running, method: &ConnectionId) {
    let action = Action::UseConnection(host(running), method.clone());
    running.apply(action);
}

fn put(running: &mut Running, method: &ConnectionId, place: usize) {
    let action = Action::MoveConnection(host(running), method.clone(), place);
    running.apply(action);
}

fn remove(running: &mut Running, method: &ConnectionId) {
    let action = Action::RemoveConnection(host(running), method.clone());
    running.apply(action);
}

fn cannot_save(running: &Running) {
    let file = running.computer.settings_file();
    fs::remove_file(&file).ok();
    fs::create_dir_all(file).expect("擋住設定檔");
}

fn can_save_again(running: &Running) {
    fs::remove_dir(running.computer.settings_file()).expect("放開設定檔");
}

fn approve(running: &mut Running) {
    running.computer.host.approve();
    running.wait(3);
}

fn pair_at(running: &mut Running, address: &str) {
    running.apply(Action::EnterAddress);
    running.apply(Action::PairAt {
        address: Typed::new(address),
        code: Typed::new(CODE),
    });
    approve(running);
}

fn with_one() -> Running {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let mut running = Running::on(computer);
    running.pair();
    approve(&mut running);
    let name = "Studio Mac".into();
    running.apply(Action::FinishAddingHost { name });
    running
}

fn with_four() -> Running {
    let mut running = with_one();
    let studio = running.computer.host.clone();
    for address in [HOME, AWAY] {
        studio.answers_at(address, Certificate::Trusted);
        running.apply(Action::AddConnectionTo(host(&running)));
        pair_at(&mut running, address);
        running.apply(Action::AddAsConnectionMethod);
        running.apply(Action::CancelAddingHost);
    }
    running.computer.ssh().leads_to(STUDIO, &studio);
    running.apply(Action::AddConnectionTo(host(&running)));
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
    running.apply(Action::AddAsConnectionMethod);
    running.apply(Action::CancelAddingHost);
    let methods = running.state().hosts[0].connections.all().iter();
    let ways: Vec<_> = methods
        .map(|method| (method.kind, method.address.as_deref()))
        .collect();
    let expected = [
        (ConnectionKind::Relay, None),
        (ConnectionKind::Https, Some("192.0.2.20:47821")),
        (ConnectionKind::Https, Some("studio.example")),
        (ConnectionKind::Ssh, Some(STUDIO)),
    ];
    assert_eq!(ways, expected);
    assert_eq!(current(&running), id(&running, RELAY));
    running
}

#[test]
fn the_chosen_method_is_used_at_once_and_nothing_open_is_lost() {
    let mut running = with_four();
    let studio = running.computer.host.clone();
    studio.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    write(&mut running, "Half a thought");
    let (chat, order) = (opened(&running), ids(&running));

    for method in [SSH, OUTSIDE, RELAY] {
        choose(&mut running, &order[method]);
        assert_eq!(current(&running), order[method]);
        assert_eq!(running.status(), HostStatus::Connected);
        assert_eq!(studio.lines(), 1);
        assert_eq!(ids(&running), order);
        assert_eq!(opened(&running), chat);
        assert_eq!(&*running.state().composer().draft, "Half a thought");
    }

    choose(&mut running, &order[SSH]);
    let dials = studio.dials();
    let running = running.reopen();
    assert_eq!(current(&running), order[SSH]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.dials(), dials);
}

#[test]
fn a_message_on_its_way_is_sent_once_before_the_old_line_closes() {
    let mut running = with_four();
    let studio = running.computer.host.clone();
    studio.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    studio.agent().holds_answers();
    send(&mut running, "Check the logs");
    let ssh = id(&running, SSH);
    choose(&mut running, &ssh);
    assert_eq!(running.status(), HostStatus::Connected);
    studio.agent().answers_at_once();
    running.wait(30);
    let delivered = ("Check the logs", OutgoingStatus::Delivered);
    assert_eq!(outgoing(&running), [delivered]);
    assert_eq!(studio.agent().prompts(), ["Check the logs"]);
    assert_eq!(studio.lines(), 1);
}

#[test]
fn the_terminal_can_be_opened_again_over_the_chosen_method() {
    let mut running = with_four();
    running.computer.host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    let (columns, rows) = (80, 24);
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::FitTerminal(TerminalSize { columns, rows }),
    ));
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
    let ssh = id(&running, SSH);
    choose(&mut running, &ssh);
    assert!(matches!(
        running.state().terminal(),
        Some(TerminalStatus::Ended(_))
    ));
    running.apply(Action::InView(Viewer::Main, ViewAct::OpenTerminalAgain));
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
    assert_eq!(running.computer.host.lines(), 1);
}

#[test]
fn a_chosen_method_that_cannot_connect_stays_chosen_and_says_why() {
    let mut running = with_four();
    let studio = running.computer.host.clone();
    studio.is_reachable_at(HOME, false);
    let (dials, at_home) = (studio.dials(), id(&running, AT_HOME));
    choose(&mut running, &at_home);
    let unreachable = HostStatus::Troubled(HostTrouble::Unreachable);
    for _ in 0..3 {
        assert_eq!(running.status(), unreachable);
        assert_eq!(current(&running), at_home);
        assert_eq!(studio.lines(), 0);
        running.wait(120);
    }
    assert_eq!(studio.dials(), dials);

    studio.is_reachable_at(HOME, true);
    running.apply(Action::TryHostAgain(host(&running)));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(studio.lines(), 1);
}

#[test]
fn choosing_the_method_already_in_use_changes_nothing() {
    let mut running = with_four();
    let dials = running.computer.host.dials();
    let relay = id(&running, RELAY);
    choose(&mut running, &relay);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.dials(), dials);
}

#[test]
fn the_order_is_kept_without_connecting_again() {
    let mut running = with_four();
    let order = ids(&running);
    let dials = running.computer.host.dials();
    let arranged = |places: [usize; 4]| places.map(|place| order[place].clone());

    put(&mut running, &order[SSH], 0);
    assert_eq!(ids(&running), arranged([SSH, RELAY, AT_HOME, OUTSIDE]));
    put(&mut running, &order[RELAY], 2);
    assert_eq!(ids(&running), arranged([SSH, AT_HOME, RELAY, OUTSIDE]));
    put(&mut running, &order[SSH], 9);
    let last = arranged([AT_HOME, RELAY, OUTSIDE, SSH]);
    assert_eq!(ids(&running), last);

    assert_eq!(current(&running), order[RELAY]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.dials(), dials);
    let running = running.reopen();
    assert_eq!(ids(&running), last);
    assert_eq!(current(&running), order[RELAY]);
}

#[test]
fn a_change_that_cannot_be_saved_is_not_made() {
    let mut running = with_four();
    let studio = running.computer.host.clone();
    let (order, relay, ssh) = (ids(&running), id(&running, RELAY), id(&running, SSH));
    let dials = studio.dials();
    let changes: [fn(&mut Running, &ConnectionId, &ConnectionId); 4] = [
        |running, _, ssh| choose(running, ssh),
        |running, _, ssh| put(running, ssh, 0),
        |running, relay, _| remove(running, relay),
        |running, _, ssh| remove(running, ssh),
    ];
    cannot_save(&running);
    for change in changes {
        change(&mut running, &relay, &ssh);
        assert_eq!(ids(&running), order);
        assert_eq!(current(&running), relay);
        assert_eq!(running.status(), HostStatus::Connected);
        let shown = &running.state().hosts[0];
        assert!(shown.connections.all().iter().all(|m| m.removal.is_none()));
        assert_eq!(running.state().connections_not_saved, Some(host(&running)));
        assert!(running.state().settings_saved);
        assert_eq!(studio.devices(), 4);
        assert_eq!(studio.dials(), dials);
    }
    can_save_again(&running);
    choose(&mut running, &ssh);
    assert_eq!(current(&running), ssh);
    assert_eq!(running.state().connections_not_saved, None);
    assert_eq!(current(&running.reopen()), ssh);
}

#[test]
fn an_earlier_change_is_still_written_after_one_that_was_not_made() {
    let mut running = with_four();
    let ssh = id(&running, SSH);
    cannot_save(&running);
    running.desktop.apply(Action::ResizeSidebar(333.));
    choose(&mut running, &ssh);
    can_save_again(&running);
    let written = running.settings();
    assert!(written.contains("333"));
    let running = running.reopen();
    assert_ne!(current(&running), ssh);
}

#[test]
fn removing_the_method_in_use_goes_to_the_first_in_order() {
    let mut running = with_four();
    let studio = running.computer.host.clone();
    let order = ids(&running);
    choose(&mut running, &order[OUTSIDE]);
    let connections = &running.state().hosts[0].connections;
    let next = connections.next_without(&order[OUTSIDE]);
    assert_eq!(next.map(|next| &next.id), Some(&order[RELAY]));

    remove(&mut running, &order[OUTSIDE]);
    let left = [RELAY, AT_HOME, SSH].map(|method| order[method].clone());
    assert_eq!(ids(&running), left);
    assert_eq!(current(&running), order[RELAY]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(studio.lines(), 1);
    assert_eq!(studio.devices(), 3);
    assert_eq!(running.computer.secrets.count(), 3);
}

#[test]
fn a_method_that_is_being_removed_cannot_be_chosen() {
    let mut running = with_four();
    let ssh = id(&running, SSH);
    running.computer.secrets.keep(
        &format!("{}:{}", host(&running).as_str(), ssh.as_str()),
        true,
    );
    remove(&mut running, &ssh);
    let failed = &running.state().hosts[0].connections.all()[SSH];
    assert_eq!(failed.removal, Some(Removal::Failed));
    choose(&mut running, &ssh);
    assert_eq!(current(&running), id(&running, RELAY));
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn only_the_last_method_is_called_the_last() {
    let running = with_one();
    let connections = &running.state().hosts[0].connections;
    let only = &connections.current().id;
    assert!(connections.is_last(only));
    assert_eq!(connections.next_without(only), None);
}

#[test]
fn adding_from_the_page_remembers_which_host_it_was_for() {
    let mut running = with_one();
    let studio = host(&running);
    running.apply(Action::ShowHostPage(studio.clone()));
    assert_eq!(running.state().settings_page, SettingsPage::Hosts);
    assert_eq!(running.state().host_page, Some(studio.clone()));

    running.apply(Action::AddConnectionTo(studio.clone()));
    assert!(matches!(
        running.adding(),
        Some(AddingHost::PasteLink { .. })
    ));
    let office = running.computer.another_host();
    office.identifies_as("office");
    running.apply(Action::PairHost(Typed::new(office.link())));
    office.approve();
    running.wait(3);
    assert_eq!(running.names(), ["Studio Mac", "Host"]);
    let added = running.state().hosts[1].id.clone();
    assert_eq!(running.adding(), Some(&AddingHost::Added(added)));
    assert_eq!(running.state().adding_connection_to, Some(studio.clone()));
    assert_eq!(running.state().hosts[0].connections.all().len(), 1);

    let name = String::new();
    running.apply(Action::FinishAddingHost { name });
    assert_eq!(running.state().adding_connection_to, None);
    running.apply(Action::AddConnectionTo(studio.clone()));
    running.apply(Action::AddHost);
    assert_eq!(running.state().adding_connection_to, None);
    assert_eq!(running.state().host_page, Some(studio));
}

#[test]
fn the_page_closes_when_its_host_is_gone() {
    let mut running = with_one();
    let studio = host(&running);
    running.apply(Action::ShowHostPage(studio.clone()));
    running.apply(Action::LeaveHostPage);
    assert_eq!(running.state().host_page, None);
    running.apply(Action::ShowHostPage(studio.clone()));
    running.apply(Action::ShowSettingsPage(SettingsPage::Hosts));
    assert_eq!(running.state().host_page, None);

    running.apply(Action::ShowHostPage(studio.clone()));
    running.apply(Action::AddConnectionTo(studio));
    let only = id(&running, RELAY);
    remove(&mut running, &only);
    assert!(running.names().is_empty());
    assert_eq!(running.state().host_page, None);
    assert_eq!(running.state().adding_connection_to, None);
}
