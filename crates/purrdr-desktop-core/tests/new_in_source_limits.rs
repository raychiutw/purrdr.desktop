mod support;

use purrdr_desktop_core::{
    Action, AddingProject, BotId, FolderAct, ItemBarrier, NewFolderAct, NewFolderTrouble, NewItem,
    NewItemAct, NewItemStage, NotCreated, PermissionMode, ProjectId, ProjectWorkspaceId, Setting,
    Typed, WorkPlace,
};
use purrdr_desktop_testing::{FakeTool, refused};
use serde_json::json;
use support::Running;
use support::creating::{
    SOURCES, Source, act, asked, form, is_filling, opening, stage, start, write,
};

const ADD: &str = "agent_source.add_project";
const MKDIR: &str = "files.mkdir";

fn project(running: &mut Running, id: &str) {
    let id = ProjectId::from(id.to_owned());
    act(running, NewItemAct::ChooseProject(Some(id)));
    running.settle();
}

fn in_payments(source: Source) -> Running {
    let mut running = opening(source, NewItem::InProject);
    project(&mut running, "p1");
    running
}

fn name(running: &mut Running, name: &str) {
    act(running, NewItemAct::Name(Typed::new(name)));
}

fn a_bot(source: Source) -> Running {
    let mut running = opening(source, NewItem::Bot);
    name(&mut running, "Docs Helper");
    running
}

fn member(running: &mut Running, id: &str, is_chosen: bool) {
    let id = BotId::from(id.to_owned());
    act(running, NewItemAct::ChooseMember(id, is_chosen));
}

fn a_group(source: Source) -> Running {
    let mut running = opening(source, NewItem::BotGroup);
    name(&mut running, "Release Team");
    member(&mut running, "b1", true);
    running
}

fn every_kind(source: Source) -> [Running; 3] {
    [in_payments(source), a_bot(source), a_group(source)]
}

#[test]
fn projects_are_listed_with_their_whole_folder() {
    let running = opening(SOURCES[0], NewItem::InProject);
    let projects = form(&running).projects.iter();
    let shown: Vec<_> = projects.map(|p| (&*p.name, &*p.folder)).collect();
    let expected = [
        ("payments", "/home/ada/payments"),
        ("catalog", "/home/ada/catalog"),
    ];
    assert_eq!(shown, expected);
}

#[test]
fn another_project_does_not_keep_the_workspace_of_the_last_one() {
    let mut running = in_payments(SOURCES[0]);
    let main = ProjectWorkspaceId::from("w1".to_owned());
    act(
        &mut running,
        NewItemAct::ChoosePlace(WorkPlace::Existing(main)),
    );
    project(&mut running, "p2");
    assert_eq!(form(&running).place, Some(WorkPlace::New));
    start(&mut running);
    let sent = &asked(&running)[0]["project"];
    assert_eq!(sent["project_id"], "p2");
    assert!(sent["workspace_id"].is_null());
}

#[test]
fn without_a_project_nothing_starts_but_a_folder_can_still_be_added() {
    let source = SOURCES[0];
    let mut running = opening(source, NewItem::InProject);
    act(&mut running, NewItemAct::Leave);
    running.computer.host.has_projects([]);
    running.finish_retries();
    running.apply(Action::New(NewItem::InProject(support::creating::id(
        source,
    ))));
    running.settle();
    assert!(form(&running).projects.is_empty());
    assert!(!form(&running).can_start());
    start(&mut running);
    assert!(asked(&running).is_empty());
    act(&mut running, NewItemAct::AddProject);
    assert!(form(&running).folders.is_some());
}

#[test]
fn a_read_only_device_sends_nothing_and_says_so() {
    for source in SOURCES {
        for mut running in every_kind(source) {
            running.computer.host.terminal().is_read_only();
            running.computer.host.goes_offline();
            running.wait(5);
            running.computer.host.comes_back();
            running.finish_retries();
            assert_eq!(form(&running).barrier, Some(ItemBarrier::ReadOnly));
            start(&mut running);
            assert!(asked(&running).is_empty());
        }
    }
}

#[test]
fn a_tool_that_stops_running_sends_nothing_and_says_so() {
    for source in SOURCES {
        for mut running in every_kind(source) {
            let tool = FakeTool::new(source.0, source.1).state("not_running");
            running
                .computer
                .host
                .upkeep()
                .has_tools([FakeTool::HERDR, tool]);
            running.computer.host.source_is(source.0, "not_running");
            running.finish_retries();
            assert!(matches!(form(&running).barrier, Some(ItemBarrier::Tool(_))));
            start(&mut running);
            assert!(asked(&running).is_empty());
        }
    }
}

