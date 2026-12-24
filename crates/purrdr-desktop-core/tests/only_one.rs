use std::fs;

use purrdr_desktop_core::{AlreadyOpen, OnlyOne};
use tempfile::TempDir;
use tokio::runtime::Builder;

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
        assert_eq!(runtime.block_on(asked.next()), Some(()));
    }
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
