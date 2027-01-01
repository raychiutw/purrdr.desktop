use crate::support;

use std::fs;

use jiff::Timestamp;
use purrdr_desktop_core::{
    Action, Host, HostIcon, HostId, HostStatus, HostTrouble, Reloading, is_host_name,
};
use purrdr_desktop_testing::{FakeChat, Herdr, Reply};
use support::Running;

fn host(running: &Running) -> &Host {
    &running.state().hosts[0]
}

fn id(running: &Running) -> HostId {
    host(running).id.clone()
}

fn changes_file(running: Running, change: impl FnOnce(&str) -> String) -> Running {
    let (file, saved) = (running.computer.settings_file(), running.settings());
    let Running {
        computer, desktop, ..
    } = running;
    drop(desktop);
    let changed = change(&saved);
    assert_ne!(changed, saved);
    fs::write(file, changed).expect("寫入設定檔");
    Running::on(computer)
}

#[test]
fn a_host_is_a_desktop_until_another_icon_is_chosen_and_the_choice_is_kept() {
    let mut running = Running::with_a_host();
    assert_eq!(host(&running).icon, HostIcon::Desktop);
    assert!(!running.settings().contains("\"icon\""));
    running.apply(Action::ChooseHostIcon(id(&running), HostIcon::MacMini));
    assert_eq!(host(&running).icon, HostIcon::MacMini);
    let running = running.reopen();
    assert_eq!(host(&running).icon, HostIcon::MacMini);
}

#[test]
fn icons_are_kept_under_the_names_the_phone_app_uses() {
    let names = HostIcon::ALL.map(HostIcon::saved_as);
    let expected = [
        "desktop", "laptop", "macMini", "rack", "pc", "display", "board", "console", "home",
        "cloud", "terminal", "none",
    ];
    assert_eq!(names, expected);
}

#[test]
fn an_icon_from_another_version_never_damages_the_settings() {
    for (saved, read) in [
        ("server", HostIcon::Rack),
        ("hologram", HostIcon::Desktop),
        ("none", HostIcon::None),
    ] {
        let mut running = Running::with_a_host();
        running.apply(Action::ChooseHostIcon(id(&running), HostIcon::Laptop));
        let running = changes_file(running, |settings| settings.replace("laptop", saved));
        assert_eq!(host(&running).icon, read, "{saved}");
        assert_eq!(running.state().settings_trouble, None, "{saved}");
        assert_eq!(running.names(), ["Studio Mac"], "{saved}");
    }
}

#[test]
fn a_name_holds_sixty_characters_and_is_never_blank() {
    let mut running = Running::with_a_host();
    let host = id(&running);
    running.apply(Action::RenameHost(host.clone(), "機".repeat(61)));
    assert_eq!(running.names(), ["機".repeat(60)]);
    running.apply(Action::RenameHost(host, " \n ".into()));
    assert_eq!(running.names(), ["機".repeat(60)]);
    for blank in ["", "  ", "\n\t"] {
        assert!(!is_host_name(blank), "{blank:?}");
    }
    assert!(is_host_name(" Studio Mac "));
}

#[test]
fn a_longer_name_from_an_earlier_version_is_left_alone() {
    let running = Running::with_a_host();
    let long = "x".repeat(64);
    let running = changes_file(running, |settings| settings.replace("Studio Mac", &long));
    assert_eq!(running.names(), [long]);
}

#[test]
fn a_read_only_host_says_so_even_while_it_is_offline() {
    let running = Running::with_a_host();
    assert!(!host(&running).read_only);
    let studio = running.computer.host.clone();
    studio.terminal().is_read_only();
    let mut running = running.reopen();
    assert!(host(&running).read_only);
    studio.goes_offline();
    running.finish_retries();
    assert!(!host(&running).is_reached);
    assert!(host(&running).read_only);
}

fn goes_offline(running: &mut Running) -> Timestamp {
    running.computer.host.goes_offline();
    running.finish_retries();
    assert!(!host(running).is_reached);
    host(running).last_connected.expect("失去連線的時間")
}

