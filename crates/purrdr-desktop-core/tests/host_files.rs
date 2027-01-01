use crate::support;

use std::fs;
use std::path::{Path, PathBuf};

use purrdr_desktop_core::{
    Action, FileAct, FileKind, FileStage, FileTrouble, HostFile, HostPath, ReadyFile, TooLargeFile,
    safe_name, told_file_size,
};
use purrdr_desktop_testing::{Certificate, Computer, FakeHost, FakeSource, Herdr};
use support::Running;
use tempfile::TempDir;

const PICTURE: &str = "/work/shots/chart.png";
const REPORT: &str = "/work/報告 v2.pdf";
const MB: usize = 1024 * 1024;

fn file(running: &Running, path: &str) -> HostPath {
    HostPath::new(&running.state().hosts[0].id, path)
}

fn act(running: &mut Running, path: &str, act: FileAct) {
    let file = file(running, path);
    running.apply(Action::OnFile(file, act));
}

fn shown<'a>(running: &'a Running, path: &str) -> &'a HostFile {
    let file = file(running, path);
    running.state().file(&file).expect("檔案")
}

fn stage<'a>(running: &'a Running, path: &str) -> &'a FileStage {
    &shown(running, path).stage
}

fn with_files() -> (Running, FakeHost) {
    let running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.files().has(PICTURE, "a picture");
    host.files().has(REPORT, "a report");
    (running, host)
}

fn ready(running: &mut Running) -> ReadyFile {
    let mut ready = running.desktop.take_ready_files();
    assert_eq!(ready.len(), 1);
    ready.remove(0)
}

fn opened(running: &mut Running) -> PathBuf {
    match ready(running) {
        ReadyFile::Open(path) | ReadyFile::QuickLook(path) => path,
        ReadyFile::Copy(_) | ReadyFile::HoldsPage(..) => panic!("應該是檔案"),
    }
}

fn is_inside(folder: &Path, wanted: &[u8]) -> bool {
    let entries = fs::read_dir(folder).expect("資料夾");
    entries
        .map(|entry| entry.expect("檔案").path())
        .any(|entry| {
            if entry.is_dir() {
                return is_inside(&entry, wanted);
            }
            let content = fs::read(entry).expect("內容");
            content.windows(wanted.len()).any(|part| part == wanted)
        })
}

#[test]
fn a_picture_is_read_once_and_kept_only_in_memory() {
    let (mut running, host) = with_files();
    act(&mut running, PICTURE, FileAct::Show);
    let FileStage::Shown(content) = stage(&running, PICTURE) else {
        panic!("圖片")
    };
    assert_eq!(content.bytes(), b"a picture");
    act(&mut running, PICTURE, FileAct::Show);
    assert_eq!(host.files().read(), [PICTURE]);
    let settings = running.computer.settings_file();
    let folder = settings.parent().expect("資料夾");
    assert!(!is_inside(folder, b"a picture"));
}

#[test]
fn files_are_read_while_herdr_is_stopped() {
    let (mut running, host) = with_files();
    host.has_sources([FakeSource::new("nestor", "Nestor")]);
    host.herdr(Herdr::NotRunning);
    running.settle();
    act(&mut running, PICTURE, FileAct::Show);
    assert!(matches!(stage(&running, PICTURE), FileStage::Shown(_)));
}

#[test]
fn a_large_picture_shows_how_far_it_is() {
    let (mut running, host) = with_files();
    host.files().has(PICTURE, vec![7; 12 * MB]);
    host.files().pauses_after(Some(6 * MB as u64));
    act(&mut running, PICTURE, FileAct::Show);
    assert_eq!(shown(&running, PICTURE).percent(), Some(50));
    assert!(shown(&running, PICTURE).over_relay);
    assert!(shown(&running, PICTURE).picture_uses_quota());
    host.files().pauses_after(None);
    act(&mut running, PICTURE, FileAct::Cancel);
    act(&mut running, PICTURE, FileAct::Show);
    assert!(matches!(stage(&running, PICTURE), FileStage::Shown(_)));
}

