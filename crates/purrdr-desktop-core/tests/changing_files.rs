use purrdr_desktop_core::{
    Counted, FileChange, FileSelect, FilesAct, FilesQuestion, FilesTrouble, FilesWindow, Language,
    SameName, Typed, told_file_time,
};
use support::Running;
use support::files::{LEDGER, there};

use crate::support;

fn choose(running: &mut Running, choice: SameName, for_the_rest: bool) {
    running.on_files(FilesAct::AnswerSameName {
        choice,
        for_the_rest,
    });
}

fn place(running: &mut Running, copies: bool, into: &str) {
    running.on_files(FilesAct::PickDestination { copies });
    running.on_files(FilesAct::PlaceIn(into.into()));
    running.on_files(FilesAct::Place);
}

fn folders(running: &Running) -> Vec<(String, usize, bool)> {
    let picker = running.window().destination.as_ref().expect("選目的地");
    let folders = picker.folders.iter();
    folders
        .map(|folder| (folder.path.clone(), folder.depth, folder.is_unfolded))
        .collect()
}

fn not_done(window: &FilesWindow) -> Vec<(&str, FilesTrouble)> {
    let outcome = window.outcome.as_ref().expect("結果");
    let items = outcome.not_done.iter();
    items
        .map(|item| (item.name.as_str(), item.trouble))
        .collect()
}

#[test]
fn a_new_folder_is_made_and_named_in_place() {
    let mut running = Running::with_files(&["README.md"]);
    running.on_files(FilesAct::NewFolder);
    let naming = running.window().naming.clone().expect("命名");
    assert_eq!(naming.path, there("untitled folder"));
    running.name_it("  Exports ");
    assert_eq!(running.listed(), ["Exports", "README.md"]);
    assert!(running.window().naming.is_none());
    assert!(running.window().selected.contains(&there("Exports")));

    running.on_files(FilesAct::NewFolder);
    running.on_files(FilesAct::CancelNaming);
    running.on_files(FilesAct::NewFolder);
    let naming = running.window().naming.clone().expect("命名");
    assert_ne!(naming.name, "untitled folder");
    assert_eq!(running.managed_files().names_in(LEDGER).len(), 4);
}

#[test]
fn renaming_tells_a_bad_name_where_it_is_typed() {
    let mut running = Running::with_files(&["a.txt"]);
    running.on_files(FilesAct::Rename(there("a.txt")));
    running.name_it("in/side");
    let naming = running.window().naming.clone().expect("命名");
    assert_eq!(naming.trouble, Some(FilesTrouble::InvalidName));
    assert_eq!(naming.name, "in/side");
    running.name_it("b.txt");
    assert_eq!(running.listed(), ["b.txt"]);

    running.on_files(FilesAct::Rename(there("b.txt")));
    running.name_it("b.txt");
    assert!(running.window().naming.is_none());

    running
        .managed_files()
        .refuses(&there("b.txt"), "files_permission_denied");
    running.on_files(FilesAct::Rename(there("b.txt")));
    running.name_it("c.txt");
    let naming = running.window().naming.clone().expect("命名");
    assert_eq!(naming.trouble, Some(FilesTrouble::AccessDenied));
}

#[test]
fn renaming_to_a_name_already_there_is_told_where_it_is_typed() {
    let mut running = Running::with_files(&["a.txt", "b.txt", "docs/c.txt"]);
    for taken in ["b.txt", "docs"] {
        running.on_files(FilesAct::Rename(there("a.txt")));
        running.name_it(taken);
        assert!(running.window().question.is_none());
        let naming = running.window().naming.clone().expect("命名");
        assert_eq!(naming.trouble, Some(FilesTrouble::Exists));
        assert_eq!((naming.name.as_str(), naming.is_under_way), (taken, false));
    }
    assert_eq!(running.computer.asked().get("files.rename"), None);
    running.name_it("c.txt");
    assert_eq!(running.listed(), ["docs", "b.txt", "c.txt"]);

    running.on_files(FilesAct::NewFolder);
    running.name_it("docs");
    assert!(running.window().question.is_none());
    let naming = running.window().naming.clone().expect("命名");
    assert_eq!(naming.trouble, Some(FilesTrouble::Exists));
}

