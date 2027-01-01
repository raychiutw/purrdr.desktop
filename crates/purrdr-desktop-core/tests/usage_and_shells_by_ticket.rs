use crate::support;

use std::time::Duration;

use purrdr_desktop_core::{
    Action, AddingHost, Language, LanguageChoice, LinkNotice, Plan, ShellAct, ShellBarrier,
    ShellKey, Step, TerminalColors, TerminalSize, TerminalStatus, TextChange, TrafficAct,
    TrafficPeriod, Typed, UsageCard, ViewAct, Viewer,
};
use purrdr_desktop_testing::{Certificate, Computer, FakeChat, FakeHost, FakePlan, Timers};
use support::{Running, opened_at_noon};

const ME: &str = "demo@example.com";
const MORNING: &str = "2025-12-05T01:00:00Z";
const NOON: &str = "2025-12-05T04:00:00Z";
const LATER: &str = "2999-01-01T00:00:00Z";
const LONG_AGO: &str = "2025-01-01T00:00:00Z";
const HOME: &str = "https://192.0.2.20:47821";
const SIZE: TerminalSize = TerminalSize {
    columns: 80,
    rows: 6,
};
const SCREEN: &str = "answer\r\n\r\n────\r\n> \r\n────\r\nmodel · 12%";

fn asked(running: &Running, kind: &str) -> usize {
    running
        .computer
        .asked()
        .get(kind)
        .copied()
        .unwrap_or_default()
}

fn goes_offline(running: &mut Running) {
    running.computer.host.goes_offline();
    running.settle();
}

fn comes_back(running: &mut Running) {
    running.computer.host.comes_back();
    running.finish_retries();
}

fn open_link(running: &mut Running, link: &str) {
    running.apply(Action::OpenLink(Typed::new(link)));
}

fn answer_link(running: &mut Running, agrees: bool) {
    let notice = running.state().link_notice.expect("有提示");
    running.apply(Action::AnswerLinkNotice(notice, agrees));
}

fn with_chats() -> Running {
    let computer = Computer::new();
    computer.host.identifies_as("Studio-1");
    computer.host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Weekly report"),
    ]);
    Running::with_the_host_of(computer)
}

#[test]
fn a_link_to_a_chat_that_is_gone_leaves_the_open_one() {
    for link in [
        "purrdr://chat?host=Studio-1&tab=t9",
        "purrdr://chat?host=Other&tab=t1",
    ] {
        let mut running = with_chats();
        let refunds = running.key("Refund retries");
        running.apply(Action::OpenChat(refunds));
        open_link(&mut running, link);
        assert_eq!(
            running.state().link_notice,
            Some(LinkNotice::ChatNotFound),
            "{link}"
        );
        assert_eq!(running.opened(), Some("Refund retries"));
        answer_link(&mut running, true);
        assert_eq!(running.state().link_notice, None);
        assert_eq!(running.opened(), Some("Refund retries"));
    }
}

#[test]
fn what_is_in_a_link_is_not_written_down() {
    let computer = Computer::new();
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    let mut running = Running::on(computer);
    let link = running.computer.host.link();
    open_link(&mut running, &link);
    let Some(AddingHost::JoinByLink(filled)) = running.adding() else {
        panic!("應該填好");
    };
    let code = filled.code.clone();
    open_link(&mut running, "purrdr://pair?secret=hunter2");
    let log = running.computer.folder().join("log.txt");
    running.apply(Action::ExportDiagnosticLog(log.clone()));
    let log = std::fs::read_to_string(log).expect("診斷記錄");
    for hidden in [code.as_str(), "192.0.2.20", "hunter2"] {
        assert!(!log.contains(hidden), "{hidden}");
        assert!(!running.settings().contains(hidden), "{hidden}");
    }
}

fn used(read_at: &str, percentage: f64) -> FakePlan {
    FakePlan::of(ME, read_at).used("five_hour", percentage, LATER)
}

fn on_two_hosts(here: FakePlan, there: FakePlan) -> (Running, FakeHost) {
    let mut running = Running::with_a_host();
    let office = running.computer.another_host();
    running.computer.host.usage().is("claude", here);
    office.usage().is("claude", there);
    running.add(&office, "Office PC");
    running.apply(Action::SeeUsage(true));
    (running, office)
}

fn plans(running: &Running) -> Vec<&Plan> {
    let cards = running.state().plan_usage.iter();
    let plans = cards.filter_map(|card| match card {
        UsageCard::Plan(plan) => Some(plan),
        _ => None,
    });
    plans.collect()
}

