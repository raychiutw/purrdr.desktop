use std::{env, fs, process::Command};

fn main() {
    println!("cargo::rerun-if-changed=Cargo.lock");
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-env-changed=BUILD_COMMIT");

    let lock = fs::read_to_string("Cargo.lock").expect("需要 Cargo.lock");
    for (package, variable) in [("gpui", "GPUI_VERSION"), ("gpui-kit", "GPUI_KIT_VERSION")] {
        println!(
            "cargo::rustc-env={variable}={}",
            locked_version(&lock, package)
        );
    }

    if let Some(log) = git(&["rev-parse", "--git-path", "logs/HEAD"]) {
        println!("cargo::rerun-if-changed={log}");
    }
    let commit = env::var("BUILD_COMMIT")
        .ok()
        .filter(|commit| !commit.is_empty())
        .map(|commit| commit.chars().take(12).collect())
        .or_else(|| git(&["describe", "--always", "--dirty", "--abbrev=12"]))
        .unwrap_or_else(|| "未知".into());
    println!("cargo::rustc-env=SOURCE_COMMIT={commit}");
}

fn locked_version(lock: &str, package: &str) -> String {
    let name = format!("name = \"{package}\"");
    let mut lines = lock.lines().skip_while(|line| *line != name);
    lines
        .nth(1)
        .and_then(|line| line.strip_prefix("version = \""))
        .and_then(|version| version.strip_suffix('"'))
        .unwrap_or_else(|| panic!("Cargo.lock 沒有 {package}"))
        .to_owned()
}

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (output.status.success() && !text.is_empty()).then_some(text)
}
