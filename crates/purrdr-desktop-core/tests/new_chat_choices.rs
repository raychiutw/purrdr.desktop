use crate::support;

use purrdr_desktop_core::{
    Action, Barrier, Content, FolderAct, FolderName, FolderPicker, FolderTrouble, LaunchChoices,
    NewChat, NewChatAct, NewChatStage, NotStarted, PermissionMode, Setting, Step, TabTerminal,
    TerminalEnd, TerminalSize, TerminalStatus, ViewAct, Viewer,
};
use purrdr_desktop_testing::{FakeChat, claude_offers, herdr_error};
use serde_json::{Value, json};
use support::Running;

const SIZE: TerminalSize = TerminalSize {
    columns: 80,
    rows: 24,
};

fn filling() -> Running {
    filling_on(|_| {})
}

fn filling_on(prepare: impl FnOnce(&Running)) -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.shows([FakeChat::new("t1", "refunds")]);
    host.offers_for("claude", claude_offers());
    host.has_folders("/home/ada", ["code", "music"]);
    host.has_folders("/home/ada/code", ["catalog", "ledger", "refund-tools"]);
    host.has_folders("/", ["home", "srv"]);
    prepare(&running);
    host.goes_offline();
    running.settle();
    running.computer.host.comes_back();
    running.finish_retries();
    running.apply(Action::NewChat);
    running
}

fn picking() -> Running {
    let mut running = filling();
    act(&mut running, NewChatAct::PickAFolder);
    running
}

fn act(running: &mut Running, act: NewChatAct) {
    running.apply(Action::OnNewChat(act));
    running.settle();
}

fn on_folders(running: &mut Running, folder: FolderAct) {
    act(running, NewChatAct::OnFolders(folder));
}

fn open(running: &mut Running, folder: &str) {
    on_folders(running, FolderAct::Open(folder.into()));
}

fn use_folder(running: &mut Running, folder: &str) {
    act(running, NewChatAct::PickAFolder);
    open(running, folder);
    on_folders(running, FolderAct::Use);
}

fn named(name: &str) -> FolderName {
    FolderName::Named(name.to_owned())
}

fn start(running: &mut Running) {
    act(running, NewChatAct::Start);
    running.settle();
}

fn form(running: &Running) -> &NewChat {
    running.state().new_chat().expect("正在新增聊天")
}

fn folders(running: &Running) -> &FolderPicker {
    form(running).folders.as_ref().expect("正在選資料夾")
}

fn names(running: &Running) -> Vec<&str> {
    let folders = folders(running).folders.iter();
    let names = folders.map(|folder| match &folder.name {
        FolderName::Home => "~",
        FolderName::Named(name) => name,
    });
    names.collect()
}

fn trail(running: &Running) -> Vec<&str> {
    let trail = folders(running).trail.iter();
    let named = trail.map(|folder| match &folder.name {
        FolderName::Home => "~",
        FolderName::Named(name) => name,
    });
    named.collect()
}

fn launch(running: &Running) -> &LaunchChoices {
    form(running).launch.as_ref().expect("會啟動 Agent")
}

fn told<T>(offer: &Setting<T>, name: impl Fn(&T) -> String) -> (Vec<String>, String, String) {
    let Setting::Known {
        choices,
        default,
        chosen,
    } = offer
    else {
        panic!("主機應該有給選項");
    };
    (
        choices.iter().map(&name).collect(),
        default.as_ref().map(&name).unwrap_or_default(),
        chosen.as_ref().map(&name).unwrap_or_default(),
    )
}

fn models(running: &Running) -> (Vec<String>, String, String) {
    told(&launch(running).models, |model| model.name.clone())
}

fn efforts(running: &Running) -> (Vec<String>, String, String) {
    told(&launch(running).efforts, |effort| effort.name.clone())
}

fn choose_model(running: &mut Running, name: &str) {
    let Setting::Known { choices, .. } = &launch(running).models else {
        panic!("主機應該有給模型");
    };
    let model = choices.iter().find(|model| model.name == name).cloned();
    act(running, NewChatAct::ChooseModel(Some(model.expect(name))));
}

