use crate::support;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{AnyWindowHandle, ElementId, Role, TestAppContext, test as gpui_test};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{
    Computer, FakeMessage, FakeOtherChat, FakeProject, FakeSource, FakeTool, Herdr, refused,
};
use serde_json::json;
use support::{Notices, SELECT_ALL, Screen, pair, type_text};

const ALL: [&str; 5] = ["read", "send", "stop", "answer", "suggestion"];
const START: &str = "start-new-item";

fn new_keys(system: System) -> &'static str {
    match system {
        System::Mac => "cmd-n",
        System::Windows | System::Linux => "ctrl-n",
    }
}

fn computer(tool: FakeTool) -> Computer {
    let computer = Computer::new();
    let host = &computer.host;
    host.upkeep().tells_what_can_be_created();
    host.upkeep().has_tools([tool]);
    host.herdr(Herdr::NotInstalled);
    host.has_sources([FakeSource::new("orca", "Orca")]);
    host.has_projects([
        FakeProject::new("p1", "payments", "/home/ada/payments").workspace("w1", "main")
    ]);
    host.has_bots([("b1", "Reviewer"), ("b2", "Scribe"), ("b3", "Tester")]);
    computer
}

fn orca() -> FakeTool {
    FakeTool::new("orca", "Orca")
}

fn in_chinese(computer: Computer) -> Computer {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    computer
}

fn joined<'a>(computer: Computer, system: System, cx: &'a mut TestAppContext) -> Screen<'a> {
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    screen.resize_to(1080., 1400.);
    join(&mut screen);
    screen
}

fn join(screen: &mut Screen) {
    pair(screen);
    screen.computer.host.approve();
    screen.settle();
    let main = screen.main;
    if screen.has(main, "host-name") {
        screen.press(SELECT_ALL);
        type_text(screen, "Studio Mac");
    }
}

fn leave_guide(screen: &mut Screen) {
    let main = screen.main;
    screen.click(main, "show-chats");
    if screen.has(main, "not-now") {
        screen.click(main, "not-now");
    }
    screen.computer.finish_retries();
    screen.settle();
}

fn said(screen: &mut Screen, window: AnyWindowHandle) -> String {
    screen.read_by_screen_reader(window).join("\n")
}

fn says(screen: &mut Screen, texts: &[&str]) {
    let main = screen.main;
    let read = said(screen, main);
    for text in texts {
        assert!(read.contains(text), "沒有「{text}」:\n{read}");
    }
}

fn says_not(screen: &mut Screen, text: &str) {
    let main = screen.main;
    let read = said(screen, main);
    assert!(!read.contains(text), "不該有「{text}」:\n{read}");
}

fn form<'a>(
    creates: &'static [&'static str],
    is_chinese: bool,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let computer = computer(orca().creates(creates));
    let computer = if is_chinese {
        in_chinese(computer)
    } else {
        computer
    };
    let mut screen = joined(computer, System::CURRENT, cx);
    leave_guide(&mut screen);
    screen.press(new_keys(System::CURRENT));
    screen.settle();
    screen
}

fn click(screen: &mut Screen, id: impl Into<ElementId>) {
    let main = screen.main;
    screen.click(main, id);
}

fn choose_payments(screen: &mut Screen) {
    let main = screen.main;
    screen.click(main, "new-item-project");
    let payments = match screen.panels.menu() {
        Some(lines) => lines.iter().find_map(|line| match line {
            purrdr_desktop::MenuLine::Choice { name, .. }
            | purrdr_desktop::MenuLine::Pictured { name, .. }
                if name.contains("payments") =>
            {
                Some(name.clone())
            }
            _ => None,
        }),
        None => screen.step(main, |window, _| {
            let items = window.find_all_by_role(Role::MenuItem);
            let mut names = items.iter().filter_map(|item| item.label());
            names
                .find(|name| name.contains("payments"))
                .map(str::to_owned)
        }),
    };
    screen.pick(main, &payments.expect("payments 專案"));
    screen.settle();
}

fn in_project(is_chinese: bool, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = form(&["project"], is_chinese, cx);
    choose_payments(&mut screen);
    screen
}

fn name(screen: &mut Screen, name: &str) {
    click(screen, "new-item-name");
    type_text(screen, name);
}

