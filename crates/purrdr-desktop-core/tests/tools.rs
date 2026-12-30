mod support;

use purrdr_desktop_core::{
    Action, HerdrStanding, HostPart, LinkCommand, SourceId, ToolStanding, ToolsUpkeep, UpkeepAct,
    UpkeepTrouble,
};
use purrdr_desktop_testing::{Computer, FakeTool, Herdr};
use support::Running;

const STATUS: &str = "ade.status";
const TOOLS: [(&str, &str); 2] = [("nestor", "Nestor"), ("quill", "Quill")];
const STATES: [(&str, ToolStanding); 8] = [
    ("available", ToolStanding::Ready),
    ("not_running", ToolStanding::NotRunning),
    ("reconnect_required", ToolStanding::NeedsPairingAgain),
    ("unsupported_version", ToolStanding::TooOld),
    ("not_paired", ToolStanding::NotPaired),
    ("not_installed", ToolStanding::NotInstalled),
    ("unknown", ToolStanding::Unknown),
    ("hibernating", ToolStanding::Unknown),
];

fn act(running: &mut Running, act: UpkeepAct) {
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::OnHost(id, act));
}

fn on_its_page(tools: &[FakeTool]) -> Running {
    let mut running = Running::with_a_host();
    let upkeep = running.computer.host.upkeep();
    upkeep.has_tools(tools.iter().copied());
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    running
}

fn tools(running: &Running) -> &ToolsUpkeep {
    let upkeep = running.state().host_upkeep.as_ref();
    &upkeep.expect("主機頁開著").tools
}

fn standing(running: &Running, id: &str) -> ToolStanding {
    let tool = tools(running).tool(&SourceId::from(id.to_owned()));
    tool.expect("主機列出它").standing
}

fn times_asked(running: &Running) -> usize {
    running.computer.host.upkeep().times_asked(STATUS)
}

#[test]
fn the_tools_come_in_the_order_of_the_host() {
    let [nestor, quill] = TOOLS.map(|(id, name)| FakeTool::new(id, name));
    let running = on_its_page(&[quill.version("1.4.2"), FakeTool::HERDR, nestor]);
    let shown: Vec<_> = tools(&running)
        .tools()
        .expect("讀到了")
        .iter()
        .map(|tool| (tool.name.as_str(), tool.version.as_deref()))
        .collect();
    assert_eq!(
        shown,
        [
            ("Quill", Some("1.4.2")),
            ("herdr", Some("0.9.5")),
            ("Nestor", None)
        ]
    );
}

#[test]
fn every_state_is_told_apart_whatever_the_tool_is_called() {
    for (id, name) in TOOLS {
        for (state, expected) in STATES {
            let tool = FakeTool::new(id, name).state(state);
            let running = on_its_page(&[FakeTool::HERDR, tool]);
            assert_eq!(standing(&running, id), expected, "{id} {state}");
        }
    }
}

#[test]
fn a_host_where_nothing_is_set_up_is_told_apart_from_one_that_only_stopped() {
    for (id, name) in TOOLS {
        let tool = FakeTool::new(id, name);
        for (herdr, state, expected) in [
            (Herdr::NotInstalled, "not_installed", true),
            (Herdr::NotInstalled, "not_paired", true),
            (Herdr::NotInstalled, "not_running", false),
            (Herdr::NotInstalled, "unknown", false),
            (Herdr::NotRunning, "not_paired", false),
            (Herdr::Running, "not_paired", false),
        ] {
            let mut running = on_its_page(&[FakeTool::HERDR, tool.state(state)]);
            running.computer.host.herdr(herdr);
            running.finish_retries();
            act(&mut running, UpkeepAct::CheckAgain);
            assert_eq!(tools(&running).none_is_set_up(), expected, "{state}");
        }
    }
    let mut running = on_its_page(&[FakeTool::HERDR]);
    running.computer.host.herdr(Herdr::NotInstalled);
    running.finish_retries();
    act(&mut running, UpkeepAct::CheckAgain);
    assert!(!tools(&running).none_is_set_up());
}

#[test]
fn a_tool_that_changes_on_the_host_is_noticed_while_its_page_is_open() {
    for (id, name) in TOOLS {
        let tool = FakeTool::new(id, name);
        let mut running = on_its_page(&[FakeTool::HERDR, tool.state("not_paired")]);
        act(
            &mut running,
            UpkeepAct::Show(HostPart::Tool(SourceId::from(id.to_owned()))),
        );
        running.computer.host.upkeep().has_tools([tool]);
        running.wait(5);
        assert_eq!(standing(&running, id), ToolStanding::Ready);
        running
            .computer
            .host
            .upkeep()
            .has_tools([tool.state("not_running")]);
        running.wait(5);
        assert_eq!(standing(&running, id), ToolStanding::NotRunning);
        running.apply(Action::LeaveHostPage);
        let asked = times_asked(&running);
        running.wait(60);
        assert_eq!(times_asked(&running), asked);
    }
}

