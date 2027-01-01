use crate::support;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use purrdr_desktop_core::{
    Action, Columns, Content, HostStatus, HostTrouble, Language, Step, Token, Typed, told_moment,
    told_time,
};
use purrdr_desktop_testing::{Computer, FakeChat, FakeHost, Reply};
use support::Running;

fn three_chats() -> Running {
    three_chats_on(|_| ())
}

fn three_chats_on(set_up: impl FnOnce(&FakeHost)) -> Running {
    let computer = Computer::new();
    set_up(&computer.host);
    let mut running = Running::with_the_host_of(computer);
    let at = |time: &str| format!("2026-12-24T{time}.000Z");
    running.computer.host.shows([
        FakeChat::new("t1", "Old one").said("Nothing left to do", &at("01:00:00")),
        FakeChat::new("t2", "New one")
            .workspace("website")
            .said("Tests pass", &at("03:00:00")),
        FakeChat::new("t3", "Waiting")
            .status("blocked")
            .said("May I?", &at("02:00:00")),
        FakeChat::new("t4", "Silent"),
    ]);
    running.settle();
    running
}

#[test]
fn chats_that_need_you_come_first_then_the_latest() {
    let running = three_chats();
    assert_eq!(
        running.chat_names(),
        ["Waiting", "New one", "Old one", "Silent"]
    );
}

#[test]
fn searching_looks_at_names_workspaces_hosts_and_last_messages() {
    let mut running = three_chats();
    let all = ["Waiting", "New one", "Old one", "Silent"];
    for (typed, found) in [
        ("old", &["Old one"][..]),
        ("WEBSITE", &["New one"]),
        ("may i", &["Waiting"]),
        ("one  tests", &["New one"]),
        ("studio", &all),
        ("  ", &all),
        ("nowhere", &[]),
    ] {
        running.apply(Action::SearchChats(Typed::new(typed)));
        assert_eq!(running.chat_names(), found, "{typed}");
    }
}

#[test]
fn a_pinned_chat_is_shown_once_above_the_others_and_is_remembered() {
    let mut running = three_chats();
    for name in ["Silent", "Old one"] {
        running.apply(Action::TogglePin(running.key(name)));
    }
    assert_eq!(running.pinned_names(), ["Silent", "Old one"]);
    assert_eq!(running.chat_names(), ["Waiting", "New one"]);

    running.apply(Action::SearchChats(Typed::new("one")));
    assert!(running.pinned_names().is_empty());
    assert_eq!(running.chat_names(), ["New one", "Old one"]);

    let mut running = running.reopen();
    assert_eq!(running.pinned_names(), ["Silent", "Old one"]);
    running.apply(Action::TogglePin(running.key("Silent")));
    assert_eq!(running.pinned_names(), ["Old one"]);
    assert_eq!(running.chat_names(), ["Waiting", "New one", "Silent"]);
}

#[test]
fn a_pin_outlives_a_restarted_agent_but_not_its_host() {
    let mut running = three_chats();
    running.apply(Action::TogglePin(running.key("Silent")));
    running.computer.host.shows([]);
    running.settle();
    assert!(running.pinned_names().is_empty());
    let mut again = FakeChat::new("t4", "Silent");
    again.pane = "another-pane".into();
    again.conversation = "another-conversation".into();
    running.computer.host.shows([again]);
    running.settle();
    assert_eq!(running.pinned_names(), ["Silent"]);

    assert!(running.settings().contains("t4"));
    running.remove_first();
    assert!(!running.settings().contains("t4"));
}

#[test]
fn the_chat_that_was_open_opens_again() {
    let mut running = three_chats();
    assert!(matches!(
        running.state().content(),
        Content::NothingSelected
    ));
    running.apply(Action::OpenChat(running.key("Old one")));
    assert_eq!(running.opened(), Some("Old one"));
    assert_eq!(running.reopen().opened(), Some("Old one"));
}

#[test]
fn the_keyboard_moves_through_what_is_shown() {
    use Step::{Next, Previous};
    let mut running = three_chats();
    running.apply(Action::TogglePin(running.key("Silent")));
    for (step, opened) in [
        (Next, "Silent"),
        (Next, "Waiting"),
        (Next, "New one"),
        (Next, "Old one"),
        (Next, "Old one"),
        (Previous, "New one"),
    ] {
        running.apply(Action::MoveSelection(step));
        assert_eq!(running.opened(), Some(opened));
    }
    running.apply(Action::SearchChats(Typed::new("silent")));
    running.apply(Action::MoveSelection(Next));
    assert_eq!(running.opened(), Some("Silent"));
}

