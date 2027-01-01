use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{FakeChat, FakeFile, FakeMessage};
use support::{Screen, add_host, mentions, type_text};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const EXPORT: &str = "changed-Sources/CSVExport.swift";
const TESTS: &str = "changed-Tests/CSVExportTests.swift";
const DIFF: &str = "\
@@ -18,3 +18,4 @@
 func row() {
-    old()
+    let day = day()
+    new(day)
 }
@@ -41,3 +42,3 @@
 func header() {
-    a()
+    b()
 }
";

fn edited() -> [FakeFile; 3] {
    [
        FakeFile::new("modified", "Sources/CSVExport.swift", DIFF),
        FakeFile::omitted("modified", "Sources/logo.png", "binary"),
        FakeFile::new(
            "untracked",
            "Tests/CSVExportTests.swift",
            "@@ -0,0 +1 @@\n+one\n",
        ),
    ]
}

fn with_panel(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1180.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Why do refunds fail?")]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    host.changes().are("csv-dates", edited());
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, CHAT);
    screen.click(main, "toggle-chat-panel");
    screen
}

fn has_keyboard(screen: &mut Screen, id: &'static str) -> bool {
    let main = screen.main;
    screen.has(main, id) && screen.find(main, id).focused() == Some(true)
}

#[gpui_kit::test]
fn the_panel_lists_what_changed(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    let read = screen.read_by_screen_reader(main);
    for expected in [
        "csv-dates · 3 files",
        "Changed Files",
        "CSVExport.swift, Modified · Sources, +3 −2",
        "logo.png, Modified · Sources",
        "CSVExportTests.swift, Untracked · Tests, +1 −0",
    ] {
        assert!(read.contains(&expected.to_owned()), "{expected}: {read:?}");
    }
}

#[gpui_kit::test]
fn a_diff_fills_the_content_and_the_conversation_comes_back(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    screen.click(main, EXPORT);
    assert!(!screen.has(main, "messages"));
    let diff = screen.find(main, "diff").bounds();
    let panel = screen.find(main, "chat-panel").bounds();
    assert!(diff.right() <= panel.left());
    let title = screen.look_up("CSVExport.swift");
    assert!(title.bounds().right() <= panel.left());
    let read = screen.read_by_screen_reader(main);
    for expected in [
        "Modified · Sources · 3 lines added, 2 deleted",
        "Line 18, Unchanged, func row() {",
        "Line 19, Deleted, old()",
        "Line 19, Added, let day = day()",
    ] {
        assert!(read.contains(&expected.to_owned()), "{expected}: {read:?}");
    }
    screen.click(main, "leave-page");
    assert!(screen.has(main, "messages"));
    assert!(!screen.has(main, "diff"));
}

#[gpui_kit::test]
fn shortcuts_move_between_files_and_changes(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    screen.click(main, EXPORT);
    screen.press("alt-cmd-down");
    assert!(screen.shows(main, "Binary File"));
    screen.press("alt-cmd-down");
    assert!(screen.shows(main, "Line 1, Added, one"));
    assert!(!screen.can_choose("Next File"));
    screen.press("alt-cmd-up");
    screen.press("alt-cmd-up");
    assert!(screen.shows(main, "Line 19, Deleted, old()"));
    screen.choose("Next Change");
    screen.press("ctrl-alt-up");
    assert!(screen.can_choose("Previous Change"));
}

#[gpui_kit::test]
fn windows_moves_with_its_own_keys(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Windows, cx);
    let main = screen.main;
    screen.click(main, EXPORT);
    screen.press("ctrl-pagedown");
    assert!(screen.shows(main, "Binary File"));
    screen.press("ctrl-pageup");
    screen.press("f7");
    assert!(screen.shows(main, "Line 19, Deleted, old()"));
}

#[gpui_kit::test]
fn the_keyboard_opens_a_file_and_comes_back(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    for _ in 0..40 {
        if has_keyboard(&mut screen, "changed-files") {
            break;
        }
        screen.press("tab");
    }
    assert!(has_keyboard(&mut screen, "changed-files"));
    screen.press("down");
    screen.press("enter");
    assert!(screen.shows(main, "Binary File"));
    screen.press("up");
    assert!(screen.shows(main, "Line 19, Deleted, old()"));
    screen.click(main, "leave-page");
    assert!(screen.has(main, "messages"));
}