fn percentages(running: &Running) -> Vec<u8> {
    plans(running)
        .iter()
        .map(|plan| plan.limits[0].used)
        .collect()
}

fn told_hosts(plan: &Plan) -> Vec<&str> {
    plan.hosts.iter().map(|(_, name)| name.as_str()).collect()
}

#[test]
fn a_host_that_fails_does_not_hide_the_plan_read_from_another() {
    let (mut running, _) = on_two_hosts(used(MORNING, 41.), used(NOON, 42.));
    running
        .computer
        .host
        .usage()
        .fails("claude", "usage_read_failed");
    running.apply(Action::ReloadUsage);
    assert_eq!(percentages(&running).first(), Some(&42));
    assert_eq!(plans(&running)[0].old, None);
}

#[test]
fn the_usage_of_a_removed_host_goes_with_it() {
    let team = |used: FakePlan| used.in_workspace("Team");
    let (mut running, _) = on_two_hosts(team(used(NOON, 41.)), team(used(MORNING, 40.)));
    running.remove_first();
    assert_eq!(plans(&running).len(), 1);
    assert_eq!(told_hosts(plans(&running)[0]), ["Office PC"]);
    running.remove_first();
    assert!(running.state().plan_usage.is_empty());
}

#[test]
fn a_read_only_computer_sees_usage() {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    computer.host.usage().is("claude", used(NOON, 41.));
    let mut running = Running::with_the_host_of(computer);
    running.apply(Action::SeeUsage(true));
    assert_eq!(percentages(&running), [41]);
}

fn traffic_act(running: &mut Running, act: TrafficAct) {
    running.apply(Action::OnTraffic(act));
}

fn on_two_metered_hosts() -> (Running, FakeHost) {
    let mut running = Running::with_the_host_of(opened_at_noon());
    let office = running.computer.another_host();
    running.add(&office, "Office PC");
    running.computer.host.moves(1000, 100);
    office.moves(500, 50);
    running.apply(Action::SeeUsage(true));
    (running, office)
}

fn totals(running: &Running) -> Vec<(String, u64, u64)> {
    let hosts = running.state().traffic.hosts.iter();
    hosts
        .map(|host| (host.name.clone(), host.received, host.sent))
        .collect()
}

fn days(running: &Running) -> Vec<(u64, u64)> {
    let days = running.state().traffic.days.iter();
    days.map(|day| (day.received, day.sent)).collect()
}

#[test]
fn each_day_is_counted_by_itself_and_quiet_days_are_shown() {
    let (mut running, _) = on_two_metered_hosts();
    running
        .computer
        .sleeps(Duration::from_hours(48), Timers::Stop);
    running.computer.host.moves(7, 3);
    running.apply(Action::SeeUsage(true));
    running.apply(Action::ReloadUsage);
    let days = days(&running);
    assert_eq!(days.len(), 7);
    assert_eq!(days[4..], [(1500, 150), (0, 0), (7, 3)]);
    let traffic = &running.state().traffic;
    for pair in traffic.days.windows(2) {
        assert_eq!(pair[0].date.tomorrow().expect("明天"), pair[1].date);
    }
}

#[test]
fn a_month_is_30_days_and_older_days_count_only_in_the_total() {
    let (mut running, _) = on_two_metered_hosts();
    traffic_act(&mut running, TrafficAct::ShowPeriod(TrafficPeriod::Month));
    assert_eq!(days(&running).len(), 30);
    running
        .computer
        .sleeps(Duration::from_hours(24 * 29), Timers::Stop);
    running.computer.host.moves(7, 3);
    running.apply(Action::SeeUsage(true));
    running.apply(Action::ReloadUsage);
    assert_eq!(days(&running).first(), Some(&(1500, 150)), "第 30 天還在");
    running
        .computer
        .sleeps(Duration::from_hours(24), Timers::Stop);
    running.computer.host.moves(1, 1);
    running.apply(Action::ReloadUsage);
    assert_eq!(days(&running).first(), Some(&(0, 0)));
    assert_eq!(totals(&running)[0].1, 1008);
}