fn choose_effort(running: &mut Running, name: &str) {
    let Setting::Known { choices, .. } = &launch(running).efforts else {
        panic!("主機應該有給推理強度");
    };
    let effort = choices.iter().find(|effort| effort.name == name).cloned();
    act(running, NewChatAct::ChooseEffort(Some(effort.expect(name))));
}

fn choose_agent(running: &mut Running, name: &str) {
    let mut agents = form(running).agents.iter();
    let agent = agents.find(|agent| agent.name == name).expect(name);
    let agent = agent.kind.clone();
    act(running, NewChatAct::ChooseAgent(agent));
}

fn asked(running: &Running, kind: &str) -> Vec<Value> {
    running.computer.host.asked_to(kind)
}

fn terminal(running: &Running) -> Option<&TabTerminal> {
    match running.state().content() {
        Content::Terminal(terminal) => Some(terminal),
        _ => None,
    }
}

fn only_a_terminal() -> Running {
    let mut running = filling();
    act(&mut running, NewChatAct::ChooseOnlyATerminal);
    start(&mut running);
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminal(SIZE)));
    running.settle();
    running
}

#[test]
fn folders_are_browsed_from_the_home_folder() {
    let mut running = picking();
    assert_eq!(trail(&running), ["~"]);
    assert_eq!(names(&running), ["code", "music"]);
    open(&mut running, "/home/ada/code");
    assert_eq!(trail(&running), ["~", "code"]);
    assert_eq!(names(&running), ["catalog", "ledger", "refund-tools"]);
    let above = folders(&running).above.clone().expect("上一層");
    open(&mut running, &above);
    assert_eq!(trail(&running), ["~"]);
    let above = folders(&running).above.clone().expect("上一層");
    assert_eq!(above, "/home");
    open(&mut running, "/");
    assert_eq!(trail(&running), ["/"]);
    assert_eq!(folders(&running).above, None);
}

#[test]
fn a_chat_starts_in_a_new_workspace_in_the_selected_folder() {
    let mut running = picking();
    open(&mut running, "/home/ada/code");
    on_folders(
        &mut running,
        FolderAct::Select("/home/ada/code/refund-tools".into()),
    );
    on_folders(&mut running, FolderAct::Use);
    let new_chat = form(&running);
    assert!(new_chat.folders.is_none());
    assert!(new_chat.place_name() == Some(named("refund-tools")));
    start(&mut running);
    assert_eq!(running.opened(), Some("made-1"));
    let created = asked(&running, "workspace.create");
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["cwd"], "/home/ada/code/refund-tools");
    assert!(asked(&running, "tab.create").is_empty());
}

#[test]
fn the_folder_being_looked_at_is_used_when_none_is_selected() {
    let mut running = filling();
    use_folder(&mut running, "/home/ada/code");
    assert!(form(&running).place_name() == Some(named("code")));
    act(&mut running, NewChatAct::PickAFolder);
    assert_eq!(trail(&running), ["~", "code"]);
}

#[test]
fn cancelling_keeps_the_workspace_that_was_chosen() {
    let mut running = picking();
    open(&mut running, "/home/ada/code");
    on_folders(&mut running, FolderAct::Cancel);
    assert!(form(&running).folders.is_none());
    assert_eq!(form(&running).workspace_name(), Some("payments"));
}

#[test]
fn folders_are_selected_one_after_another() {
    let mut running = picking();
    on_folders(&mut running, FolderAct::Step(Step::Next));
    assert_eq!(
        folders(&running).selected.as_deref(),
        Some("/home/ada/code")
    );
    for _ in 0..3 {
        on_folders(&mut running, FolderAct::Step(Step::Next));
    }
    assert_eq!(
        folders(&running).selected.as_deref(),
        Some("/home/ada/music")
    );
    on_folders(&mut running, FolderAct::Step(Step::Previous));
    assert_eq!(
        folders(&running).selected.as_deref(),
        Some("/home/ada/code")
    );
}

