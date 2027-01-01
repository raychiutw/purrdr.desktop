use crate::support;

use purrdr_desktop_core::{
    Action, AddingProject, BotId, ChatOpening, FolderAct, FolderName, HostId, ItemBarrier,
    NewFolderAct, NewFolderTrouble, NewItem, NewItemAct, NewItemStage, NotCreated, PermissionMode,
    ProjectId, ProjectWorkspaceId, Setting, ToolStanding, Typed, Viewer, WorkPlace,
};
use purrdr_desktop_testing::{
    FakeOtherChat, FakeProject, FakeSource, FakeTool, Herdr, refused, source_choices,
};
use serde_json::json;
use support::Running;
use support::creating::{
    CREATE, SOURCES, Source, act, asked, beside_herdr, form, id, is_filling, name, opening, stage,
    start, with, write,
};
use support::writing::opened;

const FIRST: &str = "先看現在怎麼存的";

fn in_project(source: Source) -> Running {
    opening(source, NewItem::InProject)
}

fn choose_project(running: &mut Running, id: &str) {
    let project = ProjectId::from(id.to_owned());
    act(running, NewItemAct::ChooseProject(Some(project)));
}

fn choose_model(running: &mut Running, name: &str) {
    let launch = form(running).launch.clone().expect("有選項");
    let Setting::Known { choices, .. } = launch.models else {
        panic!("模型讀得到");
    };
    let model = choices.into_iter().find(|model| model.name == name);
    act(running, NewItemAct::ChooseModel(model));
}

fn efforts(running: &Running) -> Vec<String> {
    match form(running).launch.clone().expect("有選項").efforts {
        Setting::Known { choices, .. } => choices,
        _ => Vec::new(),
    }
}

fn modes(running: &Running) -> (Vec<PermissionMode>, Option<PermissionMode>) {
    match form(running).launch.clone().expect("有選項").modes {
        Setting::Known {
            choices, chosen, ..
        } => (choices, chosen),
        _ => (Vec::new(), None),
    }
}

fn draft(running: &Running) -> String {
    running.state().composer().draft.to_string()
}

#[test]
fn a_chat_in_a_project_opens_once_it_was_made() {
    for source in SOURCES {
        let mut running = in_project(source);
        let new = form(&running);
        assert_eq!(
            (new.host_name(), new.tool.as_str()),
            ("Studio Mac", source.1)
        );
        let projects: Vec<_> = new.projects.iter().map(|it| it.name.as_str()).collect();
        assert_eq!(projects, ["payments", "catalog"]);
        assert_eq!(new.place, Some(WorkPlace::New));
        assert_eq!(new.agent_name(), Some("Claude Code"));
        assert_eq!(new.opening, Some(ChatOpening::Chat));
        assert!(new.can_start());
        write(&mut running, &format!("  {FIRST}\n"));
        start(&mut running);
        assert!(!is_filling(&running));
        assert_eq!(running.opened(), Some("payments"));
        let asked = asked(&running);
        let [asked] = asked.as_slice() else {
            panic!("只送一次:{asked:?}");
        };
        assert_eq!(asked["source"], source.0);
        let project = &asked["project"];
        assert_eq!(project["project_id"], "p1");
        assert_eq!(project["agent"], "claude");
        assert_eq!(project["opening"], "chat");
        assert_eq!(project["first_message"], FIRST);
        assert!(project["workspace_id"].is_null());
        let named = project["new_workspace_name"].as_str().expect("新的工作區");
        assert!(named.starts_with("chat-"), "{named}");
        assert_eq!(draft(&running), "");
    }
}

#[test]
fn what_was_chosen_is_what_the_host_is_asked_for() {
    for source in SOURCES {
        let mut running = in_project(source);
        let kept = ProjectWorkspaceId::from("w1".to_owned());
        act(
            &mut running,
            NewItemAct::ChoosePlace(WorkPlace::Existing(kept)),
        );
        let place = form(&running).chosen_workspace().expect("現有的工作區");
        assert_eq!(
            (&*place.name, &*place.folder),
            ("main", "/home/ada/payments/main")
        );
        assert_eq!(efforts(&running), ["low", "high", "max"]);
        act(&mut running, NewItemAct::ChooseEffort(Some("max".into())));
        act(
            &mut running,
            NewItemAct::ChooseOpening(ChatOpening::Terminal),
        );
        assert_eq!(efforts(&running), ["low", "high"]);
        choose_model(&mut running, "Haiku");
        assert!(efforts(&running).is_empty());
        start(&mut running);
        let project = &asked(&running)[0]["project"];
        assert_eq!(project["workspace_id"], "w1");
        assert!(project["new_workspace_name"].is_null());
        assert_eq!(project["opening"], "terminal");
        assert_eq!(project["model"], "haiku");
        assert!(project["effort"].is_null());
        assert!(project["first_message"].is_null());
    }
}

#[test]
fn an_agent_only_opens_the_way_it_can() {
    for source in SOURCES {
        let mut running = in_project(source);
        let agy = form(&running).agents[2].kind.clone();
        act(&mut running, NewItemAct::ChooseAgent(agy));
        assert_eq!(form(&running).openings, [ChatOpening::Terminal]);
        assert_eq!(form(&running).opening, Some(ChatOpening::Terminal));
        act(&mut running, NewItemAct::ChooseOpening(ChatOpening::Chat));
        assert_eq!(form(&running).opening, Some(ChatOpening::Terminal));
    }
}

#[test]
fn a_project_that_takes_no_new_worktree_uses_one_it_has() {
    let source = SOURCES[0];
    let mut running = beside_herdr(source);
    running.computer.host.has_projects([
        FakeProject::new("p1", "wiki", "/home/ada/wiki")
            .workspace("w1", "wiki")
            .only_as_it_is(),
        FakeProject::new("p2", "empty", "/home/ada/empty").only_as_it_is(),
    ]);
    running.apply(Action::New(NewItem::InProject(id(source))));
    let kept = ProjectWorkspaceId::from("w1".to_owned());
    assert_eq!(form(&running).place, Some(WorkPlace::Existing(kept)));
    act(&mut running, NewItemAct::ChoosePlace(WorkPlace::New));
    assert!(form(&running).chosen_workspace().is_some());
    choose_project(&mut running, "p2");
    assert_eq!(form(&running).place, None);
    assert!(!form(&running).can_start());
}