#[test]
fn stepping_through_chats_goes_around() {
    let mut running = three_chats();
    for (step, opened) in [
        (Step::Previous, "Silent"),
        (Step::Next, "Waiting"),
        (Step::Next, "New one"),
        (Step::Previous, "Waiting"),
        (Step::Previous, "Silent"),
    ] {
        running.apply(Action::StepChat(step));
        assert_eq!(running.opened(), Some(opened));
    }
}

#[test]
fn opening_a_chat_brings_the_content_to_the_front() {
    let mut running = three_chats();
    running.apply(Action::ShowSidebar(Columns::One));
    assert!(running.state().panes(Columns::One).sidebar);
    running.apply(Action::MoveSelection(Step::Next));
    assert!(running.state().panes(Columns::One).sidebar);
    running.apply(Action::OpenSelectedChat);
    assert!(running.state().panes(Columns::One).content);
}

#[test]
fn adding_a_host_waits_behind_an_opened_chat() {
    let mut running = three_chats();
    let another = running.computer.another_host();
    running.pair_with(&another.link());
    assert!(matches!(running.state().content(), Content::Guide(_)));
    running.apply(Action::OpenChat(running.key("Old one")));
    assert_eq!(running.opened(), Some("Old one"));
    assert!(another.is_waiting());
    running.apply(Action::AddHost);
    assert!(running.shown_code().is_some());
    assert!(matches!(running.state().content(), Content::Guide(_)));
}

#[test]
fn what_was_said_is_never_written_or_printed() {
    let mut running = three_chats();
    running.apply(Action::OpenChat(running.key("Waiting")));
    running.apply(Action::TogglePin(running.key("New one")));
    let search = Action::SearchChats(Typed::new("secret-search"));
    let mut printed = format!("{search:?}");
    running.apply(search);
    running.computer.host.shows([
        FakeChat::new("t1", "Waiting").workspace("secret-place"),
        FakeChat::new("t2", "New one").workspace("secret-place"),
    ]);
    running.settle();
    printed += &format!("{:?}", running.state());
    printed += &running.settings();
    for said in [
        "Nothing left to do",
        "Tests pass",
        "May I?",
        "New one",
        "secret-search",
        "secret-place",
    ] {
        assert!(!printed.contains(said), "{said}");
    }
}

#[test]
fn a_time_is_shown_the_way_people_say_it() {
    let zone = TimeZone::get("Asia/Taipei").expect("時區");
    let now = "2026-12-24T01:30:00Z".parse::<Timestamp>().expect("時間");
    let now = now.to_zoned_datetime(zone);
    for (at, english, chinese) in [
        ("2026-12-24T01:12:00Z", "09:12", "09:12"),
        ("2026-12-23T16:05:00Z", "00:05", "00:05"),
        ("2026-12-23T15:59:00Z", "Yesterday", "昨天"),
        ("2026-12-20T04:00:00Z", "Sunday", "星期日"),
        ("2026-12-17T04:00:00Z", "12/17", "12/17"),
        ("2025-12-24T04:00:00Z", "2025/12/24", "2025/12/24"),
        ("2026-12-24T02:00:00Z", "10:00", "10:00"),
    ] {
        let at = at.parse().expect("時間");
        assert_eq!(told_time(at, &now, Language::English), english);
        assert_eq!(told_time(at, &now, Language::TraditionalChinese), chinese);
    }
}

#[test]
fn a_host_clock_that_runs_ahead_does_not_repeat_the_time() {
    let zone = TimeZone::get("Asia/Taipei").expect("時區");
    let now = "2026-12-24T15:58:00Z".parse::<Timestamp>().expect("時間");
    let now = now.to_zoned_datetime(zone);
    let at = "2026-12-24T16:03:00Z".parse().expect("時間");
    assert_eq!(told_moment(at, &now, Language::English), "Today 00:03");
    assert_eq!(
        told_moment(at, &now, Language::TraditionalChinese),
        "今天 00:03"
    );
}

#[test]
fn the_chat_that_was_open_is_waited_for_until_its_host_answers() {
    let mut running = three_chats();
    running.apply(Action::OpenChat(running.key("Old one")));
    let host = running.computer.host.clone();
    running.computer.host.replies(Reply::Offline);
    let mut running = running.reopen();
    running.finish_retries();
    let Content::Waiting(waiting) = running.state().content() else {
        panic!("應該等主機");
    };
    assert_eq!(waiting.name, "Studio Mac");
    assert_eq!(waiting.status, HostStatus::Troubled(HostTrouble::Offline));

    host.replies(Reply::AskForApproval);
    let id = running.state().hosts[0].id.clone();
    running.apply(Action::TryHostAgain(id));
    running.finish_retries();
    assert_eq!(running.opened(), Some("Old one"));
}

