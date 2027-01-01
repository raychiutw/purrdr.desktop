use crate::support;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Role, TestAppContext};
use purrdr_desktop::{MenuLine, System};
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{
    Computer, FakeOtherChat, FakeProject, FakeSource, FakeTool, Herdr, chat_fields, refused,
};
use serde_json::{Value, json};
use support::{Notices, SELECT_ALL, Screen, pair, strike, type_text};

type Source = (&'static str, &'static str);

const SOURCES: [Source; 2] = [("nestor", "Nestor"), ("quill", "Quill")];
const PLUS: &str = "new-chat-from-sidebar";
const START: &str = "start-new-item";
const CREATE: &str = "agent_source.create";
const NEW: &str = if cfg!(target_os = "macos") {
    "cmd-n"
} else {
    "ctrl-n"
};

fn with(tools: impl IntoIterator<Item = FakeTool>, herdr: Herdr, (id, name): Source) -> Computer {
    let computer = Computer::new();
    let host = &computer.host;
    host.upkeep().tells_what_can_be_created();
    host.upkeep().has_tools(tools);
    host.herdr(herdr);
    host.has_sources([FakeSource::new(id, name)]);
    host.has_projects([
        FakeProject::new("p1", "payments", "/home/ada/payments").workspace("w1", "main"),
        FakeProject::new("p2", "catalog", "/home/ada/catalog"),
    ]);
    host.has_bots([("b1", "Reviewer"), ("b2", "Scribe")]);
    host.shows_elsewhere([FakeOtherChat::new(id, "a1", "Ledger totals")]);
    computer
}

fn on(computer: Computer, system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    screen.resize_to(1080., 1400.);
    pair(&mut screen);
    screen.computer.host.approve();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    screen.press(SELECT_ALL);
    type_text(&mut screen, "Studio Mac");
    let main = screen.main;
    let works = screen.has(main, "show-chats");
    screen.click(main, if works { "show-chats" } else { "set-up-later" });
    if screen.has(main, "not-now") {
        screen.click(main, "not-now");
    }
    screen.step(main, |window, _| window.activate_window());
    screen
}

fn beside_herdr(source: Source, system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let tool = FakeTool::new(source.0, source.1);
    let computer = with([FakeTool::HERDR, tool], Herdr::Running, source);
    on(computer, system, cx)
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn says(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    let found = screen.step(main, |window, _| window.find_all_by_label(label));
    !found.is_empty()
}

fn click(screen: &mut Screen, id: &'static str) {
    let main = screen.main;
    screen.click(main, id);
}

fn has(screen: &mut Screen, id: &'static str) -> bool {
    let main = screen.main;
    screen.has(main, id)
}

fn is_off(screen: &mut Screen, id: &'static str) -> bool {
    let main = screen.main;
    screen.find(main, id).disabled() == Some(true)
}

fn label(screen: &mut Screen, id: &'static str) -> String {
    let main = screen.main;
    let found = screen.find(main, id);
    found.label().unwrap_or_default().to_owned()
}

fn is_told(screen: &mut Screen, title: &str, told: &str) -> bool {
    let main = screen.main;
    let status = screen.find(main, "new-item-status");
    assert_eq!(status.role(), Some(Role::Status));
    let said = status.label().unwrap_or_default().to_owned();
    assert_eq!(said, format!("{title} {told}"));
    true
}

fn opening<'a>(source: Source, item: &str, cx: &'a mut TestAppContext) -> Screen<'a> {
    let mut screen = beside_herdr(source, System::Mac, cx);
    let main = screen.main;
    click(&mut screen, PLUS);
    screen.pick(main, item);
    screen.settle();
    screen
}

fn pictured(name: &str, symbol: &'static str, shows_new_keys: bool) -> MenuLine {
    MenuLine::Pictured {
        name: name.into(),
        symbol,
        shows_new_keys,
        is_disabled: false,
    }
}

fn told(name: &str) -> MenuLine {
    MenuLine::Choice {
        name: name.into(),
        detail: None,
        mark: None,
        is_checked: false,
        is_disabled: true,
    }
}

