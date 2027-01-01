use purrdr_desktop_core::{
    Action, FilesAct, FilesQuestion, FilesTrouble, SameName, Transfer, TransferStatus,
};
use purrdr_desktop_testing::Computer;
use support::Running;
use support::files::{LEDGER, there};

use crate::support;

const MIB: u64 = 1 << 20;

fn download(running: &mut Running, names: &[&str]) {
    let into = running.computer.folder().join("Downloads");
    std::fs::create_dir_all(&into).expect("資料夾");
    let paths = names.iter().map(|name| there(name)).collect();
    running.on_files(FilesAct::Download { paths, into });
}

fn downloaded(running: &Running, name: &str) -> Option<String> {
    let path = running.computer.folder().join("Downloads").join(name);
    std::fs::read_to_string(path).ok()
}

fn only(running: &Running) -> &Transfer {
    let [transfer] = running.window().transfers.as_slice() else {
        panic!("應該只有一個傳輸");
    };
    transfer
}

fn over_a_relay(names: &[&str]) -> Running {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let mut running = Running::on(computer);
    running.pair();
    running.computer.host.approve();
    running.wait(3);
    let name = "Studio Mac".into();
    running.apply(Action::FinishAddingHost { name });
    for name in names {
        running.managed_files().has_file(&there(name), "");
    }
    running.managed_files().has_file(&there("here.txt"), "");
    running.apply(Action::OpenFiles(running.host_id()));
    running.on_files(FilesAct::Allow);
    running.on_files(FilesAct::Go(LEDGER.into()));
    running
}

#[test]
fn files_go_up_and_show_that_they_arrived() {
    let mut running = Running::with_files(&["README.md"]);
    let report = running.on_this_computer("report.csv", "1,2");
    running.upload(vec![report]);
    assert_eq!(running.listed(), ["README.md", "report.csv"]);
    assert_eq!(
        running
            .managed_files()
            .contents(&there("report.csv"))
            .as_deref(),
        Some("1,2")
    );
    let transfer = only(&running);
    assert!(transfer.is_upload);
    assert_eq!((transfer.done, transfer.total), (3, 3));
    assert!(matches!(transfer.status, TransferStatus::Done { .. }));
    running.on_files(FilesAct::ClearTransfers);
    assert!(running.window().transfers.is_empty());
}

#[test]
fn files_can_be_dropped_on_a_folder_in_the_list() {
    let mut running = Running::with_files(&["Exports/old.csv"]);
    let report = running.on_this_computer("report.csv", "1,2");
    running.on_files(FilesAct::Upload {
        from: vec![report],
        into: Some(there("Exports")),
    });
    assert_eq!(
        running.managed_files().names_in(&there("Exports")),
        ["old.csv", "report.csv"]
    );
    assert_eq!(running.listed(), ["Exports"]);
}

#[test]
fn a_folder_goes_up_and_comes_down_whole() {
    let mut running = Running::with_files(&["Exports/2026/old.csv"]);
    let folder = running.computer.folder().join("Photos");
    std::fs::create_dir_all(folder.join("may")).expect("資料夾");
    std::fs::write(folder.join("may/1.txt"), "one").expect("檔案");
    running.upload(vec![folder]);
    assert_eq!(
        running
            .managed_files()
            .contents(&there("Photos/may/1.txt"))
            .as_deref(),
        Some("one")
    );
    download(&mut running, &["Exports"]);
    assert_eq!(
        downloaded(&running, "Exports/2026/old.csv").as_deref(),
        Some("Exports/2026/old.csv")
    );
}

#[test]
fn uploading_over_a_file_asks_first() {
    let mut running = Running::with_files(&["report.csv"]);
    let report = running.on_this_computer("report.csv", "new");
    running.upload(vec![report.clone()]);
    let question = running.same_name();
    assert_eq!(question.name, "report.csv");
    assert!(question.can_replace && question.can_skip);
    assert_eq!(question.there.size, Some(10));
    assert_eq!(question.coming.size, Some(3));
    assert!(question.coming.modified_at.is_some());
    running.on_files(FilesAct::AnswerSameName {
        choice: SameName::KeepBoth,
        for_the_rest: false,
    });
    assert_eq!(running.listed(), ["report (1).csv", "report.csv"]);
    let outcome = running.window().outcome.clone().expect("結果");
    assert_eq!(outcome.kept_both, 1);

    running.upload(vec![report]);
    running.on_files(FilesAct::AnswerSameName {
        choice: SameName::Replace,
        for_the_rest: false,
    });
    assert_eq!(
        running
            .managed_files()
            .contents(&there("report.csv"))
            .as_deref(),
        Some("new")
    );
}