#[test]
fn an_open_chat_the_host_no_longer_has_counts_as_none() {
    let mut running = three_chats();
    running.apply(Action::OpenChat(running.key("Old one")));
    running
        .computer
        .host
        .shows([FakeChat::new("t3", "Waiting")]);
    let running = running.reopen();
    assert!(matches!(
        running.state().content(),
        Content::NothingSelected
    ));
}

#[test]
fn return_opens_the_first_result_when_the_open_chat_is_not_one_of_them() {
    let mut running = three_chats();
    running.apply(Action::OpenChat(running.key("Silent")));
    running.apply(Action::SearchChats(Typed::new("one")));
    running.apply(Action::OpenSelectedChat);
    assert_eq!(running.opened(), Some("New one"));
}

#[test]
fn a_narrow_window_starts_with_the_list_until_a_chat_is_open() {
    let mut running = three_chats();
    assert!(running.state().panes(Columns::One).sidebar);
    running.apply(Action::OpenChat(running.key("Silent")));
    let running = running.reopen();
    assert!(running.state().panes(Columns::One).content);
    assert!(Running::new().state().panes(Columns::One).content);
}

#[test]
fn searching_brings_the_sidebar_back() {
    let mut running = three_chats();
    running.apply(Action::ToggleSidebar(Columns::Two));
    running.apply(Action::ShowSidebar(Columns::Two));
    assert!(running.state().panes(Columns::Two).sidebar);
    running.apply(Action::OpenChat(running.key("Silent")));
    running.apply(Action::ShowSidebar(Columns::One));
    assert!(running.state().panes(Columns::One).sidebar);
}

#[test]
fn what_was_searched_for_is_pointed_out_in_the_name() {
    let mut running = three_chats();
    let found = |running: &Running, name: &str| running.state().found_in(name);
    assert!(found(&running, "Old one").is_empty());
    running.apply(Action::SearchChats(Typed::new("ONE old")));
    assert_eq!(found(&running, "Old one"), [0..3, 4..7]);
    running.apply(Action::SearchChats(Typed::new("退款 款重")));
    assert_eq!(
        found(&running, "修正退款重試"),
        vec![std::ops::Range { start: 6, end: 15 }]
    );
    assert!(found(&running, "Silent").is_empty());
}

#[test]
fn a_chat_keeps_its_avatar() {
    let running = three_chats();
    let before: Vec<_> = running.chats().iter().map(|chat| chat.avatar()).collect();
    assert_eq!(running.chats()[0].initial(), "W");
    let running = running.reopen();
    let after: Vec<_> = running.chats().iter().map(|chat| chat.avatar()).collect();
    assert_eq!(before, after);
    assert!(!before.contains(&Token::SelectedFill));
}

fn pins_and_mutes_two() -> Running {
    let mut running = three_chats();
    for name in ["Silent", "Old one"] {
        let key = running.key(name);
        running.apply(Action::TogglePin(key.clone()));
        running.apply(Action::ToggleMute(key));
    }
    running
}

fn times_kept(running: &Running, tab: &str) -> usize {
    let kept: serde_json::Value = serde_json::from_str(&running.settings()).expect("設定");
    let lists = ["pinned_chats", "muted_chats"];
    let chats = lists
        .iter()
        .flat_map(|list| kept[list].as_array().expect("聊天"));
    chats.filter(|chat| chat["tab"] == tab).count()
}

#[test]
fn a_closed_tab_leaves_no_pin_or_mute_behind() {
    let mut running = pins_and_mutes_two();
    assert_eq!(times_kept(&running, "t4"), 2);
    let host = running.computer.host.clone();
    host.shows([
        FakeChat::new("t1", "Old one"),
        FakeChat::new("t2", "New one").workspace("website"),
    ]);
    running.settle();
    assert_eq!(times_kept(&running, "t4"), 0);
    assert_eq!(times_kept(&running, "t1"), 2);
}

#[test]
fn a_host_that_is_offline_or_cannot_list_its_tabs_loses_no_pin() {
    let mut running = pins_and_mutes_two();
    let host = running.computer.host.clone();
    host.goes_offline();
    running.finish_retries();
    assert_eq!(times_kept(&running, "t4"), 2);
    let mut running = running.reopen();
    assert_eq!(times_kept(&running, "t4"), 2);
    host.shows([FakeChat::new("t1", "Old one")]);
    host.refuses("agents.list", "internal_error");
    host.comes_back();
    running.finish_retries();
    assert_eq!(times_kept(&running, "t4"), 2);
}

#[test]
fn a_host_too_old_to_list_its_tabs_loses_no_pin() {
    let mut running = three_chats_on(|host| host.is_version("0.14.0"));
    running.apply(Action::TogglePin(running.key("Silent")));
    let host = running.computer.host.clone();
    host.shows([FakeChat::new("t1", "Old one")]);
    running.settle();
    assert_eq!(times_kept(&running, "t4"), 1);
}
