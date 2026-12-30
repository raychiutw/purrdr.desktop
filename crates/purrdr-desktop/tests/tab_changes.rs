mod support;

use gpui_kit::TestAppContext;
use purrdr_desktop::{MenuLine, System};
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeChat};
use support::{Notices, Screen, add_host, type_text};

const REFUNDS: &str = "Refund retries, Working, Studio Mac";
const REPORT: &str = "Weekly report, Idle, Studio Mac";

fn with_chats(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    showing_chats(Screen::open_as(system, cx))
}

fn showing_chats(mut screen: Screen<'_>) -> Screen<'_> {
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    screen.computer.host.shows([
        FakeChat::new("t1", "Refund retries").status("working"),
        FakeChat::new("t2", "Weekly report").workspace("notes"),
        FakeChat::new("t3", "Old branches"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen
}

fn asked(screen: &Screen, kind: &str) -> usize {
    screen.computer.host.asked_to(kind).len()
}

fn pick(screen: &mut Screen, chat: &str, wanted: &str) {
    let main = screen.main;
    screen.right_click_label(main, chat);
    screen.pick(main, wanted);
    screen.settle();
}

fn renames_with_the_keyboard(system: System, cx: &mut TestAppContext) {
    let mut screen = with_chats(system, cx);
    let main = screen.main;
    pick(&mut screen, REFUNDS, "Rename Tab…");
    let told = "The tab in “payments”. herdr on the host will be renamed too.";
    assert!(screen.shows(main, "Rename Tab"));
    assert!(screen.shows(main, told));
    assert_eq!(screen.find(main, "tab-name").focused(), Some(true));
    assert_eq!(screen.find(main, "rename-tab").disabled(), Some(true));
    type_text(&mut screen, "Refund flow");
    assert_ne!(screen.find(main, "rename-tab").disabled(), Some(true));
    screen.press("enter");
    screen.settle();
    assert!(!screen.has(main, "tab-name"));
    assert!(screen.shows(main, "Refund flow, Working, Studio Mac"));
    assert_eq!(asked(&screen, "tab.rename"), 1);
}

#[gpui_kit::test]
fn a_tab_is_renamed_on_a_mac(cx: &mut TestAppContext) {
    renames_with_the_keyboard(System::Mac, cx);
}

#[gpui_kit::test]
fn a_tab_is_renamed_on_linux(cx: &mut TestAppContext) {
    renames_with_the_keyboard(System::Linux, cx);
}

#[gpui_kit::test]
fn escape_keeps_the_name(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    pick(&mut screen, REFUNDS, "Rename Tab…");
    type_text(&mut screen, "Refund flow");
    screen.press("escape");
    assert!(!screen.has(main, "tab-name"));
    assert!(screen.shows(main, REFUNDS));
    assert_eq!(asked(&screen, "tab.rename"), 0);
}

#[gpui_kit::test]
fn a_name_the_host_does_not_accept_stays_in_the_field(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    pick(&mut screen, REFUNDS, "Rename Tab…");
    type_text(&mut screen, &"a".repeat(201));
    screen.click(main, "rename-tab");
    let told = "The host doesn't accept this name. Try a shorter one.";
    assert!(screen.shows(main, told));
    assert!(screen.has(main, "tab-name"));
}

#[gpui_kit::test]
fn a_name_on_its_way_cannot_be_changed(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    pick(&mut screen, REFUNDS, "Rename Tab…");
    type_text(&mut screen, "Refund flow");
    host.does_not_answer("tab.rename");
    screen.press("enter");
    type_text(&mut screen, "Other");
    let name = |screen: &mut Screen| {
        let field = screen.find(main, "tab-name");
        field.value().unwrap_or_default().to_owned()
    };
    assert_eq!(name(&mut screen), "Refund flow");
    screen.computer.finish_retries();
    screen.settle();
    type_text(&mut screen, "s");
    assert_eq!(name(&mut screen), "Refund flows");
}

fn closes_after_being_told(system: System, cx: &mut TestAppContext) {
    let mut screen = with_chats(system, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.has_a_terminal_beside("t1");
    screen.settle();
    pick(&mut screen, REFUNDS, "Close Tab…");
    assert!(screen.is_asked(main, "Close Tab “Refund retries”?"));
    let told = "Claude Code is working. This tab has 2 panes. Everything running in it will stop, including its agents. Chat history stays on the host.";
    assert!(screen.is_asked(main, told));
    screen.answer(main, false);
    assert_eq!(asked(&screen, "tab.close"), 0);
    pick(&mut screen, REFUNDS, "Close Tab…");
    screen.answer(main, true);
    screen.settle();
    assert_eq!(asked(&screen, "tab.close"), 1);
    assert!(!screen.shows(main, REFUNDS));
}

#[gpui_kit::test]
fn closing_a_tab_says_what_stops_first_on_a_mac(cx: &mut TestAppContext) {
    closes_after_being_told(System::Mac, cx);
}

#[gpui_kit::test]
fn closing_a_tab_says_what_stops_first_on_windows(cx: &mut TestAppContext) {
    closes_after_being_told(System::Windows, cx);
}

#[gpui_kit::test]
fn closing_the_last_tab_names_the_workspace(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    pick(&mut screen, REPORT, "Close Tab…");
    let asked = screen.panels.question().expect("詢問");
    assert_eq!(
        asked.told,
        "No agent is working. This tab has 1 pane. It's the last tab in “notes”, so the workspace closes too. Chat history stays on the host."
    );
    assert_eq!(asked.yes, "Close Tab and Workspace");
    assert!(asked.is_destructive);
}

#[gpui_kit::test]
fn the_question_is_asked_in_chinese(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let computer = Computer::new();
    let language = Action::ChooseLanguage(chinese);
    computer.open("en-US").apply(language);
    let screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    let mut screen = showing_chats(screen);
    pick(&mut screen, "Weekly report, 閒置, Studio Mac", "關閉 Tab⋯");
    let asked = screen.panels.question().expect("詢問");
    assert_eq!(asked.title, "要關閉 Tab「Weekly report」嗎？");
    assert_eq!(
        asked.told,
        "沒有 Agent 在工作。這個 Tab 有 1 個 Pane，也是「notes」的最後一個 Tab，所以 Workspace 會一併關閉。對話紀錄會留在主機上。"
    );
    assert_eq!(asked.yes, "關閉 Tab 與 Workspace");
}

#[gpui_kit::test]
fn the_open_chat_is_closed_from_the_chat_menu(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    screen.click_label(main, REFUNDS);
    assert_eq!(
        screen.find(main, "chat-title").label(),
        Some("Refund retries")
    );
    screen.choose("Close Tab…");
    screen.settle();
    screen.answer(main, true);
    screen.settle();
    assert!(!screen.has(main, "chat-title"));
    assert!(!screen.shows(main, REFUNDS));
}

#[gpui_kit::test]
fn a_tab_that_may_have_closed_is_told(cx: &mut TestAppContext) {
    let mut screen = with_chats(System::Mac, cx);
    let main = screen.main;
    pick(&mut screen, REFUNDS, "Close Tab…");
    screen.computer.host.is_cut_off_answering("tab.close");
    screen.answer(main, true);
    screen.settle();
    assert!(screen.is_asked(main, "The Tab May or May Not Have Closed"));
    let told = "The host didn't reply, so Purrdr can't tell whether this finished. Purrdr won't send it again. After the list updates, check whether the tab is still there, then decide.";
    assert!(screen.is_asked(main, told));
    screen.answer(main, true);
    assert_eq!(asked(&screen, "tab.close"), 1);
    assert!(screen.panels.question().is_none());
}

#[gpui_kit::test]
fn a_computer_that_only_watches_says_why_tabs_stay(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.computer.host.terminal().is_read_only();
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.right_click_label(main, REFUNDS);
    let lines = screen.panels.menu().expect("右鍵選單");
    let off = |name: &str| MenuLine::Choice {
        name: name.into(),
        detail: None,
        mark: None,
        is_checked: false,
        is_disabled: true,
    };
    assert_eq!(
        lines[5..],
        [
            MenuLine::Separator,
            MenuLine::Heading("This Computer Can Only Watch".into()),
            off("Rename Tab…"),
            MenuLine::Choice {
                name: "Show Layout".into(),
                detail: None,
                mark: None,
                is_checked: false,
                is_disabled: false,
            },
            off("New Worktree…"),
            off("Close Tab…"),
            MenuLine::Separator,
            MenuLine::Heading("Workspace “payments”".into()),
            off("This Computer Can Only Watch"),
            off("Rename Workspace…"),
            off("Close Workspace…"),
        ]
    );
    screen.click_label(main, REFUNDS);
    assert!(!screen.can_choose("This Computer Can Only Watch"));
    assert!(!screen.can_choose("Rename Tab…"));
    assert!(!screen.can_choose("Close Tab…"));
}
