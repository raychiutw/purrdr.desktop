use crate::support;

use purrdr_desktop_core::{
    Action, ChangeKind, ChangesTrouble, Diff, DiffRow, LineCount, LineKind, OpenDiff, PanelSection,
    Step, ViewAct, Viewer,
};
use purrdr_desktop_testing::{FakeChat, FakeFile, FakeMessage};
use support::Running;
use support::writing::{open, talking};

const EXPORT: &str = "Sources/CSVExport.swift";
const TESTS: &str = "Tests/CSVExportTests.swift";
const DIFF: &str = "\
@@ -18,4 +18,5 @@ struct CSV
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

fn edited() -> [FakeFile; 2] {
    [
        FakeFile::new("modified", EXPORT, DIFF),
        FakeFile::new("untracked", TESTS, "@@ -0,0 +1,2 @@\n+one\n+two\n"),
    ]
}

fn with_panel(files: impl IntoIterator<Item = FakeFile>) -> Running {
    let mut running = talking();
    running.computer.host.changes().are("csv-dates", files);
    running.apply(Action::ToggleChatPanel);
    running
}

fn paths(running: &Running) -> Vec<&str> {
    let files = running.state().changes().files.iter();
    files.map(|file| &*file.path).collect()
}

fn diff(running: &Running) -> &OpenDiff {
    running.state().open_diff().expect("開著的差異")
}

fn open_file(running: &mut Running, path: &str) {
    running.apply(Action::OpenDiff(path.into()));
}

fn times_listed(running: &Running) -> usize {
    running.computer.host.changes().times_read()
}

fn works_then_stops(running: &mut Running) {
    let host = running.computer.host.clone();
    for status in ["working", "idle"] {
        host.shows([
            FakeChat::new("t1", "Refund retries").status(status),
            FakeChat::new("t2", "Release notes"),
        ]);
        running.settle();
    }
}

#[test]
fn every_kind_of_change_is_told_apart() {
    let running = with_panel([
        FakeFile::new("added", "a", "@@ -0,0 +1 @@\n+one\n"),
        FakeFile::new("deleted", "b", "@@ -1,2 +0,0 @@\n-one\n-two\n"),
        FakeFile::new("modified", "c", DIFF),
        FakeFile::renamed("d-old", "d"),
        FakeFile::new("untracked", "e", "@@ -0,0 +1 @@\n+one\n"),
    ]);
    let changes = running.state().changes();
    assert_eq!(changes.branch.as_deref(), Some("csv-dates"));
    assert_eq!(changes.trouble, None);
    assert!(changes.read_at.is_some());
    let kinds: Vec<_> = changes.files.iter().map(|file| file.kind.clone()).collect();
    let renamed = ChangeKind::Renamed {
        from: "d-old".into(),
    };
    let expected = [
        ChangeKind::Added,
        ChangeKind::Deleted,
        ChangeKind::Modified,
        renamed,
        ChangeKind::Untracked,
    ];
    assert_eq!(kinds, expected);
    let counts: Vec<_> = changes.files.iter().map(|file| file.lines).collect();
    let count = |added, deleted| Some(LineCount { added, deleted });
    let expected = [
        count(1, 0),
        count(0, 2),
        count(3, 2),
        count(0, 0),
        count(1, 0),
    ];
    assert_eq!(counts, expected);
}

#[test]
fn changes_are_read_only_when_someone_wants_them() {
    let mut running = talking();
    running.computer.host.changes().are("main", edited());
    works_then_stops(&mut running);
    running.wait(60);
    assert_eq!(times_listed(&running), 0);

    running.apply(Action::ToggleChatPanel);
    assert_eq!(times_listed(&running), 1);
    running.wait(30);
    assert_eq!(times_listed(&running), 1);

    works_then_stops(&mut running);
    assert_eq!(times_listed(&running), 2);
    running.apply(Action::ReloadChanges);
    assert_eq!(times_listed(&running), 3);
    running.apply(Action::Reload(Viewer::Main));
    assert_eq!(times_listed(&running), 4);
}

