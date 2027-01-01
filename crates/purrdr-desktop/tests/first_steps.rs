use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeSource, FakeTool, Herdr};
use support::{SELECT_ALL, Screen, add_host, pair, type_text};

const TOOLS: [(&str, &str); 2] = [("nestor", "Nestor"), ("quill", "Quill")];

fn with(herdr: Herdr, tool: FakeTool) -> Computer {
    let computer = Computer::new();
    computer.host.upkeep().tells_what_can_be_created();
    computer.host.upkeep().has_tools([FakeTool::HERDR, tool]);
    computer.host.herdr(herdr);
    computer
}

fn just_added(computer: Computer, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_on(computer, cx);
    screen.resize(1080.);
    pair(&mut screen);
    screen.computer.host.approve();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    screen
}

fn left_for_later(computer: Computer, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = just_added(computer, cx);
    let main = screen.main;
    screen.click(main, "set-up-later");
    if screen.has(main, "not-now") {
        screen.click(main, "not-now");
    }
    screen
}

fn waits(screen: &mut Screen, seconds: u64) {
    screen
        .computer
        .wait(std::time::Duration::from_secs(seconds));
    screen.settle();
}

#[gpui_kit::test]
fn an_empty_list_offers_the_first_chat(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    assert!(screen.shows(main, "No Chats Yet"));
    assert!(screen.shows(main, "No chats yet"));
    screen.click(main, "start-first-chat");
    assert!(screen.has(main, "start-chat"));
}

fn choosing_a_tool((id, name): (&'static str, &'static str), cx: &mut TestAppContext) {
    let tool = FakeTool::new(id, name).state("not_installed");
    let mut screen = just_added(with(Herdr::NotInstalled, tool), cx);
    let main = screen.main;
    assert!(screen.shows(main, "Host Added"));
    assert!(screen.shows(main, "Your chats show up here after you set up a tool"));
    let herdr = "herdr, Purrdr installs it for you. You can start a chat as soon as it’s done.";
    assert!(screen.shows(main, herdr));
    let other = format!("{name}, Install it on the host, then pair it with Purrdr.");
    assert!(screen.shows(main, &other));
    assert!(!screen.has(main, "show-chats"));
    screen.press(SELECT_ALL);
    type_text(&mut screen, "Host mini");
    screen.click(main, "set-up-later");
    if screen.has(main, "not-now") {
        screen.click(main, "not-now");
    }
    assert!(screen.shows(main, "No Tool to Run Agents Yet"));
    assert!(screen.shows(main, "Install a tool on Host mini to get started."));
    assert!(screen.shows(main, "No chats yet"));
    assert!(!screen.shows(main, "Your chats show up here after you set up a tool"));
    screen.click(main, "choose-tool");
    screen.click(main, "leave-tools");
    assert!(screen.shows(main, "No Tool to Run Agents Yet"));
    screen.click(main, "choose-tool");
    assert!(screen.shows(main, "Choose a Tool"));
    assert!(screen.shows(main, "Host: Host mini"));
    assert!(screen.other_window().is_none());
    screen.click(main, ("choose-tool", 1_usize));
    assert!(screen.other_window().is_some());
}

#[gpui_kit::test]
fn a_host_without_a_tool_asks_for_one(cx: &mut TestAppContext) {
    choosing_a_tool(TOOLS[0], cx);
}

#[gpui_kit::test]
fn a_host_without_a_tool_asks_the_same_for_another(cx: &mut TestAppContext) {
    choosing_a_tool(TOOLS[1], cx);
}

#[gpui_kit::test]
fn pairing_the_only_tool_opens_the_chats_by_itself(cx: &mut TestAppContext) {
    let nestor =
        FakeTool::new("nestor", "Nestor").pairs_with("nestor link", "purrdr ade pair nestor");
    let computer = with(Herdr::NotInstalled, nestor.state("not_paired"));
    let mut screen = just_added(computer, cx);
    let main = screen.main;
    assert!(screen.shows(main, "Your chats show up here after you pair Nestor"));
    assert!(screen.shows(main, "Pair Nestor"));
    assert!(!screen.shows(main, "Host Added"));
    assert!(!screen.has(main, "host-name"));
    assert!(screen.has(main, "hand-over-link-command"));
    assert!(screen.shows(main, "The chat list opens by itself once it’s paired."));
    let host = screen.computer.host.clone();
    host.upkeep().has_tools([FakeTool::HERDR, nestor]);
    host.has_sources([FakeSource::new("nestor", "Nestor")]);
    waits(&mut screen, 5);
    assert!(!screen.has(main, "hand-over-link-command"));
    if screen.has(main, "not-now") {
        screen.click(main, "not-now");
    }
    assert!(screen.shows(main, "No Chats Yet"));
}

#[gpui_kit::test]
fn nothing_works_until_one_tool_is_fixed(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor").state("reconnect_required");
    let mut screen = left_for_later(with(Herdr::NotRunning, nestor), cx);
    let main = screen.main;
    assert!(screen.shows(main, "Get One Tool Working First"));
    let why = "herdr isn’t running. Nestor has to be paired again.";
    assert!(screen.shows(main, why));
    screen.click(main, ("set-up-tool", 1_usize));
    let settings = screen.other_window().expect("主機頁開著");
    assert!(screen.shows(settings, "Nestor"));
}