#[gpui_kit::test]
fn escape_leaves_a_diff_opened_over_a_narrow_window(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    screen.resize(900.);
    screen.click(main, TESTS);
    assert!(!screen.has(main, "chat-panel"));
    assert!(screen.has(main, "diff"));
    assert!(has_keyboard(&mut screen, "diff"));
    screen.press("escape");
    assert!(!screen.has(main, "diff"));
    assert!(screen.has(main, "messages"));
}

#[gpui_kit::test]
fn a_host_without_git_changes_says_what_to_do(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.refuses("git.status", "not_git_repository");
    screen.click(main, "reload-changes");
    assert!(screen.shows(main, "Not a Git Folder"));
    host.refuses("git.status", "internal_error");
    screen.click(main, "reload-changes");
    assert!(screen.shows(main, "Couldn’t Load Changes"));
    host.accepts("git.status");
    host.changes().are("csv-dates", []);
    screen.click(main, "read-changes-again");
    assert!(screen.shows(main, "No Changes"));
}

#[gpui_kit::test]
fn a_file_changed_again_offers_the_newest(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    screen.click(main, EXPORT);
    let host = screen.computer.host.clone();
    let newer = "@@ -1 +1 @@\n-a\n+newest\n";
    let newer = FakeFile::new("modified", "Sources/CSVExport.swift", newer);
    host.changes().are("csv-dates", [newer]);
    for status in ["working", "idle"] {
        host.shows([FakeChat::new("t1", "Refund retries").status(status)]);
        screen.settle();
    }
    assert!(screen.shows(main, "This File Has Changed Again"));
    assert!(screen.shows(main, "Line 19, Deleted, old()"));
    screen.click(main, "show-newest-diff");
    assert!(screen.shows(main, "Line 1, Added, newest"));
    assert!(!screen.shows(main, "This File Has Changed Again"));
}

#[gpui_kit::test]
fn the_list_follows_the_file_the_keyboard_is_on(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    let files = (10..90).map(|number| {
        let path = format!("Sources/File{number}.swift");
        FakeFile::new("added", &path, "@@ -0,0 +1 @@\n+one\n")
    });
    let host = screen.computer.host.clone();
    host.changes().are("csv-dates", files);
    screen.click(main, "reload-changes");
    for _ in 0..40 {
        if has_keyboard(&mut screen, "changed-files") {
            break;
        }
        screen.press("tab");
    }
    for _ in 0..79 {
        screen.press("down");
    }
    let sections = screen.find(main, "chat-panel-sections").bounds();
    let last = screen.look_up("File89.swift, Added · Sources, +1 −0");
    assert!(last.bounds().bottom() <= sections.bottom());
    for _ in 0..79 {
        screen.press("up");
    }
    let first = screen.look_up("File10.swift, Added · Sources, +1 −0");
    assert!(first.bounds().top() >= sections.top());
}

#[gpui_kit::test]
fn a_panel_put_away_by_opening_a_file_comes_back_in_a_wide_window(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    screen.resize(900.);
    screen.click(main, TESTS);
    assert!(!screen.has(main, "chat-panel"));
    assert!(screen.shows(main, "Show Chat Panel"));
    screen.resize(1180.);
    assert!(screen.has(main, "chat-panel"));
    assert!(screen.shows(main, "Hide Chat Panel"));
    assert!(has_keyboard(&mut screen, "diff"));

    screen.resize(900.);
    screen.press("escape");
    assert!(!screen.has(main, "chat-panel"));
    screen.resize(1180.);
    assert!(!screen.has(main, "chat-panel"));
}

#[gpui_kit::test]
fn a_panel_opened_again_shows_the_file_reached_without_it(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    let files = (10..90).map(|number| {
        let path = format!("Sources/File{number}.swift");
        FakeFile::new("added", &path, "@@ -0,0 +1 @@\n+one\n")
    });
    let host = screen.computer.host.clone();
    host.changes().are("csv-dates", files);
    screen.click(main, "reload-changes");
    screen.click(main, "changed-Sources/File10.swift");
    screen.click(main, "toggle-chat-panel");
    for _ in 0..40 {
        screen.press("alt-cmd-down");
    }
    screen.click(main, "toggle-chat-panel");
    let sections = screen.find(main, "chat-panel-sections").bounds();
    let opened = screen.look_up("File50.swift, Added · Sources, +1 −0");
    assert!(opened.bounds().top() >= sections.top());
    assert!(opened.bounds().bottom() <= sections.bottom());
}

