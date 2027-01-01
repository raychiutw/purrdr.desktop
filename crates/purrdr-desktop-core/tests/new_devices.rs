use crate::support;

use purrdr_desktop_core::{
    Action, AnswerTrouble, HostId, HostPart, NewDevice, NewDeviceKey, NewDeviceOver, NewDeviceStep,
    NotificationKind, Typed, UpkeepAct, UpkeepTrouble,
};
use purrdr_desktop_testing::{Computer, FakeHost, FakeNewDevices};
use support::Running;

const IPAD: &str = "iPad · Purrdr";
const RIGHT: &str = "482913";
const WRONG: &str = "482931";
const LONGER_THAN_IT_WAITS: u64 = 700;

fn studio(running: &Running) -> FakeHost {
    running.computer.host.clone()
}

fn at_the_door(running: &Running) -> &FakeNewDevices {
    running.computer.host.new_devices()
}

fn asks(running: &mut Running, id: &'static str, name: &str) {
    at_the_door(running).asks(id, name, RIGHT);
    running.settle();
}

fn asked() -> Running {
    let mut running = Running::with_a_host();
    asks(&mut running, "ipad", IPAD);
    running
}

fn shown(running: &Running) -> &NewDevice {
    running.state().new_device().expect("有新裝置在等")
}

fn key(running: &Running) -> NewDeviceKey {
    shown(running).key
}

fn host(running: &Running) -> HostId {
    running.state().hosts[0].id.clone()
}

fn appears(running: &mut Running) {
    let device = key(running);
    running.apply(Action::NewDeviceAppears(device));
    running.wait(1);
}

fn allow(running: &mut Running, code: &str) {
    appears(running);
    let device = key(running);
    running.apply(Action::AllowNewDevice(device, Typed::new(code)));
}

fn told(running: &Running) -> Vec<(&str, &str)> {
    let told = running.state().notifications().iter();
    told.map(|told| (told.title.as_str(), told.body.as_str()))
        .collect()
}

fn how_it_ended(running: &Running) -> Option<NewDeviceOver> {
    match running.state().new_device()?.step {
        NewDeviceStep::Over(over) => Some(over),
        step => panic!("應該已經結束:{step:?}"),
    }
}

const NOTICE: (&str, &str) = (
    "New Device",
    "Studio Mac\nA new device wants to join your host.",
);

#[test]
fn a_new_device_joins_with_the_code_it_shows() {
    let mut running = asked();
    let device = shown(&running);
    assert_eq!(device.name, IPAD);
    assert_eq!(device.host, host(&running));
    assert!(!device.is_read_only);
    assert_eq!(device.step, NewDeviceStep::Asking(None));
    allow(&mut running, RIGHT);
    assert_eq!(at_the_door(&running).let_in(), ["ipad"]);
    assert_eq!(running.state().new_device(), None);
}

#[test]
fn a_device_that_will_only_look_says_so() {
    let mut running = Running::with_a_host();
    at_the_door(&running).asks_to_look("ipad", IPAD, RIGHT);
    running.settle();
    assert!(shown(&running).is_read_only);
}

#[test]
fn nothing_is_sent_until_the_code_has_six_digits() {
    let mut running = asked();
    for code in ["", "48291", "4829131", "48291a", "４８２９１３"] {
        allow(&mut running, code);
    }
    assert_eq!(at_the_door(&running).asked(), []);
    assert_eq!(shown(&running).step, NewDeviceStep::Asking(None));
}

#[test]
fn a_wrong_code_can_be_typed_again() {
    let mut running = asked();
    allow(&mut running, WRONG);
    let step = NewDeviceStep::Asking(Some(AnswerTrouble::WrongCode));
    assert_eq!(shown(&running).step, step);
    assert!(at_the_door(&running).let_in().is_empty());
    allow(&mut running, RIGHT);
    assert_eq!(at_the_door(&running).let_in(), ["ipad"]);
}

