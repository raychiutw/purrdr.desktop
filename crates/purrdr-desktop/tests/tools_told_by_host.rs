use crate::support;

use std::time::Duration;

use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_testing::{
    Computer, FakeChat, FakeMessage, FakeOtherChat, FakeSource, FakeTool, Herdr, approval,
    asked_elsewhere,
};
use serde_json::json;
use support::{
    SELECT_ALL, Screen, in_chinese, mentions, misses, names_host, open_host_page, pair, pick_chat,
    says, strike, tab_until, type_text,
};

const PAIR: &str = "orca link --for purrdr";
const HAND_OVER: &str = "purrdr ade pair orca --stdin";
const NO_TOOL: &str = "沒有能用的工具";
const WARNING: (&str, usize) = ("host-hint", 0);
const TRY_AGAIN: (&str, usize) = ("try-host", 0);
const PAIR_ON_LINUX: &str = "/opt/Orca/orca-ide link --for purrdr";

fn with(tool: FakeTool, cx: &mut TestAppContext) -> Screen<'_> {
    with_on(Computer::new(), System::Mac, tool, cx)
}

fn with_on<'a>(
    computer: Computer,
    system: System,
    tool: FakeTool,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    computer.host.upkeep().has_tools([FakeTool::HERDR, tool]);
    with_its_tools(computer, system, cx)
}

fn with_its_tools(computer: Computer, system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = in_chinese(computer, system, cx);
    joins(&mut screen);
    is_named(&mut screen);
    screen
}

fn joins(screen: &mut Screen) {
    screen.computer.host.upkeep().tells_what_can_be_created();
    pair(screen);
    screen.computer.host.approve();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
}

fn is_named(screen: &mut Screen) {
    let main = screen.main;
    if screen.has(main, "set-up-later") {
        screen.press(SELECT_ALL);
        type_text(screen, "Studio Mac");
        screen.click(main, "set-up-later");
        if screen.has(main, "not-now") {
            screen.click(main, "not-now");
        }
    } else {
        names_host(screen, "Studio Mac");
    }
}

fn orca(state: &'static str) -> FakeTool {
    FakeTool::new("orca", "Orca")
        .state(state)
        .version("1.4.326")
}

fn later(screen: &mut Screen, seconds: u64) {
    screen.computer.wait(Duration::from_secs(seconds));
    screen.settle();
}

fn closes(mut screen: Screen, settings: AnyWindowHandle) {
    screen.close(settings);
    let main = screen.main;
    screen.close(main);
}

#[gpui_kit::test]
fn every_state_has_its_own_words(cx: &mut TestAppContext) {
    let states: [(&str, &[&str]); 5] = [
        (
            "not_installed",
            &[
                "這台主機沒有安裝 Orca",
                "在主機上安裝 Orca，再回到這裡配對。",
            ],
        ),
        (
            "not_running",
            &["Orca 沒在執行", "在主機上打開 Orca，這裡會自己更新。"],
        ),
        (
            "reconnect_required",
            &[
                "Orca 要重新配對",
                "Orca 不再接受原本的配對。請重新做一次配對的步驟。",
                "重新配對",
            ],
        ),
        (
            "unsupported_version",
            &["Orca 1.4.326 太舊", "更新前看不到 Orca 的聊天。"],
        ),
        (
            "unknown",
            &[
                "無法確認 Orca 的狀態",
                "主機沒有回報 Orca 的狀態。它可能仍在正常執行。",
                "重新檢查",
            ],
        ),
    ];
    let mut missing = Vec::new();
    for (state, told) in states {
        let mut screen = with(orca(state), cx);
        let settings = open_host_page(&mut screen);
        screen.click(settings, ("open-tool", 1_usize));
        missing.extend(misses(&mut screen, settings, told));
        if state == "unknown" {
            assert!(!mentions(&mut screen, settings, "沒有安裝"));
        }
        closes(screen, settings);
    }
    assert_eq!(missing, Vec::<String>::new());
}