#[test]
fn a_direct_connection_does_not_use_the_quota() {
    const HOME: &str = "https://192.0.2.20:47821";
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    let mut running = Running::on(computer);
    running.pair();
    running.computer.host.approve();
    running.wait(3);
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    let host = running.computer.host.clone();
    host.files().has(PICTURE, vec![7; 12 * MB]);
    act(&mut running, PICTURE, FileAct::Look);
    let found = shown(&running, PICTURE);
    assert_eq!(found.stage, FileStage::Found);
    assert!(!found.over_relay);
    assert!(!found.picture_uses_quota() && !found.asks_before_reading());
}

#[test]
fn what_the_host_says_no_to_is_told_apart() {
    let (mut running, host) = with_files();
    for (status, trouble) in [
        ("missing", FileTrouble::Missing),
        ("not_regular_file", FileTrouble::NotAFile),
        ("denied", FileTrouble::NotAllowed),
        ("too_large", FileTrouble::TooLarge { size: None }),
        ("unreadable", FileTrouble::Unreadable),
    ] {
        let path = format!("/work/{status}.png");
        host.files().says(&path, status);
        act(&mut running, &path, FileAct::Show);
        assert_eq!(*stage(&running, &path), FileStage::Failed(trouble));
    }
    host.files().has("/work/missing.png", "back again");
    act(&mut running, "/work/missing.png", FileAct::TryAgain);
    assert!(matches!(
        stage(&running, "/work/missing.png"),
        FileStage::Shown(_)
    ));
}

#[test]
fn a_file_the_host_does_not_send_tells_its_size() {
    let (mut running, host) = with_files();
    host.files().is_too_large("/work/film.png", 41_943_040);
    act(&mut running, "/work/film.png", FileAct::Show);
    let size = Some(41_943_040);
    let too_large = FileStage::Failed(FileTrouble::TooLarge { size });
    assert_eq!(*stage(&running, "/work/film.png"), too_large);
}

#[test]
fn an_old_host_service_is_asked_to_be_updated() {
    let computer = Computer::new();
    computer.host.is_version("0.3.0");
    let mut running = Running::with_the_host_of(computer);
    act(&mut running, PICTURE, FileAct::Show);
    let old = FileStage::Failed(FileTrouble::HostTooOld);
    assert_eq!(*stage(&running, PICTURE), old);
}

#[test]
fn a_file_changed_while_reading_leaves_nothing_behind() {
    let (mut running, host) = with_files();
    let folder = TempDir::new().expect("暫存資料夾");
    let place = folder.path().join("report.pdf");
    host.files().has(REPORT, vec![1; 2 * MB]);
    host.files().pauses_after(Some(MB as u64));
    act(&mut running, REPORT, FileAct::Save(place.clone()));
    assert!(shown(&running, REPORT).is_busy());
    host.goes_offline();
    running.settle();
    let lost = FileStage::Failed(FileTrouble::LostConnection);
    assert_eq!(*stage(&running, REPORT), lost);
    assert_eq!(fs::read_dir(folder.path()).expect("資料夾").count(), 0);
    host.comes_back();
    host.files().pauses_after(None);
    running.finish_retries();
    act(&mut running, REPORT, FileAct::TryAgain);
    assert_eq!(*stage(&running, REPORT), FileStage::Saved);
    assert_eq!(fs::read(place).expect("存好的檔案").len(), 2 * MB);
    assert_eq!(fs::read_dir(folder.path()).expect("資料夾").count(), 1);
}

#[test]
fn a_picture_goes_on_loading_after_the_connection_comes_back() {
    let (mut running, host) = with_files();
    host.files().pauses_after(Some(0));
    act(&mut running, PICTURE, FileAct::Show);
    host.goes_offline();
    running.settle();
    host.files().pauses_after(None);
    host.comes_back();
    running.finish_retries();
    assert!(matches!(stage(&running, PICTURE), FileStage::Shown(_)));
}