#[test]
fn a_diff_takes_the_place_of_the_conversation_and_gives_it_back() {
    let mut running = with_panel(edited());
    assert_eq!(running.state().panel_sections().len(), 4);
    open_file(&mut running, EXPORT);
    let opened = diff(&running);
    assert_eq!(opened.file.path, EXPORT);
    let shown: Vec<_> = opened.diff.rows().iter().take(4).collect();
    let DiffRow::Section { before, after } = shown[0] else {
        panic!("先說是哪一段");
    };
    assert_eq!((*before, *after), ((18, 4), (18, 5)));
    let lines: Vec<_> = shown[1..]
        .iter()
        .filter_map(|row| match row {
            DiffRow::Line(line) => Some((line.kind, line.before, line.after, &*line.text)),
            DiffRow::Section { .. } => None,
        })
        .collect();
    let expected = [
        (LineKind::Same, Some(18), Some(18), "func row() {"),
        (LineKind::Deleted, Some(19), None, "    old()"),
        (LineKind::Added, None, Some(19), "    let day = day()"),
    ];
    assert_eq!(lines, expected);
    assert_eq!(running.state().panel_sections(), [PanelSection::Changes]);

    running.apply(Action::LeavePage);
    assert!(running.state().open_diff().is_none());
    assert_eq!(running.state().panel_sections().len(), 4);
}

#[test]
fn the_next_and_previous_file_stop_at_the_ends() {
    let mut running = with_panel(edited());
    open_file(&mut running, EXPORT);
    assert!(!diff(&running).has_previous && diff(&running).has_next);
    running.apply(Action::StepFile(Step::Previous));
    assert_eq!(diff(&running).file.path, EXPORT);
    running.apply(Action::StepFile(Step::Next));
    assert_eq!(diff(&running).file.path, TESTS);
    assert!(diff(&running).has_previous && !diff(&running).has_next);
    running.apply(Action::StepFile(Step::Next));
    assert_eq!(diff(&running).file.path, TESTS);
    running.apply(Action::StepFile(Step::Previous));
    assert_eq!(diff(&running).file.path, EXPORT);
}

#[test]
fn the_next_and_previous_change_move_by_block() {
    let mut running = with_panel(edited());
    open_file(&mut running, EXPORT);
    assert_eq!(diff(&running).at, Some(2));
    running.apply(Action::StepChange(Step::Next));
    assert_eq!(diff(&running).at, Some(9));
    running.apply(Action::StepChange(Step::Next));
    assert_eq!(diff(&running).at, Some(9));
    running.apply(Action::StepChange(Step::Previous));
    assert_eq!(diff(&running).at, Some(2));
}

const UNTOLD: Diff = Diff::TooLarge {
    lines: None,
    size: None,
};

#[test]
fn a_file_too_large_to_show_tells_what_the_host_counted() {
    let mut running = with_panel([
        FakeFile::too_large("counted", Some((52_310, 8)), Some(9_437_184)),
        FakeFile::too_large("only-size", None, Some(9_437_184)),
        FakeFile::too_large("nothing", None, None),
    ]);
    let counted = LineCount {
        added: 52_310,
        deleted: 8,
    };
    let size = Some(9_437_184);
    for (path, lines, size) in [
        ("counted", Some(counted), size),
        ("only-size", None, size),
        ("nothing", None, None),
    ] {
        let files = &running.state().changes().files;
        let listed = files.iter().find(|file| file.path == path);
        assert_eq!(listed.expect("檔案").lines, lines, "{path}");
        open_file(&mut running, path);
        assert_eq!(
            diff(&running).diff,
            Diff::TooLarge { lines, size },
            "{path}"
        );
    }
}

#[test]
fn a_file_without_a_diff_says_why() {
    let mut running = with_panel([
        FakeFile::omitted("modified", "big", "too_large"),
        FakeFile::omitted("modified", "photo.png", "binary"),
        FakeFile::omitted("modified", ".env", "excluded"),
        FakeFile::renamed("old", "new"),
    ]);
    for (path, expected) in [
        ("big", UNTOLD),
        ("photo.png", Diff::Binary),
        (".env", Diff::Withheld),
        ("new", Diff::Unchanged),
    ] {
        open_file(&mut running, path);
        assert_eq!(diff(&running).diff, expected, "{path}");
    }
}

#[test]
fn a_file_left_out_because_the_others_are_large_is_read_alone() {
    let [export, tests] = edited();
    let mut running = with_panel([export.too_large_with_the_others(), tests]);
    assert_eq!(running.state().changes().files[0].lines, None);
    open_file(&mut running, EXPORT);
    assert_eq!(diff(&running).diff.rows().len(), 12);
    let lines = running.state().changes().files[0].lines;
    assert_eq!(
        lines,
        Some(LineCount {
            added: 3,
            deleted: 2
        })
    );
}