fn the_menu_lists_every_tool(source: Source, cx: &mut TestAppContext) {
    let mut screen = beside_herdr(source, System::Mac, cx);
    assert_eq!(label(&mut screen, PLUS), "New");
    click(&mut screen, PLUS);
    let lines = [
        MenuLine::Heading("herdr".into()),
        pictured("New Chat", "bubble.left", true),
        MenuLine::Separator,
        MenuLine::Heading(source.1.into()),
        pictured("New in Project…", "folder", false),
        pictured("New Bot…", "person.crop.circle", false),
        pictured("New Bot Group…", "person.3", false),
    ];
    assert_eq!(screen.panels.menu(), Some(lines.to_vec()));
    let main = screen.main;
    screen.pick(main, "New Bot…");
    assert!(shows(&mut screen, "New Bot"));
    assert!(has(&mut screen, "new-item-name"));
}

#[gpui_kit::test]
fn the_plus_menu_lists_what_each_tool_can_make(cx: &mut TestAppContext) {
    the_menu_lists_every_tool(SOURCES[0], cx);
}

#[gpui_kit::test]
fn the_plus_menu_does_not_know_the_tools_by_name(cx: &mut TestAppContext) {
    the_menu_lists_every_tool(SOURCES[1], cx);
}

#[gpui_kit::test]
fn a_single_kind_opens_without_a_menu(cx: &mut TestAppContext) {
    let source = SOURCES[0];
    let tool = FakeTool::new(source.0, source.1).creates(&["project"]);
    let computer = with([tool], Herdr::NotInstalled, source);
    let mut screen = on(computer, System::Mac, cx);
    click(&mut screen, PLUS);
    assert_eq!(screen.panels.menu(), None);
    assert!(shows(&mut screen, "New in Project"));
    click(&mut screen, "leave-new-item");
    assert!(!has(&mut screen, START));
    screen.press("cmd-n");
    assert!(has(&mut screen, START));
}

#[gpui_kit::test]
fn the_file_menu_offers_the_same(cx: &mut TestAppContext) {
    let mut screen = beside_herdr(SOURCES[0], System::Mac, cx);
    for (item, title) in [
        ("New in Project…", "New in Project"),
        ("New Bot…", "New Bot"),
        ("New Bot Group…", "New Bot Group"),
    ] {
        screen.choose(item);
        assert!(shows(&mut screen, title));
        assert!(has(&mut screen, START));
    }
}

#[gpui_kit::test]
fn other_systems_show_the_same_menu(cx: &mut TestAppContext) {
    let mut screen = beside_herdr(SOURCES[0], System::Windows, cx);
    let main = screen.main;
    click(&mut screen, PLUS);
    assert!(shows(&mut screen, "New Chat"));
    screen.click_label(main, "New Bot Group…");
    assert!(shows(&mut screen, "New Bot Group"));
    assert!(shows(&mut screen, "0 selected"));
}

#[gpui_kit::test]
fn a_host_that_makes_nothing_says_so_in_the_menu(cx: &mut TestAppContext) {
    let source = SOURCES[0];
    let tool = FakeTool::new(source.0, source.1).state("not_paired");
    let computer = with([tool.creates(&[])], Herdr::NotInstalled, source);
    let mut screen = on(computer, System::Mac, cx);
    let main = screen.main;
    click(&mut screen, PLUS);
    let lines = screen.panels.menu().expect("選單");
    assert_eq!(lines[0], told("No working tool on Host"));
    screen.pick(main, "Choose a Tool…");
    assert!(screen.other_window().is_some());
}

fn a_chat_starts_in_a_project(source: Source, cx: &mut TestAppContext) {
    let mut screen = opening(source, "New in Project…", cx);
    let main = screen.main;
    type_text(&mut screen, "Check the refunds");
    for (id, expected) in [
        ("new-item-host", "Host: Studio Mac"),
        ("new-item-project", "Project: payments"),
        ("new-item-worktree", "Worktree: New Worktree"),
        ("new-item-agent", "Agent: Claude Code"),
        ("new-item-opening", "Open In: Chat View"),
    ] {
        assert_eq!(label(&mut screen, id), expected);
    }
    click(&mut screen, "new-item-worktree");
    screen.pick(main, "main");
    assert_eq!(label(&mut screen, "new-item-worktree"), "Worktree: main");
    click(&mut screen, "new-item-model");
    screen.pick(main, "Haiku");
    assert!(!has(&mut screen, "new-item-effort"));
    click(&mut screen, START);
    screen.settle();
    assert!(!has(&mut screen, START));
    let asked = screen.computer.host.asked_to(CREATE);
    assert_eq!(asked[0]["project"]["workspace_id"], "w1");
    assert_eq!(asked[0]["project"]["model"], "haiku");
    assert_eq!(asked[0]["project"]["first_message"], "Check the refunds");
}