#[test]
fn the_fifth_wrong_code_ends_the_request() {
    let mut running = asked();
    for _ in 0..5 {
        allow(&mut running, WRONG);
    }
    let over = Some(NewDeviceOver::TooManyWrongCodes);
    assert_eq!(how_it_ended(&running), over);
    let device = key(&running);
    running.apply(Action::DismissNewDevice(device));
    assert_eq!(running.state().new_device(), None);
}

#[test]
fn a_new_device_can_be_refused() {
    let mut running = asked();
    appears(&mut running);
    let device = key(&running);
    running.apply(Action::RefuseNewDevice(device));
    assert_eq!(at_the_door(&running).asked(), [("ipad".to_owned(), false)]);
    assert!(at_the_door(&running).let_in().is_empty());
    assert_eq!(running.state().new_device(), None);
}

#[test]
fn a_request_put_away_still_waits_and_can_be_opened_again() {
    let mut running = asked();
    let device = key(&running);
    running.apply(Action::PutNewDeviceAway(device));
    assert_eq!(running.state().new_device(), None);
    assert_eq!(at_the_door(&running).asked(), []);
    let studio = host(&running);
    assert_eq!(running.state().new_devices_for(&studio).count(), 1);
    asks(&mut running, "phone", "iPhone");
    assert_eq!(shown(&running).name, "iPhone");
    running.apply(Action::ShowNewDevice(device));
    assert_eq!(shown(&running).name, IPAD);
    allow(&mut running, RIGHT);
    assert_eq!(at_the_door(&running).let_in(), ["ipad"]);
}

#[test]
fn how_a_request_ended_is_told_and_its_notification_is_taken_back() {
    for (outcome, over) in [
        ("expired", NewDeviceOver::TimedOut),
        ("approved", NewDeviceOver::AllowedElsewhere),
        ("denied", NewDeviceOver::NotAdded),
        ("something_new", NewDeviceOver::Unknown),
    ] {
        let mut running = Running::with_a_host();
        running.apply(Action::TurnNotifications(true));
        asks(&mut running, "ipad", IPAD);
        assert_eq!(told(&running), [NOTICE]);
        at_the_door(&running).ends("ipad", outcome);
        running.settle();
        assert_eq!(how_it_ended(&running), Some(over));
        assert_eq!(told(&running), []);
        assert_eq!(running.state().new_devices_for(&host(&running)).count(), 0);
        allow(&mut running, RIGHT);
        assert_eq!(at_the_door(&running).asked(), []);
    }
}

#[test]
fn a_request_put_away_ends_without_a_word() {
    let mut running = asked();
    let device = key(&running);
    running.apply(Action::PutNewDeviceAway(device));
    at_the_door(&running).ends("ipad", "expired");
    running.settle();
    assert_eq!(running.state().new_device(), None);
    assert_eq!(running.state().new_devices_for(&host(&running)).count(), 0);
}

#[test]
fn several_devices_are_answered_one_at_a_time() {
    let mut running = asked();
    asks(&mut running, "phone", "iPhone");
    assert_eq!(shown(&running).name, IPAD);
    assert_eq!(running.state().new_devices_in_line(), 2);
    let first = key(&running);
    allow(&mut running, RIGHT);
    assert_eq!(shown(&running).name, "iPhone");
    assert_eq!(running.state().new_devices_in_line(), 1);
    running.apply(Action::AllowNewDevice(first, Typed::new(RIGHT)));
    assert_eq!(at_the_door(&running).let_in(), ["ipad"]);
    assert_eq!(shown(&running).step, NewDeviceStep::Asking(None));
}

#[test]
fn an_answer_is_sent_only_once() {
    let mut running = asked();
    at_the_door(&running).ignores_answers();
    allow(&mut running, RIGHT);
    let step = NewDeviceStep::Answering { allows: true };
    assert_eq!(shown(&running).step, step);
    let studio = studio(&running);
    studio.new_devices().answers();
    allow(&mut running, RIGHT);
    let device = key(&running);
    running.apply(Action::RefuseNewDevice(device));
    assert_eq!(studio.new_devices().asked(), []);
}