#[test]
fn a_worktree_that_is_ready_is_not_made_again() {
    for source in SOURCES {
        let mut running = in_project(source);
        running.computer.host.answers_new_with(json!({
            "outcome": "workspace_only", "workspace_id": "w9", "reason": "agent_not_installed",
        }));
        write(&mut running, FIRST);
        start(&mut running);
        let made = asked(&running)[0]["project"]["new_workspace_name"].clone();
        match stage(&running) {
            NewItemStage::AgentNotStarted { workspace, why } => {
                assert_eq!(workspace.as_deref(), made.as_str());
                assert_eq!(*why, NotCreated::AgentNotInstalled);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(&*form(&running).message, FIRST);
        start(&mut running);
        let asked = asked(&running);
        assert_eq!(asked.len(), 2);
        assert_eq!(asked[1]["project"]["workspace_id"], "w9");
        assert!(asked[1]["project"]["new_workspace_name"].is_null());
        assert_eq!(running.opened(), Some("payments"));
    }
}

#[test]
fn a_first_message_that_did_not_arrive_waits_in_the_box() {
    for source in SOURCES {
        for (told, may_have_arrived) in [("not_delivered", false), ("unknown", true)] {
            let mut running = in_project(source);
            let host = running.computer.host.clone();
            let conversation = format!("{}:late", source.0);
            host.answers_new_with(json!({
                "outcome": "created", "conversation": conversation, "workspace_id": "w9",
                "first_message": told,
            }));
            write(&mut running, FIRST);
            start(&mut running);
            assert_eq!(*stage(&running), NewItemStage::Creating);
            let late = purrdr_desktop_testing::FakeOtherChat::new(source.0, "late", "payments");
            host.shows_elsewhere([late.can(&["read", "send"])]);
            running.settle();
            assert_eq!(
                *stage(&running),
                NewItemStage::MessageLeft { may_have_arrived }
            );
            act(&mut running, NewItemAct::OpenChat);
            assert_eq!(running.opened(), Some("payments"));
            assert_eq!(draft(&running), FIRST);
            assert!(host.agent().prompts().is_empty());
        }
    }
}

#[test]
fn an_outcome_nobody_knows_is_never_tried_again_by_itself() {
    for source in SOURCES {
        for item in [NewItem::InProject, NewItem::Bot, NewItem::BotGroup] {
            let mut running = opening(source, item);
            let answer = json!({"outcome": "unconfirmed"});
            running.computer.host.answers_new_with(answer);
            name(&mut running, "Night shift");
            act(
                &mut running,
                NewItemAct::ChooseMember(BotId::from("b1".to_owned()), true),
            );
            start(&mut running);
            assert_eq!(*stage(&running), NewItemStage::Unsure);
            running.finish_retries();
            running.wait(120);
            start(&mut running);
            assert_eq!(asked(&running).len(), 1);
            act(&mut running, NewItemAct::LookAtList);
            assert_eq!(*stage(&running), NewItemStage::Filling);
            assert!(form(&running).can_start());
        }
    }
}

#[test]
fn a_line_lost_while_creating_leaves_it_open_whether_it_was_made() {
    let mut running = in_project(SOURCES[0]);
    running.computer.host.is_cut_off_answering(CREATE);
    start(&mut running);
    running.finish_retries();
    assert_eq!(*stage(&running), NewItemStage::Unsure);
    assert_eq!(asked(&running).len(), 1);
}

#[test]
fn what_was_made_but_is_not_listed_yet_is_told_apart() {
    for source in SOURCES {
        let mut running = in_project(source);
        running.computer.host.does_not_list_what_is_new();
        start(&mut running);
        assert_eq!(*stage(&running), NewItemStage::Creating);
        running.wait(31);
        assert_eq!(*stage(&running), NewItemStage::NotListed);
        act(&mut running, NewItemAct::LookAtList);
        assert!(!is_filling(&running));
    }
}

#[test]
fn nothing_is_sent_where_nothing_can_be_added() {
    for source in SOURCES {
        let tool = FakeTool::new(source.0, source.1);
        let refused = tool.creates(&["project"]);
        for (tool, item, expected) in [
            (
                tool.state("not_running").creates(&[]),
                NewItem::InProject as fn(_) -> _,
                ItemBarrier::Tool(ToolStanding::NotRunning),
            ),
            (
                tool.state("reconnect_required").creates(&[]),
                NewItem::InProject,
                ItemBarrier::Tool(ToolStanding::NeedsPairingAgain),
            ),
            (
                refused.cannot_create(&[("bot", "turned_off")]),
                NewItem::Bot,
                ItemBarrier::TurnedOff,
            ),
            (
                refused.cannot_create(&[("bot", "outdated")]),
                NewItem::Bot,
                ItemBarrier::Tool(ToolStanding::TooOld),
            ),
            (refused, NewItem::BotGroup, ItemBarrier::NotOffered),
        ] {
            let mut running = with([FakeTool::HERDR, tool], Herdr::Running, source);
            running.apply(Action::New(item(id(source))));
            assert_eq!(form(&running).barrier, Some(expected));
            assert!(!form(&running).can_start());
            name(&mut running, "Reviewer");
            start(&mut running);
            assert!(asked(&running).is_empty());
        }
    }
}

#[test]
fn a_read_only_device_and_an_old_host_send_nothing() {
    let source = SOURCES[0];
    let running = beside_herdr(source);
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    running.finish_retries();
    running.apply(Action::New(NewItem::InProject(id(source))));
    assert_eq!(form(&running).barrier, Some(ItemBarrier::ReadOnly));
    start(&mut running);
    assert!(asked(&running).is_empty());

    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.has_sources([purrdr_desktop_testing::FakeSource::new(source.0, source.1)]);
    running.settle();
    running.apply(Action::New(NewItem::InProject(id(source))));
    assert_eq!(form(&running).barrier, Some(ItemBarrier::HostTooOld));
    assert_eq!(form(&running).tool, source.1);
    start(&mut running);
    assert!(asked(&running).is_empty());
}

#[test]
fn a_tool_that_comes_back_can_be_used_right_away() {
    for source in SOURCES {
        let tool = FakeTool::new(source.0, source.1);
        let stopped = tool.state("not_running").creates(&[]);
        let mut running = with([FakeTool::HERDR, stopped], Herdr::Running, source);
        running.apply(Action::New(NewItem::InProject(id(source))));
        write(&mut running, FIRST);
        running
            .computer
            .host
            .upkeep()
            .has_tools([FakeTool::HERDR, tool]);
        act(&mut running, NewItemAct::LookAgain);
        assert_eq!(form(&running).barrier, None);
        assert_eq!(&*form(&running).message, FIRST);
        assert!(form(&running).can_start());
    }
}

#[test]
fn a_refusal_says_why_and_keeps_what_was_filled_in() {
    for source in SOURCES {
        for (reason, expected) in [
            ("name_taken", NotCreated::NameTaken),
            ("invalid_name", NotCreated::InvalidName),
            ("turned_off", NotCreated::TurnedOff),
            ("agent_not_installed", NotCreated::AgentNotInstalled),
            ("option_unavailable", NotCreated::ChoiceNotOffered),
            ("project_not_found", NotCreated::ProjectGone),
            ("something_new", NotCreated::Refused),
        ] {
            let mut running = opening(source, NewItem::Bot);
            running.computer.host.answers_new_with(refused(reason));
            name(&mut running, "Reviewer");
            start(&mut running);
            assert_eq!(
                *stage(&running),
                NewItemStage::NotCreated(expected),
                "{reason}"
            );
            assert_eq!(&*form(&running).name, "Reviewer");
            assert!(form(&running).can_start());
            start(&mut running);
            assert_eq!(running.opened(), Some("Reviewer"));
        }
    }
}

#[test]
fn a_bot_needs_a_name_and_starts_without_a_project() {
    for source in SOURCES {
        let mut running = opening(source, NewItem::Bot);
        let new = form(&running);
        assert_eq!(new.project, None);
        assert!(!new.can_start());
        let (choices, chosen) = modes(&running);
        assert_eq!(chosen, Some(PermissionMode::Manual));
        assert!(choices.contains(&PermissionMode::BypassPermissions));
        name(&mut running, "  ");
        assert!(!form(&running).can_start());
        name(&mut running, " Reviewer ");
        start(&mut running);
        let bot = &asked(&running)[0]["bot"];
        assert_eq!(bot["name"], "Reviewer");
        assert_eq!(bot["agent"], "claude");
        assert_eq!(bot["permission_mode"], "normal");
        for unsaid in ["project_id", "model", "effort"] {
            assert!(bot[unsaid].is_null(), "{unsaid}");
        }
        assert_eq!(running.opened(), Some("Reviewer"));
    }
}

#[test]
fn a_bot_takes_the_project_and_the_way_it_works() {
    for source in SOURCES {
        let mut running = opening(source, NewItem::Bot);
        name(&mut running, "Reviewer");
        choose_project(&mut running, "p2");
        act(
            &mut running,
            NewItemAct::ChooseMode(Some(PermissionMode::Auto)),
        );
        choose_model(&mut running, "Haiku");
        let (choices, chosen) = modes(&running);
        assert!(!choices.contains(&PermissionMode::Auto));
        assert_eq!(chosen, None);
        act(
            &mut running,
            NewItemAct::ChooseMode(Some(PermissionMode::AcceptEdits)),
        );
        start(&mut running);
        let bot = &asked(&running)[0]["bot"];
        assert_eq!(bot["project_id"], "p2");
        assert_eq!(bot["model"], "haiku");
        assert_eq!(bot["permission_mode"], "acceptEdits");
    }
}

#[test]
fn a_bot_whose_chat_did_not_open_says_so() {
    let mut running = opening(SOURCES[0], NewItem::Bot);
    let made = json!({"outcome": "created", "chat_not_opened": true});
    running.computer.host.answers_new_with(made);
    name(&mut running, "Reviewer");
    start(&mut running);
    assert_eq!(*stage(&running), NewItemStage::BotNotOpened);
    act(&mut running, NewItemAct::LookAtList);
    assert!(!is_filling(&running));
}

#[test]
fn a_group_takes_one_to_thirty_two_bots() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        let ids: Vec<&'static str> = (0..33).map(|n| &*format!("b{n}").leak()).collect();
        let bots = ids.iter().map(|id| (*id, *id));
        running.computer.host.has_bots(bots);
        running.apply(Action::New(NewItem::BotGroup(id(source))));
        name(&mut running, "Release crew");
        assert!(!form(&running).can_start());
        assert_eq!(form(&running).bots[0].agent.as_deref(), Some("Claude Code"));
        for (is_chosen, members) in [(true, 1), (false, 0)] {
            let member = BotId::from("b0".to_owned());
            act(&mut running, NewItemAct::ChooseMember(member, is_chosen));
            assert_eq!(form(&running).members(), members);
            assert_eq!(form(&running).can_start(), is_chosen);
        }
        for member in &ids {
            let member = BotId::from((*member).to_owned());
            act(&mut running, NewItemAct::ChooseMember(member, true));
        }
        assert_eq!(form(&running).members(), 32);
        assert!(!form(&running).may_have_more_members());
        assert!(!form(&running).bots[32].is_chosen);
        act(
            &mut running,
            NewItemAct::ChooseMember(BotId::from("b0".to_owned()), false),
        );
        start(&mut running);
        let group = &asked(&running)[0]["bot_group"];
        assert_eq!(group["name"], "Release crew");
        assert_eq!(group["bot_ids"].as_array().map(Vec::len), Some(31));
        assert_eq!(running.opened(), Some("Release crew"));
        let chat = opened(&running);
        running.apply(Action::Write(chat.clone(), Typed::new("Ready?")));
        running.apply(Action::Send(chat));
        assert_eq!(running.computer.host.agent().prompts(), ["Ready?"]);
    }
}

