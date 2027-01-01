use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::{MenuLine, System};
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, git_not_installed, git_refused};
use support::{Notices, Screen, add_host, type_text};

const REFUNDS: &str = "Refund retries, Idle, Studio Mac";
const REPORT: &str = "Weekly report, Idle, Studio Mac";
const NAME: &str = "branch-name";
const CREATE: &str = "create-worktree";

fn with_chats_on(
    system: System,
    prepare: impl FnOnce(&FakeHost),
    cx: &mut TestAppContext,
) -> Screen<'_> {
    let screen = Screen::open_as(system, cx);
    prepare(&screen.computer.host);
    showing_chats(screen)
}

fn showing_chats(mut screen: Screen<'_>) -> Screen<'_> {
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    screen.computer.host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Weekly report").workspace("notes"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen
}

fn pick(screen: &mut Screen, chat: &str) {
    let main = screen.main;
    screen.right_click_label(main, chat);
    screen.pick(main, "New Worktree…");
    screen.settle();
}

fn asked(screen: &Screen) -> usize {
    screen.computer.host.asked_to("worktree.create").len()
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn opens_the_new_chat_with_the_keyboard(system: System, cx: &mut TestAppContext) {
    let mut screen = with_chats_on(system, |_| {}, cx);
    let main = screen.main;
    pick(&mut screen, REFUNDS);
    assert!(shows(&mut screen, "New Worktree"));
    let told = "Makes a new branch from “payments” and opens it as its own workspace, so its files aren’t shared with other chats in the project.";
    assert!(shows(&mut screen, told));
    assert!(shows(
        &mut screen,
        "If the branch already exists, it’s used as is."
    ));
    let field = screen.find(main, NAME);
    assert_eq!(field.label(), Some("New Branch Name"));
    assert_eq!(field.focused(), Some(true));
    assert_eq!(screen.find(main, CREATE).disabled(), Some(true));
    type_text(&mut screen, "fix/late-refunds");
    screen.press("enter");
    screen.settle();
    assert_eq!(asked(&screen), 1);
    assert!(!screen.has(main, NAME));
    assert!(screen.has(main, "start-chat"));
    let workspace = screen.find(main, "new-chat-workspace");
    let workspace = workspace.label().unwrap_or_default().to_owned();
    assert!(
        workspace.contains("payments-fix-late-refunds"),
        "{workspace}"
    );
    assert!(shows(&mut screen, "The worktree you just created."));
}

#[gpui_kit::test]
fn a_worktree_is_added_on_a_mac(cx: &mut TestAppContext) {
    opens_the_new_chat_with_the_keyboard(System::Mac, cx);
}

#[gpui_kit::test]
fn a_worktree_is_added_on_linux(cx: &mut TestAppContext) {
    opens_the_new_chat_with_the_keyboard(System::Linux, cx);
}

#[gpui_kit::test]
fn the_chat_menu_adds_a_worktree_to_the_open_chat(cx: &mut TestAppContext) {
    let mut screen = with_chats_on(System::Mac, |_| {}, cx);
    let main = screen.main;
    assert!(!screen.can_choose("New Worktree…"));
    screen.click_label(main, REPORT);
    screen.choose("New Worktree…");
    screen.settle();
    assert!(screen.has(main, NAME));
    screen.press("escape");
    screen.settle();
    assert!(!screen.has(main, NAME));
    assert_eq!(asked(&screen), 0);
}

#[gpui_kit::test]
fn a_folder_outside_git_is_said_in_the_menus(cx: &mut TestAppContext) {
    let mut screen = with_chats_on(System::Mac, |host| host.is_not_in_git("notes"), cx);
    let main = screen.main;
    screen.click_label(main, REPORT);
    screen.settle();
    screen.right_click_label(main, REPORT);
    let lines = screen.panels.menu().expect("右鍵選單");
    let why = "“notes” Isn’t a Git Project";
    let off = |name: &str| MenuLine::Choice {
        name: name.into(),
        detail: None,
        mark: None,
        is_checked: false,
        is_disabled: true,
    };
    let place = lines.iter().position(|line| *line == off(why));
    let place = place.expect("選單說明原因");
    assert_eq!(lines[place + 1], off("New Worktree…"));
    assert!(!screen.can_choose("New Worktree…"));
    assert!(!screen.can_choose(why));
    assert!(screen.can_choose("Rename Tab…"));
}

#[gpui_kit::test]
fn a_folder_outside_git_is_said_after_asking(cx: &mut TestAppContext) {
    let mut screen = with_chats_on(System::Mac, |host| host.is_not_in_git("notes"), cx);
    let main = screen.main;
    pick(&mut screen, REPORT);
    type_text(&mut screen, "tidy");
    screen.click(main, CREATE);
    screen.settle();
    assert!(shows(&mut screen, "The Worktree Wasn’t Created"));
    let why = "“notes” isn’t a Git project, so it can’t have worktrees.";
    assert!(shows(&mut screen, why));
    assert!(!screen.has(main, CREATE));
    screen.press("enter");
    screen.settle();
    assert!(!screen.has(main, NAME));
}

#[gpui_kit::test]
fn a_host_without_git_says_so(cx: &mut TestAppContext) {
    let mut screen = with_chats_on(System::Mac, |_| {}, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.refuses_to("worktree.create", Some(git_not_installed()));
    pick(&mut screen, REFUNDS);
    type_text(&mut screen, "tidy");
    screen.click(main, CREATE);
    screen.settle();
    let told = "Git isn’t installed on this host. Install it there, then try again.";
    assert!(shows(&mut screen, told));
    assert!(!shows(&mut screen, "The host gave this reason:"));
    assert_eq!(screen.find(main, NAME).value(), Some("tidy"));
}

#[gpui_kit::test]
fn what_git_said_is_read_out(cx: &mut TestAppContext) {
    let mut screen = with_chats_on(System::Mac, |_| {}, cx);
    let main = screen.main;
    let said = "fatal: 'tidy' is already used by worktree at '/srv/payments'";
    let host = screen.computer.host.clone();
    host.refuses_to("worktree.create", Some(git_refused(said)));
    pick(&mut screen, REFUNDS);
    type_text(&mut screen, "tidy");
    screen.click(main, CREATE);
    screen.settle();
    for told in [
        "The Worktree Wasn’t Created",
        "The host gave this reason:",
        said,
    ] {
        assert!(shows(&mut screen, told), "{told}");
    }
    assert_eq!(screen.find(main, NAME).value(), Some("tidy"));
    type_text(&mut screen, "-2");
    assert!(!shows(&mut screen, "The Worktree Wasn’t Created"));
    host.refuses_to("worktree.create", None);
    screen.click(main, CREATE);
    screen.settle();
    assert!(screen.has(main, "start-chat"));
}

fn says_it_may_exist(system: System, cx: &mut TestAppContext) {
    let mut screen = with_chats_on(system, |_| {}, cx);
    let main = screen.main;
    pick(&mut screen, REFUNDS);
    type_text(&mut screen, "tidy");
    let host = screen.computer.host.clone();
    host.is_cut_off_answering("worktree.create");
    screen.click(main, CREATE);
    screen.computer.finish_retries();
    screen.settle();
    assert!(!screen.has(main, NAME));
    assert!(screen.is_asked(main, "The Worktree May or May Not Have Been Created"));
    let told = "The host didn’t reply, so Purrdr can’t tell whether this finished. Purrdr won’t send it again. First look for it in the Workspace list in New Chat.";
    assert!(screen.is_asked(main, told));
    screen.answer(main, true);
    screen.settle();
    assert_eq!(asked(&screen), 1);
    assert!(!screen.has(main, "start-chat"));
}

#[gpui_kit::test]
fn a_worktree_that_may_exist_is_told_on_a_mac(cx: &mut TestAppContext) {
    says_it_may_exist(System::Mac, cx);
}

#[gpui_kit::test]
fn a_worktree_that_may_exist_is_told_on_linux(cx: &mut TestAppContext) {
    says_it_may_exist(System::Linux, cx);
}

#[gpui_kit::test]
fn adding_a_worktree_is_told_in_chinese(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let computer = Computer::new();
    let language = Action::ChooseLanguage(chinese);
    computer.open("en-US").apply(language);
    let screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    let mut screen = showing_chats(screen);
    let main = screen.main;
    let chat = "Refund retries, 閒置, Studio Mac";
    screen.right_click_label(main, chat);
    screen.pick(main, "新增 Worktree⋯");
    screen.settle();
    for told in [
        "新增 Worktree",
        "從「payments」建立新分支，並開成獨立的 Workspace。檔案不會和同一個專案的其他聊天共用。",
        "分支已經存在時，會直接使用它。",
    ] {
        assert!(shows(&mut screen, told), "{told}");
    }
    assert_eq!(screen.find(main, NAME).label(), Some("新分支的名稱"));
}
