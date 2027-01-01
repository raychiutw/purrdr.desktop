use crate::support;

use purrdr_desktop_core::{
    Action, AddingHost, HostChange, HostPart, HostSetup, HostStatus, InstallStep, ServiceRemoval,
    SetupStopped, SetupTrouble, SshTrouble, Typed, UpkeepAct,
};
use purrdr_desktop_testing::{Computer, Error, Installing, Removing, ServiceSetup};
use support::Running;

const STUDIO: &str = "me@studio.example";
const LONG_ENOUGH: u64 = 200;

fn reachable() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.ssh().leads_to(STUDIO, &computer.host);
    computer
}

fn service(running: &Running) -> &ServiceSetup {
    running.computer.ssh().setup()
}

fn join(running: &mut Running) {
    running.apply(Action::AddHost);
    running.apply(Action::EnterSshDestination);
    running.apply(Action::JoinOverSsh(Typed::new(STUDIO)));
}

fn offered() -> Running {
    let computer = reachable();
    computer.ssh().setup().is_missing();
    let mut running = Running::on(computer);
    join(&mut running);
    running
}

fn setup(running: &Running) -> &HostSetup {
    match running.adding() {
        Some(AddingHost::SettingUp(setup)) => setup,
        other => panic!("應該在安裝主機服務:{other:?}"),
    }
}

fn stopped(running: &Running) -> SetupTrouble {
    match setup(running) {
        HostSetup::Stopped(stopped) => stopped.trouble,
        other => panic!("應該說明為什麼停下來:{other:?}"),
    }
}

fn installs(running: &mut Running) {
    running.apply(Action::GoOnSettingUp);
}

const INSTALLED: HostSetup = HostSetup::Installed {
    warnings: Vec::new(),
};

#[test]
fn nothing_is_installed_before_what_changes_is_agreed_to() {
    let mut running = offered();
    let HostSetup::Offered {
        destination,
        changes,
    } = setup(&running)
    else {
        panic!("應該先列出會改變什麼");
    };
    assert_eq!(destination, STUDIO);
    let folder = HostChange::ServiceFolder("~/.purrdr/host-service".into());
    for change in [
        folder,
        HostChange::StartAtLogin,
        HostChange::AutomaticUpdates,
        HostChange::CommandPath,
        HostChange::HerdrShortcut,
    ] {
        assert!(changes.contains(&change), "{change:?}");
    }
    running.wait(LONG_ENOUGH);
    assert_eq!(service(&running).times_installed(), 0);
    running.apply(Action::CancelAddingHost);
    running.wait(LONG_ENOUGH);
    assert_eq!(running.adding(), None);
    assert_eq!(service(&running).times_installed(), 0);
}

#[test]
fn the_host_is_added_once_its_service_is_installed() {
    let mut running = offered();
    service(&running).takes_long(true);
    installs(&mut running);
    let under_way = HostSetup::UnderWay {
        destination: STUDIO.into(),
        step: InstallStep::Installing,
        was_cut_off: false,
    };
    assert_eq!(setup(&running), &under_way);
    running.apply(Action::GoOnSettingUp);
    assert_eq!(setup(&running), &under_way);
    service(&running).takes_long(false);
    running.settle();
    assert_eq!(setup(&running), &INSTALLED);
    assert!(running.names().is_empty());
    running.apply(Action::GoOnSettingUp);
    assert!(matches!(running.adding(), Some(AddingHost::Added(_))));
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(service(&running).times_installed(), 1);
}

#[test]
fn what_the_host_warns_about_is_passed_on() {
    let mut running = offered();
    let warning = "open a new terminal to use purrdr";
    service(&running).installing(Installing::Warns(warning));
    installs(&mut running);
    let warnings = vec![warning.to_owned()];
    assert_eq!(setup(&running), &HostSetup::Installed { warnings });
}

