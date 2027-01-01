use crate::support;

use std::sync::atomic::Ordering::SeqCst;

use purrdr_desktop_core::{
    Action, ConnectionId, Host, HostId, HostStatus, HostTrouble, NotSent, NotificationKind,
    OutgoingStatus, Pause, SshTrouble, Typed,
};
use purrdr_desktop_testing::{
    Certificate, Computer, DialError, FakeHost, FakeOtherChat, FakeSource, Reply,
};
use purrdr_relay_client::Error;
use support::Running;
use support::writing::{open, opened, outgoing, send, two_chats, write};

const HOME: &str = "https://192.0.2.20:47821";
const AWAY: &str = "https://studio.example";
const STUDIO: &str = "me@studio.example";
const CODE: &str = "K7QM-2XPA";

const RELAY: usize = 0;
const AT_HOME: usize = 1;
const OUTSIDE: usize = 2;
const SSH: usize = 3;

fn shown(running: &Running) -> &Host {
    &running.state().hosts[0]
}

fn host(running: &Running) -> HostId {
    shown(running).id.clone()
}

fn id(running: &Running, method: usize) -> ConnectionId {
    shown(running).connections.all()[method].id.clone()
}

fn current(running: &Running) -> usize {
    let connections = &shown(running).connections;
    let mut methods = connections.all().iter();
    let current = &connections.current().id;
    methods.position(|method| method.id == *current).unwrap()
}

fn instead(running: &Running) -> Option<usize> {
    let instead = &shown(running).using_instead()?.id;
    let mut methods = shown(running).connections.all().iter();
    methods.position(|method| method.id == *instead)
}

fn trouble(running: &Running, method: usize) -> Option<(HostStatus, Option<Pause>)> {
    let trouble = shown(running).trouble_of(&id(running, method))?;
    Some((trouble.why, trouble.pause))
}

fn try_others(running: &mut Running, tries: bool) {
    running.apply(Action::TryOtherConnections(host(running), tries));
}

fn try_relay(running: &mut Running, tries: bool) {
    running.apply(Action::TryRelayToo(host(running), tries));
}

fn choose(running: &mut Running, method: usize) {
    running.apply(Action::UseConnection(host(running), id(running, method)));
}

fn with_relay() -> Running {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let mut running = Running::on(computer);
    running.pair();
    running.computer.host.approve();
    running.wait(3);
    let name = "Studio Mac".into();
    running.apply(Action::FinishAddingHost { name });
    running
}

fn with_four() -> (Running, FakeHost) {
    let mut running = with_relay();
    let studio = running.computer.host.clone();
    for address in [HOME, AWAY] {
        studio.answers_at(address, Certificate::Trusted);
        running.apply(Action::AddConnectionTo(host(&running)));
        running.apply(Action::EnterAddress);
        running.apply(Action::PairAt {
            address: Typed::new(address),
            code: Typed::new(CODE),
        });
        studio.approve();
        running.wait(3);
        running.apply(Action::AddAsConnectionMethod);
        running.apply(Action::CancelAddingHost);
    }
    running.computer.ssh().leads_to(STUDIO, &studio);
    running.apply(Action::AddConnectionTo(host(&running)));
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
    running.apply(Action::AddAsConnectionMethod);
    running.apply(Action::CancelAddingHost);
    choose(&mut running, AT_HOME);
    assert_eq!(shown(&running).connections.all().len(), 4);
    assert_eq!(running.status(), HostStatus::Connected);
    (running, studio)
}

fn ready_to_switch() -> (Running, FakeHost) {
    let (mut running, studio) = with_four();
    try_others(&mut running, true);
    studio.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    (running, studio)
}

fn loses_the_line(running: &mut Running, studio: &FakeHost, closed: &[&str]) {
    for address in closed {
        studio.is_reachable_at(address, false);
    }
    studio.goes_offline();
    running.settle();
    studio.comes_back();
}