#[test]
fn a_folder_that_cannot_be_read_says_why_and_is_read_again() {
    for (code, trouble) in [
        ("directory_not_found", FolderTrouble::Gone),
        ("directory_not_allowed", FolderTrouble::NotAllowed),
        ("directory_unreadable", FolderTrouble::Unreadable),
    ] {
        let mut running = picking();
        let host = &running.computer.host;
        host.refuses_to(
            "directory.list",
            Some(json!({"type": "error", "code": code, "message": "?"})),
        );
        open(&mut running, "/home/ada/code");
        let picker = folders(&running);
        assert_eq!(picker.trouble, Some(trouble));
        assert!(!picker.can_use());
        assert_eq!(picker.above.as_deref(), Some("/home/ada"));
        on_folders(&mut running, FolderAct::Use);
        assert!(form(&running).folders.is_some());
        running.computer.host.refuses_to("directory.list", None);
        on_folders(&mut running, FolderAct::LookAgain);
        assert_eq!(names(&running), ["catalog", "ledger", "refund-tools"]);
    }
}

#[test]
fn a_shortened_list_of_folders_says_so() {
    let mut running = filling_on(|running| running.computer.host.shortens_folders());
    act(&mut running, NewChatAct::PickAFolder);
    assert!(folders(&running).is_shortened);
}

#[test]
fn a_host_without_workspaces_can_start_in_a_folder() {
    let mut running = filling_on(|running| running.computer.host.shows([]));
    assert_eq!(form(&running).barrier, Some(Barrier::NoWorkspaces));
    use_folder(&mut running, "/home/ada/code");
    assert_eq!(form(&running).barrier, None);
    assert!(form(&running).can_start());
}

#[test]
fn a_half_built_workspace_is_closed_when_leaving_without_starting() {
    let mut running = filling();
    use_folder(&mut running, "/home/ada/code");
    let refusal = herdr_error("agent_start_failed");
    running
        .computer
        .host
        .refuses_to("agent.start", Some(refusal));
    start(&mut running);
    assert!(matches!(form(&running).stage, NewChatStage::NotStarted(_)));
    let workspaces = form(&running).workspaces.iter();
    let workspaces: Vec<_> = workspaces.map(|kept| kept.name.as_str()).collect();
    assert_eq!(workspaces, ["payments"]);
    act(&mut running, NewChatAct::Leave);
    assert_eq!(running.computer.host.closed_tabs(), ["code"]);
}

#[test]
fn a_workspace_that_may_exist_is_not_built_twice() {
    let mut running = filling();
    use_folder(&mut running, "/home/ada/code");
    running
        .computer
        .host
        .is_cut_off_answering("workspace.create");
    start(&mut running);
    running.finish_retries();
    running.settle();
    assert_eq!(
        form(&running).stage,
        NewChatStage::NotStarted(NotStarted::NotFound {
            may_have_left_a_tab: true
        })
    );
    assert_eq!(asked(&running, "workspace.create").len(), 1);
}

#[test]
fn a_folder_that_went_away_is_told_and_stays_chosen() {
    let mut running = filling();
    use_folder(&mut running, "/home/ada/code");
    let refusal = json!({"type": "error", "code": "directory_not_found", "message": "?"});
    let host = &running.computer.host;
    host.refuses_to("workspace.create", Some(refusal));
    start(&mut running);
    assert_eq!(
        form(&running).stage,
        NewChatStage::NotStarted(NotStarted::FolderGone)
    );
    assert!(form(&running).place_name() == Some(named("code")));
}

#[test]
fn the_choices_are_the_ones_the_host_gives() {
    let running = filling();
    let (names, default, chosen) = models(&running);
    assert_eq!(names, ["Sonnet", "Opus", "Haiku"]);
    assert_eq!((default.as_str(), chosen.as_str()), ("Sonnet", ""));
    let (names, default, chosen) = efforts(&running);
    assert_eq!(names, ["Low", "Medium", "High"]);
    assert_eq!((default.as_str(), chosen.as_str()), ("Medium", ""));
    let modes = [
        PermissionMode::Manual,
        PermissionMode::AcceptEdits,
        PermissionMode::Plan,
        PermissionMode::Auto,
    ];
    assert!(matches!(
        &launch(&running).modes,
        Setting::Known { choices, default: Some(PermissionMode::Manual), chosen: None }
            if *choices == modes
    ));
}

