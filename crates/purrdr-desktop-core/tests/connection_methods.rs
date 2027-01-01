use crate::support;

use std::fs;

use purrdr_desktop_core::{
    Action, AddingHost, ConnectionKind, HostServiceId, HostStatus, LeftOnHost, Removal,
    SettingsTrouble,
};
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, Reply};
use serde_json::{Value, json};
use support::Running;

const STUDIO: &str = "c57417d8-636c-4cdd-9985-06645f814fee";
const OFFICE: &str = "c241c274-be48-4395-9521-90dbb68150ed";
const SECOND: &str = "5f0c1f86-3f0e-4a53-9d8c-0a4d9b1f7f11";

fn write(computer: &Computer, settings: &str) {
    let file = computer.settings_file();
    fs::create_dir_all(file.parent().expect("上層資料夾")).expect("建立資料夾");
    fs::write(file, settings).expect("寫入設定檔");
}

fn written(running: &Running) -> Value {
    serde_json::from_str(&running.settings()).expect("設定檔")
}

fn kinds(running: &Running, host: usize) -> Vec<ConnectionKind> {
    let methods = running.state().hosts[host].connections.all().iter();
    methods.map(|method| method.kind).collect()
}

fn current(running: &Running) -> &str {
    running.state().hosts[0].connections.current().id.as_str()
}

fn left_by_0_1_0() -> (Computer, FakeHost) {
    let computer = Computer::new();
    let office = computer.another_host();
    write(&computer, include_str!("fixtures/settings-0.1.0.json"));
    let secrets = &computer.secrets;
    secrets.put(STUDIO, computer.host.credentials_kept_by_0_1_0());
    secrets.put(OFFICE, office.credentials_kept_by_0_1_0());
    computer.host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Tax rounding"),
    ]);
    (computer, office)
}

fn two_methods(current: &str) -> Value {
    json!({
        "hosts": [{
            "id": STUDIO,
            "name": "Studio Mac",
            "connections": [
                {"id": STUDIO, "kind": "relay"},
                {"id": SECOND, "kind": "https", "address": "studio.example"},
            ],
            "current_connection": current,
        }],
    })
}

fn second_name() -> String {
    format!("{STUDIO}:{SECOND}")
}

fn with_two_methods(current: &str) -> (Computer, FakeHost) {
    let computer = Computer::new();
    let second = computer.another_host();
    write(&computer, &two_methods(current).to_string());
    let secrets = &computer.secrets;
    secrets.put(STUDIO, computer.host.credentials_kept_by_0_1_0());
    secrets.put(&second_name(), second.credentials_kept_by_0_1_0());
    (computer, second)
}

#[test]
fn what_0_1_0_left_works_without_pairing_again() {
    let (computer, office) = left_by_0_1_0();
    let mut running = Running::on(computer);
    running.apply(Action::TurnNotifications(false));
    assert_eq!(running.names(), ["Studio Mac", "Office PC"]);
    assert_eq!(running.state().settings_trouble, None);
    for (index, host) in running.state().hosts.iter().enumerate() {
        assert_eq!(host.status, HostStatus::Connected);
        assert_eq!(kinds(&running, index), [ConnectionKind::Relay]);
    }
    assert_eq!(running.pinned_names(), ["Refund retries"]);
    assert_eq!(running.opened(), Some("Tax rounding"));
    assert_eq!(running.computer.host.requests(), 0);
    assert_eq!(office.requests(), 0);
    assert_eq!(running.computer.secrets.names(), [OFFICE, STUDIO]);
}

#[test]
fn opening_what_0_1_0_left_does_not_rewrite_it_until_something_changes() {
    let (computer, _office) = left_by_0_1_0();
    let mut running = Running::on(computer);
    let old = include_str!("fixtures/settings-0.1.0.json");
    assert_eq!(running.settings(), old);

    running.apply(Action::ResizeSidebar(333.));
    let hosts = &written(&running)["hosts"];
    assert_eq!(
        hosts[0],
        json!({
            "id": STUDIO,
            "name": "Studio Mac",
            "connections": [{"id": STUDIO, "kind": "relay"}],
            "current_connection": STUDIO,
        })
    );
    let running = running.reopen();
    assert_eq!(running.names(), ["Studio Mac", "Office PC"]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.pinned_names(), ["Refund retries"]);
}