#[test]
fn an_opened_file_is_kept_until_the_app_ends() {
    let (mut running, _host) = with_files();
    act(&mut running, REPORT, FileAct::Open);
    let opened_at = opened(&mut running);
    assert_eq!(fs::read(&opened_at).expect("檔案"), b"a report");
    assert_eq!(
        opened_at.file_name().and_then(|name| name.to_str()),
        Some("報告 v2.pdf")
    );
    act(&mut running, REPORT, FileAct::QuickLook);
    assert!(matches!(ready(&mut running), ReadyFile::QuickLook(_)));
    drop(running.desktop);
    assert!(!opened_at.exists());
}

#[test]
fn opened_files_do_not_pile_up() {
    let (mut running, host) = with_files();
    let mut places = Vec::new();
    for number in 0..11 {
        let path = format!("/work/{number}.pdf");
        host.files().has(&path, vec![1; 24 * MB]);
        act(&mut running, &path, FileAct::Open);
        places.push(opened(&mut running));
    }
    let left: u64 = places
        .iter()
        .filter_map(|place| fs::metadata(place).ok())
        .map(|kept| kept.len())
        .sum();
    assert!(left <= 256 * MB as u64, "{left}");
    assert!(!places[0].exists());
    assert!(places[10].exists());
}

#[test]
fn a_program_is_only_ever_saved() {
    let (mut running, host) = with_files();
    host.files().has("/work/deploy.sh", "echo hi");
    host.files().has("/work/notes.txt", "#!/bin/sh\necho hi");
    for path in ["/work/deploy.sh", "/work/notes.txt"] {
        act(&mut running, path, FileAct::Open);
        let refused = FileStage::Failed(FileTrouble::IsProgram);
        assert_eq!(*stage(&running, path), refused);
        assert!(running.desktop.take_ready_files().is_empty());
    }
    assert!(!host.files().read().contains(&"/work/deploy.sh".to_owned()));
    let long = format!("/work/{}.bat.{}", "a".repeat(116), "b".repeat(20));
    for path in ["/work/evil.bat.", "/work/evil.bat. .", &long] {
        assert_eq!(file(&running, path).kind(), FileKind::Program, "{path}");
    }
    let page = file(&running, "/work/report.html.");
    assert_eq!(page.kind(), FileKind::WebPage);
    let folder = TempDir::new().expect("暫存資料夾");
    let place = folder.path().join("deploy.sh");
    act(
        &mut running,
        "/work/deploy.sh",
        FileAct::Save(place.clone()),
    );
    assert_eq!(fs::read(place).expect("存好的檔案"), b"echo hi");
}

#[test]
fn only_small_text_can_be_copied() {
    let (mut running, host) = with_files();
    host.files().has("/work/a.txt", "第一行\nsecond");
    act(&mut running, "/work/a.txt", FileAct::CopyText);
    assert_eq!(ready(&mut running).copied(), Some("第一行\nsecond"));
    assert_eq!(*stage(&running, "/work/a.txt"), FileStage::Copied);
    host.files().has("/work/b.txt", vec![0xff, 0xfe, 0]);
    host.files().has("/work/c.txt", vec![b'a'; 2 * MB]);
    for (path, trouble) in [
        ("/work/b.txt", FileTrouble::NotText),
        ("/work/c.txt", FileTrouble::TooLargeToCopy),
    ] {
        act(&mut running, path, FileAct::CopyText);
        assert_eq!(*stage(&running, path), FileStage::Failed(trouble));
    }
    assert!(!host.files().read().contains(&"/work/c.txt".to_owned()));
}

#[test]
fn names_and_sizes_are_safe_to_show_and_keep() {
    for (name, kept) in [
        ("報告 v2.pdf", "報告 v2.pdf"),
        ("a:b?.txt", "a_b_.txt"),
        ("CON.txt", "_CON.txt"),
        ("..", "file"),
    ] {
        assert_eq!(safe_name(name), kept);
    }
    for (bytes, told) in [
        (12, "12 bytes"),
        (3_000, "3 KB"),
        (1_200_000, "1.2 MB"),
        (18_400_000, "18 MB"),
        (999_600, "1 MB"),
        (1_960_000, "2 MB"),
    ] {
        assert_eq!(told_file_size(bytes), told);
    }
}