fn shows_three_steps(
    system: System,
    os: &'static str,
    command: &'static str,
    cx: &mut TestAppContext,
) {
    let computer = Computer::new();
    computer.host.runs(os);
    let orca = orca("not_paired").pairs_with(command, HAND_OVER);
    let mut screen = with_on(computer, system, orca, cx);
    let settings = open_host_page(&mut screen);
    screen.click(settings, ("open-tool", 1_usize));
    let copies = if system == System::Mac {
        "拷貝"
    } else {
        "複製"
    };
    let told = [
        command,
        HAND_OVER,
        &format!("{copies}出現的連結"),
        "這條連結等於密碼，不要傳給別人。",
        "Purrdr 不會收到這條連結。",
        "配對好之後，這一頁會自己更新。",
    ];
    says(&mut screen, settings, &told);
    for (button, copied) in [
        ("make-link-command", command),
        ("hand-over-link-command", HAND_OVER),
    ] {
        let reached = tab_until(&mut screen, settings, |window| {
            window.find(button).focused() == Some(true)
        });
        assert!(reached, "按 Tab 到不了 {button}");
        strike(&mut screen, "enter");
        let text = screen.cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(text.as_deref(), Some(copied), "{system:?} {os}");
    }
    closes(screen, settings);
}

#[gpui_kit::test]
fn pairing_shows_the_hosts_commands_on_a_mac(cx: &mut TestAppContext) {
    shows_three_steps(System::Mac, "macos", PAIR, cx);
}

#[gpui_kit::test]
fn pairing_shows_the_hosts_commands_on_windows(cx: &mut TestAppContext) {
    shows_three_steps(System::Windows, "linux", PAIR_ON_LINUX, cx);
}

#[gpui_kit::test]
fn pairing_shows_the_hosts_commands_on_linux(cx: &mut TestAppContext) {
    shows_three_steps(System::Linux, "windows", PAIR, cx);
}

#[gpui_kit::test]
fn a_tool_that_cannot_make_anything_explains_why(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.herdr(Herdr::NotInstalled);
    computer.host.has_sources([FakeSource::new("orca", "Orca")]);
    let mut screen = with_on(computer, System::Mac, orca("available").creates(&[]), cx);
    later(&mut screen, 5);
    let main = screen.main;
    screen.click(main, "start-first-chat");
    let told = [
        "Studio Mac 的 Orca 不能新增這一種",
        "可以改選別台主機，或直接在主機上的 Orca 新增。",
    ];
    says(&mut screen, main, &told);
}

fn an_empty_list(herdr: Herdr, state: &'static str, told: &[&str], cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.herdr(herdr);
    let mut screen = with_on(computer, System::Mac, orca(state), cx);
    later(&mut screen, 5);
    let main = screen.main;
    says(&mut screen, main, told);
    for wrong in ["離線", "請在主機安裝 herdr"] {
        assert!(!mentions(&mut screen, main, wrong), "{wrong}");
    }
    has_no_warning(&mut screen);
}

fn has_no_warning(screen: &mut Screen) {
    let main = screen.main;
    assert!(!mentions(screen, main, NO_TOOL));
    assert!(!screen.has(main, WARNING) && !screen.has(main, TRY_AGAIN));
}

#[gpui_kit::test]
fn an_empty_list_with_a_working_tool_offers_a_chat(cx: &mut TestAppContext) {
    let told = [
        "還沒有聊天",
        "從這裡新增一個，或在主機上開始，都會出現在列表。",
        "新增聊天",
    ];
    an_empty_list(Herdr::Running, "available", &told, cx);
}

#[gpui_kit::test]
fn an_empty_list_with_only_an_unpaired_tool_offers_to_pair_it(cx: &mut TestAppContext) {
    let told = [
        "Orca 還沒有配對",
        " 上 Orca 的聊天會出現在這裡。",
        "配對 Orca",
    ];
    an_empty_list(Herdr::NotInstalled, "not_paired", &told, cx);
}

#[gpui_kit::test]
fn an_empty_list_without_any_tool_offers_to_choose_one(cx: &mut TestAppContext) {
    let told = [
        "還沒有能開 Agent 的工具",
        "在 Studio Mac 上裝一個工具就能開始。",
        "選一個工具",
    ];
    an_empty_list(Herdr::NotInstalled, "not_installed", &told, cx);
}

fn with_a_chat(cx: &mut TestAppContext) -> Screen<'_> {
    let computer = Computer::new();
    computer.host.has_sources([FakeSource::new("orca", "Orca")]);
    computer
        .host
        .writes("orca:a1", [FakeMessage::agent("m0", "Hello")]);
    let memo = FakeOtherChat::new("orca", "a1", "Draft the memo");
    let all = ["read", "send", "answer", "stop"];
    computer
        .host
        .shows_elsewhere([memo.can(&all).status("working")]);
    with_on(computer, System::Mac, orca("available"), cx)
}

