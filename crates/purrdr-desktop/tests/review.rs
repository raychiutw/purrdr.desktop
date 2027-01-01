use crate::support;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Role, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_testing::{FakeChat, FakeFile, FakeMessage};
use support::{Screen, add_host, menu_item, strike, type_text};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const EXPORT: &str = "changed-Sources/CSVExport.swift";
const DIFF: &str = "\
@@ -18,3 +18,4 @@
 func row() {
-    old()
+    let day = day()
+    new(day)
 }
";
const REWRITTEN: &str = "\
@@ -18,3 +18,4 @@
 func row() {
-    old()
+    let day = day()
+    newer(day)
 }
";
const LINE: &str = "Line 20, Added, new(day)";
const COMMENT: &str = "Comment";
const SENT: &str = "Sources/CSVExport.swift:20\n> +    new(day)\nUse UTC.";

fn is_now(screen: &Screen, diff: &str) {
    let host = &screen.computer.host;
    let export = FakeFile::new("modified", "Sources/CSVExport.swift", diff);
    let tests = FakeFile::new("untracked", "Tests/Export.swift", "@@ -0,0 +1 @@\n+one\n");
    host.changes().are("csv-dates", [export, tests]);
}

fn looking(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1180.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Why do refunds fail?")]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    is_now(&screen, DIFF);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, CHAT);
    screen.click(main, "toggle-chat-panel");
    screen.click(main, EXPORT);
    screen
}

fn start_comment(screen: &mut Screen) {
    let main = screen.main;
    screen.point_at(main, LINE);
    screen.click(main, ("comment-on", 4_usize));
}

fn commented(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = looking(System::Mac, cx);
    let main = screen.main;
    start_comment(&mut screen);
    type_text(&mut screen, "Use UTC.");
    screen.click(main, "save-comment");
    screen
}

fn can_send_from_menu(screen: &mut Screen) -> bool {
    let main = screen.main;
    screen.click(main, "menu");
    screen.press("down down down down down right");
    screen.point_at_menu_item(main, "Changes");
    let item = screen.step(main, |window, _| menu_item(window, "Send Comments…"));
    item.expect("選單項目").disabled() != Some(true)
}

fn close_menus(screen: &mut Screen) {
    let main = screen.main;
    for _ in 0..4 {
        let items = screen.step(main, |window, _| window.find_all_by_role(Role::MenuItem));
        if items.is_empty() {
            return;
        }
        screen.press("escape");
    }
    panic!("選單沒有關閉");
}

fn reads(screen: &mut Screen, wanted: &[&str]) {
    let main = screen.main;
    let read = screen.read_by_screen_reader(main);
    for wanted in wanted {
        assert!(read.iter().any(|line| line == wanted), "{wanted}: {read:?}");
    }
}

fn prompts(screen: &Screen) -> Vec<String> {
    screen.computer.host.agent().prompts()
}

#[gpui_kit::test]
fn a_line_is_commented_on_and_the_comment_stays_below_it(cx: &mut TestAppContext) {
    let mut screen = looking(System::Mac, cx);
    let main = screen.main;
    assert!(!screen.has(main, "send-comments"));
    start_comment(&mut screen);
    assert_eq!(screen.look_up(COMMENT).focused(), Some(true));
    type_text(&mut screen, "Use UTC.");
    screen.click(main, "save-comment");
    assert!(!screen.shows(main, COMMENT));
    reads(
        &mut screen,
        &["Your Comment · Line 20", "Use UTC.", "1 comment in 1 file"],
    );
    assert!(screen.shows(
        main,
        "CSVExport.swift, Modified · Sources, +2 −1, 1 comment"
    ));

    screen.click_label(main, "Next File");
    assert!(!screen.shows(main, "Use UTC."));
    screen.click_label(main, "Previous File");
    assert!(screen.shows(main, "Use UTC."));

    screen.click_label(main, "Delete Comment");
    assert!(!screen.shows(main, "Use UTC."));
    assert!(!screen.has(main, "send-comments"));
}

