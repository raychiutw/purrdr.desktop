mod support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, ElementId, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeTool, Herdr};
use support::{Notices, Screen, add_host, open_host_page, strike};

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

fn in_chinese(
    tools: impl IntoIterator<Item = FakeTool>,
    system: System,
    cx: &mut TestAppContext,
) -> (Screen<'_>, AnyWindowHandle) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let computer = Computer::new();
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    computer.host.upkeep().has_tools(tools);
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    (screen, settings)
}

fn tab_to(screen: &mut Screen, window: AnyWindowHandle, id: ElementId) {
    for _ in 0..40 {
        if screen.find(window, id.clone()).focused() == Some(true) {
            return;
        }
        screen.press("tab");
    }
    panic!("Tab 到不了 {id:?}");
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
            "Chats you start in {name} show up in the list with your other chats. This page updates by itself.",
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
    let (mut screen, settings) = in_chinese([FakeTool::HERDR, nestor], System::CURRENT, cx);
    tab_to(&mut screen, settings, row(1));
    let nestor = screen.find(settings, row(1));
    assert_eq!(nestor.label(), Some("Nestor, 未安裝"));
    strike(&mut screen, "enter");
    assert!(screen.shows(
        settings,
        "這台主機沒有安裝 Nestor 在主機上安裝 Nestor，再回到這裡配對。"
    ));
}

fn is_paired_by_following_the_steps(
    (id, name): (&'static str, &'static str),
    cx: &mut TestAppContext,
) {
    let tool = FakeTool::new(id, name);
    let (mut screen, settings) = with_tools([tool.state("not_paired")], System::CURRENT, cx);
    screen.click(settings, row(0));
    assert!(screen.shows(settings, &format!("Pair {name}")));
    assert!(screen.shows(settings, "This link works like a password, so don't share it. Nothing shows on screen when you paste it, which is normal. Purrdr never receives the link."));
    for (button, command) in [
        (
            "make-link-command",
            format!("{id} pair --mobile --address 127.0.0.1"),
        ),
        (
            "make-link-on-linux-command",
            format!("{id}-ide pair --mobile --address 127.0.0.1"),
        ),
        ("hand-over-link-command", format!("purrdr {id} connect")),
    ] {
        tab_to(&mut screen, settings, button.into());
        strike(&mut screen, "enter");
        let copied = screen.cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied, Some(command));
    }
    screen.computer.host.upkeep().has_tools([tool]);
    wait(&mut screen, 5);
    assert!(screen.shows(settings, "Status, Paired"));
    assert!(!screen.has(settings, "make-link-command"));
}

#[gpui_kit::test]
fn a_tool_is_paired_by_following_the_steps(cx: &mut TestAppContext) {
    is_paired_by_following_the_steps(TOOLS[0], cx);
}

#[gpui_kit::test]
fn another_tool_is_paired_the_same_way(cx: &mut TestAppContext) {
    is_paired_by_following_the_steps(TOOLS[1], cx);
}

#[gpui_kit::test]
fn a_pairing_that_stopped_working_is_made_again(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor");
    let broken = nestor.state("reconnect_required");
    let (mut screen, settings) = with_tools([broken], System::CURRENT, cx);
    screen.click(settings, row(0));
    assert!(!screen.has(settings, "make-link-command"));
    let button = screen.find(settings, "pair-again");
    assert!(
        button
            .label()
            .is_some_and(|label| label.starts_with("Pair Again"))
    );
    tab_to(&mut screen, settings, "pair-again".into());
    strike(&mut screen, "enter");
    assert!(screen.has(settings, "make-link-command"));
    wait(&mut screen, 5);
    assert!(screen.has(settings, "make-link-command"));
    screen.computer.host.upkeep().has_tools([nestor]);
    wait(&mut screen, 5);
    assert!(screen.shows(settings, "Status, Paired"));
    assert!(!screen.has(settings, "make-link-command"));

    tab_to(&mut screen, settings, "pair-again".into());
    strike(&mut screen, "enter");
    assert!(screen.has(settings, "make-link-command"));
    strike(&mut screen, "enter");
    assert!(!screen.has(settings, "make-link-command"));
}