#[test]
fn why_nothing_was_installed_is_told_and_can_be_tried_again() {
    for (installing, trouble) in [
        (
            Installing::Says("download failed: offline"),
            SetupTrouble::NotDownloaded,
        ),
        (
            Installing::Says("checksum mismatch"),
            SetupTrouble::NotVerified,
        ),
        (
            Installing::Fails("autostart_failed", "no session"),
            SetupTrouble::CannotStartAtLogin,
        ),
        (
            Installing::Fails("disk", "no space left"),
            SetupTrouble::Failed,
        ),
    ] {
        let mut running = offered();
        service(&running).installing(installing);
        installs(&mut running);
        running.wait(LONG_ENOUGH);
        assert_eq!(stopped(&running), trouble);
        assert!(running.names().is_empty());
        service(&running).installing(Installing::Works);
        running.apply(Action::GoOnSettingUp);
        running.settle();
        assert_eq!(setup(&running), &INSTALLED, "{trouble:?}");
        assert_eq!(service(&running).times_installed(), 2);
    }
}

#[test]
fn what_the_host_says_went_wrong_is_kept() {
    let mut running = offered();
    service(&running).installing(Installing::Fails("disk", "no space left"));
    installs(&mut running);
    let stopped = SetupStopped {
        trouble: SetupTrouble::Failed,
        detail: Some("no space left".into()),
    };
    assert_eq!(setup(&running), &HostSetup::Stopped(stopped));
}

#[test]
fn a_kind_of_host_purrdr_cannot_install_on_is_not_tried_again() {
    let mut running = offered();
    service(&running).installing(Installing::Says("unsupported system: FreeBSD"));
    installs(&mut running);
    assert_eq!(stopped(&running), SetupTrouble::NotAllowedHere);
    running.apply(Action::GoOnSettingUp);
    running.wait(LONG_ENOUGH);
    assert_eq!(stopped(&running), SetupTrouble::NotAllowedHere);
    assert_eq!(service(&running).times_installed(), 1);
}

#[test]
fn a_line_that_drops_halfway_is_settled_by_looking_at_the_host() {
    let mut running = offered();
    service(&running).installing(Installing::IsCutOff { and_works: true });
    installs(&mut running);
    running.wait(LONG_ENOUGH);
    assert_eq!(setup(&running), &INSTALLED);
    assert_eq!(service(&running).times_installed(), 1);
}

#[test]
fn a_result_nobody_knows_is_only_looked_for_and_never_installed_again() {
    let mut running = offered();
    service(&running).installing(Installing::LeavesNoWayBack);
    installs(&mut running);
    running.wait(10);
    let HostSetup::UnderWay { was_cut_off, .. } = setup(&running) else {
        panic!("還在看結果");
    };
    assert!(was_cut_off);
    running.wait(LONG_ENOUGH);
    assert_eq!(stopped(&running), SetupTrouble::Unsure);
    running.apply(Action::GoOnSettingUp);
    running.wait(LONG_ENOUGH);
    assert_eq!(stopped(&running), SetupTrouble::Unsure);
    service(&running).is_back();
    running.apply(Action::GoOnSettingUp);
    running.settle();
    assert_eq!(stopped(&running), SetupTrouble::NotThereYet);
    assert_eq!(service(&running).times_installed(), 1);
}

#[test]
fn a_service_that_did_not_start_is_looked_at_again_after_starting_it_there() {
    let mut running = offered();
    service(&running).installing(Installing::DoesNotStart);
    installs(&mut running);
    running.wait(LONG_ENOUGH);
    assert_eq!(stopped(&running), SetupTrouble::NotStarted);
    service(&running).starts();
    running.apply(Action::GoOnSettingUp);
    running.settle();
    assert_eq!(setup(&running), &INSTALLED);
    assert_eq!(service(&running).times_installed(), 1);
}

#[test]
fn no_longer_waiting_does_not_claim_the_host_stopped() {
    let mut running = offered();
    service(&running).takes_long(true);
    installs(&mut running);
    running.apply(Action::StopWaitingForInstall);
    assert_eq!(stopped(&running), SetupTrouble::NoLongerWaiting);
    service(&running).is_there();
    running.apply(Action::GoOnSettingUp);
    running.settle();
    assert_eq!(setup(&running), &INSTALLED);
    assert_eq!(service(&running).times_installed(), 1);
}