#[test]
fn a_chosen_day_tells_its_numbers_and_today_is_chosen_at_first() {
    let (mut running, _) = on_two_metered_hosts();
    running
        .computer
        .sleeps(Duration::from_hours(24), Timers::Stop);
    running.computer.host.moves(7, 3);
    running.apply(Action::SeeUsage(true));
    running.apply(Action::ReloadUsage);
    let traffic = &running.state().traffic;
    assert_eq!(traffic.chosen_day().map(|day| day.received), Some(7));
    let yesterday = traffic.days[5].date;
    traffic_act(&mut running, TrafficAct::ChooseDay(yesterday));
    let chosen = |running: &Running| running.state().traffic.chosen_day().cloned().expect("選的");
    assert_eq!(
        (chosen(&running).received, chosen(&running).sent),
        (1500, 150)
    );
    traffic_act(&mut running, TrafficAct::ShowPeriod(TrafficPeriod::Month));
    assert_eq!(chosen(&running).date, yesterday);
    let long_ago = running.state().traffic.days[0].date;
    traffic_act(&mut running, TrafficAct::ChooseDay(long_ago));
    traffic_act(&mut running, TrafficAct::ShowPeriod(TrafficPeriod::Week));
    assert!(running.state().traffic.days.contains(&chosen(&running)));
}

#[test]
fn settings_written_before_any_of_this_open_with_the_usual_look() {
    let computer = Computer::new();
    let file = computer.settings_file();
    std::fs::create_dir_all(file.parent().expect("資料夾")).expect("資料夾");
    let old = std::fs::read_to_string("tests/fixtures/settings-0.1.0.json").expect("舊設定");
    std::fs::write(&file, old).expect("舊設定");
    let running = Running::on(computer);
    let state = running.state();
    assert_eq!(state.settings_trouble, None);
    assert_eq!(state.terminal_text.points(), 13);
    assert_eq!(state.terminal_colors, TerminalColors::Default);
    assert!(!state.status_bar_hidden);
    assert!(state.traffic.is_empty());
    assert!(!state.shows_usage_left && !state.shows_account_email && !state.notifies_about_usage);
}

fn shell_act(running: &mut Running, act: ShellAct) {
    running.apply(Action::OnShell(running.host_id(), act));
}

