use std::fs;
use std::time::Duration;

use purrdr_desktop_core::{AlreadyOpen, AskedTo, OnlyOne, Typed};
use tempfile::TempDir;
use tokio::runtime::Builder;
use tokio::time::timeout;

#[test]
fn opening_again_brings_the_first_one_forward() {
    let folder = TempDir::new().expect("暫存資料夾");
    let folder = folder.path().join("purrdr");
    let mut first = OnlyOne::claim(&folder).expect("第一個");
    let mut asked = first.take_opened_again().expect("只拿一次");
    assert!(first.take_opened_again().is_none());
    for _ in 0..2 {
        assert_eq!(
            OnlyOne::claim(&folder).err(),
            Some(AlreadyOpen::BroughtForward)
        );
        let runtime = Builder::new_current_thread().build().expect("runtime");
        assert_eq!(runtime.block_on(asked.next()), Some(AskedTo::ComeForward));
    }
}

#[test]
fn a_link_opened_again_is_handed_to_the_first_one() {
    let folder = TempDir::new().expect("暫存資料夾");
    let mut first = OnlyOne::claim(folder.path()).expect("第一個");
    let mut asked = first.take_opened_again().expect("只拿一次");
    let runtime = Builder::new_current_thread().build().expect("runtime");
    for link in ["purrdr://settings/host/studio".to_owned(), "長".repeat(400)] {
        let link = Typed::new(link);
        assert_eq!(
            OnlyOne::claim_with(folder.path(), Some(&link)).err(),
            Some(AlreadyOpen::BroughtForward)
        );
        assert_eq!(runtime.block_on(asked.next()), Some(AskedTo::Open(link)));
    }
}

#[test]
fn opening_at_login_leaves_the_first_one_alone() {
    let folder = TempDir::new().expect("暫存資料夾");
    let mut first = OnlyOne::claim_quietly(folder.path()).expect("第一個");
    let mut asked = first.take_opened_again().expect("只拿一次");
    assert_eq!(
        OnlyOne::claim_quietly(folder.path()).err(),
        Some(AlreadyOpen::LeftAlone)
    );
    let runtime = Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("runtime");
    let asked = runtime.block_on(async { timeout(Duration::from_millis(200), asked.next()).await });
    assert!(asked.is_err());
}

#[test]
fn a_first_one_that_does_not_answer_still_keeps_the_second_from_opening() {
    let folder = TempDir::new().expect("暫存資料夾");
    let first = OnlyOne::claim(folder.path()).expect("第一個");
    for file in fs::read_dir(folder.path()).expect("資料夾") {
        let file = file.expect("檔案").path();
        if file.extension().is_some_and(|kind| kind == "port") {
            fs::remove_file(file).expect("移除");
        }
    }
    assert_eq!(
        OnlyOne::claim(folder.path()).err(),
        Some(AlreadyOpen::NotAnswering)
    );
    drop(first);
}

#[test]
fn it_can_open_again_after_the_first_one_ended_or_crashed() {
    let folder = TempDir::new().expect("暫存資料夾");
    drop(OnlyOne::claim(folder.path()));
    assert!(OnlyOne::claim(folder.path()).is_ok());

    fs::write(folder.path().join("purrdr.lock"), "").expect("留下的檔案");
    fs::write(folder.path().join("purrdr.port"), "1 left-behind").expect("留下的檔案");
    assert!(OnlyOne::claim(folder.path()).is_ok());
}

#[test]
fn two_people_or_settings_folders_do_not_get_in_the_way() {
    let folders = [(); 2].map(|()| TempDir::new().expect("暫存資料夾"));
    let first = OnlyOne::claim(folders[0].path());
    assert!(first.is_ok());
    assert!(OnlyOne::claim(folders[1].path()).is_ok());
}