#[gpui_test]
fn an_unpaired_tool_shows_how_to_pair_it(cx: &mut TestAppContext) {
    let given = orca().pairs_with("orca link --for purrdr", "purrdr ade pair orca --stdin");
    let computer = in_chinese(computer(given.state("not_paired")));
    let mut screen = joined(computer, System::CURRENT, cx);
    says(
        &mut screen,
        &[
            "配對 Orca",
            " 上有 Orca，但還沒有配對。配對後才看得到聊天。",
            "orca link --for purrdr",
            "purrdr ade pair orca --stdin",
            "稍後再設定",
            "配對好之後，會自動打開聊天列表。",
        ],
    );
    says_not(&mut screen, "看聊天");
}

#[gpui_test]
fn with_no_tool_one_is_enough_and_others_can_wait(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let host = &computer.host;
    host.herdr(Herdr::NotInstalled);
    host.upkeep().tells_what_can_be_created();
    host.upkeep().has_tools([
        FakeTool::HERDR.state("not_installed"),
        orca().state("not_installed"),
    ]);
    let mut screen = joined(in_chinese(computer), System::CURRENT, cx);
    says(
        &mut screen,
        &[
            "herdr",
            "Orca",
            "裝一個就能開始",
            "之後也能再加其他工具",
            "稍後再設定",
        ],
    );
    click(&mut screen, "set-up-later");
    let main = screen.main;
    assert!(!screen.has(main, "set-up-later"));
}

#[gpui_test]
fn a_tool_that_works_only_offers_its_chats(cx: &mut TestAppContext) {
    let mut screen = joined(in_chinese(computer(orca())), System::CURRENT, cx);
    says(&mut screen, &["已加入主機", "看聊天"]);
    says_not(&mut screen, "稍後再設定");
}

#[gpui_test]
fn the_project_form_has_the_agreed_fields(cx: &mut TestAppContext) {
    let mut screen = in_project(true, cx);
    says(
        &mut screen,
        &[
            "主機",
            "專案",
            "工作區",
            "新的工作區是專案的一份獨立副本，不影響正在做的事。",
            "Agent",
            "打開方式",
            "聊天畫面",
            "模型",
            "推理強度",
            "第一則訊息",
            "開始",
        ],
    );
}

#[gpui_test]
fn a_workspace_without_its_agent_says_it_stays(cx: &mut TestAppContext) {
    let mut screen = in_project(true, cx);
    screen.computer.host.answers_new_with(json!({
        "outcome": "workspace_only", "workspace_id": "w9", "reason": "agent_not_installed",
    }));
    click(&mut screen, START);
    says(
        &mut screen,
        &[
            "工作區已建好，但 Claude Code 沒有啟動",
            "會留著。再試一次只會啟動 Agent，不會再建一個。",
        ],
    );
}

#[gpui_test]
fn an_unsure_result_points_to_the_list(cx: &mut TestAppContext) {
    let mut screen = in_project(true, cx);
    let host = &screen.computer.host;
    host.answers_new_with(json!({"outcome": "unconfirmed"}));
    click(&mut screen, START);
    says(&mut screen, &["不確定有沒有建立成功", "查看列表"]);
}

#[gpui_test]
fn while_it_is_being_made_the_form_says_so(cx: &mut TestAppContext) {
    let mut screen = in_project(true, cx);
    screen.computer.host.does_not_answer("agent_source.create");
    click(&mut screen, START);
    says(&mut screen, &["正在 Studio Mac 上建立"]);
}

#[gpui_test]
fn a_device_that_only_looks_is_told_so_in_the_form(cx: &mut TestAppContext) {
    let mut screen = in_project(true, cx);
    let host = &screen.computer.host;
    host.terminal().is_read_only();
    host.goes_offline();
    screen.computer.wait(std::time::Duration::from_secs(5));
    screen.computer.host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    says(&mut screen, &["這台電腦在 Studio Mac 只能看，不能新增"]);
}

#[gpui_test]
fn a_tool_that_is_not_running_is_told_in_the_form(cx: &mut TestAppContext) {
    let mut screen = in_project(true, cx);
    let host = &screen.computer.host;
    host.source_is("orca", "not_running");
    host.upkeep().has_tools([orca().state("not_running")]);
    screen.computer.finish_retries();
    screen.settle();
    says(&mut screen, &["Orca 沒在執行，不能新增"]);
}