fn comes_back(running: &mut Running) {
    running.computer.host.comes_back();
    running.apply(Action::TryHostAgain(id(running)));
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn when_a_host_was_last_connected_is_known_and_kept() {
    let mut running = Running::with_a_host();
    assert_eq!(host(&running).last_connected, None);
    let first = goes_offline(&mut running);
    comes_back(&mut running);
    running.wait(600);
    let last = goes_offline(&mut running);
    assert!(last.duration_since(first).as_secs() >= 600);
    running.wait(1200);
    assert_eq!(host(&running).last_connected, Some(last));
    running.desktop.finish_saving();
    let running = running.reopen();
    assert!(!host(&running).is_reached);
    assert_eq!(host(&running).last_connected, Some(last));
}

#[test]
fn closing_purrdr_while_connected_counts_as_the_last_time() {
    let mut running = Running::with_a_host();
    let first = goes_offline(&mut running);
    comes_back(&mut running);
    running.wait(3600);
    running.desktop.finish_saving();
    running.computer.host.replies(Reply::Offline);
    let running = running.reopen();
    let last = host(&running).last_connected.expect("結束的時間");
    assert!(last.duration_since(first).as_secs() >= 3600);
}

fn reload(running: &mut Running) {
    let action = Action::ReloadHost(id(running));
    running.apply(action);
}

#[test]
fn reloading_a_connected_host_reads_it_again_and_keeps_what_is_shown_meanwhile() {
    let mut running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    let (dials, listed) = (studio.dials(), studio.times_listed());
    studio.holds_lists();
    reload(&mut running);
    assert_eq!(host(&running).reloading, Some(Reloading::JustBegan));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.chat_names(), ["Refund retries"]);
    running.wait(1);
    assert_eq!(host(&running).reloading, Some(Reloading::TakesLong));
    assert_eq!(running.chat_names(), ["Refund retries"]);
    studio.answers_lists();
    running.settle();
    assert_eq!(host(&running).reloading, None);
    assert!(studio.times_listed() > listed);
    assert_eq!(studio.dials(), dials);
    assert_eq!(running.chat_names(), ["Refund retries"]);
}

#[test]
fn reloading_again_while_it_is_under_way_changes_nothing() {
    let mut running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.holds_lists();
    reload(&mut running);
    running.wait(1);
    reload(&mut running);
    assert_eq!(host(&running).reloading, Some(Reloading::TakesLong));
    studio.answers_lists();
    running.settle();
    assert_eq!(host(&running).reloading, None);
    running.wait(2);
    assert_eq!(host(&running).reloading, None);
}

#[test]
fn reloading_a_host_that_is_offline_connects_again_and_keeps_the_reason_until_then() {
    let mut running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.goes_offline();
    running.finish_retries();
    let method = host(&running).connections.current().id.clone();
    let offline = HostStatus::Troubled(HostTrouble::Offline);
    let why = |running: &Running| host(running).trouble_of(&method).map(|known| known.why);
    assert_eq!(why(&running), Some(offline));

    let id = id(&running);
    running.desktop.apply(Action::ReloadHost(id));
    assert_eq!(running.status(), HostStatus::Reconnecting);
    assert_eq!(why(&running), Some(offline));
    running.settle();
    assert_eq!(running.status(), offline);
    assert_eq!(host(&running).reloading, None);

    studio.comes_back();
    reload(&mut running);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(host(&running).reloading, None);
    assert_eq!(why(&running), None);
}

#[test]
fn reloading_a_host_without_herdr_finds_out_whether_it_runs_now() {
    let mut running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.herdr(Herdr::NotRunning);
    running.finish_retries();
    let stopped = HostStatus::Troubled(HostTrouble::HerdrStopped);
    assert_eq!(running.status(), stopped);
    let dials = studio.dials();
    reload(&mut running);
    assert_eq!(running.status(), stopped);
    assert_eq!(host(&running).reloading, None);
    studio.herdr(Herdr::Running);
    reload(&mut running);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(host(&running).reloading, None);
    assert_eq!(studio.dials(), dials);
}

#[test]
fn a_host_that_breaks_off_while_reloading_ends_with_what_was_found() {
    let mut running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.holds_lists();
    reload(&mut running);
    studio.goes_offline();
    running.finish_retries();
    let offline = HostStatus::Troubled(HostTrouble::Offline);
    assert_eq!(running.status(), offline);
    assert_eq!(host(&running).reloading, None);
}

#[test]
fn removing_a_host_leaves_nothing_of_it_in_the_settings() {
    let mut running = Running::with_a_host();
    let studio = running.computer.host.clone();
    studio.shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    let host = id(&running);
    let chat = running.key("Refund retries");
    running.apply(Action::ChooseHostIcon(host.clone(), HostIcon::Cloud));
    for keeps in [
        Action::ShowHost(Some(host.clone())),
        Action::OpenChat(chat.clone()),
        Action::TogglePin(chat.clone()),
        Action::ToggleMute(chat.clone()),
        Action::MarkUnread(chat),
    ] {
        running.apply(keeps);
    }
    assert!(running.settings().contains(host.as_str()));
    running.remove_first();
    let settings = running.settings();
    for trace in [host.as_str(), "Studio Mac", "cloud", "last_connected", "t1"] {
        assert!(!settings.contains(trace), "{trace}: {settings}");
    }
    assert_eq!(running.computer.secrets.count(), 0);
}

#[test]
fn reloading_a_host_that_is_connecting_does_not_interrupt_it() {
    let running = Running::with_a_host();
    let Running {
        computer, desktop, ..
    } = running;
    drop(desktop);
    let dials = computer.host.dials();
    let mut desktop = computer.open("en-US");
    let host = desktop.state().hosts[0].id.clone();
    desktop.apply(Action::ReloadHost(host));
    assert_eq!(desktop.state().hosts[0].status, HostStatus::Connecting);
    computer.settle();
    assert_eq!(computer.host.dials(), dials + 1);
}