#[test]
fn going_offline_keeps_what_was_written_and_it_can_start_later() {
    let mut running = in_payments(SOURCES[0]);
    write(&mut running, "Look at refunds");
    running.computer.host.goes_offline();
    running.wait(5);
    assert_eq!(form(&running).barrier, Some(ItemBarrier::Offline));
    start(&mut running);
    assert!(asked(&running).is_empty());
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(&*form(&running).message, "Look at refunds");
    assert_eq!(
        form(&running).project,
        Some(ProjectId::from("p1".to_owned()))
    );
    start(&mut running);
    assert_eq!(asked(&running).len(), 1);
}

#[test]
fn an_unknown_result_is_told_and_never_sent_again() {
    for source in SOURCES {
        for mut running in every_kind(source) {
            let host = &running.computer.host;
            host.answers_new_with(json!({"outcome": "unconfirmed"}));
            start(&mut running);
            assert_eq!(stage(&running), &NewItemStage::Unsure);
            start(&mut running);
            running.finish_retries();
            assert_eq!(asked(&running).len(), 1);
        }
        for mut running in every_kind(source) {
            running
                .computer
                .host
                .is_cut_off_answering("agent_source.create");
            start(&mut running);
            running.finish_retries();
            assert_eq!(stage(&running), &NewItemStage::Unsure);
            assert_eq!(asked(&running).len(), 1);
        }
    }
}

#[test]
fn pressing_start_twice_creates_once() {
    for mut running in every_kind(SOURCES[0]) {
        running.computer.host.does_not_answer("agent_source.create");
        act(&mut running, NewItemAct::Start);
        act(&mut running, NewItemAct::Start);
        assert_eq!(stage(&running), &NewItemStage::Creating);
        assert_eq!(asked(&running).len(), 1);
    }
}

#[test]
fn the_hosts_own_choices_are_shown_and_left_alone_unless_chosen() {
    let mut running = in_payments(SOURCES[0]);
    let launch = form(&running).launch.as_ref().expect("選項");
    match &launch.models {
        Setting::Known {
            default, chosen, ..
        } => {
            assert_eq!(default.as_ref().map(|model| &*model.name), Some("Opus"));
            assert!(chosen.is_none());
        }
        _ => panic!("不是預期的內容"),
    }
    start(&mut running);
    let sent = &asked(&running)[0]["project"];
    assert!(sent["model"].is_null() && sent["effort"].is_null());
}

fn choosing_a_folder(source: Source) -> Running {
    let mut running = in_payments(source);
    write(&mut running, "Look at refunds");
    let host = &running.computer.host;
    host.has_folders("/home/ada", ["catalog", "code", "empty"]);
    host.has_folders("/home/ada/code", ["ledger"]);
    host.has_folders("/home/ada/empty", []);
    host.managed_files().has_folder("/home/ada/code/ledger");
    act(&mut running, NewItemAct::AddProject);
    running.settle();
    running
}

fn on_folders(running: &mut Running, wanted: FolderAct) {
    act(running, NewItemAct::OnFolders(wanted));
    running.settle();
}

fn in_code(source: Source) -> Running {
    let mut running = choosing_a_folder(source);
    on_folders(&mut running, FolderAct::Open("/home/ada/code".into()));
    running
}

fn new_folder(running: &mut Running, name: &str) {
    for step in [
        NewFolderAct::Open,
        NewFolderAct::Name(Typed::new(name)),
        NewFolderAct::Create,
    ] {
        act(running, NewItemAct::OnNewFolder(step));
    }
    running.settle();
}

#[test]
fn an_added_folder_becomes_the_chosen_project_and_the_form_is_kept() {
    for source in SOURCES {
        let mut running = in_code(source);
        on_folders(
            &mut running,
            FolderAct::Select("/home/ada/code/ledger".into()),
        );
        on_folders(&mut running, FolderAct::Use);
        let form = form(&running);
        assert!(form.folders.is_none());
        let chosen = form
            .projects
            .iter()
            .find(|p| Some(&p.id) == form.project.as_ref());
        assert_eq!(chosen.map(|p| &*p.folder), Some("/home/ada/code/ledger"));
        assert_eq!(&*form.message, "Look at refunds");
        assert_eq!(running.computer.host.asked_to(ADD).len(), 1);
        start(&mut running);
        assert_eq!(asked(&running)[0]["project"]["project_id"], "p-ledger");
    }
}