#[test]
fn a_host_that_cannot_show_changes_says_why() {
    for (code, trouble) in [
        ("not_git_repository", ChangesTrouble::NotGit),
        ("cwd_not_allowed", ChangesTrouble::MovedFolder),
        ("internal_error", ChangesTrouble::Failed),
    ] {
        let mut running = talking();
        let host = running.computer.host.clone();
        host.refuses("git.status", code);
        running.apply(Action::ToggleChatPanel);
        assert_eq!(running.state().changes().trouble, Some(trouble), "{code}");
        assert!(!running.state().changes().is_reading);

        host.accepts("git.status");
        host.changes().are("main", edited());
        running.apply(Action::ReloadChanges);
        assert_eq!(running.state().changes().trouble, None);
        assert_eq!(paths(&running), [EXPORT, TESTS]);
    }
}

#[test]
fn an_old_host_is_not_asked() {
    let computer = purrdr_desktop_testing::Computer::new();
    computer.host.is_version("0.6.0");
    let mut running = Running::with_the_host_of(computer);
    running.computer.host.shows(support::writing::two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    running.apply(Action::ToggleChatPanel);
    let trouble = running.state().changes().trouble;
    assert_eq!(trouble, Some(ChangesTrouble::HostTooOld));
    assert!(!running.state().can_reload_changes());
    assert_eq!(times_listed(&running), 0);
}

#[test]
fn a_file_changed_again_is_told_and_not_swapped() {
    let mut running = with_panel(edited());
    open_file(&mut running, EXPORT);
    let rows = diff(&running).diff.clone();
    let host = running.computer.host.clone();
    let newer = "@@ -1 +1 @@\n-a\n+b\n";
    host.changes()
        .are("main", [FakeFile::new("modified", EXPORT, newer)]);
    works_then_stops(&mut running);
    assert!(diff(&running).has_changed_since);
    assert_eq!(diff(&running).diff, rows);
    assert_eq!(paths(&running), [EXPORT]);

    running.apply(Action::ReloadChanges);
    assert!(!diff(&running).has_changed_since);
    assert_eq!(diff(&running).diff.rows().len(), 3);

    host.changes().are("main", []);
    running.apply(Action::ReloadChanges);
    assert_eq!(diff(&running).diff, Diff::Gone);
}

#[test]
fn another_chat_starts_from_its_conversation() {
    let mut running = with_panel(edited());
    open_file(&mut running, EXPORT);
    open(&mut running, "Release notes");
    assert!(running.state().open_diff().is_none());
    assert_eq!(times_listed(&running), 2);
}

#[test]
fn a_read_only_computer_can_look() {
    let mut running = talking();
    running.computer.host.terminal().is_read_only();
    running.computer.host.changes().are("main", edited());
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.comes_back();
    running.finish_retries();
    running.settle();
    running.apply(Action::ToggleChatPanel);
    open_file(&mut running, EXPORT);
    assert!(!diff(&running).diff.rows().is_empty());
}

#[test]
fn carriage_returns_and_hidden_letters_do_not_reach_the_screen() {
    let sly = "@@ -1 +1 @@\n-a\r\n+b\u{202e}c\u{1b}[31m\r\n";
    let mut running = with_panel([FakeFile::new("modified", "a", sly)]);
    open_file(&mut running, "a");
    let rows = diff(&running).diff.rows().iter();
    let texts: Vec<_> = rows
        .filter_map(|row| match row {
            DiffRow::Line(line) => Some(&*line.text),
            DiffRow::Section { .. } => None,
        })
        .collect();
    assert_eq!(texts, ["a", "bc"]);
}

#[test]
fn changes_not_read_before_the_line_is_lost_say_so_and_are_read_once_back() {
    let mut running = talking();
    running.computer.host.changes().are("csv-dates", edited());
    running.computer.host.goes_offline();
    running.settle();
    running.apply(Action::ToggleChatPanel);
    assert_eq!(
        running.state().changes().trouble,
        Some(ChangesTrouble::LineLost)
    );
    assert!(!running.state().changes().is_reading);

    running.computer.host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(running.state().changes().trouble, None);
    assert_eq!(paths(&running), [EXPORT, TESTS]);
}

#[test]
fn opening_the_panel_again_reads_the_changes_again() {
    let mut running = with_panel(edited());
    assert_eq!(times_listed(&running), 1);
    running.apply(Action::ToggleChatPanel);
    running
        .computer
        .host
        .changes()
        .are("csv-dates", [FakeFile::new("modified", EXPORT, DIFF)]);
    running.apply(Action::ToggleChatPanel);
    assert_eq!(times_listed(&running), 2);
    assert_eq!(paths(&running), [EXPORT]);
}

#[test]
fn the_terminal_takes_the_place_of_a_diff() {
    let mut running = with_panel(edited());
    open_file(&mut running, EXPORT);
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    assert!(running.state().open_diff().is_none());
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowConversation));
    assert!(running.state().open_diff().is_none());
}