#[test]
fn a_bot_in_a_project_is_told_apart_from_one_without() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        running.computer.host.lists_bots(json!([
            {"id": "b1", "name": "Reviewer", "agent": "claude", "project": "payments"},
            {"id": "b2", "name": "Reviewer", "agent": "claude"},
            {"id": "b3", "name": "Reviewer", "project": "docs"},
        ]));
        running.apply(Action::New(NewItem::BotGroup(id(source))));
        let bots = form(&running).bots.iter();
        let bots: Vec<_> = bots
            .map(|bot| (bot.project.as_deref(), bot.agent.as_deref()))
            .collect();
        let agent = Some("Claude Code");
        let expected = [
            (Some("payments"), agent),
            (None, agent),
            (Some("docs"), None),
        ];
        assert_eq!(bots, expected);
    }
}

#[test]
fn a_group_needs_a_bot_first() {
    let source = SOURCES[0];
    let mut running = beside_herdr(source);
    running.computer.host.has_bots([]);
    running.apply(Action::New(NewItem::BotGroup(id(source))));
    assert_eq!(form(&running).barrier, Some(ItemBarrier::NoBots));
    act(&mut running, NewItemAct::AddABot);
    assert_eq!(form(&running).item, NewItem::Bot(id(source)));
}

fn adding(source: Source) -> Running {
    let mut running = beside_herdr(source);
    let host = &running.computer.host;
    host.has_folders("/home/ada", ["billing", "payments"]);
    running.apply(Action::New(NewItem::InProject(id(source))));
    act(&mut running, NewItemAct::AddProject);
    running
}