#[test]
fn nothing_is_said_about_what_was_not_chosen() {
    let mut running = filling();
    start(&mut running);
    let started = asked(&running, "agent.start").remove(0);
    for choice in ["model", "effort", "permission_mode"] {
        assert_eq!(started[choice], Value::Null, "{choice}");
    }
}

#[test]
fn what_was_chosen_is_what_starts() {
    let mut running = filling();
    choose_model(&mut running, "Opus");
    choose_effort(&mut running, "Max");
    act(
        &mut running,
        NewChatAct::ChooseMode(Some(PermissionMode::Plan)),
    );
    start(&mut running);
    let started = asked(&running, "agent.start").remove(0);
    assert_eq!(started["model"], "opus");
    assert_eq!(started["effort"], "max");
    assert_eq!(started["permission_mode"], "plan");
}

#[test]
fn an_effort_the_model_does_not_have_is_dropped() {
    let mut running = filling();
    choose_effort(&mut running, "High");
    choose_model(&mut running, "Opus");
    assert_eq!(efforts(&running).2, "High");
    choose_effort(&mut running, "Max");
    act(&mut running, NewChatAct::ChooseModel(None));
    assert_eq!(efforts(&running).2, "");
    choose_model(&mut running, "Haiku");
    assert!(matches!(launch(&running).efforts, Setting::NotOffered));
}

#[test]
fn another_agent_has_its_own_choices() {
    let mut running = filling();
    choose_model(&mut running, "Opus");
    act(
        &mut running,
        NewChatAct::ChooseMode(Some(PermissionMode::Plan)),
    );
    choose_agent(&mut running, "Codex");
    assert!(matches!(launch(&running).models, Setting::NotOffered));
    assert!(matches!(launch(&running).modes, Setting::NotOffered));
    start(&mut running);
    let started = asked(&running, "agent.start").remove(0);
    assert_eq!(started["kind"], "codex");
    assert_eq!(started["model"], Value::Null);
    assert_eq!(started["permission_mode"], Value::Null);
}

#[test]
fn an_old_host_says_it_needs_an_update_but_still_starts() {
    let mut running = filling_on(|running| {
        running.computer.host.lacks("launch_permission_modes");
    });
    assert_eq!(models(&running).1, "Sonnet");
    assert!(matches!(launch(&running).modes, Setting::HostTooOld));
    start(&mut running);
    assert_eq!(running.opened(), Some("made-1"));
}

#[test]
fn a_host_too_old_for_models_says_so() {
    let running = filling_on(|running| {
        running.computer.host.lacks("agent_launch_options");
        running.computer.host.lacks("launch_permission_modes");
    });
    assert!(matches!(launch(&running).models, Setting::HostTooOld));
    assert!(matches!(launch(&running).efforts, Setting::NotOffered));
    assert!(form(&running).can_start());
}

#[test]
fn a_chat_can_start_before_the_choices_are_read() {
    let mut running = filling_on(|running| {
        running
            .computer
            .host
            .does_not_answer("agent.launch_options");
    });
    assert!(matches!(launch(&running).models, Setting::Loading));
    assert!(form(&running).can_start());
    start(&mut running);
    assert_eq!(running.opened(), Some("made-1"));
}

#[test]
fn a_choice_the_host_no_longer_offers_is_told_and_dropped() {
    let mut running = filling();
    choose_model(&mut running, "Opus");
    let host = &running.computer.host;
    let mut offers = claude_offers();
    offers["models"].as_array_mut().unwrap().remove(1);
    host.offers_for("claude", offers);
    let refusal = json!({"type": "error", "code": "value_not_offered", "message": "?"});
    host.refuses_to("agent.start", Some(refusal));
    start(&mut running);
    assert_eq!(
        form(&running).stage,
        NewChatStage::NotStarted(NotStarted::ChoiceNotOffered)
    );
    let (names, _, chosen) = models(&running);
    assert_eq!(names, ["Sonnet", "Haiku"]);
    assert_eq!(chosen, "");
}

