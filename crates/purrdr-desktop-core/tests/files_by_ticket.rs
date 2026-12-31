mod support;

use std::path::PathBuf;

use purrdr_desktop_core::{
    Action, EditorAct, FileOrder, FileSort, FilesAct, FilesQuestion, FilesTrouble, HostPart,
    HostStatus, SameName, Transfer, TransferStatus, Typed, UpkeepAct,
};
use support::Running;
use support::files::{LEDGER, there};

const MIB: u64 = 1 << 20;

fn answer(running: &mut Running, choice: SameName, for_the_rest: bool) {
    running.on_files(FilesAct::AnswerSameName {
        choice,
        for_the_rest,
    });
}

fn here(running: &Running) -> Vec<String> {
    running.managed_files().names_in(LEDGER)
}

fn contents(running: &Running, name: &str) -> Option<String> {
    running.managed_files().contents(&there(name))
}

fn asked(running: &Running, kind: &str) -> usize {
    running
        .computer
        .asked()
        .get(kind)
        .copied()
        .unwrap_or_default()
}

fn downloads(running: &Running) -> PathBuf {
    let into = running.computer.folder().join("Downloads");
    std::fs::create_dir_all(&into).expect("資料夾");
    into
}

fn download(running: &mut Running, names: &[&str]) {
    let into = downloads(running);
    let paths = names.iter().map(|name| there(name)).collect();
    running.on_files(FilesAct::Download { paths, into });
}

fn in_downloads(running: &Running) -> Vec<String> {
    let inside = std::fs::read_dir(downloads(running)).expect("資料夾");
    let names = inside.map(|item| {
        item.expect("項目")
            .file_name()
            .to_string_lossy()
            .into_owned()
    });
    let mut names: Vec<_> = names.collect();
    names.sort();
    names
}

fn large(running: &Running, name: &str, size: u64) -> PathBuf {
    let path = running.on_this_computer(name, "");
    let file = std::fs::File::options().write(true).open(&path);
    file.expect("檔案").set_len(size).expect("大小");
    path
}

fn goes_offline(running: &mut Running) {
    running.computer.host.goes_offline();
    running.settle();
}

fn comes_back(running: &mut Running) {
    running.computer.host.comes_back();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Connected);
}

fn directly_connected(paths: &[&str]) -> Running {
    let running = Running::with_a_direct_host();
    running.managed_files().has_folder(LEDGER);
    running.showing(paths)
}

fn nothing_there() -> Running {
    let running = Running::with_a_host();
    running.managed_files().has_folder(LEDGER);
    running.showing(&[])
}

fn only(running: &Running) -> &Transfer {
    match running.window().transfers.as_slice() {
        [transfer] => transfer,
        others => panic!("應該只有一個傳輸:{}", others.len()),
    }
}

fn has_failed(running: &Running, name: &str) -> bool {
    let mut transfers = running.window().transfers.iter();
    transfers.any(|transfer| transfer.name == name && transfer.has_failed())
}

#[test]
fn nothing_is_read_before_agreeing_and_each_host_is_asked_by_itself() {
    let mut running = Running::with_a_host();
    let office = running.computer.another_host();
    let office_id = running.add(&office, "Office PC");
    let studio = running.host_id();
    running.apply(Action::OpenFiles(studio.clone()));
    assert!(!running.window().is_allowed);
    assert_eq!(asked(&running, "files.list"), 0);

    running.on_files(FilesAct::Allow);
    assert!(running.window().is_allowed);
    assert!(running.state().may_manage_files(&studio));
    assert!(!running.state().may_manage_files(&office_id));
    running.apply(Action::OpenFiles(office_id.clone()));
    let window = running.state().files_window(&office_id).expect("檔案視窗");
    assert!(!window.is_allowed);

    let mut running = running.reopen();
    assert!(running.state().may_manage_files(&studio));
    assert!(!running.state().may_manage_files(&office_id));
    running.apply(Action::OpenFiles(studio));
    assert!(running.window().is_allowed);
}