fn listed(running: &Running) -> Vec<&str> {
    let folders = form(running).folders.as_ref().expect("正在選資料夾");
    let folders = folders.folders.iter();
    let named = folders.map(|folder| match &folder.name {
        FolderName::Named(name) => name.as_str(),
        FolderName::Home => "~",
    });
    named.collect()
}

fn on_folders(running: &mut Running, folder: FolderAct) {
    act(running, NewItemAct::OnFolders(folder));
}

fn on_new_folder(running: &mut Running, folder: NewFolderAct) {
    act(running, NewItemAct::OnNewFolder(folder));
}

#[test]
fn a_folder_that_was_added_is_the_chosen_project() {
    for source in SOURCES {
        let mut running = adding(source);
        assert_eq!(listed(&running), ["billing", "payments"]);
        on_folders(&mut running, FolderAct::Select("/home/ada/billing".into()));
        on_folders(&mut running, FolderAct::Use);
        let new = form(&running);
        assert!(new.folders.is_none());
        assert_eq!(new.chosen_project().map(|it| &*it.name), Some("billing"));
        assert_eq!(new.place, Some(WorkPlace::New));
        let asked = running.computer.host.asked_to("agent_source.add_project");
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0]["path"], "/home/ada/billing");
        assert_eq!(asked[0]["source"], source.0);
        assert!(form(&running).can_start());
    }
}

#[test]
fn only_folders_the_host_allows_can_be_added() {
    let source = SOURCES[0];
    let mut running = beside_herdr(source);
    let host = running.computer.host.clone();
    host.managed_files().allows_nothing();
    host.managed_files().allows("/srv/code");
    host.has_folders("/srv/code", ["catalog"]);
    host.has_folders("/srv", ["code", "private"]);
    running.apply(Action::New(NewItem::InProject(id(source))));
    act(&mut running, NewItemAct::AddProject);
    assert_eq!(listed(&running), ["catalog"]);
    let folders = form(&running).folders.as_ref().expect("正在選資料夾");
    assert_eq!(folders.trail.len(), 1);
    assert_eq!(folders.above, None);
    on_folders(&mut running, FolderAct::Open("/srv".into()));
    assert_eq!(listed(&running), ["catalog"]);

    let mut running = beside_herdr(source);
    running.computer.host.managed_files().allows_nothing();
    running.apply(Action::New(NewItem::InProject(id(source))));
    act(&mut running, NewItemAct::AddProject);
    on_folders(&mut running, FolderAct::Use);
    let asked = running.computer.host.asked_to("agent_source.add_project");
    assert!(asked.is_empty());
}

#[test]
fn a_folder_that_cannot_be_added_says_why_and_stays_open() {
    for source in SOURCES {
        let mut running = adding(source);
        let refusal = json!({
            "type": "agent_source.add_project.result", "outcome": "refused",
            "reason": "folder_not_allowed",
        });
        let host = running.computer.host.clone();
        host.refuses_to("agent_source.add_project", Some(refusal));
        on_folders(&mut running, FolderAct::Use);
        let why = AddingProject::NotAdded(NotCreated::FolderNotAllowed);
        assert_eq!(form(&running).adding, Some(why));
        assert!(form(&running).folders.is_some());
        host.refuses_to("agent_source.add_project", None);
        on_folders(&mut running, FolderAct::Use);
        assert!(form(&running).folders.is_none());
    }
}