#[test]
fn a_tab_with_only_a_terminal_opens_its_terminal() {
    let mut running = only_a_terminal();
    let shown = terminal(&running).expect("終端機");
    assert_eq!(shown.host_name, "Studio Mac");
    assert!(shown.workspace == named("payments"));
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
    let host = &running.computer.host;
    assert_eq!(host.terminal().targets(), ["made-1-pane"]);
    assert!(asked(&running, "agent.start").is_empty());
    assert!(host.closed_tabs().is_empty());
    running
        .desktop
        .terminal_mut(&Viewer::Main)
        .expect("終端機")
        .type_text("ls\r");
    running.settle();
    assert_eq!(running.computer.host.terminal().typed(), "ls\r");
}

#[test]
fn only_a_terminal_has_no_choices_for_an_agent() {
    let mut running = filling_on(|running| running.computer.host.has_agents([]));
    assert_eq!(form(&running).barrier, Some(Barrier::NoAgents));
    act(&mut running, NewChatAct::ChooseOnlyATerminal);
    let new_chat = form(&running);
    assert!(new_chat.is_only_a_terminal());
    assert!(new_chat.launch.is_none());
    assert_eq!(new_chat.barrier, None);
    assert!(new_chat.can_start());
}

#[test]
fn a_terminal_can_open_in_a_new_workspace() {
    let mut running = filling();
    act(&mut running, NewChatAct::ChooseOnlyATerminal);
    use_folder(&mut running, "/home/ada/code");
    start(&mut running);
    assert!(terminal(&running).expect("終端機").workspace == named("code"));
}

#[test]
fn going_to_a_chat_leaves_the_terminal_running_on_the_host() {
    let mut running = only_a_terminal();
    running.apply(Action::OpenChat(running.key("refunds")));
    assert!(terminal(&running).is_none());
    assert_eq!(running.opened(), Some("refunds"));
    assert_eq!(running.state().terminal(), None);
    assert!(running.computer.host.closed_tabs().is_empty());
}

#[test]
fn a_new_chat_that_is_left_goes_back_to_the_terminal() {
    let mut running = only_a_terminal();
    running.apply(Action::NewChat);
    assert!(terminal(&running).is_none());
    act(&mut running, NewChatAct::Leave);
    assert!(terminal(&running).is_some());
}

#[test]
fn a_terminal_in_use_elsewhere_can_be_taken_over() {
    let mut running = filling();
    running.computer.host.terminal().is_in_use();
    act(&mut running, NewChatAct::ChooseOnlyATerminal);
    start(&mut running);
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminal(SIZE)));
    running.settle();
    assert_eq!(
        running.state().terminal(),
        Some(TerminalStatus::Ended(TerminalEnd::InUse))
    );
    running.apply(Action::InView(Viewer::Main, ViewAct::TakeOverTerminal));
    running.settle();
    assert_eq!(running.computer.host.terminal().taken_over(), 1);
    assert_eq!(running.state().terminal(), Some(TerminalStatus::Open));
}

#[test]
fn a_removed_host_takes_its_terminal_along() {
    let mut running = only_a_terminal();
    running.remove_first();
    assert!(terminal(&running).is_none());
}

#[test]
fn a_terminal_nobody_wanted_in_the_end_is_closed() {
    let mut running = filling();
    act(&mut running, NewChatAct::ChooseOnlyATerminal);
    running.desktop.apply(Action::OnNewChat(NewChatAct::Start));
    running.apply(Action::OpenChat(running.key("refunds")));
    running.settle();
    running.settle();
    assert!(form(&running).asks_before_leaving);
    act(&mut running, NewChatAct::Abandon);
    running.settle();
    assert_eq!(running.opened(), Some("refunds"));
    assert_eq!(running.computer.host.closed_tabs(), ["made-1"]);
}

#[test]
fn a_terminal_in_the_home_folder_says_where_it_is() {
    let mut running = filling();
    act(&mut running, NewChatAct::ChooseOnlyATerminal);
    act(&mut running, NewChatAct::PickAFolder);
    on_folders(&mut running, FolderAct::Use);
    start(&mut running);
    assert!(terminal(&running).expect("終端機").workspace == FolderName::Home);
}