#[gpui_kit::test]
fn the_steps_name_the_keys_of_a_mac(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor").state("not_paired");
    let (mut screen, settings) = in_chinese([nestor], System::Mac, cx);
    screen.click(settings, row(0));
    for told in [
        "在這台主機上打開 Nestor，開一個新的終端機，貼上這行再按 Return：",
        "拷貝出現的連結。",
        "在同一個終端機貼上這行，按 Return，再貼上剛才的連結：",
    ] {
        assert!(screen.shows(settings, told), "{told}");
    }
}

#[gpui_kit::test]
fn the_steps_name_the_keys_of_windows(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor").state("not_paired");
    let (mut screen, settings) = in_chinese([nestor], System::Windows, cx);
    screen.click(settings, row(0));
    for told in [
        "在這台主機上開啟 Nestor，開一個新的終端機，貼上這行再按 Enter：",
        "複製出現的連結。",
        "在同一個終端機貼上這行，按 Enter，再貼上剛才的連結：",
    ] {
        assert!(screen.shows(settings, told), "{told}");
    }
}

fn copies(screen: &mut Screen, window: AnyWindowHandle, named: &[(&'static str, &str)]) {
    for (button, name) in named {
        assert_eq!(screen.find(window, *button).label(), Some(*name));
    }
}

#[gpui_kit::test]
fn each_copy_button_says_what_it_copies(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor").state("not_paired");
    let (mut screen, settings) = with_tools([nestor], System::CURRENT, cx);
    screen.click(settings, row(0));
    let named = [
        ("make-link-command", "Copy the command for macOS or Windows"),
        ("make-link-on-linux-command", "Copy the command for Linux"),
        ("hand-over-link-command", "Copy the command in step 3"),
    ];
    copies(&mut screen, settings, &named);
    screen.click(settings, "hand-over-link-command");
    let named = [("hand-over-link-command", "Copied"), named[0]];
    copies(&mut screen, settings, &named);
}

#[gpui_kit::test]
fn copy_buttons_are_told_apart_in_chinese_on_a_mac(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor").state("not_paired");
    let (mut screen, settings) = in_chinese([nestor], System::Mac, cx);
    screen.click(settings, row(0));
    let named = [
        ("make-link-command", "拷貝 macOS 或 Windows 主機的指令"),
        ("make-link-on-linux-command", "拷貝 Linux 主機的指令"),
        ("hand-over-link-command", "拷貝第 3 步的指令"),
    ];
    copies(&mut screen, settings, &named);
}

#[gpui_kit::test]
fn copy_buttons_are_told_apart_in_chinese_on_windows(cx: &mut TestAppContext) {
    let nestor = FakeTool::new("nestor", "Nestor").state("not_paired");
    let (mut screen, settings) = in_chinese([nestor], System::Windows, cx);
    screen.click(settings, row(0));
    let named = [
        ("make-link-command", "複製 macOS 或 Windows 主機的指令"),
        ("make-link-on-linux-command", "複製 Linux 主機的指令"),
        ("hand-over-link-command", "複製第 3 步的指令"),
    ];
    copies(&mut screen, settings, &named);
}

#[gpui_kit::test]
fn a_host_that_tells_its_system_gets_one_command(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.runs("linux");
    let nestor = FakeTool::new("nestor", "Nestor").state("not_paired");
    computer.host.upkeep().has_tools([nestor]);
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    screen.click(settings, row(0));
    assert!(!screen.has(settings, "make-link-on-linux-command"));
    let named = [
        ("make-link-command", "Copy the command in step 1"),
        ("hand-over-link-command", "Copy the command in step 3"),
    ];
    copies(&mut screen, settings, &named);
    tab_to(&mut screen, settings, "make-link-command".into());
    strike(&mut screen, "enter");
    let copied = screen.cx.read_from_clipboard().and_then(|item| item.text());
    let command = "nestor-ide pair --mobile --address 127.0.0.1";
    assert_eq!(copied.as_deref(), Some(command));
}