#[test]
fn a_new_folder_is_made_where_i_look_and_is_selected() {
    for source in SOURCES {
        let mut running = adding(source);
        let host = running.computer.host.clone();
        on_new_folder(&mut running, NewFolderAct::Open);
        assert!(form(&running).new_folder.is_some());
        host.managed_files().has_folder("/home/ada/billing");
        on_new_folder(&mut running, NewFolderAct::Name(Typed::new("billing")));
        on_new_folder(&mut running, NewFolderAct::Create);
        let trouble = |running: &Running| {
            let folder = form(running).new_folder.as_ref();
            folder.expect("還在取名").trouble
        };
        assert_eq!(trouble(&running), Some(NewFolderTrouble::NameTaken));
        on_new_folder(&mut running, NewFolderAct::Name(Typed::new("a/b")));
        assert_eq!(trouble(&running), None);
        on_new_folder(&mut running, NewFolderAct::Create);
        assert_eq!(trouble(&running), Some(NewFolderTrouble::InvalidName));
        host.refuses("files.mkdir", "invalid_message");
        on_new_folder(&mut running, NewFolderAct::Name(Typed::new("a:b")));
        on_new_folder(&mut running, NewFolderAct::Create);
        assert_eq!(trouble(&running), Some(NewFolderTrouble::InvalidName));
        host.accepts("files.mkdir");
        host.has_folders("/home/ada", ["billing", "ledger", "payments"]);
        on_new_folder(&mut running, NewFolderAct::Name(Typed::new(" ledger ")));
        on_new_folder(&mut running, NewFolderAct::Create);
        assert!(form(&running).new_folder.is_none());
        assert!(host.managed_files().has("/home/ada/ledger"));
        let folders = form(&running).folders.as_ref().expect("回到選資料夾");
        assert_eq!(folders.selected.as_deref(), Some("/home/ada/ledger"));
        on_folders(&mut running, FolderAct::Use);
        let project = form(&running).chosen_project();
        assert_eq!(project.map(|it| &*it.name), Some("ledger"));
    }
}

#[test]
fn leaving_asks_before_anything_is_lost() {
    let source = SOURCES[0];
    let mut running = in_project(source);
    act(&mut running, NewItemAct::Leave);
    assert!(!is_filling(&running));
    running.apply(Action::New(NewItem::InProject(id(source))));
    write(&mut running, FIRST);
    act(&mut running, NewItemAct::Leave);
    assert!(form(&running).asks_before_leaving);
    act(&mut running, NewItemAct::Stay);
    assert_eq!(&*form(&running).message, FIRST);
    running.apply(Action::New(NewItem::Bot(id(source))));
    assert!(form(&running).asks_before_leaving);
    act(&mut running, NewItemAct::Abandon);
    assert_eq!(form(&running).item, NewItem::Bot(id(source)));
}

#[test]
fn choices_the_host_cannot_read_are_not_sent() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        let mut choices = source_choices();
        choices["models"] = serde_json::Value::Null;
        running.computer.host.offers_elsewhere(choices);
        running.apply(Action::New(NewItem::InProject(id(source))));
        let launch = form(&running).launch.clone().expect("有選項");
        assert!(matches!(launch.models, Setting::Unreadable { .. }));
        assert!(form(&running).can_start());
        start(&mut running);
        assert!(asked(&running)[0]["project"]["model"].is_null());
    }
}

#[test]
fn a_first_message_is_kept_while_the_chat_is_not_listed() {
    for source in SOURCES {
        for conversation in [json!(format!("{}:late", source.0)), json!(null)] {
            let mut running = in_project(source);
            let host = running.computer.host.clone();
            host.answers_new_with(json!({
                "outcome": "created", "conversation": conversation, "workspace_id": "w9",
                "first_message": "not_delivered",
            }));
            write(&mut running, FIRST);
            start(&mut running);
            running.wait(31);
            let kept = NewItemStage::MessageLeftUnlisted {
                may_have_arrived: false,
            };
            assert_eq!(*stage(&running), kept);
            assert_eq!(&*form(&running).message, FIRST);
            act(&mut running, NewItemAct::Leave);
            assert!(form(&running).asks_before_leaving);
            act(&mut running, NewItemAct::Stay);
            if conversation.is_null() {
                continue;
            }
            let late = FakeOtherChat::new(source.0, "late", "payments");
            host.shows_elsewhere([late.can(&["read", "send"])]);
            running.settle();
            act(&mut running, NewItemAct::OpenChat);
            assert_eq!(running.opened(), Some("payments"));
            assert_eq!(draft(&running), FIRST);
        }
    }
}

#[test]
fn an_agent_that_is_gone_is_named_and_another_is_never_started_for_it() {
    for source in SOURCES {
        let mut running = opening(source, NewItem::Bot);
        let host = running.computer.host.clone();
        host.answers_new_with(refused("agent_not_installed"));
        name(&mut running, "Reviewer");
        host.runs_elsewhere([("codex", &["chat", "terminal"] as &[_])], None);
        start(&mut running);
        let why = NewItemStage::NotCreated(NotCreated::AgentNotInstalled);
        assert_eq!(*stage(&running), why);
        let new = form(&running);
        assert_eq!(new.tried_agent.as_deref(), Some("Claude Code"));
        assert_eq!(new.agent, None);
        assert!(!new.can_start());
        let codex = new.agents[0].kind.clone();
        act(&mut running, NewItemAct::ChooseAgent(codex));
        assert!(form(&running).can_start());
    }
}

#[test]
fn a_new_folder_says_when_the_host_went_away() {
    let mut running = adding(SOURCES[0]);
    on_new_folder(&mut running, NewFolderAct::Open);
    on_new_folder(&mut running, NewFolderAct::Name(Typed::new("ledger")));
    running.computer.host.goes_offline();
    running.finish_retries();
    on_new_folder(&mut running, NewFolderAct::Create);
    let folder = form(&running).new_folder.as_ref().expect("還在取名");
    assert_eq!(folder.trouble, Some(NewFolderTrouble::Offline));
    assert_eq!(&*folder.name, "ledger");
}

#[test]
fn a_bot_says_when_projects_could_not_be_read() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        let refusal = json!({"type": "error", "code": "agent_source_unavailable"});
        let host = running.computer.host.clone();
        host.refuses_to("agent_source.projects", Some(refusal));
        running.apply(Action::New(NewItem::Bot(id(source))));
        assert!(form(&running).projects_unread);
        name(&mut running, "Reviewer");
        assert!(form(&running).can_start());
    }
}