#[gpui_kit::test]
fn a_stopped_herdr_does_not_stop_the_others(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor");
    let computer = with(Herdr::NotRunning, nestor);
    computer
        .host
        .has_sources([FakeSource::new("nestor", "Nestor")]);
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    screen.settle();
    assert!(screen.shows(main, "Studio Mac Is Ready"));
    assert!(screen.has(main, "start-herdr"));
    assert!(!screen.shows(main, "No working tool on Studio Mac"));
}

#[gpui_kit::test]
fn the_next_step_is_told_in_chinese_too(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor").state("not_paired");
    let computer = with(Herdr::NotInstalled, nestor);
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    let mut screen = left_for_later(computer, cx);
    let main = screen.main;
    assert!(screen.shows(main, "Nestor 還沒有配對"));
    let label = match screen.system {
        System::Mac => "配對 Nestor⋯",
        System::Windows | System::Linux => "配對 Nestor…",
    };
    assert!(screen.shows(main, label));
}

#[gpui_kit::test]
fn choosing_a_tool_starts_over_once_a_tool_was_there(cx: &mut TestAppContext) {
    let missing = FakeTool::new("nestor", "Nestor").state("not_installed");
    let mut screen = left_for_later(with(Herdr::NotInstalled, missing), cx);
    let main = screen.main;
    screen.click(main, "choose-tool");
    assert!(screen.shows(main, "Choose a Tool"));
    let host = screen.computer.host.clone();
    let paired = FakeTool::new("nestor", "Nestor").state("not_paired");
    host.upkeep().has_tools([FakeTool::HERDR, paired]);
    waits(&mut screen, 60);
    assert!(screen.shows(main, "Nestor Isn’t Paired Yet"));
    host.upkeep().has_tools([FakeTool::HERDR, missing]);
    waits(&mut screen, 60);
    assert!(screen.shows(main, "No Tool to Run Agents Yet"));
    assert!(!screen.shows(main, "Choose a Tool"));
}

fn is_added(screen: &mut Screen) -> bool {
    let main = screen.main;
    ["show-chats", "set-up-later"]
        .iter()
        .any(|id| screen.has(main, *id))
}

fn starts_working(screen: &mut Screen, tool: FakeTool) {
    let host = screen.computer.host.clone();
    host.upkeep()
        .has_tools([FakeTool::HERDR, tool.state("available")]);
    host.has_sources([FakeSource::new("nestor", "Nestor")]);
    waits(screen, 5);
}

fn goes_on_once_it_works(before: &'static str, cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor");
    let mut screen = just_added(with(Herdr::NotInstalled, nestor.state(before)), cx);
    assert!(is_added(&mut screen));
    starts_working(&mut screen, nestor);
    assert!(!is_added(&mut screen));
}

#[gpui_kit::test]
fn a_tool_that_was_installed_and_paired_goes_on_by_itself(cx: &mut TestAppContext) {
    goes_on_once_it_works("not_installed", cx);
}

#[gpui_kit::test]
fn a_tool_that_was_started_goes_on_by_itself(cx: &mut TestAppContext) {
    goes_on_once_it_works("not_running", cx);
}

#[gpui_kit::test]
fn a_tool_that_was_paired_again_goes_on_by_itself(cx: &mut TestAppContext) {
    goes_on_once_it_works("reconnect_required", cx);
}

#[gpui_kit::test]
fn a_tool_that_worked_from_the_start_waits_for_me(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor");
    let computer = with(Herdr::NotInstalled, nestor);
    let host = computer.host.clone();
    host.has_sources([FakeSource::new("nestor", "Nestor")]);
    let mut screen = just_added(computer, cx);
    waits(&mut screen, 60);
    assert!(is_added(&mut screen));
}

#[gpui_kit::test]
fn a_lost_line_is_not_a_missing_tool_and_goes_on_afterwards(cx: &mut TestAppContext) {
    let nestor =
        FakeTool::new("nestor", "Nestor").pairs_with("nestor link", "purrdr ade pair nestor");
    let computer = with(Herdr::NotInstalled, nestor.state("not_paired"));
    let mut screen = just_added(computer, cx);
    let main = screen.main;
    screen.computer.host.goes_offline();
    waits(&mut screen, 30);
    assert!(is_added(&mut screen));
    assert!(!screen.shows(main, "Your chats show up here after you set up a tool"));
    screen.computer.host.comes_back();
    screen.computer.finish_retries();
    starts_working(&mut screen, nestor);
    assert!(!is_added(&mut screen));
}

#[gpui_kit::test]
fn a_tool_set_up_later_does_not_bring_the_guide_back(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor");
    let computer = with(Herdr::NotInstalled, nestor.state("not_installed"));
    let mut screen = left_for_later(computer, cx);
    let main = screen.main;
    assert!(screen.shows(main, "No Tool to Run Agents Yet"));
    starts_working(&mut screen, nestor);
    assert!(!is_added(&mut screen));
    assert!(screen.shows(main, "No Chats Yet"));
}
