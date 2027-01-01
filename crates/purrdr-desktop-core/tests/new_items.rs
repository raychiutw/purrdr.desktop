use crate::support;

use purrdr_desktop_core::{Action, Barrier, Content, NewItem, NewItems, NothingNew};
use purrdr_desktop_testing::{Computer, FakeChat, FakeOtherChat, FakeSource, FakeTool, Herdr};
use support::Running;
use support::creating::{SOURCES, Source, beside_herdr, form, id, is_filling, with};

fn offered(new: &NewItems) -> Vec<(&str, &[NewItem])> {
    let groups = new.groups.iter();
    let groups = groups.map(|group| (group.tool.as_str(), group.items.as_slice()));
    groups.collect()
}

#[test]
fn every_tool_lists_what_it_can_make() {
    for source in SOURCES {
        let running = beside_herdr(source);
        let new = running.state().new_items();
        let elsewhere = [
            NewItem::InProject(id(source)),
            NewItem::Bot(id(source)),
            NewItem::BotGroup(id(source)),
        ];
        let expected: [(&str, &[NewItem]); 2] =
            [("herdr", &[NewItem::Chat]), (source.1, &elsewhere)];
        assert_eq!(offered(new), expected);
        assert_eq!(new.first, NewItem::Chat);
        assert_eq!(new.instead, None);
        assert!(!new.opens_at_once());
    }
}

#[test]
fn what_cannot_be_made_is_not_listed_and_a_single_kind_opens_at_once() {
    for source in SOURCES {
        let tool = FakeTool::new(source.0, source.1);
        let tool = tool.creates(&["project", "space_station"]);
        let tool = tool.cannot_create(&[("bot", "turned_off"), ("bot_group", "outdated")]);
        let mut running = with([FakeTool::HERDR, tool], Herdr::NotInstalled, source);
        let in_project = NewItem::InProject(id(source));
        let new = running.state().new_items();
        assert_eq!(
            offered(new),
            [(source.1, std::slice::from_ref(&in_project))]
        );
        assert!(new.opens_at_once());
        running.apply(Action::NewChat);
        assert_eq!(form(&running).item, in_project);
    }
}

#[test]
fn a_chat_another_tool_offers_is_listed_under_that_tool() {
    for source in SOURCES {
        let tool = FakeTool::new(source.0, source.1).creates(&["chat", "project"]);
        let running = with([FakeTool::HERDR, tool], Herdr::Running, source);
        let elsewhere = [
            NewItem::PlainChat(id(source)),
            NewItem::InProject(id(source)),
        ];
        let expected: [(&str, &[NewItem]); 2] =
            [("herdr", &[NewItem::Chat]), (source.1, &elsewhere)];
        assert_eq!(offered(running.state().new_items()), expected);
    }
}

#[test]
fn the_first_kind_is_the_one_of_the_host_being_shown() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        let office = running.computer.another_host();
        office.upkeep().tells_what_can_be_created();
        let tool = FakeTool::new(source.0, source.1);
        office.upkeep().has_tools([tool]);
        office.herdr(Herdr::NotInstalled);
        office.has_sources([FakeSource::new(source.0, source.1)]);
        let office = running.add(&office, "Office PC");
        running.finish_retries();
        assert_eq!(running.state().new_items().first, NewItem::Chat);
        running.apply(Action::ShowHost(Some(office)));
        let in_project = NewItem::InProject(id(source));
        assert_eq!(running.state().new_items().first, in_project);
        running.apply(Action::NewChat);
        assert_eq!(form(&running).host_name(), "Office PC");
    }
}

#[test]
fn a_host_where_nothing_can_be_added_says_why() {
    for source in SOURCES {
        let tool = FakeTool::new(source.0, source.1);
        let refused = tool
            .creates(&[])
            .cannot_create(&[("project", "turned_off"), ("bot", "turned_off")]);
        let old = tool.creates(&[]).cannot_create(&[("project", "not_ready")]);
        for (tool, expected) in [
            (tool.state("not_paired").creates(&[]), "no tool"),
            (refused, "turned off"),
            (old, "not offered"),
        ] {
            let running = with([tool], Herdr::NotInstalled, source);
            let new = running.state().new_items();
            assert!(new.groups.is_empty());
            let told = match new.instead.as_ref().expect("說明原因") {
                NothingNew::NoTool { name, .. } if name == "Studio Mac" => "no tool",
                NothingNew::TurnedOff { tool } if tool == source.1 => "turned off",
                NothingNew::NotOffered { host } if host == "Studio Mac" => "not offered",
                other => panic!("{other:?}"),
            };
            assert_eq!(told, expected);
        }
    }
}