#[gpui_kit::test]
fn nothing_working_is_told_over_the_list_with_each_next_step(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(cx);
    let main = screen.main;
    screen.computer.host.herdr(Herdr::NotRunning);
    screen.computer.host.source_is("orca", "reconnect_required");
    screen
        .computer
        .host
        .upkeep()
        .has_tools([FakeTool::HERDR, orca("reconnect_required")]);
    screen.settle();
    later(&mut screen, 60);
    let told = [
        "Studio Mac 沒有能用的工具. 先讓一個工具能用，聊天就會出現在這裡。",
        "herdr 沒有啟動",
        "Orca 要重新配對",
        "啟動 herdr",
        "配對 Orca",
    ];
    says(&mut screen, main, &told);
    assert!(screen.has(main, TRY_AGAIN));
}

#[gpui_kit::test]
fn a_host_just_added_without_a_working_tool_has_no_warning(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.herdr(Herdr::NotInstalled);
    let tools = [FakeTool::HERDR, orca("not_paired")];
    computer.host.upkeep().has_tools(tools);
    let mut screen = in_chinese(computer, System::Mac, cx);
    joins(&mut screen);
    let main = screen.main;
    says(&mut screen, main, &["配對 Orca 後，聊天會出現在這裡"]);
    has_no_warning(&mut screen);
}

#[gpui_kit::test]
fn the_warning_stays_where_the_next_step_is_not_told(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.herdr(Herdr::NotInstalled);
    let mut screen = with_on(computer, System::Mac, orca("not_paired"), cx);
    later(&mut screen, 5);
    let main = screen.main;
    has_no_warning(&mut screen);
    screen.resize(500.);
    assert!(!mentions(&mut screen, main, "Orca 還沒有配對"));
    says(&mut screen, main, &[NO_TOOL]);
    screen.resize(1180.);

    screen.computer.host = screen.computer.another_host();
    screen.computer.host.herdr(Herdr::NotInstalled);
    let tools = [FakeTool::HERDR, orca("not_installed")];
    screen.computer.host.upkeep().has_tools(tools);
    joins(&mut screen);
    screen.click(main, "set-up-later");
    later(&mut screen, 5);
    says(&mut screen, main, &["Orca 還沒有配對"]);
    assert!(!screen.has(main, WARNING));
    assert!(screen.has(main, ("host-hint", 1_usize)));
}

fn when_herdr_is<'a>(
    tools: &[FakeTool],
    herdr: Herdr,
    chats: usize,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let computer = Computer::new();
    computer.host.upkeep().has_tools(tools.iter().cloned());
    let mut screen = with_its_tools(computer, System::Mac, cx);
    let main = screen.main;
    let chat = FakeChat::new("t1", "Refund retries");
    screen.computer.host.shows([chat].into_iter().take(chats));
    later(&mut screen, 60);
    assert!(!screen.has(main, WARNING));
    screen.computer.host.herdr(herdr);
    later(&mut screen, 60);
    screen
}

fn warns(screen: &mut Screen, told: &str) {
    let main = screen.main;
    says(screen, main, &[told]);
    assert!(screen.has(main, TRY_AGAIN));
    assert!(!mentions(screen, main, NO_TOOL));
}

const STOPPED: &str = "Studio Mac 的 herdr 沒有執行. 請在主機開啟 herdr，聊天就會出現在這裡。";
const GONE: &str = "Studio Mac 沒有安裝 herdr. Purrdr 顯示在 herdr 裡執行的 Agent。請在主機安裝 herdr，聊天就會出現在這裡。";

#[gpui_kit::test]
fn a_host_with_only_herdr_says_when_it_stops(cx: &mut TestAppContext) {
    let mut screen = when_herdr_is(&[FakeTool::HERDR], Herdr::NotRunning, 0, cx);
    warns(&mut screen, STOPPED);
}

#[gpui_kit::test]
fn a_host_with_only_herdr_says_when_it_is_gone(cx: &mut TestAppContext) {
    let mut screen = when_herdr_is(&[FakeTool::HERDR], Herdr::NotInstalled, 0, cx);
    warns(&mut screen, GONE);
}

#[gpui_kit::test]
fn a_host_that_never_installed_another_tool_says_when_herdr_stops(cx: &mut TestAppContext) {
    let tools = [FakeTool::HERDR, orca("not_installed")];
    let mut screen = when_herdr_is(&tools, Herdr::NotRunning, 0, cx);
    warns(&mut screen, STOPPED);
}