fn loses_the_answer(running: &mut Running) {
    at_the_door(running).ignores_answers();
    allow(running, RIGHT);
    studio(running).goes_offline();
    running.wait(20);
    at_the_door(running).answers();
}

#[test]
fn an_answer_that_may_not_have_arrived_is_not_called_a_success() {
    let mut running = asked();
    loses_the_answer(&mut running);
    let over = Some(NewDeviceOver::NotSureAllowed);
    assert_eq!(how_it_ended(&running), over);
    at_the_door(&running).forgets("ipad");
    studio(&running).comes_back();
    running.finish_retries();
    assert_eq!(how_it_ended(&running), over);
}

#[test]
fn a_device_still_waiting_after_a_lost_answer_is_asked_about_again() {
    let mut running = asked();
    loses_the_answer(&mut running);
    studio(&running).comes_back();
    running.finish_retries();
    let trouble = AnswerTrouble::NotSent(UpkeepTrouble::Offline);
    assert_eq!(shown(&running).step, NewDeviceStep::Asking(Some(trouble)));
    allow(&mut running, RIGHT);
    assert_eq!(at_the_door(&running).let_in(), ["ipad"]);
}

#[test]
fn a_device_that_may_still_wait_can_be_opened_again_after_a_lost_answer() {
    let mut running = asked();
    running.apply(Action::TurnNotifications(true));
    loses_the_answer(&mut running);
    let device = key(&running);
    running.apply(Action::DismissNewDevice(device));
    assert_eq!(running.state().new_device(), None);
    assert_eq!(told(&running), []);
    let studio_mac = host(&running);
    assert_eq!(running.state().new_devices_for(&studio_mac).count(), 1);
    running.apply(Action::ShowNewDevice(device));
    let unsure = NewDeviceStep::Asking(Some(AnswerTrouble::NotSure));
    assert_eq!(shown(&running).step, unsure);
    studio(&running).comes_back();
    running.finish_retries();
    allow(&mut running, RIGHT);
    assert_eq!(at_the_door(&running).let_in(), ["ipad"]);
}

#[test]
fn a_better_reason_replaces_the_one_nobody_knew() {
    let mut running = asked();
    studio(&running).goes_offline();
    running.settle();
    at_the_door(&running).forgets("ipad");
    studio(&running).comes_back();
    running.finish_retries();
    assert_eq!(how_it_ended(&running), Some(NewDeviceOver::Unknown));
    at_the_door(&running).ends("ipad", "expired");
    running.settle();
    assert_eq!(how_it_ended(&running), Some(NewDeviceOver::TimedOut));
}

#[test]
fn nothing_can_be_answered_right_after_it_appears() {
    let mut running = asked();
    let device = key(&running);
    running.apply(Action::RefuseNewDevice(device));
    running.apply(Action::NewDeviceAppears(device));
    assert!(!shown(&running).may_answer);
    running.apply(Action::AllowNewDevice(device, Typed::new(RIGHT)));
    running.apply(Action::RefuseNewDevice(device));
    assert_eq!(at_the_door(&running).asked(), []);
    running.wait(1);
    assert!(shown(&running).may_answer);
    running.apply(Action::NewDeviceAppears(device));
    assert!(!shown(&running).may_answer);
}

#[test]
fn an_answer_is_not_sent_while_the_host_is_away() {
    let mut running = asked();
    studio(&running).goes_offline();
    running.settle();
    allow(&mut running, RIGHT);
    let trouble = AnswerTrouble::NotSent(UpkeepTrouble::Offline);
    assert_eq!(shown(&running).step, NewDeviceStep::Asking(Some(trouble)));
    assert_eq!(at_the_door(&running).asked(), []);
}