#[test]
fn a_file_over_the_limit_is_told_before_anything_is_sent() {
    let mut running = Running::with_a_direct_host().showing(&["README.md"]);
    let limit = 200 * MIB;
    let large = running.on_this_computer("video.mov", "");
    let file = std::fs::File::options().write(true).open(&large).unwrap();
    file.set_len(limit + 1).unwrap();
    let small = running.on_this_computer("small.txt", "ok");
    running.upload(vec![large, small]);
    let told = running.too_large();
    assert_eq!((told.name.as_str(), told.count), ("video.mov", 1));
    assert_eq!((told.size, told.limit), (limit + 1, limit));
    assert!(!told.is_relayed);
    assert_eq!(only(&running).name, "small.txt");
    assert_eq!(running.listed(), ["README.md", "small.txt"]);
}

#[test]
fn a_download_that_is_already_there_is_kept_next_to_it() {
    let mut running = Running::with_files(&["a.txt"]);
    download(&mut running, &["a.txt"]);
    assert_eq!(downloaded(&running, "a.txt").as_deref(), Some("a.txt"));
    let TransferStatus::Done {
        place: Some(place), ..
    } = only(&running).status.clone()
    else {
        panic!("應該下載完成");
    };
    assert!(place.ends_with("Downloads/a.txt"));
    download(&mut running, &["a.txt"]);
    let names = std::fs::read_dir(running.computer.folder().join("Downloads"));
    assert_eq!(names.unwrap().count(), 2);
}

#[test]
fn a_failed_transfer_stays_until_it_is_tried_again() {
    let mut running = Running::with_files(&["a.txt"]);
    running
        .managed_files()
        .refuses(&there("a.txt"), "files_permission_denied");
    download(&mut running, &["a.txt"]);
    let id = only(&running).id;
    assert!(only(&running).status == TransferStatus::Failed(FilesTrouble::AccessDenied));
    running.managed_files().accepts(&there("a.txt"));
    running.on_files(FilesAct::TryTransferAgain(id));
    assert!(matches!(only(&running).status, TransferStatus::Done { .. }));
    assert_eq!(downloaded(&running, "a.txt").as_deref(), Some("a.txt"));
}

#[test]
fn a_transfer_can_be_cancelled_and_leaves_nothing() {
    let mut running = Running::with_files(&["a.txt"]);
    running.computer.host.holds("files.download");
    download(&mut running, &["a.txt"]);
    let id = only(&running).id;
    assert!(only(&running).is_active());
    assert_eq!(running.state().transfers_under_way, 1);
    running.on_files(FilesAct::CancelTransfer(id));
    assert!(running.window().transfers.is_empty());
    running.computer.host.answers_again("files.download");
    running.settle();
    assert_eq!(downloaded(&running, "a.txt"), None);
    assert_eq!(running.state().transfers_under_way, 0);
}

#[test]
fn closing_the_window_asks_about_what_is_under_way() {
    let mut running = Running::with_files(&["a.txt"]);
    let host = running.host_id();
    running.computer.host.holds("files.download");
    download(&mut running, &["a.txt"]);
    running.apply(Action::CloseFiles(host.clone()));
    assert!(running.window().question == Some(FilesQuestion::LeaveTransfers(1)));
    running.on_files(FilesAct::Answer(true));
    assert!(running.state().files_window(&host).is_none());
    assert_eq!(running.state().transfers_under_way, 1);
    running.computer.host.answers_again("files.download");
    running.settle();
    assert_eq!(downloaded(&running, "a.txt").as_deref(), Some("a.txt"));

    running.apply(Action::OpenFiles(host.clone()));
    running.on_files(FilesAct::Go(LEDGER.into()));
    running.computer.host.holds("files.download");
    download(&mut running, &["a.txt"]);
    running.apply(Action::CloseFiles(host.clone()));
    running.on_files(FilesAct::Answer(false));
    assert!(running.state().files_window(&host).is_none());
    assert_eq!(running.state().transfers_under_way, 0);
}