#[test]
fn a_new_host_keeps_its_first_sign_in_where_0_1_0_looks_for_it() {
    let running = Running::with_a_host();
    let id = running.state().hosts[0].id.clone();
    assert_eq!(running.computer.secrets.names(), [id.as_str()]);
    assert_eq!(kinds(&running, 0), [ConnectionKind::Relay]);
}

#[test]
fn order_and_the_method_in_use_are_kept_and_each_signs_in_with_its_own() {
    let (computer, second) = with_two_methods(SECOND);
    let mut running = Running::on(computer);
    assert_eq!(
        kinds(&running, 0),
        [ConnectionKind::Relay, ConnectionKind::Https]
    );
    assert_eq!(current(&running), SECOND);
    let address = &running.state().hosts[0].connections.current().address;
    assert_eq!(address.as_deref(), Some("studio.example"));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(second.lines(), 1);
    assert_eq!(running.computer.host.dials(), 0);

    running.apply(Action::ResizeSidebar(333.));
    assert_eq!(written(&running)["hosts"], two_methods(SECOND)["hosts"]);
}

#[test]
fn a_connection_method_that_cannot_be_read_does_not_lose_the_host() {
    let mut newer = two_methods(SECOND);
    newer["hosts"][0]["connections"][1]["kind"] = "carrier_pigeon".into();
    let mut empty = two_methods(STUDIO);
    empty["hosts"][0]["connections"] = json!([]);
    let mut nothing_known = two_methods(STUDIO);
    nothing_known["hosts"][0]["connections"] = json!([{"id": SECOND, "kind": "carrier_pigeon"}]);
    let mut same_twice = two_methods(STUDIO);
    same_twice["hosts"][0]["connections"][1]["id"] = STUDIO.into();
    let mut unknown_current = two_methods("gone");
    unknown_current["hosts"][0]["connections"] = json!([{"id": STUDIO, "kind": "relay"}]);
    for settings in [newer, empty, nothing_known, same_twice, unknown_current] {
        let computer = Computer::new();
        write(&computer, &settings.to_string());
        let secret = computer.host.credentials_kept_by_0_1_0();
        computer.secrets.put(STUDIO, secret);
        let running = Running::on(computer);
        assert_eq!(running.names(), ["Studio Mac"], "{settings}");
        assert_eq!(kinds(&running, 0), [ConnectionKind::Relay], "{settings}");
        assert_eq!(running.status(), HostStatus::Connected, "{settings}");
        assert!(matches!(
            running.state().settings_trouble,
            Some(SettingsTrouble::Damaged { .. })
        ));
    }
}

