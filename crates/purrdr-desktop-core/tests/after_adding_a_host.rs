use crate::support;

use purrdr_desktop_core::{Action, AddingHost, FirstStep, HostId, Typed};
use purrdr_desktop_testing::{Certificate, Computer, FakeTool, Herdr};
use support::Running;

const NESTOR: FakeTool = FakeTool::new("nestor", "Nestor");
const NO_HERDR: FakeTool = FakeTool::HERDR.state("not_installed");

fn having(tools: impl IntoIterator<Item = FakeTool>) -> Computer {
    let computer = Computer::new();
    computer.host.herdr(Herdr::NotInstalled);
    computer.host.upkeep().tells_what_can_be_created();
    computer.host.upkeep().has_tools(tools);
    computer
}

fn by_link(computer: Computer) -> Running {
    let mut running = Running::on(computer);
    running.pair();
    running.computer.host.approve();
    running.settle();
    running.settle();
    running
}

fn added(running: &Running) -> HostId {
    match running.adding() {
        Some(AddingHost::Added(host)) => host.clone(),
        other => panic!("應該在完成頁:{other:?}"),
    }
}

fn step(running: &Running) -> (&'static str, Vec<String>) {
    let host = &running.state().hosts[0].id;
    let tools = running.state().tools_here(host).expect("工具");
    let named = |tools: Vec<&purrdr_desktop_core::ToolHere>| {
        let names = tools.into_iter().map(|here| here.tool.name.clone());
        names.collect()
    };
    match tools.first_step() {
        FirstStep::Start => ("start", Vec::new()),
        FirstStep::SetUp(tools) => ("set up", named(tools)),
        FirstStep::Choose(tools) => ("choose", named(tools)),
    }
}

#[test]
fn every_way_of_adding_a_host_ends_at_the_same_next_step() {
    let waiting = || having([NO_HERDR, NESTOR.state("not_paired")]);
    let expected = ("set up", vec!["Nestor".to_owned()]);

    let running = by_link(waiting());
    added(&running);
    assert_eq!(step(&running), expected, "連結");

    let computer = waiting();
    computer.ssh().leads_to("ada@studio", &computer.host);
    let mut running = Running::on(computer);
    running.apply(Action::AddHost);
    running.apply(Action::JoinOverSsh(Typed::new("ada@studio")));
    running.settle();
    added(&running);
    assert_eq!(step(&running), expected, "SSH");

    let computer = waiting();
    computer.here().runs(&computer.host);
    let mut running = Running::on(computer);
    running.apply(Action::AddHost);
    running.apply(Action::LookForThisComputer);
    running.apply(Action::JoinThisComputer);
    running.settle();
    added(&running);
    assert_eq!(step(&running), expected, "這台電腦");

    let computer = waiting();
    let address = "https://studio.example.com";
    computer.host.answers_at(address, Certificate::Trusted);
    let mut running = Running::on(computer);
    running.apply(Action::AddHost);
    running.apply(Action::EnterAddress);
    running.apply(Action::PairAt {
        address: Typed::new(address),
        code: Typed::new("K7QM-2XPA"),
    });
    running.computer.host.approve();
    running.wait(5);
    added(&running);
    assert_eq!(step(&running), expected, "位址");
}

#[test]
fn a_host_that_cannot_tell_its_tools_can_still_be_finished() {
    let silent = having([]);
    silent.host.refuses("ade.status", "internal_error");
    let old = having([]);
    old.host.upkeep().lacks(["ade_status"]);
    for (computer, why) in [(silent, "讀不到"), (old, "太舊")] {
        computer.host.herdr(Herdr::Running);
        let mut running = by_link(computer);
        added(&running);
        let name = "Studio Mac".to_owned();
        running.apply(Action::FinishAddingHost { name });
        assert!(running.adding().is_none(), "{why}");
        assert_eq!(running.names(), ["Studio Mac"], "{why}");
    }
}