#[test]
fn renaming_to_a_name_not_loaded_yet_is_told_where_it_is_typed() {
    let running = Running::with_a_host();
    running.managed_files().lists_at_once(2);
    let mut running = running.showing(&["a", "b", "c"]);
    running.on_files(FilesAct::Rename(there("a")));
    running.name_it("c");
    let naming = running.window().naming.clone().expect("命名");
    assert_eq!(naming.trouble, Some(FilesTrouble::Exists));
    assert_eq!(running.managed_files().names_in(LEDGER), ["a", "b", "c"]);
}

#[test]
fn moving_asks_about_every_same_name_and_keeps_both_only_when_told() {
    let mut running = Running::with_files(&["a", "b", "c", "d", "to/a", "to/b", "to/c"]);
    running.select_files(&["a", "b", "c", "d"]);
    place(&mut running, false, &there("to"));
    assert_eq!(running.same_name().name, "a");
    assert_eq!(running.same_name().others, 2);
    choose(&mut running, SameName::Replace, false);
    assert_eq!(running.same_name().name, "b");
    assert_eq!(
        running.managed_files().names_in(LEDGER),
        ["a", "b", "c", "d", "to"]
    );
    choose(&mut running, SameName::KeepBoth, false);
    choose(&mut running, SameName::Skip, false);

    assert_eq!(
        running.managed_files().names_in(&there("to")),
        ["a", "b", "b (1)", "c", "d"]
    );
    assert_eq!(running.listed(), ["to", "c"]);
    let outcome = running.window().outcome.clone().expect("結果");
    assert_eq!(outcome.change, FileChange::Move);
    assert_eq!(
        (
            outcome.done,
            outcome.replaced,
            outcome.kept_both,
            outcome.skipped
        ),
        (3, 1, 1, 1)
    );
    running.on_files(FilesAct::DismissOutcome);
    assert!(running.window().outcome.is_none());
}

#[test]
fn one_answer_can_settle_the_rest() {
    let mut running = Running::with_files(&["a", "b", "to/a", "to/b"]);
    running.select_files(&["a", "b"]);
    place(&mut running, true, &there("to"));
    choose(&mut running, SameName::Skip, true);
    assert!(running.window().question.is_none());
    assert_eq!(running.managed_files().names_in(&there("to")), ["a", "b"]);
    assert_eq!(
        running.managed_files().contents(&there("to/a")).as_deref(),
        Some("to/a")
    );
}

#[test]
fn replacing_a_folder_tells_how_much_is_lost() {
    let mut running =
        Running::with_files(&["Exports/new.csv", "to/Exports/1.csv", "to/Exports/2.csv"]);
    running.select_file("Exports");
    place(&mut running, false, &there("to"));
    let question = running.same_name();
    assert!(question.is_folder);
    assert_eq!(question.inside, Some(2));
    choose(&mut running, SameName::Replace, false);
    assert_eq!(
        running.managed_files().names_in(&there("to/Exports")),
        ["new.csv"]
    );
}

#[test]
fn a_file_cannot_replace_a_folder() {
    let mut running = Running::with_files(&["Exports", "to/Exports/1.csv"]);
    running.select_file("Exports");
    place(&mut running, false, &there("to"));
    assert!(!running.same_name().can_replace);
    choose(&mut running, SameName::Replace, false);
    assert!(running.window().question.is_some());
    choose(&mut running, SameName::KeepBoth, false);
    assert_eq!(
        running.managed_files().names_in(&there("to")),
        ["Exports", "Exports (1)"]
    );
}

#[test]
fn copying_next_to_the_original_keeps_both_without_asking() {
    let mut running = Running::with_files(&["a.txt"]);
    running.select_file("a.txt");
    running.on_files(FilesAct::PickDestination { copies: true });
    running.on_files(FilesAct::Place);
    assert!(running.window().question.is_none());
    assert_eq!(
        running.managed_files().names_in(LEDGER),
        ["a (1).txt", "a.txt"]
    );
}