#[gpui_kit::test]
fn a_chat_is_started_in_a_project(cx: &mut TestAppContext) {
    a_chat_starts_in_a_project(SOURCES[0], cx);
}

#[gpui_kit::test]
fn a_chat_is_started_the_same_in_another_tool(cx: &mut TestAppContext) {
    a_chat_starts_in_a_project(SOURCES[1], cx);
}

#[gpui_kit::test]
fn a_chat_in_a_project_is_started_with_the_keyboard(cx: &mut TestAppContext) {
    let source = SOURCES[0];
    let tool = FakeTool::new(source.0, source.1);
    let mut screen = on(
        with([tool], Herdr::NotInstalled, source),
        System::CURRENT,
        cx,
    );
    let main = screen.main;
    screen.press(NEW);
    type_text(&mut screen, "Check the refunds");
    for id in [
        "new-item-model",
        "new-item-opening",
        "new-item-agent",
        "new-item-worktree",
        "new-item-project",
        "new-item-host",
    ] {
        let mut steps = 0;
        while screen.find(main, id).focused() != Some(true) {
            screen.press("shift-tab");
            steps += 1;
            assert!(steps < 12, "走不到 {id}");
        }
    }
    while !has(&mut screen, START) || screen.find(main, START).focused() != Some(true) {
        screen.press("tab");
    }
    assert!(!is_off(&mut screen, START));
    strike(&mut screen, "enter");
    screen.settle();
    assert_eq!(screen.computer.host.asked_to(CREATE).len(), 1);
}

#[gpui_kit::test]
fn a_worktree_without_its_agent_can_be_tried_again(cx: &mut TestAppContext) {
    let mut screen = opening(SOURCES[0], "New in Project…", cx);
    screen.computer.host.answers_new_with(json!({
        "outcome": "workspace_only", "workspace_id": "w1", "reason": "agent_not_installed",
    }));
    click(&mut screen, START);
    screen.settle();
    is_told(
        &mut screen,
        "The Worktree Is Ready, but Claude Code Didn’t Start",
        "Install it on the host, or choose another agent. Everything else you entered is still here. The worktree main stays. Try Again only starts the agent and doesn’t create another one.",
    );
    assert!(!has(&mut screen, START));
    click(&mut screen, "start-agent-again");
    screen.settle();
    assert!(!has(&mut screen, "new-item-status"));
    let asked = screen.computer.host.asked_to(CREATE);
    assert_eq!(asked[1]["project"]["workspace_id"], "w1");
}

#[gpui_kit::test]
fn an_unknown_outcome_leads_to_the_list(cx: &mut TestAppContext) {
    let mut screen = opening(SOURCES[0], "New in Project…", cx);
    let unconfirmed = json!({"outcome": "unconfirmed"});
    screen.computer.host.answers_new_with(unconfirmed);
    click(&mut screen, START);
    screen.settle();
    is_told(
        &mut screen,
        "Not Sure It Was Created",
        "The connection dropped before the host answered. Look at the list, or try again. Trying again doesn’t create a second one.",
    );
    assert!(!has(&mut screen, START));
    click(&mut screen, "show-list");
    assert!(has(&mut screen, START));
    assert_eq!(screen.computer.host.asked_to(CREATE).len(), 1);
}