#[gpui_kit::test]
fn a_comment_is_written_saved_and_sent_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = looking(System::Mac, cx);
    let main = screen.main;
    screen.press("shift-cmd-k");
    type_text(&mut screen, "Never kept.");
    screen.press("escape");
    assert!(!screen.shows(main, "Never kept."));
    assert_eq!(screen.find(main, "diff").focused(), Some(true));

    screen.press("down down shift-cmd-k");
    type_text(&mut screen, "Use UTC.");
    screen.press("cmd-enter");
    assert!(screen.shows(main, "Your Comment · Line 20"));
    assert_eq!(screen.find(main, "diff").focused(), Some(true));

    screen.press("shift-cmd-enter");
    assert!(screen.shows(main, "Send 1 Comment"));
    screen.press("escape");
    assert!(!screen.shows(main, "Send 1 Comment"));
    assert!(prompts(&screen).is_empty());
    screen.press("shift-cmd-enter");
    strike(&mut screen, "enter");
    assert_eq!(prompts(&screen), [SENT]);
    assert!(!screen.shows(main, "Send 1 Comment"));
    assert!(!screen.has(main, "send-comments"));
}

#[gpui_kit::test]
fn windows_comments_with_its_own_keys_and_sends_from_the_menu(cx: &mut TestAppContext) {
    let mut screen = looking(System::Windows, cx);
    let main = screen.main;
    assert!(!can_send_from_menu(&mut screen));
    close_menus(&mut screen);
    screen.press("ctrl-shift-k");
    type_text(&mut screen, "Why?");
    screen.press("ctrl-enter");
    assert!(screen.shows(main, "Your Comment · Line 19"));
    assert!(can_send_from_menu(&mut screen));
    screen.click_menu_item(main, "Send Comments…");
    assert!(screen.shows(main, "Send 1 Comment"));
}

#[gpui_kit::test]
fn every_comment_can_be_changed_before_it_is_sent(cx: &mut TestAppContext) {
    let mut screen = commented(cx);
    let main = screen.main;
    screen.click(main, "send-comments");
    reads(
        &mut screen,
        &[
            "Send 1 Comment",
            "They go to Claude Code in “Refund retries” as one message.",
        ],
    );
    screen.click(main, ("edit-listed", 1_u64));
    type_text(&mut screen, " Please.");
    screen.click(main, "save-comment");
    assert!(!screen.has(main, "save-comment"));
    reads(&mut screen, &["Use UTC. Please."]);
    screen.click(main, "send-review");
    assert_eq!(prompts(&screen), [format!("{SENT} Please.")]);
}

#[gpui_kit::test]
fn a_changed_line_is_pointed_out_and_sending_anyway_is_not_the_main_button(
    cx: &mut TestAppContext,
) {
    let mut screen = commented(cx);
    let main = screen.main;
    is_now(&screen, REWRITTEN);
    screen.click(main, "send-comments");
    screen.click(main, "send-review");
    assert!(prompts(&screen).is_empty());
    reads(
        &mut screen,
        &[
            "The Code for 1 Comment Has Changed",
            "This Line Has Changed",
            "Now: newer(day)",
        ],
    );
    assert!(screen.has(main, ("line-issue", 1_u64)));
    assert!(!screen.has(main, "send-review"));
    screen.press("enter");
    assert!(prompts(&screen).is_empty());
    assert!(screen.looks_the_same(main, "send-review-as-is", "cancel-review"));
    screen.click(main, "send-review-as-is");
    assert_eq!(prompts(&screen).len(), 1);
}