#[test]
fn a_destination_must_make_sense() {
    let mut running = Running::with_files(&["Sources/deep/a.txt", "b.txt"]);
    running.select_file("Sources");
    running.on_files(FilesAct::PickDestination { copies: false });
    let picker = running.window().destination.clone().expect("選目的地");
    assert!(!picker.can_choose);
    assert_eq!(picker.chosen, LEDGER);
    assert!(folders(&running).contains(&(there("Sources"), 2, false)));

    running.on_files(FilesAct::Unfold(there("Sources"), true));
    assert!(folders(&running).contains(&(there("Sources"), 2, true)));
    assert!(folders(&running).contains(&(there("Sources/deep"), 3, false)));
    running.on_files(FilesAct::PlaceIn(there("Sources/deep")));
    let picker = running.window().destination.clone().expect("選目的地");
    assert!(picker.goes_into_itself && !picker.can_choose);
    running.on_files(FilesAct::Place);
    assert!(running.managed_files().has(&there("Sources/deep/a.txt")));
    running.on_files(FilesAct::CancelPlacing);
    assert!(running.window().destination.is_none());
}

#[test]
fn a_folder_can_be_made_while_choosing_where_to_move() {
    let mut running = Running::with_files(&["a.txt"]);
    running.select_file("a.txt");
    running.on_files(FilesAct::PickDestination { copies: false });
    running.on_files(FilesAct::NewFolderIn(Typed::new("in/side")));
    let picker = running.window().destination.clone().expect("選目的地");
    assert_eq!(picker.trouble, Some(FilesTrouble::InvalidName));
    running.on_files(FilesAct::PlaceIn(LEDGER.into()));
    running.on_files(FilesAct::NewFolderIn(Typed::new("out")));
    let picker = running.window().destination.clone().expect("選目的地");
    assert_eq!(picker.chosen, there("out"));
    assert!(picker.can_choose);
    assert!(folders(&running).contains(&(there("out"), 2, false)));
    running.on_files(FilesAct::Place);
    assert_eq!(running.managed_files().names_in(&there("out")), ["a.txt"]);
}

#[test]
fn deleting_asks_once_with_what_is_inside() {
    let mut running = Running::with_files(&["Exports/a.csv", "Exports/old/b.csv", "c.txt"]);
    running.select_files(&["Exports", "c.txt"]);
    running.on_files(FilesAct::Delete);
    let Some(FilesQuestion::Delete(deleting)) = running.window().question.clone() else {
        panic!("應該先問");
    };
    assert_eq!(
        (
            deleting.items,
            deleting.files,
            deleting.folders,
            deleting.is_counting
        ),
        (2, 3, 1, false)
    );
    running.on_files(FilesAct::Answer(false));
    assert_eq!(running.listed(), ["Exports", "c.txt"]);

    running.on_files(FilesAct::Delete);
    running.on_files(FilesAct::Answer(true));
    assert!(running.listed().is_empty());
    assert!(running.window().outcome.is_none());
}

#[test]
fn partial_trouble_names_each_one_and_why() {
    let mut running = Running::with_files(&["a", "b", "c"]);
    running.managed_files().refuses(&there("b"), "files_in_use");
    running.on_files(FilesAct::Select(FileSelect::All));
    running.on_files(FilesAct::Delete);
    running.on_files(FilesAct::Answer(true));
    assert_eq!(running.listed(), ["b"]);
    assert_eq!(running.window().outcome.as_ref().expect("結果").done, 2);
    assert_eq!(not_done(running.window()), [("b", FilesTrouble::InUse)]);
    let can_try_again = |running: &Running| {
        let outcome = running.window().outcome.as_ref();
        outcome.is_some_and(|outcome| outcome.can_try_again)
    };
    assert!(can_try_again(&running));

    running.managed_files().accepts(&there("b"));
    running.on_files(FilesAct::TryRestAgain);
    assert!(running.window().outcome.is_none());
    assert!(running.listed().is_empty());
}

#[test]
fn a_name_the_host_does_not_allow_is_told_where_it_is_typed() {
    let mut running = Running::with_files(&["a.txt"]);
    running
        .managed_files()
        .does_not_allow_the_name(&there("a.txt"));
    running.on_files(FilesAct::Rename(there("a.txt")));
    running.name_it("CON");
    let naming = running.window().naming.clone().expect("命名");
    assert_eq!(naming.trouble, Some(FilesTrouble::InvalidName));
}