fn see_last(running: &mut Running) -> ShellKey {
    let key = running
        .state()
        .shell_windows
        .last()
        .expect("Shell 視窗")
        .key
        .clone();
    let viewer = Viewer::Shell(key.clone());
    running.apply(Action::InView(viewer.clone(), ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(viewer, ViewAct::FitTerminal(SIZE)));
    key
}

fn open_shell(running: &mut Running) -> ShellKey {
    shell_act(running, ShellAct::Open);
    see_last(running)
}

fn shell_status(running: &Running, key: &ShellKey) -> Option<TerminalStatus> {
    let view = running.state().view(&Viewer::Shell(key.clone()));
    view.expect("Shell 視窗").terminal
}

#[test]
fn a_shell_whose_end_is_not_confirmed_is_not_said_to_be_over() {
    let mut running = Running::with_a_direct_host();
    running.apply(Action::ShowHostPage(running.host_id()));
    let key = open_shell(&mut running);
    running.computer.host.holds("shell.close");
    shell_act(&mut running, ShellAct::EndIn(key));
    shell_act(&mut running, ShellAct::Answer(true));
    goes_offline(&mut running);
    running.wait(60);
    let windows = &running.state().shell_windows;
    assert!(windows.iter().all(|window| !window.is_over()));
    assert!(running.state().host_shells.not_ended.is_some());
}

fn barrier(running: &mut Running) -> Option<ShellBarrier> {
    running.apply(Action::ShowHostPage(running.host_id()));
    running.state().host_shells.barrier
}

#[test]
fn a_shell_is_not_available_when_read_only_old_or_offline() {
    let computer = || {
        let computer = Computer::new();
        computer.host.identifies_as("studio");
        computer.host.answers_at(HOME, Certificate::SelfSigned);
        computer
    };
    let on = |computer: Computer| {
        let mut running = Running::on(computer);
        running.pair();
        running.computer.host.approve();
        running.wait(3);
        running.apply(Action::FinishAddingHost {
            name: "Studio Mac".into(),
        });
        running
    };
    let read_only = computer();
    read_only.host.terminal().is_read_only();
    assert_eq!(barrier(&mut on(read_only)), Some(ShellBarrier::ReadOnly));
    let old = computer();
    old.host.shells().is_too_old();
    let mut old = on(old);
    assert_eq!(barrier(&mut old), Some(ShellBarrier::HostTooOld));
    shell_act(&mut old, ShellAct::Open);
    assert_eq!(asked(&old, "shell.open"), 0);
    let mut offline = on(computer());
    assert_eq!(barrier(&mut offline), None);
    goes_offline(&mut offline);
    assert_eq!(barrier(&mut offline), Some(ShellBarrier::Offline));
}

#[test]
fn a_fourth_shell_waits_until_one_ends() {
    let mut running = Running::with_a_direct_host();
    running.apply(Action::ShowHostPage(running.host_id()));
    for _ in 0..3 {
        open_shell(&mut running);
    }
    assert_eq!(barrier(&mut running), Some(ShellBarrier::TooMany));
    shell_act(&mut running, ShellAct::Open);
    assert_eq!(running.computer.host.shells().running().len(), 3);
    let first = running.state().shell_windows[0].key.clone();
    shell_act(&mut running, ShellAct::EndIn(first));
    shell_act(&mut running, ShellAct::Answer(true));
    assert_eq!(barrier(&mut running), None);
    open_shell(&mut running);
    assert_eq!(running.computer.host.shells().running().len(), 3);
}

#[test]
fn a_lost_connection_is_taken_up_again_without_sending_anything_twice() {
    let mut running = Running::with_a_direct_host();
    let key = open_shell(&mut running);
    let viewer = Viewer::Shell(key.clone());
    let write = |running: &mut Running, text| {
        running
            .desktop
            .terminal_mut(&viewer)
            .expect("終端機")
            .type_text(text);
        running.settle();
    };
    write(&mut running, "ls");
    goes_offline(&mut running);
    assert_eq!(
        shell_status(&running, &key),
        Some(TerminalStatus::Reconnecting)
    );
    write(&mut running, "rm");
    comes_back(&mut running);
    assert_eq!(shell_status(&running, &key), Some(TerminalStatus::Open));
    assert_eq!(running.computer.host.shells().typed(), "ls");
}

#[test]
fn removing_a_host_closes_only_its_shells() {
    let mut running = Running::with_a_direct_host();
    let office = running.computer.another_host();
    office.identifies_as("office");
    office.answers_at("https://192.0.2.30:47821", Certificate::SelfSigned);
    running.pair_with(&office.link());
    office.approve();
    running.wait(3);
    running.apply(Action::FinishAddingHost {
        name: "Office PC".into(),
    });
    let office_id = running.state().hosts[1].id.clone();
    open_shell(&mut running);
    running.apply(Action::OnShell(office_id.clone(), ShellAct::Open));
    see_last(&mut running);
    let numbers: Vec<_> = running
        .state()
        .shell_windows
        .iter()
        .map(|it| it.number)
        .collect();
    assert_eq!(numbers, [1, 1], "各主機分開編號");
    running.remove_first();
    let left: Vec<_> = running
        .state()
        .shell_windows
        .iter()
        .map(|it| it.key.host().clone())
        .collect();
    assert_eq!(left, [office_id]);
}

fn in_terminal_of(agent: &str) -> Running {
    let mut running = Running::with_a_host();
    let mut chat = FakeChat::new("t1", "Refunds");
    chat.agent = agent.into();
    running.computer.host.shows([chat]);
    running.settle();
    let terminal = running.computer.host.terminal();
    terminal.remembers((SIZE.columns, SIZE.rows), SCREEN);
    terminal.has_status_bar(1, SIZE.rows);
    let refunds = running.key("Refunds");
    running.apply(Action::OpenChat(refunds));
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    running.apply(Action::InView(Viewer::Main, ViewAct::SeeTerminal(true)));
    running.apply(Action::InView(Viewer::Main, ViewAct::FitTerminal(SIZE)));
    running
}

#[test]
fn terminal_text_and_conversation_text_are_changed_apart() {
    let mut running = Running::with_a_host();
    running.apply(Action::StepTerminalText(Step::Next));
    assert_eq!(running.state().terminal_text.points(), 14);
    assert!(running.state().text_size.is_default());
    running.apply(Action::ResizeText(TextChange::Larger));
    assert_eq!(running.state().terminal_text.points(), 14);
    running.apply(Action::ResetTerminalText);
    assert_eq!(running.state().terminal_text.points(), 13);
    assert!(!running.state().text_size.is_default());
}

#[test]
fn settings_that_make_no_sense_fall_back_and_leave_the_rest() {
    let mut running = Running::with_a_host();
    running.apply(Action::StepTerminalText(Step::Next));
    running.apply(Action::ChooseTerminalColors(TerminalColors::Dracula));
    let mut saved: serde_json::Value = serde_json::from_str(&running.settings()).expect("設定檔");
    assert_eq!(saved["terminal_text"], 14);
    saved["terminal_text"] = 200.into();
    saved["terminal_colors"] = "Nonsense".into();
    let file = running.computer.settings_file();
    let computer = running.crashes();
    std::fs::write(file, saved.to_string()).expect("設定檔");
    let running = Running::on(computer);
    assert!((9..=24).contains(&running.state().terminal_text.points()));
    assert_eq!(running.state().terminal_colors, TerminalColors::Default);
    assert_eq!(running.names(), ["Studio Mac"]);
}

#[test]
fn colours_a_program_picks_itself_stay_the_same_in_every_scheme() {
    let mut running = in_terminal_of("claude");
    running
        .computer
        .host
        .terminal()
        .shows("\x1b[H\x1b[2J\x1b[38;2;1;2;3mown\x1b[0m \x1b[31mred");
    running.settle();
    let terminal = running.desktop.terminal(&Viewer::Main).expect("終端機");
    let screen = terminal.screen().expect("畫面");
    let colour = |colors, text: &str| {
        let runs = screen.runs_in(colors);
        let run = runs.iter().find(|run| run.text.contains(text));
        run.expect("這段文字").foreground
    };
    for colors in TerminalColors::ALL {
        assert_eq!(colour(colors, "own"), 0x01_0203);
        assert_eq!(colour(colors, "red"), colors.ansi(1));
    }
}

const AT_80: &str = "Claude Usage Is at 80%";

fn told_about_usage() -> Running {
    let mut running = Running::with_a_host();
    running.apply(Action::TurnNotifications(true));
    running.apply(Action::TurnUsageNotifications(true));
    running
}

fn reads(running: &mut Running, plan: FakePlan) {
    running.computer.host.usage().is("claude", plan);
    running.apply(Action::SeeUsage(true));
    running.apply(Action::ReloadUsage);
}

fn titles(running: &Running) -> Vec<&str> {
    let told = running.state().notifications().iter();
    told.map(|told| told.title.as_str()).collect()
}

#[test]
fn usage_read_beside_a_chat_is_told_too() {
    let mut running = told_about_usage();
    running
        .computer
        .host
        .shows([FakeChat::new("t1", "Refunds")]);
    running.computer.host.usage().is("claude", used(NOON, 85.));
    running.settle();
    let refunds = running.key("Refunds");
    running.apply(Action::OpenChat(refunds));
    if !running.state().panel_is_open() {
        running.apply(Action::ToggleChatPanel);
    }
    running.settle();
    assert_eq!(titles(&running), [AT_80]);
}

#[test]
fn old_numbers_and_periods_without_an_end_or_already_over_are_not_told() {
    for plan in [
        used(NOON, 85.).from_last_time(),
        FakePlan::of(ME, LONG_AGO).used("five_hour", 85., LONG_AGO),
        FakePlan::of(ME, NOON).used_by("gemini", "five_hour", 85.),
    ] {
        let mut running = told_about_usage();
        reads(&mut running, plan);
        assert!(titles(&running).is_empty());
    }
}

#[test]
fn telling_about_usage_is_off_at_first_and_follows_both_switches() {
    let mut running = Running::with_a_host();
    assert!(!running.state().notifies_about_usage);
    running.apply(Action::TurnNotifications(true));
    reads(&mut running, used(NOON, 85.));
    assert!(titles(&running).is_empty());
    running.apply(Action::TurnNotifications(false));
    running.apply(Action::TurnUsageNotifications(true));
    reads(&mut running, used(NOON, 86.));
    assert!(titles(&running).is_empty());
}

#[test]
fn turning_it_off_takes_the_notice_back_and_on_again_does_not_repeat_it() {
    let mut running = told_about_usage();
    reads(&mut running, used(NOON, 85.));
    running.apply(Action::TurnUsageNotifications(false));
    assert!(titles(&running).is_empty());
    running.apply(Action::TurnUsageNotifications(true));
    reads(&mut running, used(NOON, 86.));
    assert!(titles(&running).is_empty());
}

#[test]
fn a_usage_notice_is_in_the_chosen_language() {
    let mut running = told_about_usage();
    running.apply(Action::ChooseLanguage(LanguageChoice::Fixed(
        Language::TraditionalChinese,
    )));
    reads(&mut running, used(NOON, 85.));
    let told = &running.state().notifications()[0];
    assert_eq!(told.title, "Claude 用量已用 80%");
    assert!(told.body.starts_with("5 小時用量，") && told.body.ends_with("重設。"));
}