#[test]
fn choices_that_cannot_be_read_are_told_and_read_again() {
    let mut running = filling_on(|running| {
        let refusal = json!({"type": "error", "code": "internal_error", "message": "?"});
        let host = &running.computer.host;
        host.refuses_to("agent.launch_options", Some(refusal));
    });
    assert!(matches!(
        launch(&running).modes,
        Setting::Unreadable { chosen: None }
    ));
    assert!(matches!(
        launch(&running).models,
        Setting::Unreadable { chosen: None }
    ));
    assert!(form(&running).can_start());
    let host = running.computer.host.clone();
    host.refuses_to("agent.launch_options", None);
    running.wait(10);
    running.settle();
    assert_eq!(models(&running).1, "Sonnet");
}

#[test]
fn what_was_chosen_stays_when_the_choices_cannot_be_read_again() {
    let mut running = filling();
    let plan = PermissionMode::Plan;
    act(&mut running, NewChatAct::ChooseMode(Some(plan)));
    let host = running.computer.host.clone();
    let refusal = |code: &str| Some(json!({"type": "error", "code": code, "message": "?"}));
    host.refuses_to("agent.start", refusal("value_not_offered"));
    host.refuses_to("agent.launch_options", refusal("internal_error"));
    start(&mut running);
    assert!(matches!(
        launch(&running).modes,
        Setting::Unreadable {
            chosen: Some(PermissionMode::Plan)
        }
    ));
    host.refuses_to("agent.start", None);
    start(&mut running);
    let started = asked(&running, "agent.start").pop().unwrap();
    assert_eq!(started["permission_mode"], "plan");
}

#[test]
fn a_refused_choice_can_be_taken_back_while_the_choices_cannot_be_read() {
    let mut running = filling();
    let plan = PermissionMode::Plan;
    act(&mut running, NewChatAct::ChooseMode(Some(plan)));
    let host = running.computer.host.clone();
    let refusal = |code: &str| Some(json!({"type": "error", "code": code, "message": "?"}));
    host.refuses_to("agent.start", refusal("value_not_offered"));
    host.refuses_to("agent.launch_options", refusal("internal_error"));
    start(&mut running);
    act(&mut running, NewChatAct::ChooseMode(None));
    host.refuses_to("agent.start", None);
    start(&mut running);
    let started = asked(&running, "agent.start").pop().unwrap();
    assert_eq!(started["permission_mode"], Value::Null);
}

#[test]
fn the_folder_above_one_that_went_away_can_be_opened() {
    let mut running = filling();
    use_folder(&mut running, "/home/ada/code");
    let refusal = json!({"type": "error", "code": "directory_not_found", "message": "?"});
    let host = running.computer.host.clone();
    host.refuses_to("directory.list", Some(refusal));
    act(&mut running, NewChatAct::PickAFolder);
    assert_eq!(folders(&running).trouble, Some(FolderTrouble::Gone));
    assert_eq!(folders(&running).above.as_deref(), Some("/home/ada"));
}

#[test]
fn folders_of_a_host_that_is_away_say_so() {
    let mut running = picking();
    running.computer.host.goes_offline();
    running.settle();
    open(&mut running, "/home/ada/code");
    assert_eq!(folders(&running).trouble, Some(FolderTrouble::Offline));
    assert!(!folders(&running).is_loading);
    running.computer.host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(names(&running), ["catalog", "ledger", "refund-tools"]);
}

#[test]
fn an_effort_the_host_may_override_is_told_once_chosen() {
    let mut running = filling_on(|running| {
        let mut offers = claude_offers();
        offers["effort_may_be_ignored"] = true.into();
        running.computer.host.offers_for("claude", offers);
    });
    assert!(!launch(&running).effort_may_be_ignored);
    choose_effort(&mut running, "High");
    assert!(launch(&running).effort_may_be_ignored);
}

#[test]
fn an_empty_folder_can_be_used() {
    let mut running = picking();
    let music = FolderAct::Open("/home/ada/music".into());
    act(&mut running, NewChatAct::OnFolders(music));
    let picker = form(&running).folders.as_ref().expect("正在選資料夾");
    assert!(picker.folders.is_empty());
    act(&mut running, NewChatAct::OnFolders(FolderAct::Use));
    assert!(form(&running).place_name() == Some(FolderName::Named("music".into())));
}