#[test]
fn an_older_host_tells_that_the_name_is_taken() {
    let running = Running::with_files(&["a.txt", "b.txt", "to/a.txt"]);
    running.managed_files().cannot_choose_same_names();
    let mut running = running.reopen();
    running.on_files(FilesAct::Go(LEDGER.into()));
    running.select_files(&["a.txt", "b.txt"]);
    place(&mut running, false, &there("to"));
    assert!(running.window().question.is_none());
    assert_eq!(
        not_done(running.window()),
        [("a.txt", FilesTrouble::Exists)]
    );
    assert_eq!(running.managed_files().names_in(LEDGER), ["a.txt", "to"]);
    assert_eq!(
        running.managed_files().names_in(&there("to")),
        ["a.txt", "b.txt"]
    );
}

#[test]
fn replacing_the_rest_still_asks_before_replacing_a_folder() {
    let mut running = Running::with_files(&["a/new", "b/new", "c", "to/a/old", "to/b/old", "to/c"]);
    running.select_files(&["a", "b", "c"]);
    place(&mut running, false, &there("to"));
    assert_eq!(running.same_name().name, "a");
    choose(&mut running, SameName::Replace, true);
    let question = running.same_name();
    assert_eq!((question.name.as_str(), question.is_folder), ("b", true));
    assert_eq!(question.others, 0);
    assert_eq!(running.managed_files().names_in(&there("to/b")), ["old"]);
    choose(&mut running, SameName::Replace, false);
    assert_eq!(running.managed_files().names_in(&there("to/b")), ["new"]);
}

#[test]
fn a_lost_answer_is_told_and_never_sent_again() {
    let mut running = Running::with_files(&["a", "to/b"]);
    running.computer.host.holds("files.move");
    running.select_file("a");
    place(&mut running, false, &there("to"));
    let under_way = running.window().under_way.clone().expect("正在移動");
    assert_eq!(under_way.change, FileChange::Move);
    assert_eq!(under_way.count, 1);
    assert_eq!(under_way.into.as_deref(), Some("to"));
    let asked = running.computer.asked()["files.move"];
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.answers_again("files.move");
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(not_done(running.window()), [("a", FilesTrouble::Unsure)]);
    let outcome = running.window().outcome.as_ref();
    assert!(outcome.is_some_and(|outcome| !outcome.can_try_again));
    running.on_files(FilesAct::TryRestAgain);
    assert_eq!(running.computer.asked()["files.move"], asked);
}

#[test]
fn a_read_only_pairing_changes_nothing() {
    let running = Running::with_files(&["a.txt", "to/b"]);
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    running.on_files(FilesAct::Go(LEDGER.into()));
    assert!(running.window().is_read_only);
    assert!(!running.window().can_change());
    running.select_file("a.txt");
    assert!(running.window().can_download());
    for act in [
        FilesAct::NewFolder,
        FilesAct::Rename(there("a.txt")),
        FilesAct::PickDestination { copies: false },
        FilesAct::Delete,
    ] {
        running.on_files(act);
        let window = running.window();
        assert!(window.naming.is_none());
        assert!(window.destination.is_none() && window.question.is_none());
    }
    assert_eq!(running.managed_files().names_in(LEDGER), ["a.txt", "to"]);
}

#[test]
fn a_same_name_cannot_be_answered_while_the_host_is_away() {
    let mut running = Running::with_files(&["a", "to/a"]);
    running.select_file("a");
    place(&mut running, false, &there("to"));
    running.computer.host.goes_offline();
    running.settle();
    choose(&mut running, SameName::Replace, false);
    assert_eq!(running.same_name().name, "a");

    running.managed_files().has_file(&there("to/a"), "newer");
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(running.computer.asked().get("files.move"), None);
    let there_now = running.managed_files().contents(&there("to/a"));
    assert_eq!(there_now.as_deref(), Some("newer"));
    choose(&mut running, SameName::KeepBoth, false);
    assert_eq!(
        running.managed_files().names_in(&there("to")),
        ["a", "a (1)"]
    );
}

#[test]
fn what_was_answered_but_not_sent_is_given_up_when_the_line_is_lost() {
    let mut running = Running::with_files(&["a", "b", "to/a", "to/b"]);
    running.select_files(&["a", "b"]);
    place(&mut running, false, &there("to"));
    choose(&mut running, SameName::Replace, false);
    assert_eq!(running.same_name().name, "b");
    running.computer.host.goes_offline();
    running.settle();
    assert!(running.window().question.is_none());
    assert_eq!(
        not_done(running.window()),
        [("a", FilesTrouble::Offline), ("b", FilesTrouble::Offline)]
    );
    let outcome = running.window().outcome.as_ref().expect("結果");
    assert!(!outcome.can_try_again);

    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(running.computer.asked().get("files.move"), None);
    assert_eq!(running.managed_files().names_in(LEDGER), ["a", "b", "to"]);
}