#[test]
fn a_host_that_0_1_0_wrote_again_is_still_there() {
    let (computer, _second) = with_two_methods(STUDIO);
    let hosts = json!([{"id": STUDIO, "name": "Studio Mac"}]);
    write(&computer, &json!({ "hosts": hosts }).to_string());
    let running = Running::on(computer);
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn removing_a_host_takes_this_computer_off_through_every_method() {
    let (computer, second) = with_two_methods(STUDIO);
    let mut running = Running::on(computer);
    running.remove_first();
    assert!(running.names().is_empty());
    assert_eq!(running.computer.host.devices(), 0);
    assert_eq!(second.devices(), 0);
    assert_eq!(running.computer.secrets.count(), 0);
    assert_eq!(running.state().left_on_host, None);
    assert!(running.reopen().names().is_empty());
}

#[test]
fn removing_a_host_says_when_one_method_could_not_take_this_computer_off() {
    let (computer, second) = with_two_methods(STUDIO);
    let mut running = Running::on(computer);
    second.replies(Reply::Offline);
    running.remove_first();
    assert_eq!(running.status(), HostStatus::Removing);
    running.finish_retries();
    assert!(running.names().is_empty());
    assert_eq!(running.computer.host.devices(), 0);
    assert_eq!(running.computer.secrets.count(), 0);
    let name = Some("Studio Mac".into());
    assert_eq!(running.state().left_on_host, Some(LeftOnHost { name }));
}

#[test]
fn a_host_with_one_sign_in_that_cannot_be_erased_stays_with_that_one() {
    let (computer, _second) = with_two_methods(STUDIO);
    let mut running = Running::on(computer);
    running.computer.secrets.keep(&second_name(), true);
    running.remove_first();
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.status(), HostStatus::NotRemoved);
    assert_eq!(kinds(&running, 0), [ConnectionKind::Https]);
    assert_eq!(running.computer.secrets.names(), [second_name()]);

    running.computer.secrets.keep(&second_name(), false);
    running.remove_first();
    assert!(running.names().is_empty());
    assert_eq!(running.computer.secrets.count(), 0);
}

fn remove_method(running: &mut Running, method: usize) {
    let host = &running.state().hosts[0];
    let method = host.connections.all()[method].id.clone();
    running.apply(Action::RemoveConnection(host.id.clone(), method));
}

#[test]
fn removing_the_method_in_use_goes_on_with_the_next_one() {
    let (computer, second) = with_two_methods(STUDIO);
    let mut running = Running::on(computer);
    second.shows([FakeChat::new("t1", "Refund retries")]);
    remove_method(&mut running, 0);
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(kinds(&running, 0), [ConnectionKind::Https]);
    assert_eq!(current(&running), SECOND);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.chat_names(), ["Refund retries"]);
    assert_eq!(running.computer.host.devices(), 0);
    assert_eq!(second.devices(), 1);
    assert_eq!(running.computer.secrets.names(), [second_name()]);
    assert_eq!(running.state().left_on_host, None);

    let running = running.reopen();
    assert_eq!(kinds(&running, 0), [ConnectionKind::Https]);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn removing_a_method_that_is_not_in_use_does_not_disturb_the_line() {
    let (computer, second) = with_two_methods(STUDIO);
    let mut running = Running::on(computer);
    let dials = running.computer.host.dials();
    second.refuses("device.revoke_self", "internal_error");
    let host = running.state().hosts[0].clone();
    let method = host.connections.all()[1].id.clone();
    running
        .desktop
        .apply(Action::RemoveConnection(host.id, method));
    let methods = running.state().hosts[0].connections.all();
    assert_eq!(methods[1].removal, Some(Removal::UnderWay));
    running.settle();
    assert_eq!(kinds(&running, 0), [ConnectionKind::Relay]);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(running.computer.host.dials(), dials);
    assert_eq!(running.computer.host.devices(), 1);
    assert_eq!(running.computer.secrets.names(), [STUDIO]);
    let name = Some("Studio Mac".into());
    assert_eq!(running.state().left_on_host, Some(LeftOnHost { name }));
}

#[test]
fn removing_the_last_method_removes_the_host() {
    let (computer, _second) = with_two_methods(STUDIO);
    let mut running = Running::on(computer);
    let host = running.state().hosts[0].clone();
    for method in host.connections.all() {
        let remove = Action::RemoveConnection(host.id.clone(), method.id.clone());
        running.desktop.apply(remove);
    }
    running.settle();
    assert!(running.names().is_empty());
    assert_eq!(running.computer.secrets.count(), 0);
    assert_eq!(running.state().left_on_host, None);
}