#[test]
fn chosen_members_are_not_lost_without_asking() {
    let mut running = opening(SOURCES[0], NewItem::BotGroup);
    let bot = BotId::from("b1".to_owned());
    act(&mut running, NewItemAct::ChooseMember(bot, true));
    act(&mut running, NewItemAct::Leave);
    assert!(form(&running).asks_before_leaving);
}

#[test]
fn a_bot_for_a_group_is_made_on_the_host_of_the_group() {
    let source = SOURCES[0];
    let mut running = beside_herdr(source);
    let office = running.computer.another_host();
    office.upkeep().tells_what_can_be_created();
    office
        .upkeep()
        .has_tools([FakeTool::new(source.0, source.1)]);
    office.herdr(Herdr::NotInstalled);
    office.has_sources([FakeSource::new(source.0, source.1)]);
    let office = running.add(&office, "Office PC");
    running.finish_retries();
    running.apply(Action::New(NewItem::BotGroup(id(source))));
    assert_eq!(form(&running).host_name(), "Studio Mac");
    act(&mut running, NewItemAct::ChooseHost(office));
    assert_eq!(form(&running).barrier, Some(ItemBarrier::NoBots));
    act(&mut running, NewItemAct::AddABot);
    assert_eq!(form(&running).item, NewItem::Bot(id(source)));
    assert_eq!(form(&running).host_name(), "Office PC");
}

const OPTIONS: &str = "agent_source.create_options";

fn secret() -> String {
    ["用這把金鑰 AK", "IAZ7Q2M4K9X3W5B8NT"].concat()
}

fn with_an_office(source: Source) -> (Running, HostId) {
    let mut running = beside_herdr(source);
    let office = running.computer.another_host();
    office.upkeep().tells_what_can_be_created();
    let tool = FakeTool::new(source.0, source.1);
    office.upkeep().has_tools([tool]);
    office.herdr(Herdr::NotInstalled);
    office.has_sources([FakeSource::new(source.0, source.1)]);
    office.has_projects([FakeProject::new("p9", "billing", "/srv/billing")]);
    let office = running.add(&office, "Office PC");
    running.finish_retries();
    (running, office)
}

#[test]
fn a_secret_in_the_first_message_waits_until_it_is_sent_anyway() {
    for source in SOURCES {
        let mut running = in_project(source);
        write(&mut running, &secret());
        start(&mut running);
        assert!(running.state().found_secrets().is_some());
        assert!(asked(&running).is_empty());
        running.apply(Action::BackToEditing(Viewer::Main));
        assert_eq!(&*form(&running).message, secret());
        start(&mut running);
        running.apply(Action::SendAnyway(Viewer::Main));
        running.settle();
        assert!(running.state().found_secrets().is_none());
        assert_eq!(asked(&running)[0]["project"]["first_message"], *secret());
        assert_eq!(asked(&running).len(), 1);
    }
}

#[test]
fn a_secret_is_not_sent_once_the_form_was_left() {
    let mut running = in_project(SOURCES[0]);
    write(&mut running, &secret());
    start(&mut running);
    assert!(running.state().found_secrets().is_some());
    act(&mut running, NewItemAct::Abandon);
    assert!(running.state().found_secrets().is_none());
    running.apply(Action::SendAnyway(Viewer::Main));
    running.settle();
    assert!(asked(&running).is_empty());
}

#[test]
fn a_project_that_is_gone_is_never_replaced_by_another() {
    for source in SOURCES {
        for item in [NewItem::InProject as fn(_) -> _, NewItem::Bot] {
            let mut running = opening(source, item);
            name(&mut running, "Reviewer");
            choose_project(&mut running, "p2");
            let host = running.computer.host.clone();
            host.answers_new_with(refused("project_not_found"));
            host.has_projects([FakeProject::new("p1", "payments", "/home/ada/payments")]);
            start(&mut running);
            assert_eq!(
                *stage(&running),
                NewItemStage::NotCreated(NotCreated::ProjectGone)
            );
            assert_eq!(form(&running).project, None);
            assert!(!form(&running).can_start());
            act(&mut running, NewItemAct::LookAgain);
            running.settle();
            assert_eq!(form(&running).project, None);
            start(&mut running);
            assert_eq!(asked(&running).len(), 1);
            choose_project(&mut running, "p1");
            assert!(form(&running).can_start());
        }
    }
}

#[test]
fn a_bot_can_go_without_the_project_that_is_gone() {
    let mut running = opening(SOURCES[0], NewItem::Bot);
    name(&mut running, "Reviewer");
    choose_project(&mut running, "p2");
    running.computer.host.has_projects([]);
    act(&mut running, NewItemAct::LookAgain);
    running.settle();
    assert!(!form(&running).can_start());
    act(&mut running, NewItemAct::ChooseProject(None));
    assert!(form(&running).can_start());
}

#[test]
fn a_worktree_that_is_gone_is_never_replaced_by_another() {
    for source in SOURCES {
        let mut running = in_project(source);
        let kept = ProjectWorkspaceId::from("w1".to_owned());
        let place = NewItemAct::ChoosePlace(WorkPlace::Existing(kept));
        act(&mut running, place);
        let host = running.computer.host.clone();
        host.answers_new_with(refused("workspace_not_found"));
        host.has_projects([FakeProject::new("p1", "payments", "/home/ada/payments")]);
        start(&mut running);
        let new = form(&running);
        assert_eq!(new.chosen_project().map(|it| &*it.name), Some("payments"));
        assert_eq!(new.place, None);
        assert!(!new.can_start());
        choose_project(&mut running, "p1");
        assert_eq!(form(&running).place, None);
        start(&mut running);
        assert_eq!(asked(&running).len(), 1);
        act(&mut running, NewItemAct::ChoosePlace(WorkPlace::New));
        running.settle();
        assert!(form(&running).can_start());
    }
}