#[test]
fn a_relay_is_asked_about_before_using_its_quota() {
    let mut running = over_a_relay(&["movie.mov", "backup.zip"]);
    running
        .managed_files()
        .has_large_file(&there("movie.mov"), 12 * MIB);
    running
        .managed_files()
        .has_large_file(&there("backup.zip"), 60 * MIB);
    running.on_files(FilesAct::Reload);

    download(&mut running, &["movie.mov"]);
    let Some(FilesQuestion::UseRelay { count, name, size }) = running.window().question.clone()
    else {
        panic!("應該先問");
    };
    assert_eq!(
        (count, name.as_str(), size),
        (1, "movie.mov", Some(12 * MIB))
    );
    running.on_files(FilesAct::Answer(false));
    assert!(running.window().question.is_none());
    assert!(running.window().transfers.is_empty());

    download(&mut running, &["backup.zip"]);
    let told = running.too_large();
    assert_eq!(told.name, "backup.zip");
    assert_eq!((told.size, told.limit), (60 * MIB, 50 * MIB));
    assert!(told.is_relayed);
    assert!(running.window().transfers.is_empty());
    running.on_files(FilesAct::Answer(true));
    assert!(running.window().question.is_none());
}

#[test]
fn a_read_only_pairing_can_only_download() {
    let running = Running::with_files(&["a.txt"]);
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    running.on_files(FilesAct::Go(LEDGER.into()));
    let report = running.on_this_computer("report.csv", "1");
    running.upload(vec![report]);
    assert!(running.window().transfers.is_empty());
    assert_eq!(running.managed_files().names_in(LEDGER), ["a.txt"]);
    download(&mut running, &["a.txt"]);
    assert_eq!(downloaded(&running, "a.txt").as_deref(), Some("a.txt"));
}

#[test]
fn an_older_host_that_takes_no_uploads_says_so() {
    let running = Running::with_files(&["a.txt"]);
    running.managed_files().lacks("folder_upload");
    let mut running = running.reopen();
    running.on_files(FilesAct::Go(LEDGER.into()));
    assert!(!running.window().takes_uploads);
    assert!(!running.window().can_upload());
}

fn replace(running: &mut Running, for_the_rest: bool) {
    running.on_files(FilesAct::AnswerSameName {
        choice: SameName::Replace,
        for_the_rest,
    });
}

fn contents(running: &Running, name: &str) -> Option<String> {
    running.managed_files().contents(&there(name))
}

#[test]
fn an_upload_that_was_to_replace_a_file_is_not_sent_after_reconnecting() {
    let names = ["a", "b", "c"];
    let mut running = Running::with_files(&names);
    let from = names.map(|name| running.on_this_computer(name, "new"));
    running.upload(from.to_vec());
    running.computer.host.goes_offline();
    running.settle();
    replace(&mut running, true);
    assert_eq!(running.same_name().others, 2);
    running.computer.host.comes_back();
    running.finish_retries();

    running.computer.host.holds("folder.upload.start");
    replace(&mut running, true);
    running.computer.host.goes_offline();
    running.settle();
    let waited = &running.window().transfers[2];
    assert_eq!(waited.name, "c");
    assert!(waited.has_failed());
    running.computer.host.answers_again("folder.upload.start");
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(
        names.map(|name| contents(&running, name)),
        names.map(|name| Some(name.into()))
    );
}