#[test]
fn changes_made_while_the_line_was_lost_are_read_once_back() {
    let mut running = with_panel(edited());
    let host = running.computer.host.clone();
    host.goes_offline();
    running.settle();
    let made = FakeFile::new("modified", EXPORT, DIFF);
    host.changes().are("csv-dates", [made]);
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(paths(&running), [EXPORT]);
}

#[test]
fn an_answer_that_comes_late_stays_out_of_another_chat() {
    let mut running = with_panel(edited());
    let other = running.computer.another_host();
    other.writes("o1", [FakeMessage::agent("a1", "Hello")]);
    other.shows([FakeChat::new("o1", "Elsewhere")]);
    let theirs = FakeFile::new("added", "x.txt", "@@ -0,0 +1 @@\n+x\n");
    other.changes().are("other", [theirs]);
    running.add(&other, "Office PC");
    let host = running.computer.host.clone();
    host.holds("git.status");
    host.holds("git.diff");
    running.apply(Action::ReloadChanges);
    open(&mut running, "Elsewhere");
    host.answers_again("git.status");
    host.answers_again("git.diff");
    running.settle();
    assert_eq!(running.state().changes().branch.as_deref(), Some("other"));
    assert_eq!(paths(&running), ["x.txt"]);
}

#[test]
fn a_diff_that_comes_late_does_not_replace_the_open_one() {
    let [export, tests] = edited().map(FakeFile::too_large_with_the_others);
    let mut running = with_panel([export, tests]);
    let host = running.computer.host.clone();
    host.holds("git.diff");
    open_file(&mut running, EXPORT);
    assert_eq!(diff(&running).diff, Diff::Reading);
    open_file(&mut running, TESTS);
    host.answers_again("git.diff");
    running.settle();
    assert_eq!(diff(&running).file.path, TESTS);
    assert_eq!(diff(&running).diff.rows().len(), 3);
}

#[test]
fn what_was_read_stays_while_the_host_is_away() {
    let [export, tests] = edited();
    let mut running = with_panel([export, tests.too_large_with_the_others()]);
    open_file(&mut running, EXPORT);
    let rows = diff(&running).diff.clone();
    let host = running.computer.host.clone();
    host.goes_offline();
    running.settle();
    running.apply(Action::ReloadChanges);
    assert_eq!(paths(&running), [EXPORT, TESTS]);
    assert_eq!(diff(&running).diff, rows);
    open_file(&mut running, TESTS);
    let lost = Diff::Failed(ChangesTrouble::LineLost);
    assert_eq!(diff(&running).diff, lost);
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(diff(&running).diff.rows().len(), 3);
}

#[test]
fn reloading_with_the_panel_put_away_reads_no_changes() {
    let mut running = with_panel(edited());
    running.apply(Action::ToggleChatPanel);
    let before = times_listed(&running);
    running.apply(Action::Reload(Viewer::Main));
    assert_eq!(times_listed(&running), before);
}

#[test]
fn a_diff_not_read_while_the_host_was_away_becomes_what_it_is_now() {
    let [export, tests] = edited();
    let committed = vec![export.clone()];
    let readable = vec![export.clone(), tests.clone()];
    for (now, expected) in [(committed, None), (readable, Some(3))] {
        let mut running = with_panel([export.clone(), tests.clone().too_large_with_the_others()]);
        let host = running.computer.host.clone();
        host.goes_offline();
        running.settle();
        open_file(&mut running, TESTS);
        host.changes().are("csv-dates", now);
        host.comes_back();
        running.finish_retries();
        running.settle();
        match expected {
            None => assert_eq!(diff(&running).diff, Diff::Gone),
            Some(rows) => assert_eq!(diff(&running).diff.rows().len(), rows),
        }
        assert!(!diff(&running).has_changed_since);
    }
}

