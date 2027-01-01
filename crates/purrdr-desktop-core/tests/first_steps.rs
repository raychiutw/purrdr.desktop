use crate::support;

use purrdr_desktop_core::{Action, FirstStep, HostId, HostStatus, StartHere, ToolStanding, Typed};
use purrdr_desktop_testing::{Computer, FakeChat, FakeOtherChat, FakeSource, FakeTool, Herdr};
use support::Running;

const TOOLS: [(&str, &str); 2] = [("nestor", "Nestor"), ("quill", "Quill")];

fn beside_herdr(herdr: Herdr, tool: FakeTool) -> Running {
    let computer = Computer::new();
    let upkeep = computer.host.upkeep();
    upkeep.tells_what_can_be_created();
    upkeep.has_tools([FakeTool::HERDR, tool]);
    computer.host.herdr(herdr);
    let mut running = Running::with_the_host_of(computer);
    running.finish_retries();
    running
}

fn id(running: &Running) -> HostId {
    running.state().hosts[0].id.clone()
}

fn here(running: &Running) -> StartHere<'_> {
    running.state().start_here().expect("列表是空的")
}

fn step(running: &Running) -> (&'static str, Vec<&str>) {
    let (step, tools) = match here(running).step {
        FirstStep::Start => ("start", Vec::new()),
        FirstStep::SetUp(tools) => ("set up", tools),
        FirstStep::Choose(tools) => ("choose", tools),
    };
    let names = tools.into_iter().map(|known| known.tool.id.as_str());
    (step, names.collect())
}

#[test]
fn an_empty_list_starts_with_the_first_thing_that_is_missing() {
    for (id, name) in TOOLS {
        let tool = FakeTool::new(id, name);
        for (herdr, state, expected) in [
            (Herdr::Running, "available", ("start", vec![])),
            (Herdr::Running, "not_paired", ("start", vec![])),
            (Herdr::NotInstalled, "not_paired", ("set up", vec![id])),
            (
                Herdr::NotRunning,
                "reconnect_required",
                ("set up", vec!["herdr", id]),
            ),
            (
                Herdr::NotInstalled,
                "not_installed",
                ("choose", vec!["herdr", id]),
            ),
            (Herdr::NotInstalled, "unknown", ("start", vec![])),
        ] {
            let running = beside_herdr(herdr, tool.state(state));
            assert_eq!(step(&running), expected, "{herdr:?} {state}");
        }
    }
}

#[test]
fn a_host_without_herdr_is_fine_while_another_tool_works() {
    for (id, name) in TOOLS {
        let mut running = beside_herdr(Herdr::NotInstalled, FakeTool::new(id, name));
        let host = running.computer.host.clone();
        host.has_sources([FakeSource::new(id, name)]);
        running.finish_retries();
        assert_eq!(running.status(), HostStatus::Connected);
        assert_eq!(step(&running), ("start", vec![]));
        host.shows_elsewhere([FakeOtherChat::new(id, "a1", "Ledger totals")]);
        running.settle();
        assert_eq!(running.state().start_here(), None);
    }
}

#[test]
fn what_is_missing_is_looked_at_again_until_something_works() {
    for (tool, name) in TOOLS {
        let known = FakeTool::new(tool, name);
        let mut running = beside_herdr(Herdr::NotInstalled, known.state("not_installed"));
        assert_eq!(step(&running).0, "choose");
        let upkeep = running.computer.host.clone();
        upkeep
            .upkeep()
            .has_tools([FakeTool::HERDR, known.state("not_paired")]);
        running.wait(5);
        assert_eq!(step(&running), ("set up", vec![tool]));
        upkeep.upkeep().has_tools([FakeTool::HERDR, known]);
        running.wait(5);
        assert_eq!(step(&running), ("start", vec![]));
        let asked = upkeep.upkeep().times_asked("ade.status");
        running.wait(60);
        assert_eq!(upkeep.upkeep().times_asked("ade.status"), asked);
        let tools = running.state().tools_here(&id(&running)).expect("讀到了");
        let standing = tools.all().iter().map(|known| known.tool.standing);
        let standing: Vec<_> = standing.collect();
        assert_eq!(standing, [ToolStanding::NotInstalled, ToolStanding::Ready]);
    }
}

