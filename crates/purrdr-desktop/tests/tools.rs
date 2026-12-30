mod support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, ElementId, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeTool, Herdr};
use support::{Screen, add_host, open_host_page, strike};

const TOOLS: [(&str, &str); 2] = [("nestor", "Nestor"), ("quill", "Quill")];

fn row(place: usize) -> ElementId {
    ("open-tool", place).into()
}

fn with_tools(
    tools: impl IntoIterator<Item = FakeTool>,
    system: System,
    cx: &mut TestAppContext,
) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = Screen::open_as(system, cx);
    add_host(&mut screen, "Studio Mac");
    screen.computer.host.upkeep().has_tools(tools);
    let settings = open_host_page(&mut screen);
    (screen, settings)
}

fn wait(screen: &mut Screen, seconds: u64) {
    screen.computer.wait(Duration::from_secs(seconds));
    screen.settle();
}

#[gpui_kit::test]
fn each_tool_has_a_row_with_its_version_or_what_is_missing(cx: &mut TestAppContext) {
    let [nestor, quill] = TOOLS.map(|(id, name)| FakeTool::new(id, name).version("1.4.326"));
    let tools = [
        FakeTool::HERDR,
        nestor,
        quill.state("not_paired"),
        nestor.state("not_installed"),
        nestor.state("not_running"),
    ];
    let (mut screen, settings) = with_tools(tools, System::CURRENT, cx);
    assert!(screen.shows(settings, "ADE"));
    let herdr = screen.find(settings, "open-herdr");
    assert_eq!(herdr.label(), Some("herdr, 0.9.5"));
    for (place, expected) in [
        (1, "Nestor, 1.4.326"),
        (2, "Quill, Not paired"),
        (3, "Nestor, Not installed"),
        (4, "Nestor, 1.4.326 · Not running"),
    ] {
        assert_eq!(screen.find(settings, row(place)).label(), Some(expected));
    }
    assert!(!screen.shows(settings, "Install and pair one to start agents."));
}

#[gpui_kit::test]
fn a_host_with_nothing_set_up_says_what_to_do(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.herdr(Herdr::NotInstalled);
    let missing = FakeTool::new("nestor", "Nestor").state("not_installed");
    computer.host.upkeep().has_tools([FakeTool::HERDR, missing]);
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    assert!(screen.shows(settings, "Install and pair one to start agents."));
}

fn explains_every_state((id, name): (&'static str, &'static str), cx: &mut TestAppContext) {
    let tool = FakeTool::new(id, name).version("1.3.0");
    let (mut screen, settings) = with_tools([tool], System::CURRENT, cx);
    screen.click(settings, row(0));
    assert_eq!(screen.find(settings, "host-name").label(), Some(name));
    for (state, status, told) in [
        (
            "available",
            "Paired",
            "Chats, bots, and bot groups you start in {name} show up in the list with your other chats. This page updates by itself.",
        ),
        (
            "not_installed",
            "Not installed",
            "{name} Isn't Installed on This Host Install {name} on the host, then come back here to pair it.",
        ),
        (
            "not_running",
            "Not running",
            "{name} Isn't Running Open {name} on the host. This page updates by itself.",
        ),
        (
            "reconnect_required",
            "Needs pairing again",
            "{name} Needs to Be Paired Again {name} no longer accepts the old pairing. Go through the steps again.",
        ),
        (
            "unsupported_version",
            "Too old",
            "{name} 1.3.0 Is Too Old Update {name} on the host. Its chats don't show until you do.",
        ),
        (
            "unknown",
            "Unknown",
            "Couldn't Check {name} The host didn't report {name}'s status. It may still be running fine.",
        ),
    ] {
        screen.computer.host.upkeep().has_tools([tool.state(state)]);
        wait(&mut screen, 5);
        assert!(
            screen.shows(settings, &format!("Status, {status}")),
            "{state}"
        );
        let told = told.replace("{name}", name);
        assert!(screen.shows(settings, &told), "{state}");
    }
    screen.computer.host.upkeep().has_tools([tool]);
    screen.click(settings, "check-host-again");
    assert!(screen.shows(settings, "Status, Paired"));
}

#[gpui_kit::test]
fn every_state_is_explained_on_the_page_of_the_tool(cx: &mut TestAppContext) {
    explains_every_state(TOOLS[0], cx);
}

#[gpui_kit::test]
fn another_tool_is_explained_the_same_way(cx: &mut TestAppContext) {
    explains_every_state(TOOLS[1], cx);
}

#[gpui_kit::test]
fn a_host_that_is_away_shows_how_the_tool_was(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor").version("1.4.326");
    let (mut screen, settings) = with_tools([nestor], System::CURRENT, cx);
    screen.click(settings, row(0));
    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    let read = screen.read_by_screen_reader(settings);
    let told = read
        .iter()
        .find(|text| text.starts_with("This Host Isn't Connected It was “Paired” "));
    let told = told.unwrap_or_else(|| panic!("{read:?}"));
    assert!(told.ends_with(". That may have changed."), "{told}");
    screen.click(settings, "leave-host");
    let nestor = screen.find(settings, row(0));
    assert_eq!(nestor.label(), Some("Nestor, Was 1.4.326"));
    assert_eq!(nestor.disabled(), Some(true));
}

#[gpui_kit::test]
fn a_host_service_that_cannot_tell_has_to_be_updated_first(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.upkeep().lacks(["ade_status"]);
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    assert!(screen.has(settings, "open-herdr"));
    assert!(screen.shows(settings, "Update the host service to see the other tools."));
    screen.click(settings, "go-to-host-service");
    let title = screen.find(settings, "host-name");
    assert_eq!(title.label(), Some("Host Service"));
}

#[gpui_kit::test]
fn a_tool_is_opened_with_the_keyboard_and_told_in_chinese(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor").state("not_installed");
    let (mut screen, settings) = with_tools([FakeTool::HERDR, nestor], System::Mac, cx);
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    screen.apply(Action::ChooseLanguage(chinese));
    for _ in 0..40 {
        if screen.find(settings, row(1)).focused() == Some(true) {
            break;
        }
        screen.press("tab");
    }
    let nestor = screen.find(settings, row(1));
    assert_eq!(nestor.label(), Some("Nestor, 未安裝"));
    strike(&mut screen, "enter");
    assert!(screen.shows(
        settings,
        "這台主機沒有安裝 Nestor 在主機上安裝 Nestor，再回到這裡配對。"
    ));
}
