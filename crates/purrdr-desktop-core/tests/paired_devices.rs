use crate::support;

use purrdr_desktop_core::{
    Action, DeviceTransport, DevicesUpkeep, HostPart, LastConnected, PairedDevice, UpkeepAct,
    UpkeepTrouble,
};
use purrdr_desktop_testing::FakeHost;
use support::Running;

const LIST: &str = "devices.list";
const REVOKE: &str = "devices.revoke";
const IPHONE: &str = "iPhone · Purrdr";
const IPAD: &str = "iPad · Purrdr";
const THIS: &str = "MacBook Air · Purrdr";

fn opens_the_page(running: &mut Running) -> FakeHost {
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    running.computer.host.clone()
}

fn with_its_page() -> (Running, FakeHost) {
    let mut running = Running::with_a_host();
    let studio = opens_the_page(&mut running);
    (running, studio)
}

fn act(running: &mut Running, act: UpkeepAct) {
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::OnHost(id, act));
}

fn devices(running: &Running) -> &DevicesUpkeep {
    let upkeep = running.state().host_upkeep.as_ref();
    &upkeep.expect("主機頁開著").devices
}

fn names(running: &Running) -> Vec<&str> {
    let known = devices(running).now.known.iter().flatten();
    known.map(|device| device.name.as_str()).collect()
}

fn device(running: &Running, name: &str) -> PairedDevice {
    let mut known = devices(running).now.known.iter().flatten();
    let device = known.find(|device| device.name == name);
    device.expect("清單裡有這台").clone()
}

fn clears(running: &mut Running, names: &[&str]) {
    let wanted = names.iter().map(|name| device(running, name)).collect();
    act(running, UpkeepAct::ClearDevices(wanted));
}

fn picks(running: &mut Running, name: &str, is_picked: bool) {
    let device = device(running, name);
    act(running, UpkeepAct::PickDevice(device, is_picked));
}

#[test]
fn the_list_starts_with_this_computer_and_says_when_each_was_last_connected() {
    let (running, _) = with_its_page();
    assert_eq!(names(&running), [THIS, IPHONE, IPAD]);
    assert!(device(&running, THIS).is_this_device);
    let ways = Some(vec![DeviceTransport::Relay]);
    assert_eq!(device(&running, IPHONE).connected_by, ways);
    let ipad = device(&running, IPAD);
    assert!(ipad.is_read_only);
    let last = LastConnected::At("2025-10-03T13:40:00Z".into());
    assert_eq!(ipad.last_connected, last);
    assert!(devices(&running).tells_last_connected());
}

#[test]
fn an_older_host_does_not_tell_when_a_device_was_last_connected() {
    let running = Running::with_a_host();
    let lacks = ["paired_device_details"];
    running.computer.host.upkeep().lacks(lacks);
    let mut running = running.reopen();
    opens_the_page(&mut running);
    assert_eq!(names(&running).len(), 3);
    assert!(!devices(&running).tells_last_connected());
}

#[test]
fn a_cleared_device_leaves_the_list_only_after_the_host_says_so() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().holds(REVOKE);
    clears(&mut running, &[IPAD]);
    assert_eq!(names(&running).len(), 3);
    let ipad = device(&running, IPAD);
    assert!(devices(&running).is_being_cleared(&ipad));
    clears(&mut running, &[IPHONE]);
    studio.upkeep().answers();
    running.settle();
    assert_eq!(names(&running), [THIS, IPHONE]);
    assert!(!devices(&running).is_clearing());
    assert_eq!(studio.upkeep().paired(), ["d-iphone", "d-this"]);
    assert_eq!(studio.upkeep().times_asked(REVOKE), 1);
}

#[test]
fn this_computer_can_be_neither_picked_nor_cleared() {
    let (mut running, studio) = with_its_page();
    act(&mut running, UpkeepAct::PickDevices(true));
    picks(&mut running, THIS, true);
    assert_eq!(devices(&running).picked, Some(vec![]));
    clears(&mut running, &[THIS]);
    assert_eq!(studio.upkeep().times_asked(REVOKE), 0);
    assert!(!devices(&running).is_clearing());
}

