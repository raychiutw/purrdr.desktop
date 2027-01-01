use crate::support;

use purrdr_desktop_core::{Action, FirstStep, HostId};
use purrdr_desktop_testing::{Computer, FakeChat, FakeTool, Herdr};
use support::Running;

const TOOLS: [(&str, &str); 2] = [("orca", "Orca"), ("quill", "Quill Desk")];

fn with(tools: impl IntoIterator<Item = FakeTool>) -> Running {
    let computer = Computer::new();
    computer.host.upkeep().has_tools(tools);
    computer.host.upkeep().tells_what_can_be_created();
    let mut running = Running::with_the_host_of(computer);
    let host = host(&running);
    running.apply(Action::ShowHostPage(host));
    running
}

fn host(running: &Running) -> HostId {
    running.state().hosts[0].id.clone()
}

fn tools(running: &Running) -> Vec<String> {
    let tools = running
        .state()
        .host_upkeep
        .as_ref()
        .expect("主機頁")
        .tools
        .tools();
    let tools = tools.expect("工具").iter();
    tools.map(|tool| tool.name.clone()).collect()
}

#[test]
fn another_hosts_page_shows_its_own_tools_even_to_a_read_only_device() {
    let mut running = with([FakeTool::HERDR, FakeTool::new("orca", "Orca")]);
    let office = running.computer.another_host();
    office.terminal().is_read_only();
    office
        .upkeep()
        .has_tools([FakeTool::HERDR, FakeTool::new("quill", "Quill Desk")]);
    let office = running.add(&office, "Office PC");
    running.apply(Action::ShowHostPage(office));
    assert_eq!(tools(&running), ["herdr", "Quill Desk"]);
}

#[test]
fn only_the_host_without_a_working_tool_is_pointed_out() {
    let mut running = with([FakeTool::HERDR, FakeTool::new("orca", "Orca")]);
    running
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries")]);
    let office = running.computer.another_host();
    office.herdr(Herdr::NotInstalled);
    office.upkeep().has_tools([
        FakeTool::HERDR,
        FakeTool::new("orca", "Orca").state("not_paired"),
    ]);
    office.upkeep().tells_what_can_be_created();
    let office = running.add(&office, "Office PC");
    running.wait(5);
    let studio = host(&running);
    let state = running.state();
    assert_eq!(
        state.first_step(&studio).expect("主機").step,
        FirstStep::Start
    );
    assert!(matches!(
        state.first_step(&office).expect("主機").step,
        FirstStep::SetUp(_)
    ));
    running.apply(Action::ShowHost(Some(office.clone())));
    assert_eq!(
        running.state().start_here().expect("下一步").host.id,
        office
    );
}

#[test]
fn a_host_without_herdr_whose_other_tool_is_not_paired_has_no_working_tool() {
    for (id, name) in TOOLS {
        let computer = Computer::new();
        let host = computer.host.clone();
        host.herdr(Herdr::NotInstalled);
        host.upkeep().tells_what_can_be_created();
        host.upkeep()
            .has_tools([FakeTool::HERDR, FakeTool::new(id, name).state("not_paired")]);
        let mut running = Running::with_the_host_of(computer);
        running.finish_retries();
        assert!(running.state().hosts[0].no_tool_works());
    }
}

#[test]
fn a_host_that_only_uses_herdr_still_reports_herdr_when_it_stops() {
    for (id, name) in TOOLS {
        let computer = Computer::new();
        let host = computer.host.clone();
        host.herdr(Herdr::NotRunning);
        host.upkeep().tells_what_can_be_created();
        let other = FakeTool::new(id, name).state("not_installed");
        host.upkeep().has_tools([FakeTool::HERDR, other]);
        let mut running = Running::with_the_host_of(computer);
        running.finish_retries();
        assert!(!running.state().hosts[0].no_tool_works());
    }
}