#[test]
fn a_diff_read_alone_stays_until_the_newest_arrives() {
    let [export, tests] = edited();
    let large = [export.too_large_with_the_others(), tests];
    let mut running = with_panel(large.clone());
    open_file(&mut running, EXPORT);
    let rows = diff(&running).diff.clone();
    let changes = running.computer.host.clone();
    changes.changes().cannot_be_read_alone();
    running.apply(Action::ReloadChanges);
    assert_eq!(diff(&running).diff, rows);
    assert_eq!(diff(&running).trouble, Some(ChangesTrouble::Failed));
    assert_eq!(running.state().changes().trouble, None);
}

#[test]
fn a_diff_read_alone_becomes_the_newest_when_reloaded() {
    let [export, tests] = edited();
    let mut running = with_panel([export.too_large_with_the_others(), tests.clone()]);
    open_file(&mut running, EXPORT);
    let newer = FakeFile::new("modified", EXPORT, "@@ -1 +1 @@\n-a\n+b\n");
    let newer = [newer.too_large_with_the_others(), tests];
    running.computer.host.changes().are("csv-dates", newer);
    running.apply(Action::ReloadChanges);
    assert_eq!(diff(&running).diff.rows().len(), 3);
    assert!(!diff(&running).has_changed_since);
}

#[test]
fn reloading_while_changes_are_being_read_does_not_read_them_twice() {
    let mut running = with_panel(edited());
    let host = running.computer.host.clone();
    let before = times_listed(&running);
    host.holds("git.diff");
    running.apply(Action::ReloadChanges);
    running.apply(Action::ReloadChanges);
    host.answers_again("git.diff");
    running.settle();
    assert_eq!(times_listed(&running), before + 1);
}

#[test]
fn the_next_and_previous_change_start_from_the_line_i_am_on() {
    let mut running = with_panel(edited());
    open_file(&mut running, EXPORT);
    running.apply(Action::PointAtRow(10));
    assert_eq!(diff(&running).at, Some(10));
    running.apply(Action::StepChange(Step::Previous));
    assert_eq!(diff(&running).at, Some(9));
    running.apply(Action::PointAtRow(5));
    running.apply(Action::StepChange(Step::Previous));
    assert_eq!(diff(&running).at, Some(2));
    running.apply(Action::PointAtRow(5));
    running.apply(Action::ReloadChanges);
    assert_eq!(diff(&running).at, Some(5));
    running.apply(Action::PointAtRow(500));
    assert_eq!(diff(&running).at, Some(5));
}

#[test]
fn reloading_a_diff_while_the_host_is_away_says_it_is_an_old_one() {
    let mut running = with_panel(edited());
    let host = running.computer.host.clone();
    open_file(&mut running, EXPORT);
    let rows = diff(&running).diff.clone();
    host.goes_offline();
    running.settle();
    assert_eq!(diff(&running).trouble, None);
    running.apply(Action::ReloadChanges);
    assert_eq!(diff(&running).diff, rows);
    assert_eq!(diff(&running).trouble, Some(ChangesTrouble::LineLost));
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(diff(&running).trouble, None);
}

#[test]
fn reloading_keeps_the_line_i_am_on_when_lines_move() {
    let [export, tests] = edited();
    let moved = DIFF.replace("struct CSV\n", "struct CSV\n+// new\n");
    let moved = FakeFile::new("modified", EXPORT, &moved);
    let alone = |file: &FakeFile| file.clone().too_large_with_the_others();
    for (was, now) in [
        (export.clone(), moved.clone()),
        (alone(&export), alone(&moved)),
    ] {
        let mut running = with_panel([was, tests.clone()]);
        open_file(&mut running, EXPORT);
        running.apply(Action::PointAtRow(8));
        let changes = running.computer.host.clone();
        changes.changes().are("csv-dates", [now, tests.clone()]);
        running.apply(Action::ReloadChanges);
        assert_eq!(diff(&running).diff.rows().len(), 13);
        assert_eq!(diff(&running).at, Some(9));
    }
}