#[test]
fn several_devices_are_picked_and_cleared_together() {
    let (mut running, studio) = with_its_page();
    act(&mut running, UpkeepAct::PickDevices(true));
    picks(&mut running, IPHONE, true);
    picks(&mut running, IPAD, true);
    picks(&mut running, IPHONE, false);
    let ipad = device(&running, IPAD);
    assert_eq!(devices(&running).picked, Some(vec![ipad]));
    picks(&mut running, IPHONE, true);
    clears(&mut running, &[IPHONE, IPAD]);
    let outcome = devices(&running).outcome.as_ref().expect("說明結果");
    assert_eq!(outcome.cleared.len(), 2);
    assert_eq!(outcome.not_cleared, []);
    assert_eq!(devices(&running).picked, None);
    assert_eq!(names(&running), [THIS]);
    assert_eq!(studio.upkeep().paired(), ["d-this"]);
}

#[test]
fn the_ones_that_were_not_cleared_are_told_and_stay_picked() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().does_not_clear("d-ipad", true);
    act(&mut running, UpkeepAct::PickDevices(true));
    picks(&mut running, IPHONE, true);
    picks(&mut running, IPAD, true);
    clears(&mut running, &[IPHONE, IPAD]);
    let outcome = devices(&running).outcome.clone().expect("說明結果");
    let cleared: Vec<_> = outcome.cleared.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(cleared, [IPHONE]);
    let ipad = device(&running, IPAD);
    let failed = [(ipad.clone(), UpkeepTrouble::Failed)];
    assert_eq!(outcome.not_cleared, failed);
    assert!(devices(&running).is_picked(&ipad));
    studio.upkeep().does_not_clear("d-ipad", false);
    clears(&mut running, &[IPAD]);
    assert_eq!(names(&running), [THIS]);
}

#[test]
fn picked_devices_stay_picked_when_the_list_is_read_again() {
    let (mut running, studio) = with_its_page();
    act(&mut running, UpkeepAct::PickDevices(true));
    picks(&mut running, IPHONE, true);
    picks(&mut running, IPAD, true);
    studio.upkeep().device_connects("d-ipad");
    studio
        .upkeep()
        .pairs("d-new", "New iPhone", "2025-12-05T12:00:00Z");
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ReloadHost(id));
    assert_eq!(names(&running).len(), 4);
    let ipad = device(&running, IPAD);
    assert_eq!(ipad.connected_by, Some(vec![DeviceTransport::Ssh]));
    let picked = devices(&running).picked.clone().expect("還在選");
    assert_eq!(picked, [device(&running, IPHONE), ipad]);
}

#[test]
fn two_devices_that_cannot_be_told_apart_are_not_kept_picked() {
    let (mut running, studio) = with_its_page();
    act(&mut running, UpkeepAct::PickDevices(true));
    picks(&mut running, IPAD, true);
    studio
        .upkeep()
        .pairs("d-twin", IPAD, "2025-09-08T12:00:00Z");
    act(&mut running, UpkeepAct::CheckAgain);
    assert_eq!(names(&running).len(), 4);
    assert_eq!(devices(&running).picked, Some(vec![]));
}

#[test]
fn an_answer_that_got_lost_is_settled_by_reading_the_list_and_not_sent_again() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().holds(REVOKE);
    clears(&mut running, &[IPHONE, IPAD]);
    studio.goes_offline();
    running.wait(20);
    let outcome = devices(&running).outcome.clone().expect("說明結果");
    let unsure: Vec<_> = outcome.unsure.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(unsure, [IPHONE]);
    let ipad = device(&running, IPAD);
    let not_sent = [(ipad, UpkeepTrouble::Offline)];
    assert_eq!(outcome.not_cleared, not_sent);
    studio.upkeep().answers();
    studio.comes_back();
    running.finish_retries();
    let outcome = devices(&running).outcome.clone().expect("說明結果");
    let cleared: Vec<_> = outcome.cleared.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(cleared, [IPHONE]);
    assert_eq!(outcome.unsure, []);
    assert_eq!(names(&running), [THIS, IPAD]);
    assert_eq!(studio.upkeep().times_asked(REVOKE), 1);
}

#[test]
fn a_device_that_turns_out_to_be_there_still_was_not_cleared() {
    let (mut running, studio) = with_its_page();
    studio.upkeep().does_not_clear("d-ipad", true);
    studio.is_cut_off_answering(REVOKE);
    clears(&mut running, &[IPAD]);
    running.finish_retries();
    let outcome = devices(&running).outcome.clone().expect("說明結果");
    let ipad = device(&running, IPAD);
    assert_eq!(outcome.not_cleared, [(ipad, UpkeepTrouble::Offline)]);
    assert_eq!(studio.upkeep().times_asked(REVOKE), 1);
}