fn on_backup() -> (Running, FakeHost) {
    let (mut running, studio) = ready_to_switch();
    loses_the_line(&mut running, &studio, &[HOME]);
    running.wait(16);
    assert_eq!(instead(&running), Some(OUTSIDE));
    assert_eq!(running.status(), HostStatus::Connected);
    (running, studio)
}

#[test]
fn the_choices_are_off_until_turned_on_and_are_kept_on_this_computer() {
    let running = with_relay();
    assert!(!shown(&running).connections.has_others());
    let (mut running, _) = with_four();
    let connections = &shown(&running).connections;
    assert!(connections.has_others() && connections.has_relay());
    assert!(!connections.tries_others() && !connections.tries_relay());
    assert!(!running.settings().contains("backup"));

    let dials = running.computer.host.times_opened_over_https();
    try_others(&mut running, true);
    try_relay(&mut running, true);
    assert_eq!(running.computer.host.times_opened_over_https(), dials);
    let mut running = running.reopen();
    let connections = &shown(&running).connections;
    assert!(connections.tries_others() && connections.tries_relay());

    for method in [SSH, OUTSIDE, RELAY] {
        let method = id(&running, method);
        running.apply(Action::RemoveConnection(host(&running), method));
    }
    let connections = &shown(&running).connections;
    assert!(!connections.tries_others() && !connections.tries_relay());
    assert!(!running.settings().contains("backup"));
}

#[test]
fn a_choice_that_cannot_be_saved_is_not_made() {
    let (mut running, _) = with_four();
    let file = running.computer.settings_file();
    std::fs::remove_file(&file).ok();
    std::fs::create_dir_all(&file).unwrap();
    try_others(&mut running, true);
    assert!(!shown(&running).connections.tries_others());
    assert_eq!(running.state().connections_not_saved, Some(host(&running)));
}

#[test]
fn nothing_else_is_tried_while_it_is_off() {
    let (mut running, studio) = with_four();
    loses_the_line(&mut running, &studio, &[HOME]);
    for _ in 0..4 {
        running.wait(60);
        let unreachable = HostStatus::Troubled(HostTrouble::Unreachable);
        assert_eq!(running.status(), unreachable);
        assert_eq!(studio.lines(), 0);
        assert_eq!(trouble(&running, AT_HOME), Some((unreachable, None)));
        assert_eq!(shown(&running).troubles.len(), 1);
    }
}