#[gpui_kit::test]
fn a_panel_opened_again_shows_the_open_file_wherever_it_is_now(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    let files = |from: usize| {
        (from..90).map(|number| {
            let path = format!("Sources/File{number}.swift");
            FakeFile::new("added", &path, "@@ -0,0 +1 @@\n+one\n")
        })
    };
    let host = screen.computer.host.clone();
    host.changes().are("csv-dates", files(40));
    screen.click(main, "reload-changes");
    screen.click(main, "changed-Sources/File40.swift");
    screen.click(main, "toggle-chat-panel");
    host.changes().are("csv-dates", files(10));
    screen.choose("Reload Changes");
    screen.click(main, "toggle-chat-panel");
    let sections = screen.find(main, "chat-panel-sections").bounds();
    let opened = screen.look_up("File40.swift, Added · Sources, +1 −0");
    assert!(opened.bounds().top() >= sections.top());
    assert!(opened.bounds().bottom() <= sections.bottom());
}

#[gpui_kit::test]
fn changes_the_host_could_not_read_do_not_blame_git(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.changes().are("csv-dates", []);
    host.refuses("git.status", "internal_error");
    screen.choose("Reload Changes");
    screen.settle();
    let read = screen.read_by_screen_reader(main);
    let told = "The host couldn’t read them. Try again later.";
    assert!(read.iter().any(|text| text.contains(told)), "{read:?}");
}

#[gpui_kit::test]
fn a_file_too_large_to_compare_tells_what_the_host_counted(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    for (lines, size, told) in [
        (
            Some((52_310, 8)),
            None,
            "Lines added: 52310. Lines removed: 8. That’s too much to show here. Look at it on the host.",
        ),
        (
            None,
            Some(9_437_184),
            "This file is 9.4 MB. The host didn’t count the changed lines. Look at it on the host.",
        ),
        (
            None,
            None,
            "There’s too much to show here. Look at it on the host.",
        ),
    ] {
        let host = screen.computer.host.clone();
        let large = FakeFile::too_large("Sources/large.csv", lines, size);
        host.changes().are("csv-dates", [large]);
        screen.choose("Reload Changes");
        screen.settle();
        let read = screen.read_by_screen_reader(main);
        let row = read.iter().find(|text| text.starts_with("large.csv, "));
        let row = row.unwrap_or_else(|| panic!("{read:?}")).clone();
        assert_eq!(row.ends_with("+52310 −8"), lines.is_some(), "{row}");
        screen.click_label(main, &row);
        assert!(screen.shows(main, told), "{told}");
        screen.press("escape");
    }
}

#[gpui_kit::test]
fn nothing_in_the_menus_changes_the_repository(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    for there in ["Reload Changes", "Next File", "Previous File"] {
        assert!(screen.is_in_menus(there), "{there}");
    }
    for never in ["Commit", "Commit…", "Stage", "Discard Changes", "Revert"] {
        assert!(!screen.is_in_menus(never), "{never}");
    }
}

#[gpui_kit::test]
fn changes_notes_searching_and_stopping_are_told_in_chinese(cx: &mut TestAppContext) {
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    let mut screen = Screen::open_after(Some(chinese), cx);
    screen.resize_to(1180., 1000.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::user("u1", "Hi")]);
    host.changes().are("csv-dates", edited());
    host.notes()
        .says("t1", "日期用固定的格式。", Some("試算表會猜。"));
    host.agent().stops_with("not_stopped", None, None);
    host.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, "Refund retries, 工作中, Studio Mac");
    screen.click(main, "toggle-chat-panel");
    screen.click_label(main, "停止");
    screen.press(if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    });
    type_text(&mut screen, "發票");
    let read = screen.read_by_screen_reader(main).join("\n");
    for told in [
        "CSVExport.swift, 修改",
        "深入了解",
        "早就知道",
        "在聊天中討論",
        "找不到「發票」",
        "Claude Code 沒有停下來",
        if cfg!(target_os = "macos") {
            "強制結束⋯"
        } else {
            "強制結束…"
        },
    ] {
        assert!(read.contains(told), "{told}: {read}");
    }
}