#[test]
fn reloading_reads_the_list_again_and_keeps_what_is_known_until_then() {
    let (mut running, studio) = with_its_page();
    studio
        .upkeep()
        .pairs("d-new", "New iPhone", "2025-12-05T12:00:00Z");
    studio.upkeep().holds(LIST);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ReloadHost(id));
    assert_eq!(names(&running).len(), 3);
    studio.upkeep().answers();
    running.settle();
    assert_eq!(names(&running).len(), 4);
}

#[test]
fn leaving_the_part_forgets_what_was_picked() {
    let (mut running, _) = with_its_page();
    act(&mut running, UpkeepAct::Show(HostPart::Devices));
    act(&mut running, UpkeepAct::PickDevices(true));
    picks(&mut running, IPAD, true);
    opens_the_page(&mut running);
    assert_eq!(devices(&running).picked, None);
}

#[test]
fn a_read_only_device_can_look_but_clears_nothing() {
    let running = Running::with_a_host();
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    let studio = opens_the_page(&mut running);
    assert_eq!(names(&running).len(), 3);
    clears(&mut running, &[IPAD]);
    let outcome = devices(&running).outcome.clone().expect("說明結果");
    let ipad = device(&running, IPAD);
    assert_eq!(outcome.not_cleared, [(ipad, UpkeepTrouble::ReadOnly)]);
    assert_eq!(studio.upkeep().times_asked(REVOKE), 0);
}

#[test]
fn a_host_that_cannot_list_devices_yet_says_so() {
    let running = Running::with_a_host();
    running.computer.host.is_version("0.6.0");
    let mut running = running.reopen();
    opens_the_page(&mut running);
    assert_eq!(devices(&running).now.known, None);
    let trouble = Some(UpkeepTrouble::HostTooOld);
    assert_eq!(devices(&running).now.trouble, trouble);
}

#[test]
fn connected_devices_come_first_and_then_the_ones_connected_last() {
    let (mut running, studio) = with_its_page();
    studio
        .upkeep()
        .pairs("d-new", "New iPhone", "2025-12-05T12:00:00Z");
    act(&mut running, UpkeepAct::CheckAgain);
    assert_eq!(names(&running), [THIS, IPHONE, IPAD, "New iPhone"]);
    studio.upkeep().device_connects("d-new");
    act(&mut running, UpkeepAct::CheckAgain);
    assert_eq!(names(&running)[0], THIS);
    assert_eq!(names(&running)[3], IPAD);
}

#[test]
fn devices_agreed_on_are_cleared_even_when_the_list_was_read_again_since() {
    let (mut running, studio) = with_its_page();
    let agreed = vec![device(&running, IPHONE), device(&running, IPAD)];
    studio.upkeep().device_connects("d-ipad");
    act(&mut running, UpkeepAct::CheckAgain);
    act(&mut running, UpkeepAct::ClearDevices(agreed.clone()));
    let outcome = devices(&running).outcome.clone().expect("說明結果");
    assert_eq!(outcome.cleared.len(), 2);
    assert_eq!(studio.upkeep().paired(), ["d-this"]);
    act(&mut running, UpkeepAct::ClearDevices(agreed));
    let outcome = devices(&running).outcome.clone().expect("說明結果");
    assert_eq!(outcome.cleared.len(), 2);
    assert_eq!(studio.upkeep().times_asked(REVOKE), 2);
}

#[test]
fn picked_devices_that_are_still_there_after_a_lost_answer_stay_picked() {
    let (mut running, studio) = with_its_page();
    act(&mut running, UpkeepAct::PickDevices(true));
    picks(&mut running, IPHONE, true);
    picks(&mut running, IPAD, true);
    studio.upkeep().does_not_clear("d-iphone", true);
    studio.upkeep().holds(REVOKE);
    clears(&mut running, &[IPHONE, IPAD]);
    studio.goes_offline();
    running.settle();
    studio.upkeep().answers();
    studio.comes_back();
    running.finish_retries();
    let picked = devices(&running).picked.clone().expect("還在選");
    let both = [device(&running, IPAD), device(&running, IPHONE)];
    assert_eq!(picked, both);
}