#[test]
fn a_folder_that_was_added_but_is_not_listed_is_not_replaced() {
    let mut running = adding(SOURCES[0]);
    let host = running.computer.host.clone();
    let added = json!({
        "type": "agent_source.add_project.result", "outcome": "created", "project_id": "p-late",
    });
    host.refuses_to("agent_source.add_project", Some(added));
    on_folders(&mut running, FolderAct::Select("/home/ada/billing".into()));
    on_folders(&mut running, FolderAct::Use);
    running.settle();
    assert!(form(&running).folders.is_none());
    assert_eq!(form(&running).project, None);
    assert!(!form(&running).can_start());
}

#[test]
fn a_folder_that_was_added_starts_in_a_worktree_of_its_own() {
    let mut running = beside_herdr(SOURCES[0]);
    let host = running.computer.host.clone();
    host.has_folders("/home/ada", ["billing"]);
    running.apply(Action::New(NewItem::InProject(id(SOURCES[0]))));
    let kept = ProjectWorkspaceId::from("w1".to_owned());
    let place = NewItemAct::ChoosePlace(WorkPlace::Existing(kept));
    act(&mut running, place);
    act(&mut running, NewItemAct::AddProject);
    on_folders(&mut running, FolderAct::Select("/home/ada/billing".into()));
    on_folders(&mut running, FolderAct::Use);
    running.settle();
    assert_eq!(form(&running).place, Some(WorkPlace::New));
    assert!(form(&running).can_start());
}

#[test]
fn nothing_starts_before_the_choices_of_the_agent_are_known() {
    for source in SOURCES {
        let mut running = opening(source, NewItem::Bot);
        name(&mut running, "Reviewer");
        let host = running.computer.host.clone();
        host.holds(OPTIONS);
        let codex = form(&running).agents[1].kind.clone();
        act(&mut running, NewItemAct::ChooseAgent(codex));
        assert!(form(&running).is_loading);
        start(&mut running);
        assert!(asked(&running).is_empty());
        host.answers_again(OPTIONS);
        running.settle();
        assert_eq!(modes(&running).1, Some(PermissionMode::Manual));
        start(&mut running);
        assert_eq!(asked(&running)[0]["bot"]["permission_mode"], "normal");
    }
}

#[test]
fn a_bot_whose_choices_cannot_be_read_can_still_be_made() {
    let failed = json!({"type": "error", "code": "agent_source_unavailable"});
    let left_out = json!({
        "type": "agent_source.create_options.result",
        "agents": [{"agent": "codex", "opens": ["chat"]}],
    });
    for (source, refusal) in SOURCES.into_iter().zip([failed, left_out]) {
        let mut running = opening(source, NewItem::Bot);
        name(&mut running, "Reviewer");
        running.computer.host.refuses_to(OPTIONS, Some(refusal));
        let codex = form(&running).agents[1].kind.clone();
        act(&mut running, NewItemAct::ChooseAgent(codex));
        running.settle();
        let launch = form(&running).launch.clone().expect("有選項");
        assert!(matches!(launch.modes, Setting::Unreadable { .. }));
        assert!(form(&running).can_start());
        start(&mut running);
        assert!(asked(&running)[0]["bot"]["permission_mode"].is_null());
    }
}

#[test]
fn asking_for_the_same_on_another_host_opens_it_there() {
    let source = SOURCES[0];
    let (mut running, office) = with_an_office(source);
    let item = NewItem::InProject(id(source));
    running.apply(Action::New(item.clone()));
    assert_eq!(form(&running).host_name(), "Studio Mac");
    running.apply(Action::ShowHost(Some(office)));
    running.apply(Action::New(item));
    assert_eq!(form(&running).host_name(), "Office PC");
}

#[test]
fn asking_again_keeps_the_host_i_chose_in_the_form() {
    let source = SOURCES[0];
    let (mut running, office) = with_an_office(source);
    let item = NewItem::InProject(id(source));
    running.apply(Action::New(item.clone()));
    act(&mut running, NewItemAct::ChooseHost(office));
    write(&mut running, FIRST);
    running.apply(Action::New(item));
    assert!(!form(&running).asks_before_leaving);
    assert_eq!(form(&running).host_name(), "Office PC");
    assert_eq!(&*form(&running).message, FIRST);
}

#[test]
fn what_i_wrote_moves_to_another_host_when_its_host_is_removed() {
    let source = SOURCES[0];
    let (mut running, _) = with_an_office(source);
    running.apply(Action::New(NewItem::InProject(id(source))));
    write(&mut running, FIRST);
    running.remove_first();
    running.settle();
    assert_eq!(form(&running).host_name(), "Office PC");
    assert_eq!(&*form(&running).message, FIRST);
    assert_eq!(
        form(&running).chosen_project().map(|it| &*it.name),
        Some("billing")
    );
    assert!(form(&running).can_start());
    running.remove_first();
    assert!(!is_filling(&running));
}

#[test]
fn what_was_already_made_does_not_move_to_another_host() {
    let source = SOURCES[0];
    let (mut running, _) = with_an_office(source);
    running.computer.host.does_not_list_what_is_new();
    running.apply(Action::New(NewItem::InProject(id(source))));
    write(&mut running, FIRST);
    start(&mut running);
    running.wait(31);
    assert_eq!(*stage(&running), NewItemStage::NotListed);
    running.remove_first();
    assert!(!is_filling(&running));
}

#[test]
fn a_bot_is_not_made_in_a_project_that_can_no_longer_be_named() {
    let mut running = opening(SOURCES[0], NewItem::Bot);
    name(&mut running, "Reviewer");
    choose_project(&mut running, "p2");
    let refusal = json!({"type": "error", "code": "agent_source_unavailable"});
    let host = running.computer.host.clone();
    host.refuses_to("agent_source.projects", Some(refusal));
    act(&mut running, NewItemAct::LookAgain);
    running.settle();
    assert!(form(&running).chosen_project().is_none());
    start(&mut running);
    assert!(asked(&running).is_empty());
    act(&mut running, NewItemAct::ChooseProject(None));
    start(&mut running);
    assert!(asked(&running)[0]["bot"]["project_id"].is_null());
}