#[test]
fn a_host_that_may_still_be_installing_is_only_looked_at() {
    let mut running = offered();
    service(&running).takes_long(true);
    installs(&mut running);
    running.apply(Action::StopWaitingForInstall);
    for _ in 0..2 {
        running.apply(Action::GoOnSettingUp);
        assert_eq!(stopped(&running), SetupTrouble::NotThereYet);
    }
    service(&running).is_there();
    running.apply(Action::GoOnSettingUp);
    assert_eq!(setup(&running), &INSTALLED);
    assert_eq!(service(&running).times_installed(), 1);
}

#[test]
fn a_line_that_drops_before_anything_was_installed_is_not_called_unreachable() {
    let mut running = offered();
    service(&running).installing(Installing::IsCutOff { and_works: false });
    installs(&mut running);
    running.wait(LONG_ENOUGH);
    assert_eq!(stopped(&running), SetupTrouble::CutOff);
    service(&running).installing(Installing::Works);
    running.apply(Action::GoOnSettingUp);
    running.settle();
    assert_eq!(setup(&running), &INSTALLED);
    assert_eq!(service(&running).times_installed(), 2);
}

#[test]
fn a_host_that_cannot_even_be_looked_at_says_why() {
    let mut running = offered();
    let ssh = running.computer.ssh().clone();
    ssh.refuses(Error::SshKeyRefused);
    installs(&mut running);
    let refused = SetupTrouble::Ssh(SshTrouble::KeyRefused);
    assert_eq!(stopped(&running), refused);
    ssh.refuses(None);
    running.apply(Action::GoOnSettingUp);
    running.settle();
    assert_eq!(setup(&running), &INSTALLED);
}

fn with_its_page() -> Running {
    let mut running = Running::on(reachable());
    join(&mut running);
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    act(&mut running, UpkeepAct::Show(HostPart::HostService));
    running
}

fn act(running: &mut Running, act: UpkeepAct) {
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::OnHost(id, act));
}

fn removal(running: &Running) -> Option<&ServiceRemoval> {
    let upkeep = running.state().host_upkeep.as_ref();
    upkeep.expect("主機頁開著").service.removal.as_ref()
}

fn is_removed() -> ServiceRemoval {
    let warnings = Vec::new();
    ServiceRemoval::Removed { warnings }
}

#[test]
fn the_service_is_removed_and_the_host_stays_in_the_list() {
    let mut running = with_its_page();
    service(&running).takes_long(true);
    act(&mut running, UpkeepAct::RemoveService);
    assert_eq!(removal(&running), Some(&ServiceRemoval::UnderWay));
    act(&mut running, UpkeepAct::RemoveService);
    act(&mut running, UpkeepAct::Update);
    service(&running).takes_long(false);
    running.settle();
    assert_eq!(removal(&running), Some(&is_removed()));
    assert_eq!(service(&running).times_removed(), 1);
    assert_eq!(running.names(), ["Studio Mac"]);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::LeaveHostPage);
    running.apply(Action::ShowHostPage(id));
    assert_eq!(removal(&running), Some(&is_removed()));
}