#[test]
fn a_request_that_ended_while_the_host_was_away_does_not_say_how() {
    let mut running = asked();
    studio(&running).goes_offline();
    running.settle();
    at_the_door(&running).forgets("ipad");
    studio(&running).comes_back();
    running.finish_retries();
    assert_eq!(how_it_ended(&running), Some(NewDeviceOver::Unknown));
}

#[test]
fn a_request_does_not_outlive_its_time_while_the_host_is_away() {
    let mut running = asked();
    studio(&running).goes_offline();
    running.settle();
    assert_eq!(shown(&running).step, NewDeviceStep::Asking(None));
    running.wait(LONGER_THAN_IT_WAITS);
    assert_eq!(how_it_ended(&running), Some(NewDeviceOver::Unknown));
}

#[test]
fn a_notification_is_sent_whatever_the_host_chooses_to_tell() {
    let mut running = Running::with_a_host();
    running.apply(Action::TurnNotifications(true));
    let studio = host(&running);
    for kind in NotificationKind::ALL {
        running.apply(Action::TurnNotificationKind(studio.clone(), kind, false));
    }
    running.apply(Action::TurnHostNotifications(studio, false));
    asks(&mut running, "ipad", IPAD);
    assert_eq!(told(&running), [NOTICE]);
    allow(&mut running, RIGHT);
    assert_eq!(told(&running), []);
}

#[test]
fn no_notification_is_sent_while_they_are_all_off() {
    let mut running = asked();
    assert_eq!(told(&running), []);
    running.apply(Action::TurnNotifications(true));
    assert_eq!(told(&running), []);
}

#[test]
fn opening_the_notification_shows_that_device() {
    let mut running = Running::with_a_host();
    running.apply(Action::TurnNotifications(true));
    asks(&mut running, "ipad", IPAD);
    let tag = running.state().notifications()[0].tag.clone();
    asks(&mut running, "phone", "iPhone");
    for name in [IPAD, "iPhone"] {
        assert_eq!(shown(&running).name, name);
        let device = key(&running);
        running.apply(Action::PutNewDeviceAway(device));
    }
    assert_eq!(running.state().new_device(), None);
    running.apply(Action::OpenNotification(tag.clone()));
    assert_eq!(shown(&running).name, IPAD);
    assert_eq!(told(&running), [NOTICE]);
    assert_ne!(running.state().notifications()[0].tag, tag);
    assert_eq!(running.state().host_of(&tag), None);
}

#[test]
fn the_list_of_devices_is_read_again_once_one_joins() {
    let mut running = asked();
    let studio = host(&running);
    running.apply(Action::ShowHostPage(studio.clone()));
    let show = UpkeepAct::Show(HostPart::Devices);
    running.apply(Action::OnHost(studio, show));
    let upkeep = running.computer.host.clone();
    let before = upkeep.upkeep().times_asked("devices.list");
    allow(&mut running, RIGHT);
    let after = upkeep.upkeep().times_asked("devices.list");
    assert_eq!(after, before + 1);
}

#[test]
fn removing_the_host_forgets_who_was_waiting_there() {
    let mut running = asked();
    running.remove_first();
    assert_eq!(running.state().new_device(), None);
}

#[test]
fn a_read_only_computer_is_never_asked() {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let mut running = Running::with_the_host_of(computer);
    asks(&mut running, "ipad", IPAD);
    assert_eq!(running.state().new_device(), None);
    assert!(running.state().hosts[0].read_only);
}

#[test]
fn a_host_that_cannot_let_devices_in_says_so() {
    let running = Running::with_a_host();
    assert!(running.state().hosts[0].lets_devices_in);
    let computer = Computer::new();
    computer.host.new_devices().are_not_supported();
    let running = Running::with_the_host_of(computer);
    assert!(!running.state().hosts[0].lets_devices_in);
}
