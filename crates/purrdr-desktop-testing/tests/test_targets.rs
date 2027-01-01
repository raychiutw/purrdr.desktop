//! 每個套件的測試併成一個執行檔(`tests/main.rs`)，少連結幾百次。
//! 代價是 `autotests = false`:新的測試檔沒有登記就不會編譯，也不會有人發現，所以在這裡檢查。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn read(file: PathBuf) -> String {
    let text = fs::read_to_string(&file);
    let text = text.unwrap_or_else(|error| panic!("{}:{error}", file.display()));
    text.replace("\r\n", "\n")
}

fn packages() -> Vec<PathBuf> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let entries = fs::read_dir(crates).expect("crates 資料夾");
    let folders = entries.map(|entry| entry.expect("套件").path());
    folders
        .filter(|folder| folder.join("Cargo.toml").is_file())
        .collect()
}

fn test_files(package: &Path) -> BTreeSet<String> {
    let Ok(entries) = fs::read_dir(package.join("tests")) else {
        return BTreeSet::new();
    };
    let files = entries.map(|entry| entry.expect("測試檔").path());
    files
        .filter(|file| file.extension().is_some_and(|kind| kind == "rs"))
        .map(|file| file.file_stem().expect("檔名").display().to_string())
        .collect()
}

fn modules(main: &str) -> BTreeSet<String> {
    let names = main.lines().filter_map(|line| {
        let name = line.strip_prefix("mod ")?.strip_suffix(';')?;
        Some(name.to_owned())
    });
    names.collect()
}

fn own_targets(manifest: &str) -> BTreeSet<String> {
    let tables = manifest.split("\n[").filter_map(|table| {
        let table = table.strip_prefix("[test]]\n")?;
        let name = table.lines().find_map(|line| line.strip_prefix("name = "));
        Some(name.expect("[[test]] 的 name").trim_matches('"').to_owned())
    });
    tables.collect()
}

#[test]
fn every_test_file_ends_up_in_one_test_binary() {
    let mut merged = 0;
    for package in packages() {
        let files = test_files(&package);
        if files.len() < 2 {
            continue;
        }
        let name = package.display();
        let manifest = read(package.join("Cargo.toml"));
        assert!(
            manifest.contains("\nautotests = false\n"),
            "{name} 的每個測試檔各自連結一個執行檔，要併進 tests/main.rs"
        );
        let main = read(package.join("tests/main.rs"));
        let modules = modules(&main);
        let own = own_targets(&manifest);
        assert!(own.contains("main"), "{name} 的 [[test]] 少了 main");
        let twice: Vec<_> = modules.intersection(&own).collect();
        assert!(twice.is_empty(), "{name} 有測試檔會跑兩次:{twice:?}");
        let known: BTreeSet<_> = modules.union(&own).cloned().collect();
        let left_out: Vec<_> = files.difference(&known).collect();
        assert!(
            left_out.is_empty(),
            "{name} 有測試檔不會跑，要在 tests/main.rs 加 mod 或在 Cargo.toml 加 [[test]]:{left_out:?}"
        );
        merged += 1;
    }
    assert_eq!(merged, 2, "核心與畫面兩個套件");
}