#[test]
fn a_second_file_with_the_same_name_never_replaces_the_first() {
    let mut running = Running::with_files(&["a.txt"]);
    let first = running.on_this_computer("a.txt", "first");
    let elsewhere = first.with_file_name("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("資料夾");
    let second = elsewhere.join("a.txt");
    std::fs::write(&second, "second").expect("檔案");
    running.upload(vec![first, second]);
    replace(&mut running, false);
    assert!(running.window().question.is_none());
    let mut kept = ["a.txt", "a (1).txt"].map(|name| contents(&running, name));
    kept.sort();
    assert_eq!(kept, [Some("first".into()), Some("second".into())]);
}

#[test]
fn an_upload_nobody_knows_the_end_of_is_not_sent_again() {
    let mut running = Running::with_files(&["README.md"]);
    let report = running.on_this_computer("report.csv", "1,2");
    running.computer.host.holds("folder.upload.chunk");
    running.upload(vec![report]);
    running.computer.host.goes_offline();
    running.settle();
    running.computer.host.answers_again("folder.upload.chunk");
    running.computer.host.comes_back();
    running.finish_retries();
    assert!(only(&running).status == TransferStatus::Failed(FilesTrouble::Unsure));
    assert!(!only(&running).can_try_again());
    let asked = running.computer.asked()["folder.upload.start"];
    let id = only(&running).id;
    running.on_files(FilesAct::TryTransferAgain(id));
    assert!(only(&running).has_failed());
    assert_eq!(running.computer.asked()["folder.upload.start"], asked);
}

#[test]
fn a_folder_cut_off_halfway_may_leave_a_part_behind() {
    let mut running = Running::with_files(&["README.md"]);
    let folder = running.computer.folder().join("Photos");
    std::fs::create_dir_all(&folder).expect("資料夾");
    std::fs::write(folder.join("1.txt"), "one").expect("檔案");
    running.computer.host.holds("folder.upload.start");
    running.upload(vec![folder]);
    assert!(only(&running).may_leave_a_part());
    assert_eq!(running.state().folder_uploads_under_way, 1);
    let id = only(&running).id;
    running.on_files(FilesAct::CancelTransfer(id));
    assert!(only(&running).status == TransferStatus::Failed(FilesTrouble::Interrupted));
    assert!(only(&running).may_leave_a_part());
    assert_eq!(running.state().folder_uploads_under_way, 0);
    running.on_files(FilesAct::DismissTransfer(id));

    let report = running.on_this_computer("report.csv", "1");
    running.upload(vec![report]);
    assert!(!only(&running).may_leave_a_part());
}

#[test]
fn a_question_about_the_relay_brings_the_window_back() {
    let mut running = over_a_relay(&["movie.mov"]);
    let host = running.host_id();
    running
        .managed_files()
        .has_large_file(&there("movie.mov"), 12 * MIB);
    running.on_files(FilesAct::Reload);
    running.computer.host.holds("files.download");
    download(&mut running, &["movie.mov"]);
    running.apply(Action::CloseFiles(host.clone()));
    running.on_files(FilesAct::Answer(true));
    assert!(running.state().files_window(&host).is_none());

    running.computer.host.answers_again("files.download");
    running.settle();
    assert!(matches!(
        running.window().question,
        Some(FilesQuestion::UseRelay { count: 1, .. })
    ));
    assert!(running.window().times_asked > 0);
}

#[test]
fn what_was_kept_next_to_another_tells_its_new_name() {
    let mut running = Running::with_files(&["report.csv"]);
    let report = running.on_this_computer("report.csv", "new");
    running.upload(vec![report]);
    running.on_files(FilesAct::AnswerSameName {
        choice: SameName::KeepBoth,
        for_the_rest: false,
    });
    let kept_as = |running: &Running| match &only(running).status {
        TransferStatus::Done { kept_as, .. } => kept_as.clone(),
        _ => panic!("應該傳完"),
    };
    assert_eq!(kept_as(&running).as_deref(), Some("report (1).csv"));
    running.on_files(FilesAct::ClearTransfers);
    download(&mut running, &["report.csv"]);
    assert_eq!(kept_as(&running), None);
    running.on_files(FilesAct::ClearTransfers);
    download(&mut running, &["report.csv"]);
    let name = kept_as(&running).expect("新的名稱");
    assert_eq!(downloaded(&running, &name).as_deref(), Some("report.csv"));
    assert_ne!(name, "report.csv");
}

#[cfg(not(target_os = "linux"))]
#[test]
fn what_is_downloaded_is_marked_as_coming_from_elsewhere() {
    let mut running = Running::with_files(&["a.txt", "Exports/b.txt"]);
    download(&mut running, &["a.txt", "Exports"]);
    let folder = running.computer.folder().join("Downloads");
    for name in ["a.txt", "Exports/b.txt"] {
        assert!(
            support::files::comes_from_elsewhere(&folder.join(name)),
            "{name}"
        );
    }
}

#[test]
fn an_answered_upload_waiting_for_the_relay_is_given_up_when_the_line_is_lost() {
    let mut running = over_a_relay(&["movie.mov"]);
    let movie = running.on_this_computer("movie.mov", "x".repeat(12 << 20));
    running.upload(vec![movie]);
    replace(&mut running, false);
    assert!(only(&running).status == TransferStatus::AsksAboutRelay);
    running.computer.host.goes_offline();
    running.settle();
    assert!(only(&running).status == TransferStatus::Failed(FilesTrouble::Offline));
    assert!(!only(&running).can_try_again());
    running.computer.host.comes_back();
    running.finish_retries();
    assert!(running.window().question.is_none());
    assert_eq!(contents(&running, "movie.mov").as_deref(), Some(""));
}

#[test]
fn a_question_about_the_relay_keeps_the_window_open() {
    let mut running = over_a_relay(&["movie.mov"]);
    let host = running.host_id();
    running
        .managed_files()
        .has_large_file(&there("movie.mov"), 12 * MIB);
    running.on_files(FilesAct::Reload);
    running.computer.host.holds("files.download");
    download(&mut running, &["movie.mov"]);
    running.apply(Action::CloseFiles(host));
    running.computer.host.answers_again("files.download");
    running.settle();
    running.on_files(FilesAct::Answer(true));
    assert!(matches!(
        running.window().question,
        Some(FilesQuestion::UseRelay { count: 1, .. })
    ));
}

#[test]
fn a_folder_cut_off_before_any_progress_may_leave_a_part_behind() {
    let mut running = Running::with_files(&["README.md"]);
    let folder = running.computer.folder().join("Photos");
    std::fs::create_dir_all(&folder).expect("資料夾");
    for name in ["1.txt", "2.txt"] {
        std::fs::write(folder.join(name), "").expect("檔案");
    }
    running.computer.host.holds("folder.upload.start");
    running.upload(vec![folder]);
    running.computer.host.goes_offline();
    running.wait(200);
    assert!(only(&running).has_failed());
    assert_eq!(only(&running).done, 0);
    assert!(only(&running).may_leave_a_part());
}

fn uploads_a_folder(running: &mut Running) {
    let folder = running.computer.folder().join("Photos");
    std::fs::create_dir_all(&folder).expect("資料夾");
    std::fs::write(folder.join("1.txt"), "one").expect("檔案");
    running.upload(vec![folder]);
}

#[test]
fn a_whole_folder_cut_off_halfway_leaves_nothing_behind() {
    let running = Running::with_files(&["README.md"]);
    running.managed_files().takes_whole_folders();
    let mut running = running.reopen();
    running.on_files(FilesAct::Go(LEDGER.into()));
    running.computer.host.holds("folder.upload.start");
    uploads_a_folder(&mut running);
    assert!(only(&running).arrives_whole);
    assert!(!only(&running).may_leave_a_part());
    assert_eq!(running.state().folder_uploads_under_way, 0);
    running.computer.host.goes_offline();
    running.wait(200);
    running.computer.host.answers_again("folder.upload.start");
    running.computer.host.comes_back();
    running.finish_retries();
    running.wait(30);
    assert!(only(&running).has_failed());
    assert!(!only(&running).may_leave_a_part());
    assert_eq!(running.managed_files().names_in(LEDGER), ["README.md"]);
}

#[test]
fn a_whole_folder_arrives_in_its_place() {
    let running = Running::with_files(&["README.md"]);
    running.managed_files().takes_whole_folders();
    let mut running = running.reopen();
    running.on_files(FilesAct::Go(LEDGER.into()));
    uploads_a_folder(&mut running);
    let names = running.managed_files().names_in(LEDGER);
    assert_eq!(names, ["Photos", "README.md"]);
    let arrived = running.managed_files().contents(&there("Photos/1.txt"));
    assert_eq!(arrived.as_deref(), Some("one"));
}

fn a_folder_with(running: &Running, files: &[(&str, u64)]) -> std::path::PathBuf {
    let folder = running.computer.folder().join("Photos");
    std::fs::create_dir_all(folder.join("may")).expect("資料夾");
    for (name, size) in files {
        let file = std::fs::File::create(folder.join(name)).expect("檔案");
        file.set_len(*size).expect("大小");
    }
    folder
}

#[test]
fn a_folder_sent_over_a_relay_tells_how_much_it_is() {
    let mut running = over_a_relay(&[]);
    let folder = a_folder_with(&running, &[("may/1.mov", 12 * MIB), ("2.txt", 3)]);
    running.upload(vec![folder]);
    running.settle();
    let Some(FilesQuestion::UseRelay { name, size, .. }) = running.window().question.clone() else {
        panic!("應該先問");
    };
    assert_eq!((name.as_str(), size), ("Photos", Some(12 * MIB + 3)));
}

#[test]
fn a_folder_from_the_host_does_not_claim_a_size_nobody_knows() {
    let mut running = over_a_relay(&["Photos/2.txt"]);
    running
        .managed_files()
        .has_large_file(&there("Photos/1.mov"), 12 * MIB);
    running.on_files(FilesAct::Reload);
    download(&mut running, &["Photos"]);
    let Some(FilesQuestion::UseRelay { size, .. }) = running.window().question.clone() else {
        panic!("應該先問");
    };
    assert_eq!(size, None);
}

#[test]
fn a_file_over_the_limit_inside_a_folder_is_told_before_anything_is_sent() {
    let mut running = Running::with_a_direct_host().showing(&["README.md"]);
    let limit = 200 * MIB;
    let folder = a_folder_with(&running, &[("may/1.mov", limit + 1), ("2.txt", 3)]);
    running.upload(vec![folder]);
    let told = running.too_large();
    assert_eq!((told.name.as_str(), told.count), ("1.mov", 1));
    assert_eq!((told.size, told.limit), (limit + 1, limit));
    running.settle();
    assert_eq!(
        running.managed_files().names_in(&there("Photos")),
        ["2.txt", "may"]
    );
    let may = running.managed_files().names_in(&there("Photos/may"));
    assert_eq!(may, [""; 0]);
}

#[test]
fn a_file_can_be_downloaded_after_moving_to_another_folder() {
    let mut running = Running::with_files(&["Logs/today.log", "README.md"]);
    running.on_files(FilesAct::Go(there("Logs")));
    running.on_files(FilesAct::Go(LEDGER.into()));
    download(&mut running, &["Logs/today.log"]);
    let contents = downloaded(&running, "today.log");
    assert_eq!(contents.as_deref(), Some("Logs/today.log"));
    let paths = vec!["/etc/passwd".to_owned()];
    let into = running.computer.folder().join("Downloads");
    running.on_files(FilesAct::Download { paths, into });
    assert_eq!(running.window().transfers.len(), 1);
}

#[test]
fn files_dropped_while_the_last_ones_are_being_checked_go_up_too() {
    let mut running = Running::with_files(&["README.md"]);
    let [one, two, three] =
        ["1.txt", "2.txt", "3.txt"].map(|name| running.on_this_computer(name, name));
    running.computer.host.holds("files.list");
    running.upload(vec![one]);
    running.upload(vec![two]);
    running.upload(vec![three]);
    running.computer.host.answers_again("files.list");
    running.settle();
    assert_eq!(running.listed(), ["1.txt", "2.txt", "3.txt", "README.md"]);
}

#[test]
fn a_folder_with_very_many_files_still_tells_how_much_it_is() {
    let mut running = over_a_relay(&[]);
    let folder = a_folder_with(&running, &[("may/1.mov", 12 * MIB)]);
    for number in 0..10_001 {
        std::fs::File::create(folder.join(format!("{number}.txt"))).expect("檔案");
    }
    running.upload(vec![folder]);
    running.settle();
    let Some(FilesQuestion::UseRelay { size, .. }) = running.window().question.clone() else {
        panic!("應該先問");
    };
    assert_eq!(size, Some(12 * MIB));
}

#[test]
fn what_i_was_told_about_the_first_files_is_not_replaced_by_the_next() {
    let mut running = Running::with_a_direct_host().showing(&["README.md"]);
    let limit = 200 * MIB;
    let folder = a_folder_with(&running, &[("one.mov", limit + 1), ("two.mov", limit + 1)]);
    let missing = folder.join("missing.txt");
    let small = running.on_this_computer("small.txt", "small");
    running.upload(vec![folder.join("one.mov"), missing]);
    running.upload(vec![folder.join("two.mov"), small]);
    running.settle();
    assert_eq!(running.too_large().name, "one.mov");
    running.on_files(FilesAct::Answer(true));
    running.settle();
    assert_eq!(running.too_large().name, "two.mov");
    running.on_files(FilesAct::Answer(true));
    running.settle();
    assert_eq!(running.listed(), ["README.md", "small.txt"]);
    let outcome = running.window().outcome.clone().expect("沒完成的項目");
    let names = outcome.not_done.iter().map(|item| item.name.as_str());
    assert_eq!(names.collect::<Vec<_>>(), ["missing.txt"]);
}