#[gpui_kit::test]
fn a_message_that_was_left_goes_to_the_message_box(cx: &mut TestAppContext) {
    let source = SOURCES[0];
    let mut screen = opening(source, "New in Project…", cx);
    let host = screen.computer.host.clone();
    host.shows_elsewhere([
        FakeOtherChat::new(source.0, "a1", "Ledger totals"),
        FakeOtherChat::new(source.0, "late", "payments").can(&["read", "send"]),
    ]);
    host.answers_new_with(json!({
        "outcome": "created", "conversation": format!("{}:late", source.0),
        "workspace_id": "w9", "first_message": "not_delivered",
    }));
    type_text(&mut screen, "Check the refunds");
    click(&mut screen, START);
    screen.settle();
    is_told(
        &mut screen,
        "The First Message Wasn’t Delivered",
        "The chat is ready. Your message is in the message box, so you can send it again.",
    );
    click(&mut screen, "open-new-chat");
    screen.settle();
    let composer = screen.look_up("Message Claude Code");
    assert_eq!(composer.value(), Some("Check the refunds"));
    assert_eq!(composer.focused(), Some(true));
}

#[gpui_kit::test]
fn a_bot_that_is_refused_keeps_its_name(cx: &mut TestAppContext) {
    let mut screen = opening(SOURCES[0], "New Bot…", cx);
    let main = screen.main;
    assert!(is_off(&mut screen, START));
    assert!(shows(
        &mut screen,
        "With a project, the bot can use what’s in it. Without one, it works in its own folder."
    ));
    assert_eq!(
        label(&mut screen, "new-item-project"),
        "Project (Optional): None"
    );
    type_text(&mut screen, "Reviewer");
    let host = screen.computer.host.clone();
    host.answers_new_with(refused("name_taken"));
    screen.press("enter");
    screen.settle();
    is_told(
        &mut screen,
        "There’s Already a Bot Named “Reviewer”",
        "Choose another name. Everything else you entered is still here.",
    );
    let name = screen.find(main, "new-item-name");
    assert_eq!(name.value(), Some("Reviewer"));
    type_text(&mut screen, " two");
    screen.press("enter");
    screen.settle();
    assert!(!has(&mut screen, START));
    assert_eq!(host.asked_to(CREATE)[1]["bot"]["name"], "Reviewer two");
}

#[gpui_kit::test]
fn bots_that_are_turned_off_are_told_before_anything_is_filled_in(cx: &mut TestAppContext) {
    let source = SOURCES[0];
    let mut screen = opening(source, "New Bot…", cx);
    let main = screen.main;
    let tool = FakeTool::new(source.0, source.1).creates(&["project"]);
    let tool = tool.cannot_create(&[("bot", "turned_off")]);
    let host = screen.computer.host.clone();
    host.upkeep().has_tools([FakeTool::HERDR, tool]);
    click(&mut screen, "new-item-host");
    screen.pick(main, "Studio Mac");
    screen.settle();
    is_told(
        &mut screen,
        "Bots Are Turned Off in Nestor on Studio Mac",
        "Turn them on in Nestor’s settings on the host, then try again.",
    );
    assert!(!has(&mut screen, "new-item-name"));
    assert!(is_off(&mut screen, START));
}

#[gpui_kit::test]
fn members_are_chosen_with_check_boxes(cx: &mut TestAppContext) {
    let mut screen = opening(SOURCES[0], "New Bot Group…", cx);
    let main = screen.main;
    type_text(&mut screen, "Release crew");
    assert!(is_off(&mut screen, START));
    assert!(shows(&mut screen, "No members selected yet."));
    screen.click(main, ("new-item-member", 1_usize));
    let member = screen.find(main, ("new-item-member", 1_usize));
    assert_eq!(member.role(), Some(Role::CheckBox));
    assert!(shows(&mut screen, "1 selected"));
    click(&mut screen, START);
    screen.settle();
    let asked = screen.computer.host.asked_to(CREATE);
    assert_eq!(asked[0]["bot_group"]["bot_ids"], json!(["b2"]));
    assert!(!has(&mut screen, START));
}