#[test]
fn choosing_the_same_order_again_turns_it_round() {
    let by_name = FileSort::by(FileOrder::Name);
    let again = by_name.chosen_again(FileOrder::Name);
    assert_ne!(by_name.descending, again.descending);
    assert_eq!(again.chosen_again(FileOrder::Name), by_name);
    assert_eq!(again.chosen_again(FileOrder::Size).by, FileOrder::Size);
}

#[test]
fn searching_covers_only_this_folder_and_ends_when_leaving_it() {
    let mut running = Running::with_files(&["docs/export.csv", "Sample.CSV", "README.md"]);
    running.on_files(FilesAct::Search(Typed::new("csv")));
    assert_eq!(running.listed(), ["Sample.CSV"]);
    running.on_files(FilesAct::Search(Typed::new("發票")));
    assert!(running.listed().is_empty());
    assert_eq!(running.window().total, 3);
    running.on_files(FilesAct::Go(there("docs")));
    assert_eq!(running.window().search, "");
    assert_eq!(running.listed(), ["export.csv"]);
}

#[test]
fn an_empty_folder_is_not_mistaken_for_one_being_read() {
    let mut running = Running::with_files(&["a.txt"]);
    running.managed_files().has_folder(&there("empty"));
    running.on_files(FilesAct::Go(there("empty")));
    let window = running.window();
    assert!(window.is_read && !window.is_loading && window.items.is_empty());
    assert_eq!(window.trouble, None);
    assert!(window.can_upload());
}

#[test]
fn an_offline_host_keeps_the_list_and_is_read_again_when_it_is_back() {
    let mut running = Running::with_files(&["a.txt"]);
    goes_offline(&mut running);
    assert_eq!(running.listed(), ["a.txt"]);
    assert!(!running.window().is_reached);
    running.managed_files().has_file(&there("b.txt"), "b");
    comes_back(&mut running);
    assert!(running.window().is_reached);
    assert_eq!(running.listed(), ["a.txt", "b.txt"]);
}

#[test]
fn reloading_a_long_folder_keeps_what_was_loaded_and_what_was_selected() {
    let running = Running::with_a_host();
    running.managed_files().lists_at_once(2);
    let mut running = running.showing(&["a", "b", "c"]);
    running.on_files(FilesAct::LoadMore);
    running.select_file("c");
    running.on_files(FilesAct::Reload);
    assert_eq!(running.listed(), ["a", "b", "c"]);
    assert_eq!(running.window().selected_items().len(), 1);
}

#[test]
fn an_old_host_is_not_asked_for_files() {
    let running = Running::with_a_host();
    running.managed_files().is_too_old();
    let mut running = running.reopen();
    running.apply(Action::OpenFiles(running.host_id()));
    running.on_files(FilesAct::Allow);
    assert!(running.window().is_too_old);
    running.on_files(FilesAct::Go(LEDGER.into()));
    assert_eq!(
        asked(&running, "files.list") + asked(&running, "files.roots"),
        0
    );
}