#[test]
fn a_host_that_cannot_say_what_it_has_is_as_it_was() {
    let mut running = Running::with_a_host();
    assert_eq!(step(&running), ("start", vec![]));
    assert_eq!(running.state().tools_here(&id(&running)), None);
    assert_eq!(running.computer.host.upkeep().times_asked("ade.status"), 0);
    running.computer.host.herdr(Herdr::NotInstalled);
    running.finish_retries();
    assert_eq!(running.state().start_here(), None);
    running.computer.host.herdr(Herdr::Running);
    running.computer.host.shows([FakeChat::new("t1", "Notes")]);
    running.finish_retries();
    assert_eq!(running.state().start_here(), None);
}

#[test]
fn a_host_that_was_just_added_says_what_comes_next() {
    for (tool, name) in TOOLS {
        let computer = Computer::new();
        let known = FakeTool::new(tool, name);
        computer.host.upkeep().tells_what_can_be_created();
        computer
            .host
            .upkeep()
            .has_tools([FakeTool::HERDR, known.state("not_paired")]);
        computer.host.herdr(Herdr::NotInstalled);
        let mut running = Running::on(computer);
        running.pair();
        running.computer.host.approve();
        running.settle();
        running.finish_retries();
        let next = |running: &Running| {
            let here = running.state().first_step(&id(running));
            matches!(here.expect("連上了").step, FirstStep::Start)
        };
        assert!(running.adding().is_some());
        assert!(!next(&running));
        let host = running.computer.host.clone();
        host.upkeep().has_tools([FakeTool::HERDR, known]);
        host.has_sources([FakeSource::new(tool, name)]);
        running.wait(5);
        assert!(next(&running));
        running.apply(Action::FinishAddingHost {
            name: "Studio Mac".into(),
        });
        assert_eq!(running.names(), ["Studio Mac"]);
        assert!(running.adding().is_none());
    }
}

#[test]
fn what_needs_me_is_told_while_there_are_chats_too() {
    for (id, name) in TOOLS {
        let tool = FakeTool::new(id, name);
        for (herdr, state, expected) in [
            (Herdr::Running, "available", None),
            (Herdr::NotRunning, "available", Some("start")),
            (Herdr::NotRunning, "reconnect_required", Some("set up")),
            (Herdr::NotRunning, "not_installed", None),
        ] {
            let mut running = beside_herdr(Herdr::Running, tool);
            let host = running.computer.host.clone();
            host.has_sources([FakeSource::new(id, name)]);
            host.shows([FakeChat::new("t1", "Notes")]);
            running.finish_retries();
            assert_eq!(running.state().start_here(), None);
            assert_eq!(running.state().what_needs_you(), None);
            host.upkeep()
                .has_tools([FakeTool::HERDR, tool.state(state)]);
            host.herdr(herdr);
            running.finish_retries();
            running.wait(15);
            let here = running.state().what_needs_you();
            let step = here.map(|here| match here.step {
                FirstStep::Start => "start",
                FirstStep::SetUp(_) => "set up",
                FirstStep::Choose(_) => "choose",
            });
            assert_eq!(step, expected, "{herdr:?} {state}");
        }
    }
}

#[test]
fn an_old_herdr_does_not_stop_a_host_from_being_added_any_way() {
    const STUDIO: &str = "me@studio.example";
    for (tool, name) in TOOLS {
        for by_ssh in [false, true] {
            let computer = Computer::new();
            let host = computer.host.clone();
            host.upkeep().tells_what_can_be_created();
            host.upkeep().herdr_is_too_old("0.1.0");
            host.upkeep()
                .has_tools([FakeTool::HERDR, FakeTool::new(tool, name)]);
            host.has_sources([FakeSource::new(tool, name)]);
            computer.ssh().leads_to(STUDIO, &host);
            let mut running = Running::on(computer);
            if by_ssh {
                running.apply(Action::AddHost);
                running.apply(Action::EnterSshDestination);
                running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
            } else {
                running.pair();
                host.approve();
            }
            running.settle();
            running.finish_retries();
            running.apply(Action::FinishAddingHost {
                name: "Studio Mac".into(),
            });
            assert_eq!(running.names(), ["Studio Mac"]);
            assert_eq!(step(&running), ("start", vec![]));
            running.apply(Action::NewChat);
            assert!(running.state().new_in_source().is_some());
        }
    }
}