#[test]
fn a_host_too_old_to_add_there_shows_what_an_update_brings() {
    for source in SOURCES {
        let mut running = Running::with_a_host();
        let host = running.computer.host.clone();
        host.herdr(Herdr::NotInstalled);
        host.has_sources([FakeSource::new(source.0, source.1)]);
        host.shows_elsewhere([FakeOtherChat::new(source.0, "a1", "Ledger totals")]);
        running.finish_retries();
        let new = running.state().new_items();
        assert_eq!(new.groups[0].items.len(), 3);
        assert!(
            matches!(&new.instead, Some(NothingNew::UpdateHost { tool, .. }) if tool == source.1)
        );
    }
}

#[test]
fn a_read_only_device_adds_nothing() {
    for source in SOURCES {
        let running = beside_herdr(source);
        running.computer.host.terminal().is_read_only();
        let mut running = running.reopen();
        running.finish_retries();
        let new = running.state().new_items();
        assert!(new.groups.is_empty());
        assert!(matches!(new.instead, Some(NothingNew::ReadOnly { .. })));
    }
}

#[test]
fn a_host_with_only_herdr_starts_a_chat_as_before() {
    let mut running = Running::with_a_host();
    running.computer.host.shows([FakeChat::new("t1", "Notes")]);
    running.settle();
    assert_eq!(*running.state().new_items(), NewItems::default());
    assert!(running.state().new_items().opens_at_once());
    running.apply(Action::NewChat);
    assert!(matches!(running.state().content(), Content::NewChat(_)));
    assert!(!is_filling(&running));
}

fn only_known_by_its_state(source: Source, herdr: Herdr, state: &'static str) -> Running {
    let computer = Computer::new();
    let tool = FakeTool::new(source.0, source.1).state(state).creates(&[]);
    computer.host.upkeep().tells_what_can_be_created();
    let herdr_there = FakeTool::HERDR.creates(match herdr {
        Herdr::Running => &["chat"],
        _ => &[],
    });
    computer.host.upkeep().has_tools([herdr_there, tool]);
    computer.host.herdr(herdr);
    let mut running = Running::with_the_host_of(computer);
    running.finish_retries();
    running
}

#[test]
fn a_tool_that_is_not_set_up_does_not_have_to_be_a_source() {
    for source in SOURCES {
        for state in ["not_paired", "not_installed"] {
            let running = only_known_by_its_state(source, Herdr::NotInstalled, state);
            let new = running.state().new_items();
            assert!(new.groups.is_empty());
            assert!(matches!(new.instead, Some(NothingNew::NoTool { .. })));
            assert!(!new.opens_at_once());
        }
    }
}

#[test]
fn a_host_that_only_uses_herdr_is_as_before_when_herdr_stops() {
    for source in SOURCES {
        let running = only_known_by_its_state(source, Herdr::NotRunning, "not_installed");
        assert_eq!(*running.state().new_items(), NewItems::default());
    }
}

#[test]
fn a_new_chat_opens_on_the_host_it_was_offered_for() {
    let source = SOURCES[0];
    let mut running = only_known_by_its_state(source, Herdr::NotInstalled, "not_paired");
    let office = running.computer.another_host();
    office.upkeep().tells_what_can_be_created();
    office
        .upkeep()
        .has_tools([FakeTool::new(source.0, source.1)]);
    office.herdr(Herdr::NotInstalled);
    office.has_sources([FakeSource::new(source.0, source.1)]);
    running.add(&office, "Office PC");
    running.finish_retries();
    let offered = running.state().start_here().expect("還沒有聊天");
    let offered = offered.host.id.clone();
    running.apply(Action::NewOn(offered));
    assert_eq!(form(&running).item, NewItem::InProject(id(source)));
    assert_eq!(form(&running).host_name(), "Office PC");
}

#[test]
fn only_a_herdr_that_is_not_there_makes_way_for_another_tool() {
    for source in SOURCES {
        for (herdr, state, expected) in [
            (Herdr::NotRunning, "not_running", Barrier::Herdr),
            (Herdr::NotInstalled, "not_installed", Barrier::NoTool),
        ] {
            let computer = Computer::new();
            let upkeep = computer.host.upkeep();
            upkeep.tells_what_can_be_created();
            let other = FakeTool::new(source.0, source.1);
            let other = other.state(match expected {
                Barrier::NoTool => "not_installed",
                _ => "not_paired",
            });
            let tools = [FakeTool::HERDR.state(state), other];
            upkeep.has_tools(tools.map(|tool| tool.creates(&[])));
            computer.host.herdr(herdr);
            let mut running = Running::with_the_host_of(computer);
            running.finish_retries();
            running.apply(Action::NewChat);
            let Content::NewChat(new) = running.state().content() else {
                panic!("新增聊天");
            };
            assert_eq!(new.barrier, Some(expected));
        }
    }
}