#[test]
fn an_older_host_question_answered_while_away_says_nothing_was_done() {
    let running = Running::with_files(&["report.csv"]);
    running.managed_files().cannot_choose_same_names();
    let mut running = running.reopen();
    running.on_files(FilesAct::Go(LEDGER.into()));
    let report = running.on_this_computer("report.csv", "new");
    running.upload(vec![report]);
    assert!(running.same_name().needs_update);
    running.computer.host.goes_offline();
    running.settle();
    choose(&mut running, SameName::KeepBoth, false);
    assert!(running.window().question.is_none());
    assert_eq!(
        not_done(running.window()),
        [("report.csv", FilesTrouble::Offline)]
    );
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(running.managed_files().names_in(LEDGER), ["report.csv"]);
}

#[test]
fn only_what_is_known_not_to_be_done_counts_as_tried_again() {
    let mut running = Running::with_files(&["a", "b", "c"]);
    running.managed_files().refuses(&there("b"), "files_in_use");
    running.managed_files().says_nothing_about(&there("c"));
    running.on_files(FilesAct::Select(FileSelect::All));
    running.on_files(FilesAct::Delete);
    running.on_files(FilesAct::Answer(true));
    let outcome = running.window().outcome.clone().expect("結果");
    assert_eq!(outcome.not_done.len(), 2);
    assert_eq!(outcome.to_try_again(), 1);
    assert!(outcome.has_unsure());
}

#[test]
fn a_new_folder_is_not_renamed_after_leaving_where_it_was_made() {
    let mut running = Running::with_files(&["src/main.rs"]);
    running.computer.host.holds("files.mkdir");
    running.on_files(FilesAct::NewFolder);
    running.on_files(FilesAct::Go(there("src")));
    running.computer.host.answers_again("files.mkdir");
    running.settle();
    assert!(running.window().naming.is_none());

    running.on_files(FilesAct::Rename(there("src/main.rs")));
    assert!(running.window().naming.is_some());
    running.on_files(FilesAct::GoUp);
    assert!(running.window().naming.is_none());
}

#[test]
fn a_folder_made_for_a_move_is_not_renamed_after_the_move_is_given_up() {
    let mut running = Running::with_files(&["a.txt"]);
    running.select_file("a.txt");
    running.on_files(FilesAct::PickDestination { copies: false });
    running.computer.host.holds("files.mkdir");
    running.on_files(FilesAct::NewFolderIn(Typed::new("out")));
    running.on_files(FilesAct::CancelPlacing);
    running.computer.host.answers_again("files.mkdir");
    running.settle();
    assert!(running.window().naming.is_none());
    assert_eq!(running.listed(), ["out", "a.txt"]);
}

#[test]
fn the_time_of_a_file_has_a_comma_in_english_only() {
    let now = "2026-12-24T09:12:00+08:00[Asia/Taipei]"
        .parse()
        .expect("現在");
    let at = "2026-12-24T01:12:00Z".parse().expect("時間");
    assert_eq!(told_file_time(at, &now, Language::English), "Today, 09:12");
    assert_eq!(
        told_file_time(at, &now, Language::TraditionalChinese),
        "今天 09:12"
    );
}

fn held(files: u64, folders: u64) -> Option<Counted> {
    Some(Counted { files, folders })
}

const OUT: [&str; 6] = [
    "out/a.js",
    "out/b.js",
    "out/lib/c.js",
    "out/lib/d.js",
    "out/map/e.js",
    "z.txt",
];

fn deletes_out(running: &mut Running, kept: &[&str], tells_the_rest: bool) {
    let kept: Vec<_> = kept.iter().map(|path| there(path)).collect();
    let kept: Vec<_> = kept.iter().map(String::as_str).collect();
    let files = running.managed_files();
    files.deletes_all_but(&there("out"), &kept, tells_the_rest);
    running.select_files(&["out"]);
    running.on_files(FilesAct::Delete);
    running.on_files(FilesAct::Answer(true));
}