#[test]
fn the_list_of_tools_follows_the_host_too() {
    let nestor = FakeTool::new("nestor", "Nestor");
    let mut running = on_its_page(&[FakeTool::HERDR, nestor.state("not_installed")]);
    running
        .computer
        .host
        .upkeep()
        .has_tools([FakeTool::HERDR, nestor]);
    running.computer.host.upkeep().herdr_is_too_old("0.8.2");
    running.wait(15);
    assert_eq!(standing(&running, "nestor"), ToolStanding::Ready);
    let upkeep = running.state().host_upkeep.as_ref().expect("主機頁開著");
    let herdr = upkeep.herdr.now.known.as_ref().expect("讀到了");
    assert_eq!(herdr.standing, HerdrStanding::TooOld);
}

#[test]
fn what_was_known_stays_while_the_host_is_read_again_or_away() {
    let nestor = FakeTool::new("nestor", "Nestor").version("1.4.2");
    let mut running = on_its_page(&[nestor]);
    let studio = running.computer.host.clone();
    studio.upkeep().has_tools([nestor.state("not_running")]);
    studio.upkeep().holds(STATUS);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ReloadHost(id));
    assert!(tools(&running).is_checking);
    assert_eq!(standing(&running, "nestor"), ToolStanding::Ready);
    studio.upkeep().answers();
    running.settle();
    assert!(!tools(&running).is_checking);
    assert_eq!(standing(&running, "nestor"), ToolStanding::NotRunning);
    studio.goes_offline();
    running.finish_retries();
    assert_eq!(standing(&running, "nestor"), ToolStanding::NotRunning);
}

#[test]
fn a_host_that_is_too_old_to_tell_is_asked_once() {
    let running = Running::with_a_host();
    running.computer.host.upkeep().lacks(["ade_status"]);
    let mut running = running.reopen();
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    assert_eq!(tools(&running).tools(), None);
    assert_eq!(tools(&running).now.trouble, Some(UpkeepTrouble::HostTooOld));
    let asked = times_asked(&running);
    running.wait(60);
    assert_eq!(times_asked(&running), asked);
}

fn shows_pairing(running: &Running, id: &str) -> bool {
    let tools = tools(running);
    let tool = tools.tool(&SourceId::from(id.to_owned()));
    tools.shows_pairing(tool.expect("主機列出它"))
}

#[test]
fn the_steps_to_pair_come_by_themselves_only_when_they_are_needed() {
    for (id, name) in TOOLS {
        for (state, expected) in STATES {
            let running = on_its_page(&[FakeTool::new(id, name).state(state)]);
            let is_needed = expected == ToolStanding::NotPaired;
            assert_eq!(shows_pairing(&running, id), is_needed, "{state}");
        }
    }
}

#[test]
fn the_steps_to_pair_again_go_away_once_it_is_paired() {
    for (id, name) in TOOLS {
        let tool = FakeTool::new(id, name);
        let mut running = on_its_page(&[tool.state("reconnect_required")]);
        let source = SourceId::from(id.to_owned());
        act(
            &mut running,
            UpkeepAct::Show(HostPart::Tool(source.clone())),
        );
        act(&mut running, UpkeepAct::ShowPairing(source, true));
        running.wait(5);
        assert!(shows_pairing(&running, id));
        running.computer.host.upkeep().has_tools([tool]);
        running.wait(5);
        assert!(!shows_pairing(&running, id));
    }
}

#[test]
fn leaving_the_page_puts_the_steps_away() {
    let mut running = on_its_page(&[FakeTool::new("nestor", "Nestor")]);
    let nestor = SourceId::from("nestor".to_owned());
    act(
        &mut running,
        UpkeepAct::Show(HostPart::Tool(nestor.clone())),
    );
    act(&mut running, UpkeepAct::ShowPairing(nestor, true));
    assert!(shows_pairing(&running, "nestor"));
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    assert!(!shows_pairing(&running, "nestor"));
}

fn link_command((id, name): (&'static str, &'static str), os: Option<&'static str>) -> LinkCommand {
    let computer = Computer::new();
    if let Some(os) = os {
        computer.host.runs(os);
    }
    let tool = FakeTool::new(id, name).state("not_paired");
    computer.host.upkeep().has_tools([tool]);
    let mut running = Running::with_the_host_of(computer);
    let host = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(host));
    let shown = tools(&running).tool(&SourceId::from(id.to_owned()));
    shown.expect("主機列出它").pairing_commands().make_a_link
}

#[test]
fn only_the_command_for_the_system_of_the_host_is_given_when_it_is_known() {
    let plain = "nestor pair --mobile --address 127.0.0.1";
    let on_linux = "nestor-ide pair --mobile --address 127.0.0.1";
    for (os, command) in [("macos", plain), ("windows", plain), ("linux", on_linux)] {
        let expected = LinkCommand::ForThisHost(command.into());
        assert_eq!(link_command(TOOLS[0], Some(os)), expected, "{os}");
    }
    for os in [None, Some("plan9")] {
        let expected = LinkCommand::BySystem {
            on_mac_and_windows: plain.into(),
            on_linux: on_linux.into(),
        };
        assert_eq!(link_command(TOOLS[0], os), expected, "{os:?}");
    }
    let quill = "quill-ide pair --mobile --address 127.0.0.1";
    let expected = LinkCommand::ForThisHost(quill.into());
    assert_eq!(link_command(TOOLS[1], Some("linux")), expected);
}