#[test]
fn what_failed_just_before_the_line_was_lost_is_read_after_reconnecting() {
    let (mut running, host) = with_files();
    host.holds("file.stat");
    act(&mut running, PICTURE, FileAct::Show);
    running.wait(25);
    let lost = FileStage::Failed(FileTrouble::LostConnection);
    assert_eq!(*stage(&running, PICTURE), lost);
    assert!(running.state().hosts[0].is_reached);
    host.goes_offline();
    running.settle();
    assert!(!running.state().hosts[0].is_reached);
    host.answers_again("file.stat");
    host.comes_back();
    running.finish_retries();
    assert!(matches!(stage(&running, PICTURE), FileStage::Shown(_)));
}

#[test]
fn only_kinds_that_are_known_to_be_safe_are_opened() {
    let (mut running, host) = with_files();
    for name in [
        "help.chm",
        "setup.application",
        "app.appinstaller",
        "app.msixbundle",
        "add.xll",
        "a.settingcontent-ms",
        "a.library-ms",
        "a.search-ms",
        "a.diagcab",
        "a.sct",
        "a.rdp",
        "a.img",
        "a.vhdx",
        "a.jnlp",
        "a.inetloc",
        "a.fileloc",
        "a.flatpakref",
        "a.xsl",
        "a.docm",
        "a.something",
        "no-extension",
    ] {
        let path = format!("/work/{name}");
        host.files().has(&path, "hello");
        for wanted in [FileAct::Open, FileAct::QuickLook] {
            act(&mut running, &path, wanted);
            let refused = FileStage::Failed(FileTrouble::NotRecognized);
            assert_eq!(*stage(&running, &path), refused, "{name}");
        }
        assert!(file(&running, &path).kind().is_only_saved(), "{name}");
        assert!(running.desktop.take_ready_files().is_empty());
    }
    for name in [
        "a.pdf", "a.docx", "a.xlsx", "a.png", "a.heic", "a.mp4", "a.mp3", "a.txt", "a.csv", "a.rs",
        "a.vue", "a.zip", "a.tar.gz", "a.7z",
    ] {
        let path = format!("/work/{name}");
        host.files().has(&path, "hello");
        act(&mut running, &path, FileAct::Open);
        assert!(matches!(ready(&mut running), ReadyFile::Open(_)), "{name}");
    }
}

#[test]
fn a_program_is_not_looked_at_either() {
    let (mut running, host) = with_files();
    host.files().has("/work/setup.pkg", "x");
    host.files().has("/work/notes.txt", "#!/bin/sh\necho hi");
    for path in ["/work/setup.pkg", "/work/notes.txt"] {
        act(&mut running, path, FileAct::QuickLook);
        let refused = FileStage::Failed(FileTrouble::IsProgram);
        assert_eq!(*stage(&running, path), refused);
        assert!(running.desktop.take_ready_files().is_empty());
    }
}