#[test]
fn a_host_that_refuses_keeps_its_service() {
    let mut running = with_its_page();
    service(&running).removing(Removing::Says("permission denied"));
    act(&mut running, UpkeepAct::RemoveService);
    let stopped = SetupStopped {
        trouble: SetupTrouble::Failed,
        detail: Some("permission denied".into()),
    };
    let not_removed = ServiceRemoval::NotRemoved(stopped);
    assert_eq!(removal(&running), Some(&not_removed));
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn a_removal_that_was_cut_off_is_settled_by_looking_at_the_host() {
    let mut running = with_its_page();
    service(&running).removing(Removing::IsCutOff { and_works: true });
    act(&mut running, UpkeepAct::RemoveService);
    running.wait(LONG_ENOUGH);
    assert_eq!(removal(&running), Some(&is_removed()));
    assert_eq!(service(&running).times_removed(), 1);
}

#[test]
fn a_removal_nobody_can_confirm_is_told_as_unsure() {
    let mut running = with_its_page();
    service(&running).removing(Removing::LeavesNoWayBack);
    act(&mut running, UpkeepAct::RemoveService);
    running.wait(LONG_ENOUGH);
    let unsure = ServiceRemoval::NotRemoved(SetupTrouble::Unsure.into());
    assert_eq!(removal(&running), Some(&unsure));
    running.wait(LONG_ENOUGH);
    assert_eq!(service(&running).times_removed(), 1);
}

fn why_not_removed(running: &Running) -> SetupTrouble {
    match removal(running) {
        Some(ServiceRemoval::NotRemoved(stopped)) => stopped.trouble,
        other => panic!("應該說明為什麼沒有移除:{other:?}"),
    }
}

#[test]
fn what_the_host_warns_about_while_removing_is_passed_on() {
    let mut running = with_its_page();
    service(&running).removing(Removing::Warns("the login item is still there"));
    act(&mut running, UpkeepAct::RemoveService);
    let warnings = vec!["the login item is still there".to_owned()];
    let removed = ServiceRemoval::Removed { warnings };
    assert_eq!(removal(&running), Some(&removed));
}

#[test]
fn a_service_still_answering_after_the_line_dropped_was_not_removed() {
    let mut running = with_its_page();
    service(&running).removing(Removing::IsCutOff { and_works: false });
    act(&mut running, UpkeepAct::RemoveService);
    running.wait(LONG_ENOUGH);
    assert_eq!(why_not_removed(&running), SetupTrouble::CutOff);
    assert_eq!(service(&running).times_removed(), 1);
    assert_eq!(running.status(), HostStatus::Connected);
}

#[test]
fn nothing_is_removed_from_another_host_behind_the_same_destination() {
    let mut running = with_its_page();
    running.computer.host.identifies_as("office");
    act(&mut running, UpkeepAct::RemoveService);
    assert_eq!(why_not_removed(&running), SetupTrouble::AnotherHost);
    assert_eq!(service(&running).times_removed(), 0);
}

#[test]
fn nothing_is_removed_while_the_host_cannot_be_confirmed() {
    let mut running = with_its_page();
    running.computer.ssh().refuses(Error::SshKeyRefused);
    act(&mut running, UpkeepAct::RemoveService);
    let refused = SetupTrouble::Ssh(SshTrouble::KeyRefused);
    assert_eq!(why_not_removed(&running), refused);
    assert_eq!(service(&running).times_removed(), 0);
}

#[test]
fn a_host_found_without_its_service_after_reopening_can_be_installed_again() {
    let mut running = with_its_page();
    act(&mut running, UpkeepAct::RemoveService);
    let mut running = running.reopen();
    running.computer.host.goes_offline();
    running.finish_retries();
    assert!(running.state().hosts[0].lost_its_service());
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ReinstallHostService(id));
    assert!(matches!(setup(&running), HostSetup::Offered { .. }));
}

#[test]
fn a_read_only_device_removes_nothing() {
    let computer = reachable();
    computer.host.terminal().is_read_only();
    let mut running = Running::on(computer);
    join(&mut running);
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    act(&mut running, UpkeepAct::RemoveService);
    assert_eq!(removal(&running), None);
    assert_eq!(service(&running).times_removed(), 0);
}

#[test]
fn a_host_without_ssh_cannot_have_its_service_removed() {
    let mut running = Running::with_a_host();
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ShowHostPage(id));
    act(&mut running, UpkeepAct::RemoveService);
    assert_eq!(removal(&running), None);
}

#[test]
fn installing_again_brings_back_the_same_host() {
    let mut running = with_its_page();
    act(&mut running, UpkeepAct::RemoveService);
    running.finish_retries();
    assert!(!running.state().hosts[0].is_reached);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::ReinstallHostService(id.clone()));
    assert!(matches!(setup(&running), HostSetup::Offered { .. }));
    installs(&mut running);
    running.settle();
    running.apply(Action::GoOnSettingUp);
    assert_eq!(running.adding(), Some(&AddingHost::AlreadyHere(id.clone())));
    assert_eq!(running.names(), ["Studio Mac"]);
    assert_eq!(running.state().hosts[0].id, id);
    assert_eq!(running.status(), HostStatus::Connected);
    assert_eq!(removal(&running), None);
    assert!(running.state().left_on_host.is_none());
}