#[gpui_kit::test]
fn bots_with_the_same_name_are_told_apart_by_their_project(cx: &mut TestAppContext) {
    let computer = with(
        [FakeTool::HERDR, FakeTool::new("nestor", "Nestor")],
        Herdr::Running,
        SOURCES[0],
    );
    computer.host.lists_bots(json!([
        {"id": "b1", "name": "Reviewer", "agent": "claude", "project": "payments"},
        {"id": "b2", "name": "Reviewer", "agent": "claude"},
        {"id": "b3", "name": "Reviewer", "project": "docs"},
    ]));
    let mut screen = on(computer, System::Mac, cx);
    let main = screen.main;
    click(&mut screen, PLUS);
    screen.pick(main, "New Bot Group…");
    screen.settle();
    let read = screen.read_by_screen_reader(main);
    let told = |wanted: &str| read.iter().any(|text| text == wanted);
    assert!(told("payments · Claude Code"), "{read:?}");
    assert!(told("Claude Code") && told("docs"), "{read:?}");
}

#[gpui_kit::test]
fn a_group_without_bots_starts_with_a_bot(cx: &mut TestAppContext) {
    let source = SOURCES[0];
    let mut screen = beside_herdr(source, System::Mac, cx);
    let main = screen.main;
    screen.computer.host.has_bots([]);
    click(&mut screen, PLUS);
    screen.pick(main, "New Bot Group…");
    is_told(
        &mut screen,
        "Add a Bot First",
        "A bot group needs at least one bot.",
    );
    click(&mut screen, "add-a-bot-first");
    screen.settle();
    assert!(shows(&mut screen, "New Bot"));
}