#[gpui_kit::test]
fn an_old_host_is_named_where_the_command_runs(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.resize(1180.);
    screen.computer.host.is_version("0.6.0");
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, CHAT);
    screen.click(main, "toggle-chat-panel");
    let read = screen.read_by_screen_reader(main);
    assert!(read.contains(&"Update the Host Service to See Changes".to_owned()));
    let unnamed = "Run this on the host:".to_owned();
    assert!(!read.contains(&unnamed), "{read:?}");
}

#[gpui_kit::test]
fn a_diff_an_old_host_cannot_give_says_to_update(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    let export = FakeFile::new(
        "modified",
        "Sources/CSVExport.swift",
        "@@ -1 +1 @@\n-a\n+b\n",
    );
    let others = FakeFile::new("untracked", "notes.txt", "@@ -0,0 +1 @@\n+b\n");
    let files = [export.too_large_with_the_others(), others];
    host.changes().are("csv-dates", files);
    screen.click(main, "reload-changes");
    host.refuses("git.diff", "invalid_message");
    screen.click(main, EXPORT);
    assert!(screen.shows(main, "Couldn’t Load the Diff"));
    assert!(screen.shows(main, "Update the Host Service to See Changes"));
    assert!(!screen.shows(main, "Run this on the host:"));
}

#[gpui_kit::test]
fn a_file_moved_to_another_folder_says_which(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    let moved = [
        FakeFile::renamed("Sources/Logo.swift", "Shared/Logo.swift"),
        FakeFile::renamed("Sources/Old.swift", "Sources/New.swift"),
    ];
    screen.computer.host.changes().are("csv-dates", moved);
    screen.press("cmd-r");
    let read = screen.read_by_screen_reader(main);
    for expected in [
        "Logo.swift, Renamed · was Sources/Logo.swift",
        "New.swift, Renamed · was Old.swift",
    ] {
        let is_read = read.iter().any(|read| read.starts_with(expected));
        assert!(is_read, "{expected}: {read:?}");
    }
    screen.click(main, "changed-Shared/Logo.swift");
    let told = "Renamed from Sources/Logo.swift to Shared/Logo.swift.";
    assert!(mentions(&mut screen, main, told));
}

#[gpui_kit::test]
fn the_next_change_starts_from_the_line_i_moved_to(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Windows, cx);
    let main = screen.main;
    screen.click(main, EXPORT);
    screen.press("ctrl-shift-k");
    screen.press("escape");
    for _ in 0..8 {
        screen.press("down");
    }
    screen.press("shift-f7");
    screen.press("ctrl-shift-k");
    type_text(&mut screen, "Why?");
    screen.press("ctrl-enter");
    let read = screen.read_by_screen_reader(main);
    assert!(
        read.contains(&"Your Comment · Line 42".to_owned()),
        "{read:?}"
    );
}

#[gpui_kit::test]
fn a_diff_that_cannot_be_read_again_says_so(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    screen.click(main, EXPORT);
    screen.computer.host.goes_offline();
    screen.settle();
    screen.click(main, "reload-changes");
    assert!(screen.shows(main, "Couldn’t Load the Diff Again"));
    assert!(screen.shows(main, "Line 19, Deleted, old()"));
}

#[gpui_kit::test]
fn reloading_a_diff_keeps_where_i_scrolled_to(cx: &mut TestAppContext) {
    let mut screen = with_panel(System::Mac, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    let long = |lines: usize| {
        let added: String = (0..lines).map(|line| format!("+line {line}\n")).collect();
        let diff = format!("@@ -0,0 +1,{lines} @@\n{added}");
        FakeFile::new("added", "Sources/CSVExport.swift", &diff)
    };
    host.changes().are("csv-dates", [long(400)]);
    screen.click(main, "reload-changes");
    screen.click(main, EXPORT);
    screen.press("shift-cmd-k");
    screen.press("escape");
    for _ in 0..3 {
        screen.press("pagedown");
    }
    assert!(!screen.has(main, ("diff-line", 1_usize)));
    host.changes().are("csv-dates", [long(401)]);
    screen.click(main, "reload-changes");
    assert!(mentions(&mut screen, main, "+401 −0"));
    assert!(!screen.has(main, ("diff-line", 1_usize)));
}