#[gpui_kit::test]
fn the_list_cannot_be_opened_while_its_comments_are_being_sent(cx: &mut TestAppContext) {
    let mut screen = commented(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    assert!(screen.can_choose("Send Comments…"));
    host.agent().holds_answers();
    screen.click(main, "send-comments");
    screen.click(main, "send-review");
    assert!(screen.shows(main, "Use UTC."));
    assert!(!screen.can_choose("Send Comments…"));
    screen.press("shift-cmd-enter");
    assert!(!screen.has(main, "cancel-review"));
    host.agent().answers();
    screen.settle();
    assert!(!screen.shows(main, "Use UTC."));
    assert!(!screen.has(main, "cancel-review"));
}

#[gpui_kit::test]
fn an_unknown_outcome_is_told_and_leads_to_the_chat(cx: &mut TestAppContext) {
    let mut screen = commented(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.agent().refuses("request_interrupted", None);
    screen.click(main, "send-comments");
    screen.click(main, "send-review");
    reads(&mut screen, &["The Comments May Not Have Arrived"]);
    assert!(screen.shows(main, "Use UTC."));
    screen.click(main, "check-the-chat");
    assert!(!screen.has(main, "diff"));
}

#[gpui_kit::test]
fn a_watching_computer_cannot_comment_and_says_why(cx: &mut TestAppContext) {
    let mut screen = looking(System::Mac, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.terminal().is_read_only();
    host.goes_offline();
    screen.settle();
    host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    reads(
        &mut screen,
        &["This computer can only watch Studio Mac. It can’t comment or stop work."],
    );
    assert!(!screen.shows(main, "Comment on This Line"));
    assert!(!screen.can_choose("Comment on Line…"));
}

#[gpui_kit::test]
fn without_the_panel_the_diff_says_why_and_sends(cx: &mut TestAppContext) {
    let mut screen = commented(cx);
    let main = screen.main;
    screen.click(main, "toggle-chat-panel");
    reads(&mut screen, &["1 comment in 1 file"]);
    assert!(screen.has(main, "send-comments"));
    screen.click(main, ("delete-comment", 1_u64));

    let host = screen.computer.host.clone();
    host.terminal().is_read_only();
    host.goes_offline();
    screen.settle();
    host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    reads(
        &mut screen,
        &["This computer can only watch Studio Mac. It can’t comment or stop work."],
    );
}

#[gpui_kit::test]
fn another_chat_does_not_get_what_is_being_written(cx: &mut TestAppContext) {
    let mut screen = looking(System::Mac, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.writes("t2", [FakeMessage::user("u2", "Write the notes")]);
    host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes"),
    ]);
    screen.settle();
    start_comment(&mut screen);
    type_text(&mut screen, "Use UTC.");
    screen.click_label(main, "Release notes, Idle, Studio Mac");
    screen.click(main, EXPORT);
    start_comment(&mut screen);
    assert_eq!(screen.look_up(COMMENT).value(), Some(""));
    screen.click_label(main, CHAT);
    screen.click(main, EXPORT);
    assert_eq!(screen.look_up(COMMENT).value(), Some("Use UTC."));
}

#[gpui_kit::test]
fn a_narrower_window_leaves_the_keyboard_in_the_question(cx: &mut TestAppContext) {
    let mut screen = commented(cx);
    let main = screen.main;
    screen.click(main, "send-comments");
    screen.click(main, ("edit-listed", 1_u64));
    screen.resize(900.);
    type_text(&mut screen, " Please.");
    assert_eq!(screen.look_up(COMMENT).value(), Some("Use UTC. Please."));
    screen.press("escape");
    screen.press("escape");
    assert!(!screen.has(main, "send-review"));
    assert!(screen.has(main, "chat-panel"));
}

#[gpui_kit::test]
fn a_comment_with_a_token_is_asked_about_first(cx: &mut TestAppContext) {
    let mut screen = looking(System::Mac, cx);
    let main = screen.main;
    let token = ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat();
    start_comment(&mut screen);
    type_text(&mut screen, &token);
    screen.click(main, "save-comment");
    screen.click(main, "send-comments");
    strike(&mut screen, "enter");
    assert!(screen.shows(main, "Message May Contain a Secret"));
    assert_eq!(screen.find(main, "back-to-editing").focused(), Some(true));
    screen.press("escape");
    screen.settle();
    assert!(!screen.has(main, "back-to-editing"));
    assert!(screen.has(main, "send-review"));
    assert!(prompts(&screen).is_empty());
    screen.click(main, "send-review");
    screen.click(main, "send-anyway");
    assert_eq!(prompts(&screen).len(), 1);
    assert!(!screen.has(main, "send-review"));
}

#[gpui_kit::test]
fn the_panel_takes_the_keyboard_once_the_question_is_closed(cx: &mut TestAppContext) {
    let mut screen = commented(cx);
    let main = screen.main;
    screen.press("shift-cmd-enter");
    assert!(screen.has(main, "send-review"));
    screen.resize(900.);
    screen.press("escape");
    screen.settle();
    assert!(!screen.has(main, "send-review"));
    assert!(screen.has(main, "chat-panel"));
    screen.press("escape");
    assert!(!screen.has(main, "chat-panel"));
    assert!(screen.has(main, "diff"));
}