#[test]
fn a_method_whose_sign_in_cannot_be_erased_stays_and_can_be_removed_later() {
    let (computer, _second) = with_two_methods(STUDIO);
    let mut running = Running::on(computer);
    running.computer.secrets.keep(STUDIO, true);
    remove_method(&mut running, 0);
    let methods = running.state().hosts[0].connections.all();
    assert_eq!(methods[0].removal, Some(Removal::Failed));
    assert_eq!(current(&running), SECOND);
    assert_eq!(running.status(), HostStatus::Connected);

    running.computer.secrets.keep(STUDIO, false);
    remove_method(&mut running, 0);
    assert_eq!(kinds(&running, 0), [ConnectionKind::Https]);
    assert_eq!(running.computer.secrets.names(), [second_name()]);
}

#[test]
fn pairing_again_replaces_only_the_sign_in_of_that_method() {
    for in_use in [STUDIO, SECOND] {
        let mut settings = two_methods(in_use);
        settings["hosts"][0]["connections"][1]["kind"] = "relay".into();
        let (computer, second) = with_two_methods(in_use);
        write(&computer, &settings.to_string());
        let mut running = Running::on(computer);
        let studio = running.computer.host.tokens();
        let old = second.tokens();
        let dials = running.computer.host.dials();
        running.pair_with(&second.link());
        second.approve();
        running.settle();
        let id = running.state().hosts[0].id.clone();
        assert_eq!(running.adding(), Some(&AddingHost::AlreadyHere(id)));
        assert_eq!(current(&running), in_use);
        assert_eq!(running.status(), HostStatus::Connected);
        assert_eq!(running.computer.host.tokens(), studio);
        assert_eq!(running.computer.host.dials(), dials);
        assert_eq!(second.devices(), 1);
        assert_ne!(second.tokens(), old);
        assert_eq!(running.computer.secrets.count(), 2);
        assert_eq!(running.names(), ["Studio Mac"]);
    }
}

#[test]
fn which_host_service_it_is_stays_written_down() {
    let mut settings = two_methods(STUDIO);
    settings["hosts"][0]["host_service_id"] = "made-up-host-service".into();
    let (computer, _second) = with_two_methods(STUDIO);
    write(&computer, &settings.to_string());
    let mut running = Running::on(computer);
    let service = running.state().hosts[0].service.as_ref();
    let service = service.map(HostServiceId::as_str);
    assert_eq!(service, Some("made-up-host-service"));
    running.apply(Action::ResizeSidebar(333.));
    assert_eq!(written(&running)["hosts"], settings["hosts"]);
}

#[test]
fn a_relay_that_no_longer_signs_in_is_replaced_and_a_working_one_is_asked_about() {
    type Breaks = fn(&Running);
    let cases: [(&str, Breaks, bool); 4] = [
        ("還能用", |_| {}, false),
        (
            "遺失",
            |running| running.computer.secrets.forget_all(),
            true,
        ),
        (
            "讀不懂",
            |running| {
                let secrets = &running.computer.secrets;
                secrets.put(&secrets.names()[0], "?");
            },
            true,
        ),
        (
            "主機已移除",
            |running| running.computer.host.removes_every_device(),
            true,
        ),
    ];
    for (name, breaks, is_replaced) in cases {
        let computer = Computer::new();
        computer.host.identifies_as("studio");
        let mut running = Running::on(computer);
        let host = running.computer.host.clone();
        let id = running.add(&host, "Studio Mac");
        breaks(&running);
        let mut running = running.reopen();
        let moved = running.computer.another_host();
        moved.identifies_as("studio");
        running.pair_with(&moved.link());
        moved.approve();
        running.settle();
        let replaced = running.adding() == Some(&AddingHost::AlreadyHere(id));
        assert_eq!(replaced, is_replaced, "{name}");
        let asked = matches!(running.adding(), Some(AddingHost::SameHost { .. }));
        assert_eq!(asked, !is_replaced, "{name}");
        assert_eq!(running.state().hosts.len(), 1, "{name}");
        assert_eq!(running.state().hosts[0].connections.all().len(), 1);
        assert_eq!(running.status(), HostStatus::Connected, "{name}");
    }
}