#[test]
fn the_next_one_is_used_after_two_failures_and_the_choice_stays() {
    let (mut running, studio) = with_four();
    try_others(&mut running, true);
    choose(&mut running, SSH);
    studio.is_reachable_at(HOME, false);
    choose(&mut running, AT_HOME);
    assert_eq!(studio.lines(), 0);
    assert_eq!(instead(&running), None);
    running.wait(6);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(instead(&running), Some(OUTSIDE));
    assert_eq!(current(&running), AT_HOME);
    assert_eq!(studio.lines(), 1);
    let unreachable = HostStatus::Troubled(HostTrouble::Unreachable);
    assert_eq!(trouble(&running, AT_HOME), Some((unreachable, None)));

    studio.is_reachable_at(HOME, true);
    let running = running.reopen();
    assert_eq!(current(&running), AT_HOME);
    assert_eq!(instead(&running), None);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_line_that_is_up_is_never_changed_and_a_short_break_is_waited_out() {
    let (mut running, studio) = ready_to_switch();
    write(&mut running, "Half a thought");
    let chat = opened(&running);
    studio.is_reachable_at(HOME, false);
    running.wait(300);
    assert_eq!((instead(&running), studio.lines()), (None, 1));

    loses_the_line(&mut running, &studio, &[HOME]);
    running.wait(10);
    assert_eq!((instead(&running), studio.lines()), (None, 0));
    studio.is_reachable_at(HOME, true);
    running.wait(4);
    assert_eq!((instead(&running), studio.lines()), (None, 1));
    running.wait(60);
    assert_eq!(instead(&running), None);

    loses_the_line(&mut running, &studio, &[HOME]);
    running.wait(16);
    assert_eq!((instead(&running), studio.lines()), (Some(OUTSIDE), 1));
    assert_eq!(opened(&running), chat);
    assert_eq!(&*running.state().composer().draft, "Half a thought");
}

#[test]
fn one_that_does_not_answer_is_given_up_after_fifteen_seconds() {
    let (mut running, studio) = ready_to_switch();
    studio.is_silent_at(HOME, true);
    choose(&mut running, SSH);
    choose(&mut running, AT_HOME);
    running.wait(14);
    assert_eq!((instead(&running), studio.lines()), (None, 0));
    running.wait(2);
    assert_eq!((instead(&running), studio.lines()), (Some(OUTSIDE), 1));
}

#[test]
fn a_slow_one_is_not_cut_off_when_there_is_nothing_else() {
    let mut running = with_relay();
    let studio = running.computer.host.clone();
    try_others(&mut running, true);
    studio.goes_offline();
    running.wait(120);
    let offline = HostStatus::Troubled(HostTrouble::Offline);
    assert_eq!(running.status(), offline);
    studio.comes_back();
    running.wait(61);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn when_the_backup_breaks_the_chosen_one_is_tried_first() {
    let (mut running, studio) = on_backup();
    studio.is_reachable_at(HOME, true);
    running.wait(600);
    assert_eq!(instead(&running), Some(OUTSIDE));
    loses_the_line(&mut running, &studio, &[]);
    running.wait(6);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!((instead(&running), current(&running)), (None, AT_HOME));
    assert_eq!(studio.lines(), 1);
}

#[test]
fn the_user_can_switch_back_or_keep_the_backup() {
    let (mut running, studio) = on_backup();
    write(&mut running, "Half a thought");
    studio.is_reachable_at(HOME, true);
    running.apply(Action::SwitchBack(host(&running)));
    assert_eq!(instead(&running), None);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(studio.lines(), 1);
    assert_eq!(&*running.state().composer().draft, "Half a thought");

    let (mut running, studio) = on_backup();
    let opened = studio.times_opened_over_https();
    choose(&mut running, OUTSIDE);
    assert_eq!((instead(&running), current(&running)), (None, OUTSIDE));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(studio.times_opened_over_https(), opened);
}

#[test]
fn turning_it_off_goes_back_to_the_chosen_one() {
    let (mut running, studio) = on_backup();
    try_others(&mut running, false);
    assert_eq!((instead(&running), studio.lines()), (None, 0));
    running.wait(120);
    assert_eq!((instead(&running), studio.lines()), (None, 0));
    try_others(&mut running, true);
    running.wait(6);
    assert_eq!((instead(&running), studio.lines()), (Some(OUTSIDE), 1));
}

#[test]
fn a_message_on_its_way_is_not_sent_twice() {
    let (mut running, studio) = ready_to_switch();
    studio.agent().holds_answers();
    send(&mut running, "Check the logs");
    write(&mut running, "Half a thought");
    loses_the_line(&mut running, &studio, &[HOME]);
    running.wait(16);
    assert_eq!(instead(&running), Some(OUTSIDE));
    running.wait(60);
    assert_eq!(studio.agent().prompts(), ["Check the logs"]);
    let unknown = ("Check the logs", OutgoingStatus::Unknown);
    assert_eq!(outgoing(&running), [unknown]);
    assert_eq!(&*running.state().composer().draft, "Half a thought");
    assert_eq!(studio.lines(), 1);
}

#[test]
fn the_relay_is_not_used_without_agreement() {
    let (mut running, studio) = ready_to_switch();
    running
        .computer
        .ssh()
        .refuses(Some(Error::SshPasswordRequired));
    let dials = studio.dials();
    loses_the_line(&mut running, &studio, &[HOME, AWAY]);
    for _ in 0..10 {
        running.wait(30);
    }
    assert_eq!(studio.dials(), dials);
    assert!(shown(&running).nothing_works());
    let password = HostStatus::Troubled(HostTrouble::Ssh(SshTrouble::PasswordRequired));
    let paused = Some((password, Some(Pause::UntilFixed)));
    assert_eq!(trouble(&running, SSH), paused);

    try_relay(&mut running, true);
    for _ in 0..4 {
        running.wait(6);
    }
    assert_eq!(instead(&running), Some(RELAY));
    assert_eq!(studio.lines(), 1);
    try_relay(&mut running, false);
    assert_eq!((instead(&running), studio.lines()), (None, 0));
}

#[test]
fn a_used_up_relay_rests_and_the_next_one_is_used_at_once() {
    let (mut running, studio) = ready_to_switch();
    studio.replies(Reply::Unreachable(DialError::Rejected(429)));
    choose(&mut running, RELAY);
    assert_eq!(instead(&running), Some(AT_HOME));
    let busy = HostStatus::Troubled(HostTrouble::RelayBusy);
    assert_eq!(trouble(&running, RELAY), Some((busy, Some(Pause::ForNow))));
    let dials = studio.dials();
    loses_the_line(&mut running, &studio, &[]);
    running.wait(16);
    assert_eq!(studio.dials(), dials);
    assert_eq!(instead(&running), Some(AT_HOME));
    running.wait(300);
    loses_the_line(&mut running, &studio, &[]);
    running.wait(6);
    assert_eq!(instead(&running), None);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_backup_that_leads_to_another_host_is_not_used() {
    let (mut running, studio) = ready_to_switch();
    loses_the_line(&mut running, &studio, &[HOME]);
    studio.identifies_as("another");
    running.wait(16);
    let another = HostStatus::Troubled(HostTrouble::IdentityChanged);
    let paused = Some((another, Some(Pause::UntilFixed)));
    assert_eq!(trouble(&running, OUTSIDE), paused);
    assert_eq!(trouble(&running, SSH), paused);
    assert_eq!((instead(&running), studio.lines()), (None, 0));
    let service = shown(&running).service.as_ref().unwrap();
    assert_eq!(service.as_str(), "studio");

    studio.identifies_as("studio");
    running.wait(600);
    assert_eq!((instead(&running), studio.lines()), (None, 0));
    let ssh = id(&running, SSH);
    running.apply(Action::ResumeConnection(host(&running), ssh));
    assert_eq!(trouble(&running, SSH), None);
    running.wait(6);
    assert_eq!((instead(&running), studio.lines()), (Some(SSH), 1));
}

#[test]
fn a_wrong_host_is_let_go_even_when_nothing_else_is_left() {
    let (mut running, studio) = ready_to_switch();
    let away = id(&running, OUTSIDE);
    running.apply(Action::RemoveConnection(host(&running), away));
    choose(&mut running, 2);
    studio.shows([]);
    running.settle();
    running
        .computer
        .ssh()
        .refuses(Some(Error::SshHostKeyChanged));
    studio.identifies_as("another");
    studio.shows(two_chats());
    loses_the_line(&mut running, &studio, &[]);
    running.wait(16);
    running.wait(60);
    assert_eq!(studio.lines(), 0);
    assert!(shown(&running).nothing_works());
}

#[test]
fn when_nothing_works_the_tries_come_further_apart() {
    let (mut running, studio) = ready_to_switch();
    loses_the_line(&mut running, &studio, &[HOME, AWAY]);
    running.computer.ssh().refuses(Some(Error::SshUnreachable));
    for _ in 0..12 {
        running.wait(30);
    }
    assert!(shown(&running).nothing_works());
    let opened = studio.times_opened_over_https();
    for _ in 0..20 {
        running.wait(30);
    }
    let tries = studio.times_opened_over_https() - opened;
    assert!((8..=40).contains(&tries), "{tries}");

    studio.is_reachable_at(HOME, true);
    running.apply(Action::TryHostAgain(host(&running)));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!((instead(&running), studio.lines()), (None, 1));
    assert_eq!(shown(&running).troubles, []);
}

#[test]
fn a_host_without_herdr_does_not_make_it_try_others() {
    let (mut running, studio) = ready_to_switch();
    studio.herdr(purrdr_desktop_testing::Herdr::NotInstalled);
    running.wait(120);
    let missing = HostStatus::Troubled(HostTrouble::HerdrMissing);
    assert_eq!(running.status(), missing);
    assert_eq!((instead(&running), studio.lines()), (None, 1));
}

#[test]
fn removing_the_backup_in_use_goes_back_to_the_chosen_one() {
    let (mut running, studio) = on_backup();
    studio.is_reachable_at(HOME, true);
    let away = id(&running, OUTSIDE);
    running.apply(Action::RemoveConnection(host(&running), away));
    assert_eq!((instead(&running), current(&running)), (None, AT_HOME));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(studio.lines(), 1);
}

fn pass(running: &mut Running, minutes: usize) {
    for _ in 0..minutes * 6 {
        running.wait(10);
    }
}

fn offline_on_every_line() -> (Running, FakeHost) {
    let (mut running, studio) = ready_to_switch();
    running.apply(Action::TurnNotifications(true));
    let offline = NotificationKind::HostOffline;
    running.apply(Action::TurnNotificationKind(host(&running), offline, true));
    running.computer.ssh().refuses(Error::SshUnreachable);
    loses_the_line(&mut running, &studio, &[HOME, AWAY]);
    (running, studio)
}

#[test]
fn a_host_is_told_as_offline_while_one_of_its_connections_waits_to_be_fixed() {
    let (mut running, _studio) = offline_on_every_line();
    pass(&mut running, 10);
    running.computer.ssh().refuses(Error::SshPasswordRequired);
    pass(&mut running, 4);
    let paused = trouble(&running, SSH).expect("SSH 有問題").1;
    assert_eq!(paused, Some(Pause::UntilFixed));
    assert_eq!(running.state().notifications(), []);
    pass(&mut running, 2);
    assert_eq!(running.state().notifications().len(), 1);
}

#[test]
fn a_host_is_not_told_as_offline_once_every_connection_waits_to_be_fixed() {
    let (mut running, studio) = offline_on_every_line();
    pass(&mut running, 16);
    assert_eq!(running.state().notifications().len(), 1);
    studio.removes_every_device();
    for address in [HOME, AWAY] {
        studio.is_reachable_at(address, true);
    }
    running.computer.ssh().refuses(None);
    pass(&mut running, 5);
    assert_eq!(running.status(), HostStatus::Troubled(HostTrouble::Removed));
    assert_eq!(running.state().notifications(), []);
}

fn secret_of(running: &Running, method: usize) -> String {
    let id = id(running, method);
    let names = running.computer.secrets.names();
    let mut names = names.into_iter().filter(|name| name.ends_with(id.as_str()));
    names.next().expect("登入資料")
}

fn goes_around(running: &mut Running) {
    for _ in 0..180 {
        running.wait(10);
    }
}

fn only_home_answers(running: &mut Running, studio: &FakeHost) {
    studio.replies(Reply::Unreachable(DialError::Rejected(429)));
    studio.is_reachable_at(HOME, true);
    goes_around(running);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(instead(running), None);
}

fn cannot_be_reached(running: &Running, studio: &FakeHost) {
    studio.goes_offline();
    for address in [HOME, AWAY] {
        studio.is_reachable_at(address, false);
    }
    let unreachable = Error::SshUnreachable;
    running.computer.ssh().refuses(Some(unreachable));
}

#[test]
fn a_locked_password_storage_does_not_keep_the_host_away_after_unlocking() {
    let (mut running, _studio) = with_four();
    try_others(&mut running, true);
    let secrets = running.computer.secrets.clone();
    secrets.cannot_load.store(true, SeqCst);
    let before = secrets.times_loaded();
    let mut running = running.reopen();
    assert_eq!(running.status(), HostStatus::CredentialsUnreadable);
    goes_around(&mut running);
    assert_eq!(secrets.times_loaded() - before, 3);
    let looked = secrets.times_loaded_quietly();
    assert!((30..=200).contains(&looked), "{looked}");

    secrets.cannot_load.store(false, SeqCst);
    running.wait(60);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_locked_one_is_tried_again_when_the_others_cannot_be_reached() {
    let (mut running, studio) = with_four();
    try_others(&mut running, true);
    let at_home = secret_of(&running, AT_HOME);
    let secrets = running.computer.secrets.clone();
    secrets.lock(&at_home);
    studio.is_reachable_at(AWAY, false);
    running
        .computer
        .ssh()
        .refuses(Some(Error::SshPasswordRequired));
    let mut running = running.reopen();
    running.wait(10 * 60);
    assert_eq!(studio.lines(), 0);
    let unreadable = HostStatus::CredentialsUnreadable;
    assert_eq!(
        trouble(&running, AT_HOME),
        Some((unreadable, Some(Pause::ForNow)))
    );

    secrets.unlock(&at_home);
    running.wait(3 * 60);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!((instead(&running), current(&running)), (None, AT_HOME));
}

#[test]
fn going_around_the_methods_may_ask_me_only_once_for_each() {
    let (mut running, studio) = with_four();
    try_others(&mut running, true);
    let secrets = running.computer.secrets.clone();
    cannot_be_reached(&running, &studio);
    let before = secrets.times_loaded();
    let mut running = running.reopen();
    goes_around(&mut running);
    assert_eq!(studio.lines(), 0);
    assert_eq!(secrets.times_loaded() - before, 3);
    assert!(secrets.times_loaded_quietly() > 3);

    running.apply(Action::TryHostAgain(host(&running)));
    goes_around(&mut running);
    assert_eq!(secrets.times_loaded() - before, 6);
}

#[test]
fn a_sign_in_i_allowed_once_still_connects_when_the_host_comes_back() {
    let (mut running, studio) = with_four();
    try_others(&mut running, true);
    let secrets = running.computer.secrets.clone();
    secrets.cannot_load_quietly.store(true, SeqCst);
    cannot_be_reached(&running, &studio);
    let before = secrets.times_loaded();
    let mut running = running.reopen();
    goes_around(&mut running);
    let status = running.status();
    assert_ne!(status, HostStatus::CredentialsUnreadable);

    studio.comes_back();
    studio.is_reachable_at(HOME, true);
    goes_around(&mut running);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(secrets.times_loaded() - before, 3);
}

#[test]
fn what_i_do_to_a_method_while_connected_lets_it_ask_me_again() {
    type Do = fn(&Running) -> Action;
    let resumes: Do = |running| Action::ResumeConnection(host(running), id(running, AT_HOME));
    let chooses: Do = |running| Action::UseConnection(host(running), id(running, OUTSIDE));
    for does in [resumes, chooses] {
        let (mut running, studio) = on_backup();
        let secrets = running.computer.secrets.clone();
        let action = does(&running);
        running.apply(action);
        assert_eq!(running.status(), HostStatus::Connected);
        let before = secrets.times_loaded();
        cannot_be_reached(&running, &studio);
        goes_around(&mut running);
        assert_eq!(secrets.times_loaded() - before, 3);
    }
}

#[test]
fn signing_in_again_leaves_a_sign_in_that_works_whether_or_not_it_is_saved() {
    for is_saved in [false, true] {
        let (mut running, studio) = with_four();
        try_others(&mut running, true);
        try_relay(&mut running, true);
        cannot_be_reached(&running, &studio);
        goes_around(&mut running);
        only_home_answers(&mut running, &studio);
        studio.comes_back();

        let secrets = running.computer.secrets.clone();
        let tokens = studio.tokens();
        secrets.cannot_save.store(!is_saved, SeqCst);
        running.apply(Action::AddHost);
        running.pair();
        studio.approve();
        running.wait(3);
        running.apply(Action::CancelAddingHost);
        assert_eq!(studio.tokens() != tokens, is_saved);

        secrets.cannot_load.store(true, SeqCst);
        cannot_be_reached(&running, &studio);
        goes_around(&mut running);
        only_home_answers(&mut running, &studio);
    }
}

#[test]
fn choosing_another_one_keeps_why_the_first_did_not_work() {
    let (mut running, studio) = with_four();
    loses_the_line(&mut running, &studio, &[HOME]);
    running.wait(60);
    let unreachable = HostStatus::Troubled(HostTrouble::Unreachable);
    assert_eq!(trouble(&running, AT_HOME), Some((unreachable, None)));
    choose(&mut running, OUTSIDE);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(trouble(&running, AT_HOME), Some((unreachable, None)));
    assert_eq!(trouble(&running, OUTSIDE), None);
    studio.is_reachable_at(HOME, true);
    choose(&mut running, AT_HOME);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(trouble(&running, AT_HOME), None);
}

#[test]
fn reloading_ends_once_every_one_was_tried_even_when_none_answers() {
    let (mut running, studio) = ready_to_switch();
    loses_the_line(&mut running, &studio, &[HOME, AWAY]);
    running.computer.ssh().refuses(Some(Error::SshUnreachable));
    for _ in 0..12 {
        running.wait(30);
    }
    assert!(shown(&running).nothing_works());
    for address in [HOME, AWAY] {
        studio.is_reachable_at(address, true);
        studio.is_silent_at(address, true);
    }
    running.apply(Action::ReloadHost(host(&running)));
    assert!(shown(&running).reloading.is_some());
    for _ in 0..12 {
        running.wait(30);
    }
    assert_ne!(running.status(), HostStatus::Connected);
    assert_eq!(shown(&running).reloading, None);
}

#[test]
fn what_i_send_elsewhere_while_changing_methods_waits_for_the_new_list() {
    let (mut running, studio) = with_four();
    let chat = |text: &str, at: &str| {
        let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
        chat.can(&["read", "send"]).said(text, at)
    };
    studio.has_sources([FakeSource::new("nestor", "Nestor")]);
    studio.shows_elsewhere([chat("Adding them up", "2099-01-01T01:00:00.000Z")]);
    running.settle();
    open(&mut running, "Ledger totals");
    write(&mut running, "Check March");
    running.wait(3);
    let other = FakeOtherChat::new("nestor", "a2", "Another one");
    studio.shows_elsewhere([chat("Adding them up", "2099-01-01T01:00:00.000Z"), other]);
    running.wait(3);
    let key = opened(&running);
    let changes = Action::UseConnection(host(&running), id(&running, OUTSIDE));
    running.desktop.apply(changes);
    let text = Typed::new("Check March too");
    running.desktop.apply(Action::Write(key.clone(), text));
    running.desktop.apply(Action::Send(key));
    let queued = [("Check March too", OutgoingStatus::Queued)];
    assert_eq!(outgoing(&running), queued);
    studio.shows_elsewhere([chat("Starting over", "2099-01-01T02:00:00.000Z")]);
    running.wait(5);
    let why = OutgoingStatus::NotSent(NotSent::MayHaveChanged);
    assert_eq!(outgoing(&running), [("Check March too", why)]);
    assert!(studio.agent().prompts().is_empty());
}

#[test]
fn what_the_old_connection_gives_back_goes_out_over_the_new_one() {
    let (mut running, studio) = with_four();
    studio.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    studio.goes_offline();
    running.settle();
    send(&mut running, "First");
    assert_eq!(outgoing(&running), [("First", OutgoingStatus::Queued)]);
    studio.agent().refuses("pane_changed", None);
    studio.comes_back();
    running.finish_retries();
    let why = OutgoingStatus::NotSent(NotSent::ChatChanged);
    assert_eq!(outgoing(&running), [("First", why)]);
    studio.agent().accepts();

    studio.is_reachable_at(HOME, false);
    studio.goes_offline();
    running.computer.settle();
    let first = running.state().composer().outgoing[0].id;
    let again = Action::SendAgain(opened(&running), first);
    running.desktop.apply(again);
    assert_eq!(outgoing(&running), [("First", OutgoingStatus::Sending)]);
    studio.comes_back();
    choose(&mut running, OUTSIDE);
    for _ in 0..90 {
        running.wait(1);
    }
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(studio.agent().prompts(), ["First"]);
    assert_eq!(outgoing(&running), [("First", OutgoingStatus::Delivered)]);
}
