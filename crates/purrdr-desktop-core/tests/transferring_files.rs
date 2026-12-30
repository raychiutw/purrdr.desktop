use purrdr_desktop_core::{
    Action, FilesAct, FilesQuestion, FilesTrouble, SameName, Transfer, TransferStatus,
};
use purrdr_desktop_testing::Computer;
use support::Running;
use support::files::{LEDGER, there};

mod support;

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
    assert_eq!((count, name.as_str(), size), (1, "movie.mov", 12 * MIB));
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
