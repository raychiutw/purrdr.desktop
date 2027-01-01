use crate::support;

use purrdr_desktop_core::{Action, CheckFailure, NewVersion, VersionCheck};
use purrdr_desktop_testing::{Computer, FakeRelease};
use support::Running;

fn check(running: &mut Running) -> VersionCheck {
    running.apply(Action::CheckForNewVersion);
    running.state().version_check
}

fn offered(running: &Running) -> Option<&str> {
    let offered = running.state().new_version.as_ref();
    offered.map(|offered| offered.version.as_str())
}

#[test]
fn a_newer_release_is_offered_with_its_page() {
    let mut running = Running::new();
    running
        .computer
        .github
        .publishes([FakeRelease::new("0.2.0"), FakeRelease::new("0.1.0")]);
    assert_eq!(running.state().version_check, VersionCheck::NotAsked);
    assert_eq!(check(&mut running), VersionCheck::Found);
    assert_eq!(
        running.state().new_version,
        Some(NewVersion {
            version: "0.2.0".into(),
            page: "https://github.com/raychiutw/purrdr.desktop/releases/tag/v0.2.0".into(),
        })
    );
    assert_eq!(running.state().version, "0.1.0");
}

#[test]
fn only_a_newer_version_is_offered() {
    let mut running = Running::new();
    running.computer.version = "0.9.0";
    let mut running = running.reopen();
    for (published, expected) in [
        (vec!["0.9.0"], None),
        (vec!["0.8.9", "0.1.0"], None),
        (vec![], None),
        (vec!["0.9.1", "0.10.0", "0.9.0"], Some("0.10.0")),
    ] {
        let releases = published.iter().map(|version| FakeRelease::new(version));
        running.computer.github.publishes(releases);
        let told = match expected {
            Some(_) => VersionCheck::Found,
            None => VersionCheck::UpToDate,
        };
        assert_eq!(check(&mut running), told, "{published:?}");
        assert_eq!(offered(&running), expected, "{published:?}");
    }
}

#[test]
fn a_version_counts_only_with_an_installer_for_this_system() {
    let installers = [
        "macos-arm64.dmg",
        "macos-x64.dmg",
        "windows-x64-setup.exe",
        "linux-x64.deb",
    ];
    for installer in installers {
        let mut computer = Computer::new();
        computer.installer = installer;
        let mut running = Running::on(computer);
        let others = installers.into_iter().filter(|other| *other != installer);
        let for_others = others.map(|other| FakeRelease::new("0.4.0").only_for(other));
        let not_ours = ["Purrdr-0.1.0-", "Purrdr-0.3.0-beta.1-", "Old-Purrdr-0.3.0-"];
        let not_ours = not_ours.map(|start| format!("{start}{installer}"));
        let not_ours = not_ours.each_ref().map(String::as_str);
        let ours = [
            FakeRelease::new("0.3.0").with_files(&not_ours),
            FakeRelease::new("0.2.0").only_for(installer),
        ];
        running.computer.github.publishes(for_others.chain(ours));
        assert_eq!(check(&mut running), VersionCheck::Found, "{installer}");
        assert_eq!(offered(&running), Some("0.2.0"), "{installer}");
    }
}

fn running_version(version: &'static str) -> Running {
    let mut computer = Computer::new();
    computer.version = version;
    Running::on(computer)
}

#[test]
fn a_regular_version_ignores_test_versions() {
    let mut running = running_version("0.2.0");
    running.computer.github.publishes([
        FakeRelease::new("0.5.0").for_testing(),
        FakeRelease::new("0.4.0-beta.1"),
        FakeRelease::new("0.3.0"),
        FakeRelease::new("0.2.0"),
    ]);
    check(&mut running);
    assert_eq!(offered(&running), Some("0.3.0"));
}

#[test]
fn a_test_version_is_offered_both_kinds() {
    let beta = FakeRelease::new("0.2.0-beta.2");
    let marked = FakeRelease::new("0.2.0").for_testing();
    for (version, installed) in [("0.2.0-beta.2", beta), ("0.2.0", marked)] {
        for newer in [
            FakeRelease::new("0.3.0").for_testing(),
            FakeRelease::new("0.3.0"),
        ] {
            let mut running = running_version(version);
            let releases = [newer, installed.clone()];
            running.computer.github.publishes(releases);
            check(&mut running);
            assert_eq!(offered(&running), Some("0.3.0"), "{version}");
        }
    }
}