#[test]
fn a_page_with_another_name_is_asked_about_before_it_opens() {
    let (mut running, host) = with_files();
    let xhtml = "\u{feff}<?xml version=\"1.0\"?>\n<!-- note -->\n\
        <html xmlns=\"http://www.w3.org/1999/xhtml\"><script/></html>";
    let wide: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain("<svg/>".encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    let prefixed = "<x:svg xmlns:x=\"http://www.w3.org/2000/svg\"><x:script/></x:svg>";
    let pages: [(&str, Vec<u8>); 5] = [
        ("/work/a.xml", xhtml.into()),
        ("/work/b.xml", "<SVG onload='x()'>".into()),
        ("/work/c.txt", "<!DOCTYPE html><p>hi".into()),
        ("/work/d.xml", wide),
        ("/work/e.xml", prefixed.into()),
    ];
    let acts = [FileAct::Open, FileAct::QuickLook].into_iter().cycle();
    for ((path, content), wanted) in pages.into_iter().zip(acts) {
        host.files().has(path, content);
        act(&mut running, path, wanted.clone());
        let page = file(&running, path);
        assert!(ready(&mut running) == ReadyFile::HoldsPage(page.clone(), wanted.clone()));
        assert_eq!(shown(&running, path).kind(&page), FileKind::WebPage);
        act(&mut running, path, wanted);
        assert!(opened(&mut running).exists());
    }
    host.files()
        .has("/work/data.xml", "<?xml version=\"1.0\"?><rows/>");
    act(&mut running, "/work/data.xml", FileAct::Open);
    assert!(matches!(ready(&mut running), ReadyFile::Open(_)));
}

#[cfg(not(target_os = "linux"))]
#[test]
fn files_from_the_host_are_marked_as_coming_from_elsewhere() {
    let (mut running, _host) = with_files();
    act(&mut running, REPORT, FileAct::Open);
    assert!(support::files::comes_from_elsewhere(&opened(&mut running)));
    let folder = TempDir::new().expect("暫存資料夾");
    let place = folder.path().join("report.pdf");
    act(&mut running, REPORT, FileAct::Save(place.clone()));
    assert!(support::files::comes_from_elsewhere(&place));
}

fn temporary(running: &Running) -> Vec<String> {
    let folder = running.computer.settings_file();
    let folder = folder.parent().expect("資料夾").join("opened-files");
    let mut kept = Vec::new();
    for number in fs::read_dir(folder).into_iter().flatten().flatten() {
        for file in fs::read_dir(number.path()).expect("資料夾").flatten() {
            kept.push(fs::read_to_string(file.path()).expect("內容"));
        }
    }
    kept.sort();
    kept
}

#[test]
fn canceling_leaves_nothing_behind() {
    let (mut running, host) = with_files();
    host.files().has(REPORT, vec![b'a'; 2 * MB]);
    host.files().pauses_after(Some(MB as u64));
    act(&mut running, REPORT, FileAct::Open);
    assert_eq!(shown(&running, REPORT).percent(), Some(50));
    act(&mut running, REPORT, FileAct::Cancel);
    host.files().pauses_after(None);
    running.wait(120);
    assert!(running.desktop.take_ready_files().is_empty());
    assert!(temporary(&running).is_empty());
}

#[test]
fn a_file_written_again_while_reading_is_not_put_together() {
    let (mut running, host) = with_files();
    host.holds("file.read");
    act(&mut running, REPORT, FileAct::Open);
    host.files().has(REPORT, "another report");
    host.answers_again("file.read");
    running.settle();
    let changed = FileStage::Failed(FileTrouble::Changed);
    assert_eq!(*stage(&running, REPORT), changed);
    assert!(temporary(&running).is_empty());
    act(&mut running, REPORT, FileAct::TryAgain);
    let opened = opened(&mut running);
    assert_eq!(fs::read(opened).expect("內容"), b"another report");
}

#[test]
fn opened_files_left_by_a_crash_are_removed() {
    let (mut running, _host) = with_files();
    act(&mut running, REPORT, FileAct::Open);
    assert_eq!(temporary(&running), ["a report"]);
    let running = Running::on(running.crashes());
    assert!(temporary(&running).is_empty());
}

#[test]
fn a_removed_host_takes_the_files_opened_from_it_along() {
    let (mut running, _host) = with_files();
    let other = running.computer.another_host();
    other.files().has(REPORT, "another report");
    let elsewhere = HostPath::new(&running.add(&other, "Office PC"), REPORT);
    act(&mut running, REPORT, FileAct::Open);
    running.apply(Action::OnFile(elsewhere, FileAct::Open));
    assert_eq!(running.desktop.take_ready_files().len(), 2);
    assert_eq!(temporary(&running), ["a report", "another report"]);
    running.remove_first();
    running.settle();
    assert_eq!(temporary(&running), ["another report"]);
}

#[test]
fn opening_twice_reads_once() {
    let (mut running, host) = with_files();
    let open = Action::OnFile(file(&running, REPORT), FileAct::Open);
    running.desktop.apply(open.clone());
    running.desktop.apply(open);
    running.settle();
    assert_eq!(running.desktop.take_ready_files().len(), 1);
    assert_eq!(host.files().read(), [REPORT]);
}

#[test]
fn a_computer_that_can_only_watch_opens_and_saves() {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    computer.host.files().has(REPORT, "a report");
    let mut running = Running::with_the_host_of(computer);
    act(&mut running, REPORT, FileAct::Open);
    assert!(opened(&mut running).exists());
    let folder = TempDir::new().expect("暫存資料夾");
    let place = folder.path().join("report.pdf");
    act(&mut running, REPORT, FileAct::Save(place.clone()));
    assert_eq!(fs::read(place).expect("存好的檔案"), b"a report");
}

#[test]
fn a_host_that_is_away_or_a_place_that_is_gone_is_told() {
    let (mut running, host) = with_files();
    let nowhere = running.computer.folder().join("gone/report.pdf");
    act(&mut running, REPORT, FileAct::Save(nowhere));
    let not_saved = FileStage::Failed(FileTrouble::NotSaved);
    assert_eq!(*stage(&running, REPORT), not_saved);
    host.goes_offline();
    running.settle();
    act(&mut running, REPORT, FileAct::Open);
    let lost = FileStage::Failed(FileTrouble::LostConnection);
    assert_eq!(*stage(&running, REPORT), lost);
}

#[test]
fn a_file_nobody_waits_for_any_more_is_removed_once_it_is_written() {
    for removes_host in [false, true] {
        let (mut running, _host) = with_files();
        let report = file(&running, REPORT);
        let give_up = match removes_host {
            true => Action::RemoveHost(report.host().clone()),
            false => Action::OnFile(report.clone(), FileAct::Cancel),
        };
        running.desktop.apply(Action::OnFile(report, FileAct::Open));
        running.computer.settle();
        assert_eq!(temporary(&running), ["a report"]);
        running.apply(give_up);
        assert!(running.desktop.take_ready_files().is_empty());
        assert!(temporary(&running).is_empty(), "{removes_host}");
    }
}

const LARGE: u64 = 31 * MB as u64;

fn with_a_large_picture(can_save: Option<bool>) -> (Running, FakeHost) {
    let (running, host) = with_files();
    host.files().is_too_large(PICTURE, LARGE);
    if let Some(can_save) = can_save {
        host.files().can_be_saved(PICTURE, can_save);
    }
    host.managed_files().allows("/work");
    host.managed_files().has_file(PICTURE, "a large picture");
    (running, host)
}

#[test]
fn a_picture_too_large_to_show_tells_its_size_and_whether_it_can_be_saved() {
    for (can_save, expected) in [
        (Some(true), Some(true)),
        (Some(false), Some(false)),
        (None, Some(false)),
    ] {
        let (mut running, _) = with_a_large_picture(can_save);
        act(&mut running, PICTURE, FileAct::Show);
        let size = Some(LARGE);
        let trouble = FileTrouble::TooLarge { size };
        assert_eq!(*stage(&running, PICTURE), FileStage::Failed(trouble));
        let too_large = TooLargeFile {
            size,
            can_save: expected,
        };
        assert_eq!(shown(&running, PICTURE).too_large, Some(too_large));
        assert_eq!(shown(&running, PICTURE).size, size);
        assert!(shown(&running, PICTURE).asks_before_reading());
    }
}

#[test]
fn a_picture_too_large_to_show_is_saved_where_i_said() {
    let (mut running, _) = with_a_large_picture(Some(true));
    act(&mut running, PICTURE, FileAct::Show);
    let folder = TempDir::new().expect("暫存資料夾");
    let place = folder.path().join("mine.png");
    fs::write(&place, "an older one").expect("舊的");
    act(&mut running, PICTURE, FileAct::Save(place.clone()));
    running.settle();
    assert_eq!(*stage(&running, PICTURE), FileStage::Saved);
    assert_eq!(fs::read(&place).expect("存好的檔案"), b"a large picture");
    assert_eq!(fs::read_dir(folder.path()).expect("資料夾").count(), 1);
    let is_marked = support::files::comes_from_elsewhere(&place);
    assert_eq!(is_marked, !cfg!(target_os = "linux"));
    assert!(shown(&running, PICTURE).too_large.is_some());
}

#[test]
fn a_large_picture_not_saved_leaves_what_was_there() {
    let (mut running, host) = with_a_large_picture(Some(true));
    act(&mut running, PICTURE, FileAct::Show);
    host.managed_files().refuses(PICTURE, "files_not_found");
    let folder = TempDir::new().expect("暫存資料夾");
    let place = folder.path().join("mine.png");
    fs::write(&place, "an older one").expect("舊的");
    act(&mut running, PICTURE, FileAct::Save(place.clone()));
    running.settle();
    let missing = FileStage::Failed(FileTrouble::Missing);
    assert_eq!(*stage(&running, PICTURE), missing);
    assert_eq!(fs::read(&place).expect("舊的"), b"an older one");
    assert_eq!(fs::read_dir(folder.path()).expect("資料夾").count(), 1);
}

#[test]
fn a_picture_over_what_the_relay_carries_is_not_saved() {
    let (mut running, host) = with_a_large_picture(Some(true));
    host.files().is_too_large(PICTURE, 60 * MB as u64);
    host.managed_files().has_large_file(PICTURE, 60 * MB as u64);
    act(&mut running, PICTURE, FileAct::Show);
    let too_large = shown(&running, PICTURE).too_large.expect("太大");
    assert_eq!(too_large.can_save, Some(true));
    let limit = 50 * MB as u64;
    assert_eq!(shown(&running, PICTURE).over_the_limit(), Some(limit));
    let folder = TempDir::new().expect("暫存資料夾");
    let place = folder.path().join("mine.png");
    act(&mut running, PICTURE, FileAct::Save(place));
    running.settle();
    let trouble = FileTrouble::TooLargeToSend { limit };
    assert_eq!(*stage(&running, PICTURE), FileStage::Failed(trouble));
    assert_eq!(fs::read_dir(folder.path()).expect("資料夾").count(), 0);
}

#[test]
fn whether_a_large_picture_can_be_saved_is_asked_again_when_it_was_not_told() {
    let (mut running, host) = with_a_large_picture(Some(true));
    host.files().fails_once_after(PICTURE, 1);
    act(&mut running, PICTURE, FileAct::Show);
    let size = Some(LARGE);
    let unknown = TooLargeFile {
        size,
        can_save: None,
    };
    assert_eq!(shown(&running, PICTURE).too_large, Some(unknown));
    assert!(!shown(&running, PICTURE).saves_too_large());
    act(&mut running, PICTURE, FileAct::TryAgain);
    let known = TooLargeFile {
        size,
        can_save: Some(true),
    };
    assert_eq!(shown(&running, PICTURE).too_large, Some(known));
}

#[test]
fn a_file_too_large_to_open_is_saved_where_i_said() {
    for first in [FileAct::Look, FileAct::Open] {
        let (mut running, host) = with_files();
        host.files().is_too_large(REPORT, LARGE);
        host.files().can_be_saved(REPORT, true);
        host.managed_files().allows("/work");
        host.managed_files().has_file(REPORT, "a large report");
        act(&mut running, REPORT, first);
        assert!(shown(&running, REPORT).saves_too_large());
        let folder = TempDir::new().expect("暫存資料夾");
        let place = folder.path().join("mine.pdf");
        act(&mut running, REPORT, FileAct::Save(place.clone()));
        running.settle();
        assert_eq!(*stage(&running, REPORT), FileStage::Saved);
        assert_eq!(fs::read(&place).expect("存好的檔案"), b"a large report");
    }
}