#[test]
fn adding_a_folder_that_is_already_a_project_chooses_that_project() {
    let mut running = choosing_a_folder(SOURCES[0]);
    running
        .computer
        .host
        .managed_files()
        .has_folder("/home/ada/catalog");
    on_folders(&mut running, FolderAct::LookAgain);
    on_folders(&mut running, FolderAct::Select("/home/ada/catalog".into()));
    on_folders(&mut running, FolderAct::Use);
    assert_eq!(
        form(&running).project,
        Some(ProjectId::from("p2".to_owned()))
    );
    assert_eq!(form(&running).projects.len(), 2);
}

#[test]
fn a_blank_folder_name_makes_nothing() {
    let mut running = in_code(SOURCES[0]);
    let before = running
        .computer
        .host
        .managed_files()
        .names_in("/home/ada/code");
    new_folder(&mut running, "   ");
    assert!(form(&running).new_folder.is_some());
    let after = running
        .computer
        .host
        .managed_files()
        .names_in("/home/ada/code");
    assert_eq!(before, after);
}

#[test]
fn an_unknown_result_of_adding_or_making_a_folder_is_told_and_sent_once() {
    let mut running = in_code(SOURCES[0]);
    running.computer.host.is_cut_off_answering(ADD);
    on_folders(&mut running, FolderAct::Use);
    running.finish_retries();
    assert_eq!(form(&running).adding, Some(AddingProject::MayBeAdded));
    assert_eq!(running.computer.host.asked_to(ADD).len(), 1);

    let mut running = in_code(SOURCES[0]);
    running.computer.host.is_cut_off_answering(MKDIR);
    new_folder(&mut running, "history");
    running.finish_retries();
    let naming = form(&running).new_folder.as_ref().expect("還在命名");
    assert_eq!(naming.trouble, Some(NewFolderTrouble::MayBeCreated));
    let files = running.computer.host.managed_files();
    assert_eq!(files.names_in("/home/ada/code"), ["history", "ledger"]);
}

#[test]
fn an_unreadable_or_empty_folder_still_lets_the_person_go_back() {
    let mut running = choosing_a_folder(SOURCES[0]);
    let host = &running.computer.host;
    host.refuses("directory.list", "directory_not_readable");
    on_folders(&mut running, FolderAct::Open("/home/ada/code".into()));
    let picker = form(&running).folders.as_ref().expect("選資料夾");
    assert!(picker.trouble.is_some());
    assert_eq!(picker.above.as_deref(), Some("/home/ada"));
    running.computer.host.accepts("directory.list");
    on_folders(&mut running, FolderAct::Open("/home/ada".into()));
    on_folders(&mut running, FolderAct::Open("/home/ada/empty".into()));
    let picker = form(&running).folders.as_ref().expect("選資料夾");
    assert!(picker.folders.is_empty() && picker.trouble.is_none());
    assert!(picker.can_use());
}

#[test]
fn losing_the_line_while_choosing_a_folder_keeps_the_form() {
    let mut running = in_code(SOURCES[0]);
    running.computer.host.goes_offline();
    running.wait(5);
    on_folders(&mut running, FolderAct::Use);
    assert!(running.computer.host.asked_to(ADD).is_empty());
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(&*form(&running).message, "Look at refunds");
    assert_eq!(
        form(&running).project,
        Some(ProjectId::from("p1".to_owned()))
    );
}

fn agent(running: &mut Running, wanted: &str) {
    let mut agents = form(running).agents.iter();
    let kind = agents.find(|agent| agent.kind.as_str() == wanted);
    let kind = kind.expect("主機上的 Agent").kind.clone();
    act(running, NewItemAct::ChooseAgent(kind));
    running.settle();
}

fn choose_opus_max(running: &mut Running) {
    let launch = form(running).launch.as_ref().expect("選項");
    let Setting::Known { choices, .. } = &launch.models else {
        panic!("模型");
    };
    let opus = choices.iter().find(|model| model.name == "Opus").cloned();
    act(running, NewItemAct::ChooseModel(opus));
    act(running, NewItemAct::ChooseEffort(Some("max".into())));
    let mode = Some(PermissionMode::AcceptEdits);
    act(running, NewItemAct::ChooseMode(mode));
}