#[test]
fn reloading_keeps_the_list_and_selection_until_the_answer_comes() {
    let mut running = Running::with_files(&["a.txt", "b.txt"]);
    running.select_file("b.txt");
    running.computer.host.holds("files.list");
    running.managed_files().has_file(&there("c.txt"), "c");
    running.on_files(FilesAct::Reload);
    assert_eq!(running.listed(), ["a.txt", "b.txt"]);
    assert_eq!(running.window().selected_items().len(), 1);
    running.computer.host.answers_again("files.list");
    running.settle();
    assert_eq!(running.listed(), ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(running.window().selected_items()[0].name, "b.txt");
}

#[test]
fn a_late_answer_does_not_replace_the_folder_opened_after_it() {
    let mut running = Running::with_files(&["one/1.txt", "two/2.txt"]);
    running.computer.host.holds("files.list");
    running.on_files(FilesAct::Go(there("one")));
    running.on_files(FilesAct::Go(there("two")));
    running.computer.host.answers_again("files.list");
    running.settle();
    assert_eq!(
        running.window().folder.as_deref(),
        Some(there("two").as_str())
    );
    assert_eq!(running.listed(), ["2.txt"]);
}

#[test]
fn a_folder_that_is_no_longer_allowed_is_told_and_how_to_add_one_is_shown() {
    let mut running = Running::with_files(&["a.txt"]);
    running.managed_files().allows_nothing();
    running.on_files(FilesAct::Reload);
    assert_eq!(running.window().trouble, Some(FilesTrouble::NotAllowed));

    let host = running.host_id();
    running.apply(Action::ShowHostPage(host.clone()));
    running.apply(Action::OnHost(host, UpkeepAct::Show(HostPart::Files)));
    let allowed = &running.state().allowed_folders;
    assert!(allowed.is_known && allowed.folders.is_empty());
    assert!(allowed.add_command.starts_with("purrdr file-roots add"));
}

#[test]
fn a_new_folder_the_host_cannot_name_so_says_the_name_is_wrong() {
    let mut running = Running::with_files(&["a.txt"]);
    running
        .computer
        .host
        .refuses("files.mkdir", "invalid_message");
    running.select_file("a.txt");
    running.on_files(FilesAct::PickDestination { copies: false });
    running.on_files(FilesAct::PlaceIn(LEDGER.into()));
    running.on_files(FilesAct::NewFolderIn(Typed::new("a:b")));
    let picker = running.window().destination.as_ref().expect("選目的地");
    assert_eq!(picker.trouble, Some(FilesTrouble::InvalidName));
}

#[test]
fn saving_as_a_name_the_host_cannot_use_says_the_name_is_wrong() {
    let mut running = Running::with_files(&["notes.md"]);
    running.on_files(FilesAct::Open(there("notes.md")));
    running
        .computer
        .host
        .refuses("files.text.write", "invalid_message");
    let id = running.state().editors[0].id;
    running.apply(Action::OnEditor(id, EditorAct::StartSavingAs));
    let name = Typed::new("a:b.md");
    running.apply(Action::OnEditor(id, EditorAct::SaveAs(name)));
    let saving = running.state().editors[0].saving_as.as_ref();
    let trouble = saving.expect("留在原地").trouble;
    assert_eq!(trouble, Some(FilesTrouble::InvalidName));
}

#[test]
fn answering_before_the_count_arrives_deletes_nothing() {
    let mut running = Running::with_files(&["out/1.txt"]);
    running.computer.host.holds("files.delete");
    running.select_file("out");
    running.on_files(FilesAct::Delete);
    let question = &running.window().question;
    assert!(matches!(question, Some(FilesQuestion::Delete(deleting)) if deleting.is_counting));
    running.on_files(FilesAct::Answer(true));
    running.computer.host.answers_again("files.delete");
    running.settle();
    assert_eq!(here(&running), ["out"]);
}

#[test]
fn a_folder_with_protected_files_is_left_whole() {
    let mut running = Running::with_files(&["config/key.pem", "config/a.txt"]);
    running
        .managed_files()
        .refuses(&there("config"), "files_protected");
    running.select_file("config");
    running.on_files(FilesAct::Delete);
    let trouble = match &running.window().question {
        Some(FilesQuestion::Delete(deleting)) => deleting.trouble,
        _ => None,
    };
    assert_eq!(trouble, Some(FilesTrouble::HoldsProtected));
    running.on_files(FilesAct::Answer(true));
    assert_eq!(running.managed_files().names_in(&there("config")).len(), 2);
}

#[test]
fn an_old_host_can_only_keep_both() {
    let running = Running::with_a_host();
    running.managed_files().cannot_choose_same_names();
    let mut running = running.reopen().showing(&["a.txt", "docs/a.txt"]);
    let mine = running.on_this_computer("a.txt", "mine");
    running.upload(vec![mine]);
    let question = running.same_name();
    assert!(!question.can_replace && !question.can_skip && question.needs_update);
    answer(&mut running, SameName::Replace, false);
    assert_eq!(
        contents(&running, "a.txt").as_deref(),
        Some("a.txt"),
        "不會改成別的處理"
    );
}

#[test]
fn deleting_twice_in_a_row_is_sent_once() {
    let mut running = Running::with_files(&["a.txt", "b.txt"]);
    running.select_file("a.txt");
    running.on_files(FilesAct::Delete);
    running.computer.host.holds("files.delete");
    let before = asked(&running, "files.delete");
    running.on_files(FilesAct::Answer(true));
    running.on_files(FilesAct::Answer(true));
    running.on_files(FilesAct::Delete);
    running.on_files(FilesAct::Answer(true));
    assert_eq!(asked(&running, "files.delete"), before + 1);
    running.computer.host.answers_again("files.delete");
    running.settle();
    assert_eq!(here(&running), ["b.txt"]);
}

#[test]
fn files_and_folders_are_uploaded_here_or_into_the_folder_they_are_dropped_on() {
    let mut running = Running::with_files(&["docs/z.txt"]);
    let report = running.on_this_computer("report.txt", "report");
    let empty = running.on_this_computer("empty.txt", "");
    let photos = running.computer.folder().join("mine/photos");
    std::fs::create_dir_all(photos.join("nothing")).expect("資料夾");
    std::fs::write(photos.join("1.jpg"), "1").expect("檔案");
    running.upload(vec![report.clone(), empty, photos]);
    assert_eq!(
        here(&running),
        ["docs", "empty.txt", "photos", "report.txt"]
    );
    assert_eq!(
        running.listed(),
        ["docs", "photos", "empty.txt", "report.txt"]
    );
    assert_eq!(contents(&running, "photos/1.jpg").as_deref(), Some("1"));
    running.on_files(FilesAct::Upload {
        from: vec![report],
        into: Some(there("docs")),
    });
    assert_eq!(
        contents(&running, "docs/report.txt").as_deref(),
        Some("report")
    );
}

#[test]
fn cancelling_one_or_all_leaves_nothing_on_the_host() {
    let mut running = nothing_there();
    running.computer.host.holds("folder.upload.start");
    let files: Vec<_> = ["a", "b", "c"]
        .map(|name| running.on_this_computer(name, name))
        .into();
    running.upload(files);
    assert_eq!(running.window().active_transfers(), 3);
    let first = running.window().transfers[0].id;
    running.on_files(FilesAct::CancelTransfer(first));
    assert_eq!(running.window().active_transfers(), 2);
    running.on_files(FilesAct::CancelAllTransfers);
    assert_eq!(running.window().active_transfers(), 0);
    running.computer.host.answers_again("folder.upload.start");
    running.settle();
    assert!(here(&running).is_empty());
}

#[test]
fn a_failed_upload_stays_until_it_is_tried_again_or_cleared() {
    let mut running = nothing_there();
    running
        .managed_files()
        .refuses(&there("b"), "files_disk_full");
    let files: Vec<_> = ["a", "b"]
        .map(|name| running.on_this_computer(name, name))
        .into();
    running.upload(files);
    assert_eq!(here(&running), ["a"]);
    assert!(has_failed(&running, "b") && !has_failed(&running, "a"));
    let transfers = &running.window().transfers;
    let failed = transfers.iter().find(|it| it.name == "b").expect("失敗的");
    assert!(matches!(
        failed.status,
        TransferStatus::Failed(FilesTrouble::DiskFull)
    ));
    let id = failed.id;
    running.managed_files().accepts(&there("b"));
    running.on_files(FilesAct::TryTransferAgain(id));
    assert_eq!(here(&running), ["a", "b"]);
    assert!(!has_failed(&running, "b"));
    running.on_files(FilesAct::ClearTransfers);
    assert!(running.window().transfers.is_empty());
}

#[test]
fn a_direct_connection_takes_200_mib_and_no_more() {
    let mut running = directly_connected(&[]);
    running.computer.host.holds("folder.upload.start");
    let fits = large(&running, "fits.bin", 200 * MIB);
    running.upload(vec![fits]);
    assert!(running.window().question.is_none());
    assert_eq!(running.window().active_transfers(), 1);
    running.on_files(FilesAct::CancelAllTransfers);

    let mut running = directly_connected(&[]);
    let over = large(&running, "over.bin", 200 * MIB + 1);
    running.upload(vec![over]);
    let told = running.too_large();
    assert_eq!((told.limit, told.is_relayed), (200 * MIB, false));
    running.on_files(FilesAct::Answer(true));
    assert_eq!(asked(&running, "folder.upload.start"), 0);
}

#[test]
fn a_relay_asks_above_10_mib_and_refuses_above_50() {
    let mut running = nothing_there();
    running.computer.host.holds("folder.upload.start");
    let ten = large(&running, "ten.bin", 10 * MIB);
    running.upload(vec![ten]);
    assert!(running.window().question.is_none(), "剛好 10 MiB 不問");
    running.on_files(FilesAct::CancelAllTransfers);

    for size in [10 * MIB + 1, 50 * MIB] {
        let mut running = nothing_there();
        let file = large(&running, "large.bin", size);
        running.upload(vec![file]);
        let question = &running.window().question;
        assert!(
            matches!(question, Some(FilesQuestion::UseRelay { .. })),
            "{size}"
        );
        assert_eq!(asked(&running, "folder.upload.start"), 0);
        running.on_files(FilesAct::Answer(false));
        assert_eq!(asked(&running, "folder.upload.start"), 0);
        assert!(here(&running).is_empty());
    }

    let mut running = nothing_there();
    let over = large(&running, "over.bin", 50 * MIB + 1);
    running.upload(vec![over]);
    let told = running.too_large();
    assert_eq!((told.limit, told.is_relayed), (50 * MIB, true));
    running.on_files(FilesAct::Answer(true));
    assert_eq!(asked(&running, "folder.upload.start"), 0);
}

#[test]
fn downloads_have_the_same_limits() {
    let relayed = Running::with_a_host();
    relayed
        .managed_files()
        .has_large_file(&there("ask.bin"), 11 * MIB);
    relayed
        .managed_files()
        .has_large_file(&there("over.bin"), 51 * MIB);
    let mut running = relayed.showing(&[]);
    download(&mut running, &["over.bin"]);
    assert!(running.too_large().is_relayed);
    running.on_files(FilesAct::Answer(true));
    download(&mut running, &["ask.bin"]);
    assert!(matches!(
        running.window().question,
        Some(FilesQuestion::UseRelay { .. })
    ));
    running.on_files(FilesAct::Answer(false));
    assert!(in_downloads(&running).is_empty());

    let direct = Running::with_a_direct_host();
    direct
        .managed_files()
        .has_large_file(&there("over.bin"), 200 * MIB + 1);
    let mut running = direct.showing(&[]);
    download(&mut running, &["over.bin"]);
    assert_eq!(running.too_large().limit, 200 * MIB);
}

#[test]
fn closing_the_window_without_transfers_does_not_ask() {
    let mut running = Running::with_files(&["a.txt"]);
    download(&mut running, &["a.txt"]);
    let host = running.host_id();
    running.apply(Action::CloseFiles(host.clone()));
    assert!(running.state().files_window(&host).is_none());
}

#[test]
fn an_upload_cut_off_halfway_is_told_and_leaves_no_part_of_a_file() {
    let mut running = nothing_there();
    running.computer.host.holds("folder.upload.start");
    let file = running.on_this_computer("a.txt", "a");
    running.upload(vec![file]);
    goes_offline(&mut running);
    running.computer.host.answers_again("folder.upload.start");
    comes_back(&mut running);
    assert!(only(&running).has_failed());
    assert!(here(&running).is_empty());
    let id = only(&running).id;
    assert!(only(&running).can_try_again());
    running.on_files(FilesAct::TryTransferAgain(id));
    assert_eq!(contents(&running, "a.txt").as_deref(), Some("a"));
}

#[test]
fn a_download_that_ends_early_leaves_no_file_on_this_computer() {
    let running = Running::with_a_host();
    running
        .managed_files()
        .has_large_file(&there("demo.mov"), 5000);
    let mut running = running.showing(&[]);
    download(&mut running, &["demo.mov"]);
    assert!(only(&running).has_failed());
    assert!(in_downloads(&running).is_empty());
}

#[test]
fn removing_the_host_closes_its_window_and_stops_its_transfers() {
    let mut running = nothing_there();
    running.computer.host.holds("folder.upload.start");
    let file = running.on_this_computer("a.txt", "a");
    running.upload(vec![file]);
    running.remove_first();
    assert!(running.state().files_windows.is_empty());
    assert_eq!(running.state().transfers_under_way, 0);
}