fn adds_a_folder(source: Source, cx: &mut TestAppContext) {
    let mut screen = opening(source, "New in Project…", cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.has_folders("/home/ada", ["billing", "payments"]);
    click(&mut screen, "new-item-project");
    screen.pick(main, "Add Another Folder…");
    let told = format!(
        "The folder you choose is added to {} as a project.",
        source.1
    );
    assert!(shows(&mut screen, &told));
    click(&mut screen, "new-folder-for-project");
    assert!(is_off(&mut screen, "create-folder"));
    host.managed_files().has_folder("/home/ada/billing");
    type_text(&mut screen, "billing");
    screen.press("enter");
    screen.settle();
    assert!(has(&mut screen, "new-folder-name"));
    host.has_folders("/home/ada", ["billing", "billing-2", "payments"]);
    type_text(&mut screen, "-2");
    screen.press("enter");
    screen.settle();
    assert!(!has(&mut screen, "new-folder-name"));
    screen.click_label(main, "Add");
    screen.settle();
    assert_eq!(label(&mut screen, "new-item-project"), "Project: billing-2");
    let asked = host.asked_to("agent_source.add_project");
    assert_eq!(asked[0]["path"], "/home/ada/billing-2");
}

#[gpui_kit::test]
fn a_new_folder_becomes_a_project(cx: &mut TestAppContext) {
    adds_a_folder(SOURCES[0], cx);
}

#[gpui_kit::test]
fn a_new_folder_becomes_a_project_of_any_tool(cx: &mut TestAppContext) {
    adds_a_folder(SOURCES[1], cx);
}

#[gpui_kit::test]
fn what_was_filled_in_is_not_lost_without_asking(cx: &mut TestAppContext) {
    let mut screen = opening(SOURCES[0], "New Bot…", cx);
    let main = screen.main;
    type_text(&mut screen, "Reviewer");
    click(&mut screen, "leave-new-item");
    assert!(screen.is_asked(main, "Discard This?"));
    screen.answer(main, false);
    assert!(has(&mut screen, START));
    click(&mut screen, "leave-new-item");
    screen.answer(main, true);
    assert!(!has(&mut screen, START));
}

#[gpui_kit::test]
fn everything_is_told_in_chinese_too(cx: &mut TestAppContext) {
    let source = SOURCES[0];
    let tool = FakeTool::new(source.0, source.1);
    let computer = with([FakeTool::HERDR, tool], Herdr::Running, source);
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    let mut screen = on(computer, System::Mac, cx);
    let main = screen.main;
    click(&mut screen, PLUS);
    screen.pick(main, "在專案中新增⋯");
    for (id, expected) in [
        ("new-item-project", "專案: payments"),
        ("new-item-worktree", "工作區: 新的工作區"),
        ("new-item-opening", "打開方式: 聊天畫面"),
    ] {
        assert_eq!(label(&mut screen, id), expected);
    }
}

#[gpui_kit::test]
fn a_secret_in_the_first_message_is_asked_about(cx: &mut TestAppContext) {
    let mut screen = opening(SOURCES[0], "New in Project…", cx);
    type_text(&mut screen, &["AK", "IAZ7Q2M4K9X3W5B8NT"].concat());
    click(&mut screen, START);
    screen.settle();
    assert!(screen.computer.host.asked_to(CREATE).is_empty());
    assert!(shows(&mut screen, "Message May Contain a Secret"));
    click(&mut screen, "back-to-editing");
    assert!(has(&mut screen, START));
    click(&mut screen, START);
    click(&mut screen, "send-anyway");
    screen.settle();
    assert_eq!(screen.computer.host.asked_to(CREATE).len(), 1);
}

#[gpui_kit::test]
fn a_project_that_is_gone_has_to_be_chosen_again(cx: &mut TestAppContext) {
    let mut screen = opening(SOURCES[0], "New in Project…", cx);
    let main = screen.main;
    click(&mut screen, "new-item-project");
    screen.pick(main, "catalog");
    let host = screen.computer.host.clone();
    host.answers_new_with(refused("project_not_found"));
    host.has_projects([
        FakeProject::new("p1", "payments", "/home/ada/payments").workspace("w1", "main")
    ]);
    click(&mut screen, START);
    screen.settle();
    let project = label(&mut screen, "new-item-project");
    assert_eq!(project, "Project: Choose a Project");
    assert!(is_off(&mut screen, START));
    click(&mut screen, "new-item-project");
    screen.pick(main, "payments");
    screen.settle();
    click(&mut screen, "new-item-worktree");
    screen.pick(main, "main");
    host.answers_new_with(refused("workspace_not_found"));
    host.has_projects([FakeProject::new("p1", "payments", "/home/ada/payments")]);
    click(&mut screen, START);
    screen.settle();
    let worktree = label(&mut screen, "new-item-worktree");
    assert_eq!(worktree, "Worktree: Choose a Worktree");
    assert!(is_off(&mut screen, START));
    click(&mut screen, "new-item-worktree");
    screen.pick(main, "New Worktree");
    screen.settle();
    assert!(!is_off(&mut screen, START));
}

#[gpui_kit::test]
fn a_bot_whose_choices_cannot_be_read_says_who_decides(cx: &mut TestAppContext) {
    let mut screen = opening(SOURCES[0], "New Bot…", cx);
    let main = screen.main;
    let told = "Couldn’t load the choices. The tool decides what this bot may do.";
    type_text(&mut screen, "Reviewer");
    assert!(!shows(&mut screen, told));
    let refusal = json!({"type": "error", "code": "agent_source_unavailable"});
    let host = screen.computer.host.clone();
    host.refuses_to("agent_source.create_options", Some(refusal));
    click(&mut screen, "new-item-agent");
    screen.pick(main, "Codex");
    screen.settle();
    assert!(shows(&mut screen, told));
    assert!(!is_off(&mut screen, START));
}

fn plain_chat<'a>(
    fields: Option<Value>,
    language: Language,
    system: System,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let source = SOURCES[0];
    let tool = FakeTool::new(source.0, source.1).creates(&["chat"]);
    let computer = with([tool], Herdr::NotInstalled, source);
    if let Some(fields) = fields {
        computer.host.asks_for_a_chat(fields);
    }
    let language = LanguageChoice::Fixed(language);
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(language));
    let mut screen = on(computer, system, cx);
    screen.press(new_keys(system));
    screen.settle();
    screen
}

fn new_keys(system: System) -> &'static str {
    match system {
        System::Mac => "cmd-n",
        System::Windows | System::Linux => "ctrl-n",
    }
}

#[gpui_kit::test]
fn a_plain_chat_is_started_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = plain_chat(None, Language::English, System::CURRENT, cx);
    let main = screen.main;
    assert!(shows(&mut screen, "New Chat"));
    assert!(!has(&mut screen, "new-item-project"));
    assert!(!has(&mut screen, "new-item-worktree"));
    assert!(!has(&mut screen, "new-item-mode"));
    assert!(says(&mut screen, "First Message (Optional)"));
    type_text(&mut screen, "Explain this error");
    for _ in 0..80 {
        if screen.find(main, START).focused() == Some(true) {
            break;
        }
        screen.press("tab");
    }
    assert_eq!(screen.find(main, START).focused(), Some(true));
    strike(&mut screen, "enter");
    screen.settle();
    assert!(!has(&mut screen, START));
    let asked = screen.computer.host.asked_to(CREATE);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["chat"]["first_message"], "Explain this error");
}

