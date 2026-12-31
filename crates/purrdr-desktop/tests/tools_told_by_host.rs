mod support;

use std::time::Duration;

use gpui_kit::test::TestQueryExt;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_testing::{
    Computer, FakeMessage, FakeOtherChat, FakeSource, FakeTool, Herdr, approval, asked_elsewhere,
};
use serde_json::json;
use support::{
    SELECT_ALL, Screen, in_chinese, mentions, misses, names_host, open_host_page, pair, pick_chat,
    says, strike, tab_until, type_text,
};

const PAIR: &str = "orca pair --mobile --address 127.0.0.1";
const PAIR_ON_LINUX: &str = "orca-ide pair --mobile --address 127.0.0.1";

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
    computer.host.upkeep().tells_what_can_be_created();
    let mut screen = in_chinese(computer, system, cx);
    pair(&mut screen);
    screen.computer.host.approve();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    let main = screen.main;
    if screen.has(main, "set-up-later") {
        screen.press(SELECT_ALL);
        type_text(&mut screen, "Studio Mac");
        screen.click(main, "set-up-later");
        if screen.has(main, "not-now") {
            screen.click(main, "not-now");
        }
    } else {
        names_host(&mut screen, "Studio Mac");
    }
    screen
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
fn every_state_has_its_own_words_and_missing_is_not_a_warning(cx: &mut TestAppContext) {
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

fn shows_three_steps(system: System, os: &'static str, command: &str, cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.runs(os);
    let mut screen = with_on(computer, system, orca("not_paired"), cx);
    let settings = open_host_page(&mut screen);
    screen.click(settings, ("open-tool", 1_usize));
    let copies = if system == System::Mac {
        "拷貝"
    } else {
        "複製"
    };
    let told = [
        command,
        "purrdr orca connect",
        &format!("{copies}出現的連結"),
        "這條連結等於密碼，不要傳給別人。",
        "Purrdr 不會收到這條連結。",
        "配對好之後，這一頁會自己更新。",
    ];
    says(&mut screen, settings, &told);
    for (button, copied) in [
        ("make-link-command", command),
        ("hand-over-link-command", "purrdr orca connect"),
    ] {
        screen.click(settings, button);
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
        "Studio Mac 沒有能用的工具",
        "先讓一個工具能用",
        "herdr 沒有啟動",
        "Orca 要重新配對",
        "啟動 herdr",
        "配對 Orca",
    ];
    says(&mut screen, main, &told);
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
