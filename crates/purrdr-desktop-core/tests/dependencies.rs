use std::process::Command;

#[test]
fn the_core_does_not_depend_on_gpui() {
    let output = Command::new(env!("CARGO"))
        .args(["tree", "--locked", "--package", "purrdr-desktop-core"])
        .args(["--target", "all", "--all-features", "--edges", "all"])
        .args(["--prefix", "none", "--format", "{p}"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("執行 cargo tree");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let packages = String::from_utf8(output.stdout).expect("UTF-8");
    assert!(packages.contains("purrdr-desktop-core"));
    let gpui: Vec<_> = packages
        .lines()
        .filter(|package| package.starts_with("gpui") || package.starts_with("purrdr-desktop v"))
        .collect();
    assert!(gpui.is_empty(), "核心套件不能依賴畫面:{gpui:#?}");
}