#[gpui_kit::test]
fn the_menu_lists_a_plain_chat_of_another_tool(cx: &mut TestAppContext) {
    let source = SOURCES[1];
    let tool = FakeTool::new(source.0, source.1).creates(&["chat", "project"]);
    let computer = with([tool], Herdr::NotInstalled, source);
    let mut screen = on(computer, System::Mac, cx);
    let main = screen.main;
    click(&mut screen, PLUS);
    let lines = screen.panels.menu().expect("選單");
    let named = lines.iter().map(|line| match line {
        MenuLine::Pictured { name, .. } => name.as_str(),
        _ => "",
    });
    assert_eq!(named.collect::<Vec<_>>(), ["New Chat", "New in Project…"]);
    screen.pick(main, "New Chat");
    screen.settle();
    assert!(has(&mut screen, START));
    assert_eq!(label(&mut screen, "new-item-agent"), "Agent: Claude Code");
}

#[gpui_kit::test]
fn a_first_message_the_host_needs_is_not_called_optional(cx: &mut TestAppContext) {
    let fields = chat_fields(&["first_message"]);
    let mut screen = plain_chat(Some(fields), Language::English, System::Mac, cx);
    assert!(says(&mut screen, "First Message"));
    assert!(!says(&mut screen, "First Message (Optional)"));
    assert!(is_off(&mut screen, START));
    type_text(&mut screen, "Explain this error");
    assert!(!is_off(&mut screen, START));
}

#[gpui_kit::test]
fn a_field_nobody_here_knows_asks_for_a_newer_purrdr(cx: &mut TestAppContext) {
    let fields = json!([
        {"name": "agent", "is_required": true}, {"name": "opening", "is_required": true},
        {"name": "planet", "is_required": true},
    ]);
    let mut screen = plain_chat(Some(fields), Language::English, System::Mac, cx);
    is_told(
        &mut screen,
        "Update Purrdr to Add This Here",
        "Studio Mac asks for something this version doesn’t know. Until then, add it in Nestor on the host.",
    );
    assert!(is_off(&mut screen, START));
}

#[gpui_kit::test]
fn an_unknown_outcome_can_be_tried_again_safely(cx: &mut TestAppContext) {
    let mut screen = plain_chat(None, Language::TraditionalChinese, System::Mac, cx);
    screen.computer.host.loses_answers_to_new(1);
    click(&mut screen, START);
    screen.settle();
    is_told(
        &mut screen,
        "不確定有沒有建立成功",
        "連線在主機回覆前中斷了。請看列表裡有沒有，或再試一次；再試一次不會多出一個。",
    );
    click(&mut screen, "create-item-again");
    screen.settle();
    assert!(!has(&mut screen, "new-item-status"));
    let asked = screen.computer.host.asked_to(CREATE);
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0]["idempotency_key"], asked[1]["idempotency_key"]);
}

#[gpui_kit::test]
fn a_host_without_any_tool_says_so_instead_of_blaming_herdr(cx: &mut TestAppContext) {
    let source = SOURCES[0];
    let tool = FakeTool::new(source.0, source.1).state("not_installed");
    let herdr = FakeTool::HERDR.state("not_installed");
    let tools = [herdr.creates(&[]), tool.creates(&[])];
    let computer = Computer::new();
    computer.host.upkeep().tells_what_can_be_created();
    computer.host.upkeep().has_tools(tools);
    computer.host.herdr(Herdr::NotInstalled);
    let mut screen = on(computer, System::Mac, cx);
    screen.press("cmd-n");
    let main = screen.main;
    assert!(says(&mut screen, "No working tool on Studio Mac"));
    assert!(!says(&mut screen, "herdr Isn’t Responding"));
    screen.click(main, "choose-a-tool");
    assert!(screen.other_window().is_some());
}