#[test]
fn a_bots_agent_model_effort_and_mode_reach_the_host() {
    let mut running = a_bot(SOURCES[0]);
    agent(&mut running, "codex");
    choose_opus_max(&mut running);
    start(&mut running);
    let sent = &asked(&running)[0]["bot"];
    assert_eq!(sent["agent"], "codex");
    assert_eq!(sent["model"], "opus");
    assert_eq!(sent["effort"], "max");
    assert_eq!(sent["permission_mode"], "acceptEdits");
}

#[test]
fn another_agent_does_not_take_over_the_last_ones_choices() {
    let mut running = a_bot(SOURCES[0]);
    choose_opus_max(&mut running);
    agent(&mut running, "codex");
    start(&mut running);
    let sent = &asked(&running)[0]["bot"];
    assert_eq!(sent["agent"], "codex");
    assert!(sent["model"].is_null() && sent["effort"].is_null());
    assert_ne!(sent["permission_mode"], "acceptEdits");
}

#[test]
fn a_group_takes_one_to_thirty_two_bots() {
    let mut running = opening(SOURCES[0], NewItem::BotGroup);
    act(&mut running, NewItemAct::Leave);
    let ids: Vec<&'static str> = (1..=33).map(|n| &*format!("b{n}").leak()).collect();
    running
        .computer
        .host
        .has_bots(ids.iter().map(|id| (*id, *id)));
    running.finish_retries();
    running.apply(Action::New(NewItem::BotGroup(support::creating::id(
        SOURCES[0],
    ))));
    running.settle();
    name(&mut running, "Release Team");
    assert!(!form(&running).can_start(), "沒有成員");
    start(&mut running);
    assert!(asked(&running).is_empty());
    member(&mut running, "b1", true);
    assert!(form(&running).can_start(), "一個成員");
    member(&mut running, "b1", false);
    assert_eq!(form(&running).members(), 0);
    for id in &ids {
        member(&mut running, id, true);
    }
    assert_eq!(form(&running).members(), 32);
    start(&mut running);
    let sent = asked(&running);
    let members = sent[0]["bot_group"]["bot_ids"].as_array().expect("成員");
    assert_eq!(members.len(), 32);
}

#[test]
fn a_group_needs_a_name_and_a_bot_to_exist() {
    let mut running = opening(SOURCES[0], NewItem::BotGroup);
    member(&mut running, "b1", true);
    assert!(!form(&running).can_start());
    act(&mut running, NewItemAct::Leave);
    if is_filling(&running) {
        act(&mut running, NewItemAct::Abandon);
    }
    running.computer.host.has_bots([]);
    running.finish_retries();
    running.apply(Action::New(NewItem::BotGroup(support::creating::id(
        SOURCES[0],
    ))));
    running.settle();
    assert_eq!(form(&running).barrier, Some(ItemBarrier::NoBots));
    act(&mut running, NewItemAct::AddABot);
    assert!(matches!(form(&running).item, NewItem::Bot(_)));
}

#[test]
fn a_refused_group_keeps_its_members() {
    let mut running = a_group(SOURCES[0]);
    member(&mut running, "b2", true);
    running
        .computer
        .host
        .answers_new_with(refused("invalid_name"));
    start(&mut running);
    let expected = NewItemStage::NotCreated(NotCreated::InvalidName);
    assert_eq!(stage(&running), &expected);
    assert_eq!(form(&running).members(), 2);
}

#[test]
fn a_bot_that_is_gone_from_the_host_is_not_sent_along() {
    let mut running = a_group(SOURCES[0]);
    member(&mut running, "b2", true);
    running
        .computer
        .host
        .answers_new_with(refused("bot_not_found"));
    running.computer.host.has_bots([("b2", "Scribe")]);
    start(&mut running);
    running.finish_retries();
    assert_eq!(
        stage(&running),
        &NewItemStage::NotCreated(NotCreated::BotGone)
    );
    let names: Vec<_> = form(&running).bots.iter().map(|bot| &*bot.name).collect();
    assert_eq!(names, ["Scribe"]);
    start(&mut running);
    assert_eq!(asked(&running)[1]["bot_group"]["bot_ids"], json!(["b2"]));
}