#[gpui_test]
fn the_bot_form_explains_what_a_project_changes(cx: &mut TestAppContext) {
    let mut screen = form(&["bot"], true, cx);
    says(
        &mut screen,
        &[
            "不指定",
            "選了專案，Bot 就能使用那個專案的內容；不選就在自己的資料夾工作。",
            "建立",
        ],
    );
}

#[gpui_test]
fn every_refused_bot_is_explained(cx: &mut TestAppContext) {
    let mut screen = form(&["bot"], true, cx);
    name(&mut screen, "Docs Helper");
    screen.computer.host.answers_new_with(refused("name_taken"));
    click(&mut screen, START);
    says(
        &mut screen,
        &[
            "已經有叫「Docs Helper」的 Bot",
            "請換一個名字。其他內容都還在。",
        ],
    );
    screen.computer.host.answers_new_with(refused("turned_off"));
    click(&mut screen, START);
    says(&mut screen, &["Studio Mac 的 Orca 沒有開啟 Bot 功能"]);
}

#[gpui_test]
fn the_group_form_counts_its_members(cx: &mut TestAppContext) {
    let mut screen = form(&["bot_group"], true, cx);
    says(
        &mut screen,
        &[
            "還沒有選成員。",
            "可以選 1 到 32 個 Bot。傳給群組的訊息，每個成員都會看到。",
        ],
    );
    for member in 0..3_usize {
        click(&mut screen, ("new-item-member", member));
    }
    says(&mut screen, &["已選 3 個"]);
    click(&mut screen, ("new-item-member", 0_usize));
    says(&mut screen, &["已選 2 個"]);
}

#[gpui_test]
fn the_group_form_in_english(cx: &mut TestAppContext) {
    let mut screen = form(&["bot_group"], false, cx);
    for member in 0..3_usize {
        click(&mut screen, ("new-item-member", member));
    }
    says(&mut screen, &["New Bot Group", "3 selected"]);
}

fn talking(messages: Vec<FakeMessage>) -> Computer {
    let computer = computer(orca());
    let host = &computer.host;
    host.writes("orca:refunds", messages);
    host.shows_elsewhere([FakeOtherChat::new("orca", "refunds", "Refund retries").can(&ALL)]);
    host.switches_elsewhere();
    host.lists_commands_elsewhere();
    host.tells_usage_elsewhere();
    host.suggests_elsewhere("orca:refunds", None);
    computer
}

fn opened<'a>(computer: Computer, system: System, cx: &'a mut TestAppContext) -> Screen<'a> {
    let mut screen = joined(computer, system, cx);
    leave_guide(&mut screen);
    let main = screen.main;
    let label = screen.read_by_screen_reader(main);
    let mut labels = label.into_iter();
    let chat = labels.find(|label| label.contains("Refund retries"));
    screen.click_label(main, &chat.expect("聊天"));
    screen
}

fn letters() -> Vec<FakeMessage> {
    vec![
        FakeMessage::letters("a", "received", &[("審查 Bot", "退款測試結果", "全部通過")]),
        FakeMessage::letters("b", "received", &[("測試 Bot", "涵蓋率", "上升一點")]),
        FakeMessage::letters("c", "sent", &[("審查 Bot", "請再看一次", "麻煩了")]),
    ]
}

#[gpui_test]
fn letters_between_agents_are_read_with_their_names(cx: &mut TestAppContext) {
    let computer = in_chinese(talking(letters()));
    let mut screen = opened(computer, System::CURRENT, cx);
    says(
        &mut screen,
        &[
            "審查 Bot、測試 Bot",
            "2 則訊息",
            "交給 審查 Bot",
            "請再看一次",
        ],
    );
    says_not(&mut screen, "全部通過");
}

#[gpui_test]
fn letters_between_agents_in_english(cx: &mut TestAppContext) {
    let mut screen = opened(talking(letters()), System::CURRENT, cx);
    says(&mut screen, &["2 messages", "To 審查 Bot"]);
}

#[gpui_test]
fn an_agent_with_nothing_to_report_says_so(cx: &mut TestAppContext) {
    let messages = vec![
        FakeMessage::user("u", "有新的嗎？"),
        FakeMessage::quiet("q"),
    ];
    let computer = in_chinese(talking(messages));
    let mut screen = opened(computer, System::CURRENT, cx);
    says(&mut screen, &["沒有要回報的事"]);
}