#[gpui_kit::test]
fn its_chats_stay_under_the_warning_when_herdr_stops(cx: &mut TestAppContext) {
    let tools = [FakeTool::HERDR, orca("not_installed")];
    let mut screen = when_herdr_is(&tools, Herdr::NotRunning, 1, cx);
    warns(&mut screen, STOPPED);
    let main = screen.main;
    says(&mut screen, main, &["Refund retries"]);
}

#[gpui_kit::test]
fn its_chats_stay_under_the_warning_when_herdr_is_gone(cx: &mut TestAppContext) {
    let tools = [FakeTool::HERDR, orca("not_installed")];
    let mut screen = when_herdr_is(&tools, Herdr::NotInstalled, 1, cx);
    warns(&mut screen, GONE);
    let main = screen.main;
    says(&mut screen, main, &["Refund retries"]);
}

#[gpui_kit::test]
fn a_herdr_that_does_not_respond_can_still_be_tried_again(cx: &mut TestAppContext) {
    let mut screen = when_herdr_is(&[orca("not_paired")], Herdr::Running, 0, cx);
    screen.computer.host.refuses("agents.list", "herdr_error");
    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.host.comes_back();
    screen.computer.finish_retries();
    later(&mut screen, 5);
    let main = screen.main;
    says(&mut screen, main, &["Orca 還沒有配對"]);
    assert!(screen.has(main, WARNING) && screen.has(main, TRY_AGAIN));
}

#[gpui_kit::test]
fn a_busy_host_without_any_tool_can_still_be_tried_again(cx: &mut TestAppContext) {
    let tools = [FakeTool::HERDR, orca("not_installed")];
    let mut screen = when_herdr_is(&tools, Herdr::NotInstalled, 0, cx);
    has_no_warning(&mut screen);
    screen
        .computer
        .host
        .refuses("agents.list", "internal_error");
    later(&mut screen, 60);
    let main = screen.main;
    says(&mut screen, main, &["還沒有能開 Agent 的工具"]);
    assert!(screen.has(main, WARNING) && screen.has(main, TRY_AGAIN));
}

#[gpui_kit::test]
fn a_chat_without_any_ability_shows_no_way_to_act(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(cx);
    let main = screen.main;
    let memo = FakeOtherChat::new("orca", "a1", "Draft the memo").status("working");
    screen.computer.host.shows_elsewhere([memo.can(&["read"])]);
    screen.settle();
    pick_chat(&mut screen, "Draft the memo");
    for action in ["send", "stop", "show-terminal"] {
        assert!(!screen.has(main, action), "{action}");
    }
    let memo = FakeOtherChat::new("orca", "a1", "Draft the memo").status("blocked");
    screen.computer.host.shows_elsewhere([memo.can(&["read"])]);
    screen.settle();
    later(&mut screen, 10);
    assert!(!screen.has(main, ("choice", 0_usize)));
    says(&mut screen, main, &["請在主機上打開 Orca 回答"]);
}

#[gpui_kit::test]
fn an_approval_is_answered_from_the_keyboard_in_the_hosts_words(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(cx);
    let main = screen.main;
    let mut request = approval("r1", "x", "command", "make deploy");
    request["permission"]["options"] = json!([
        {"index": 0, "suggestion_json": "{}", "label": "Go for it", "semantic": "allow"},
        {"index": 1, "suggestion_json": "{}", "label": "Not today", "semantic": "deny"},
    ]);
    let request = asked_elsewhere(request, "orca:a1");
    screen.computer.host.agent_requests().opens(request);
    screen.settle();
    pick_chat(&mut screen, "Draft the memo");
    later(&mut screen, 1);
    for label in ["Go for it", "Not today"] {
        let read = screen.read_by_screen_reader(main);
        let times = read.iter().filter(|read| read.contains(label)).count();
        assert_eq!(times, 1, "{label}：{read:?}");
    }
    let reached = tab_until(&mut screen, main, |window| {
        let found = window.try_find_by_label("Not today");
        found.is_some_and(|choice| choice.focused() == Some(true))
    });
    assert!(reached, "按 Tab 到不了選項");
    strike(&mut screen, "enter");
    let answers = screen.computer.host.agent_requests().answers();
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["option_index"], 1);
}