#[test]
fn a_folder_that_was_partly_deleted_counts_what_went_and_what_stays() {
    let mut running = Running::with_files(&OUT);
    deletes_out(&mut running, &["out/lib/c.js", "out/lib/d.js"], true);
    let outcome = running.window().outcome.clone().expect("結果");
    let item = &outcome.not_done[0];
    assert_eq!((item.deleted, item.remaining), (held(3, 1), held(2, 1)));
    let partly = outcome.partly_deleted().expect("刪了一部分");
    assert_eq!(partly.name, "out");
    assert!(outcome.can_try_again);

    running.managed_files().deletes_everything();
    running.on_files(FilesAct::TryRestAgain);
    assert!(running.window().outcome.is_none());
    assert_eq!(running.listed(), ["z.txt"]);
}

#[test]
fn what_the_host_cannot_count_stays_unknown() {
    let mut running = Running::with_files(&OUT);
    deletes_out(&mut running, &["out/lib/c.js"], false);
    let outcome = running.window().outcome.clone().expect("結果");
    let partly = outcome.partly_deleted().expect("刪了一部分");
    assert_eq!((partly.deleted, partly.remaining), (held(4, 1), None));
}

#[test]
fn a_folder_nothing_was_deleted_from_is_not_called_partly_deleted() {
    let mut running = Running::with_files(&["out/a.js"]);
    deletes_out(&mut running, &["out/a.js"], true);
    let outcome = running.window().outcome.clone().expect("結果");
    assert_eq!(outcome.not_done.len(), 1);
    assert!(outcome.partly_deleted().is_none());

    let mut running = Running::with_files(&["out/a.js"]);
    running.select_files(&["out"]);
    running.on_files(FilesAct::Delete);
    let files = running.managed_files();
    files.refuses(&there("out"), "files_in_use");
    running.on_files(FilesAct::Answer(true));
    let outcome = running.window().outcome.clone().expect("結果");
    assert_eq!(outcome.not_done[0].deleted, None);
    assert!(outcome.partly_deleted().is_none());
}

#[test]
fn going_on_without_getting_further_still_counts_what_went_before() {
    let mut running = Running::with_files(&OUT);
    deletes_out(&mut running, &["out/lib/c.js"], true);
    running.on_files(FilesAct::TryRestAgain);
    let outcome = running.window().outcome.clone().expect("結果");
    let partly = outcome.partly_deleted().expect("刪了一部分");
    assert_eq!((partly.deleted, partly.remaining), (held(4, 1), held(1, 1)));

    let files = running.managed_files();
    files.deletes_all_but(&there("out"), &[], true);
    running.on_files(FilesAct::TryRestAgain);
    let outcome = running.window().outcome.clone().expect("結果");
    let partly = outcome.partly_deleted().expect("刪了一部分");
    assert_eq!((partly.deleted, partly.remaining), (held(5, 2), held(0, 0)));

    running.managed_files().deletes_everything();
    let files = running.managed_files();
    files.refuses(&there("out"), "files_in_use");
    running.on_files(FilesAct::TryRestAgain);
    let outcome = running.window().outcome.clone().expect("結果");
    let partly = outcome.partly_deleted().expect("刪了一部分");
    assert_eq!((partly.deleted, partly.remaining), (held(5, 2), None));
}

#[test]
fn going_on_with_a_folder_that_is_gone_by_now_is_done() {
    let mut running = Running::with_files(&OUT);
    deletes_out(&mut running, &["out/lib/c.js"], true);
    running.managed_files().deletes_everything();
    let files = running.managed_files();
    files.refuses(&there("out"), "files_not_found");
    running.on_files(FilesAct::TryRestAgain);
    let outcome = running.window().outcome.clone();
    let not_done = outcome.map(|outcome| outcome.not_done.len());
    assert_eq!(not_done.unwrap_or_default(), 0);
}

#[test]
fn deleting_again_from_the_start_counts_from_nothing() {
    let mut running = Running::with_files(&OUT);
    deletes_out(&mut running, &["out/lib/c.js"], true);
    running.on_files(FilesAct::DismissOutcome);
    deletes_out(&mut running, &["out/lib/c.js"], true);
    let outcome = running.window().outcome.clone().expect("結果");
    assert!(outcome.partly_deleted().is_none());
}