#[test]
fn reading_failed_choices_again_does_not_hold_anything_up() {
    let mut running = opening(SOURCES[0], NewItem::Bot);
    name(&mut running, "Reviewer");
    let refusal = json!({"type": "error", "code": "agent_source_unavailable"});
    let host = running.computer.host.clone();
    host.refuses_to(OPTIONS, Some(refusal));
    let codex = form(&running).agents[1].kind.clone();
    act(&mut running, NewItemAct::ChooseAgent(codex));
    running.settle();
    assert!(form(&running).can_start());
    host.holds(OPTIONS);
    let before = host.asked_to(OPTIONS).len();
    host.source_is("nestor", "not_running");
    running.settle();
    host.source_is("nestor", "available");
    running.settle();
    assert!(form(&running).can_start());
    host.answers_again(OPTIONS);
    running.settle();
    assert!(host.asked_to(OPTIONS).len() > before);
}

#[test]
fn choices_that_failed_elsewhere_are_waited_for_in_another_worktree() {
    let mut running = in_project(SOURCES[0]);
    let refusal = json!({"type": "error", "code": "agent_source_unavailable"});
    let host = running.computer.host.clone();
    host.refuses_to(OPTIONS, Some(refusal));
    let codex = form(&running).agents[1].kind.clone();
    act(&mut running, NewItemAct::ChooseAgent(codex));
    running.settle();
    assert!(form(&running).can_start());
    host.refuses_to(OPTIONS, None);
    host.holds(OPTIONS);
    let project = form(&running).chosen_project().expect("有專案");
    let place = WorkPlace::Existing(project.workspaces[0].id.clone());
    act(&mut running, NewItemAct::ChoosePlace(place));
    running.settle();
    assert!(!form(&running).can_start());
    let launch = form(&running).launch.clone().expect("有選項");
    assert!(matches!(launch.models, Setting::Loading));
    host.answers_again(OPTIONS);
    running.settle();
    assert!(form(&running).can_start());
}

fn cannot_read_models(running: &Running) -> bool {
    let launch = form(running).launch.clone().expect("有選項");
    matches!(launch.models, Setting::Unreadable { .. })
}

#[test]
fn choices_that_could_not_be_read_are_read_again_in_a_while() {
    for source in SOURCES {
        let mut running = opening(source, NewItem::Bot);
        name(&mut running, "Reviewer");
        let refusal = json!({"type": "error", "code": "agent_source_unavailable"});
        let host = running.computer.host.clone();
        host.refuses_to(OPTIONS, Some(refusal));
        let codex = form(&running).agents[1].kind.clone();
        act(&mut running, NewItemAct::ChooseAgent(codex));
        running.settle();
        assert!(cannot_read_models(&running));
        for _ in 0..2 {
            let before = host.asked_to(OPTIONS).len();
            running.wait(10);
            running.settle();
            assert_eq!(host.asked_to(OPTIONS).len(), before + 1);
            assert!(cannot_read_models(&running));
            assert!(form(&running).can_start());
        }
        host.refuses_to(OPTIONS, None);
        running.wait(10);
        running.settle();
        assert!(!cannot_read_models(&running));
        let before = host.asked_to(OPTIONS).len();
        running.wait(30);
        running.settle();
        assert_eq!(host.asked_to(OPTIONS).len(), before);
    }
}

#[test]
fn models_that_were_missing_are_read_again_and_what_was_chosen_stays() {
    for source in SOURCES {
        let mut running = beside_herdr(source);
        let host = running.computer.host.clone();
        let mut choices = source_choices();
        choices["models"] = serde_json::Value::Null;
        host.offers_elsewhere(choices);
        running.apply(Action::New(NewItem::Bot(id(source))));
        name(&mut running, "Reviewer");
        act(
            &mut running,
            NewItemAct::ChooseMode(Some(PermissionMode::AcceptEdits)),
        );
        let chosen = Some(PermissionMode::AcceptEdits);
        assert!(cannot_read_models(&running));
        host.holds(OPTIONS);
        running.wait(10);
        running.settle();
        assert!(form(&running).can_start());
        let refusal = json!({"type": "error", "code": "agent_source_unavailable"});
        host.refuses_to(OPTIONS, Some(refusal));
        host.answers_again(OPTIONS);
        running.settle();
        assert_eq!(modes(&running).1, chosen);
        host.refuses_to(OPTIONS, None);
        host.offers_elsewhere(source_choices());
        running.wait(10);
        running.settle();
        assert!(!cannot_read_models(&running));
        assert_eq!(modes(&running).1, chosen);
    }
}

#[test]
fn reading_again_does_not_undo_the_choice_of_a_mode() {
    for source in SOURCES {
        for (chosen, kept) in [
            (None, None),
            (Some(PermissionMode::Auto), Some(PermissionMode::Manual)),
        ] {
            let mut running = beside_herdr(source);
            let host = running.computer.host.clone();
            let mut choices = source_choices();
            choices["models"] = serde_json::Value::Null;
            host.offers_elsewhere(choices);
            running.apply(Action::New(NewItem::Bot(id(source))));
            name(&mut running, "Reviewer");
            assert_eq!(modes(&running).1, Some(PermissionMode::Manual));
            act(&mut running, NewItemAct::ChooseMode(chosen));
            let mut choices = source_choices();
            choices["models"][0]["unavailable_permission_modes"] = json!(["auto"]);
            host.offers_elsewhere(choices);
            running.wait(10);
            running.settle();
            assert!(!cannot_read_models(&running));
            assert_eq!(modes(&running).1, kept);
        }
    }
}