#[test]
fn a_regular_version_is_found_behind_many_test_versions() {
    let mut running = running_version("0.2.0");
    let tests = (1..=250).rev().map(|number| {
        let version = format!("0.4.0-beta.{number}");
        FakeRelease::new(&version).for_testing()
    });
    let regular = ["0.3.0", "0.2.0"].map(FakeRelease::new);
    let late_fix = [FakeRelease::new("0.1.9")];
    let releases = late_fix.into_iter().chain(tests).chain(regular);
    running.computer.github.publishes(releases);
    check(&mut running);
    assert_eq!(offered(&running), Some("0.3.0"));
    let page =
        |number| format!("/repos/raychiutw/purrdr.desktop/releases?per_page=100&page={number}");
    assert_eq!(running.computer.github.asked()[1..], [1, 2, 3].map(page));
}

#[test]
fn a_long_history_is_not_read_forever() {
    let mut running = running_version("0.2.0");
    let long_ago = (0..5000).map(|_| FakeRelease::new("0.1.0"));
    running.computer.github.publishes(long_ago);
    assert_eq!(check(&mut running), VersionCheck::UpToDate);
    assert_eq!(running.computer.github.asked()[1..].len(), 10);
}

#[test]
fn a_failed_check_says_why() {
    let mut running = Running::new();
    let github = running.computer.github.clone();
    github.is_offline(true);
    let unreachable = VersionCheck::Failed(CheckFailure::Unreachable);
    assert_eq!(check(&mut running), unreachable);
    github.is_offline(false);
    for (status, body, failure) in [
        (403, r#"{"message":"rate limit"}"#, CheckFailure::Busy),
        (429, "", CheckFailure::Busy),
        (404, r#"{"message":"Not Found"}"#, CheckFailure::Unreadable),
        (500, "[]", CheckFailure::Unreadable),
        (301, "[]", CheckFailure::Unreadable),
        (200, "<html>", CheckFailure::Unreadable),
    ] {
        github.answers(status, body);
        let told = check(&mut running);
        assert_eq!(told, VersionCheck::Failed(failure), "{status} {body}");
    }
    assert_eq!(running.state().new_version, None);
}

#[test]
fn only_one_check_runs_and_it_does_not_wait_forever() {
    let mut running = Running::new();
    let github = running.computer.github.clone();
    github.publishes([FakeRelease::new("0.2.0")]);
    github.is_silent(true);
    assert_eq!(check(&mut running), VersionCheck::Checking);
    assert_eq!(check(&mut running), VersionCheck::Checking);
    assert_eq!(github.asked().len(), 2);
    running.wait(60);
    let unreachable = VersionCheck::Failed(CheckFailure::Unreachable);
    assert_eq!(running.state().version_check, unreachable);
    github.is_silent(false);
    assert_eq!(check(&mut running), VersionCheck::Found);
    assert_eq!(github.asked().len(), 3);
}

#[test]
fn later_puts_the_offer_away_until_i_check_again() {
    let mut running = Running::new();
    let github = running.computer.github.clone();
    github.publishes([FakeRelease::new("0.2.0")]);
    check(&mut running);
    running.apply(Action::PutOffNewVersion);
    assert_eq!(offered(&running), None);
    assert_eq!(running.state().version_check, VersionCheck::NotAsked);
    assert_eq!(check(&mut running), VersionCheck::Found);
    assert_eq!(offered(&running), Some("0.2.0"));
}

#[test]
fn a_read_result_goes_away_and_the_offer_stays() {
    let mut running = Running::new();
    let github = running.computer.github.clone();
    github.publishes([FakeRelease::new("0.2.0")]);
    check(&mut running);
    github.is_offline(true);
    check(&mut running);
    running.apply(Action::DismissVersionCheck);
    assert_eq!(running.state().version_check, VersionCheck::NotAsked);
    assert_eq!(offered(&running), Some("0.2.0"));
    github.is_offline(false);
    github.is_silent(true);
    check(&mut running);
    running.apply(Action::DismissVersionCheck);
    running.apply(Action::PutOffNewVersion);
    assert_eq!(running.state().version_check, VersionCheck::Checking);
}

#[test]
fn a_tag_that_is_not_a_version_is_passed_over() {
    let mut running = Running::new();
    running.computer.github.publishes([
        FakeRelease::tagged("v9.9.9/../../../../elsewhere"),
        FakeRelease::tagged("nightly"),
        FakeRelease::new("0.2.0"),
    ]);
    check(&mut running);
    assert_eq!(offered(&running), Some("0.2.0"));
}
