use crate::support;

use purrdr_desktop_core::{Action, ChatSort, HostId, Language, LanguageChoice, Step, Typed};
use purrdr_desktop_testing::FakeChat;
use support::Running;

fn at(time: &str) -> String {
    format!("2026-12-24T{time}:00.000Z")
}

fn two_hosts() -> Running {
    let mut running = Running::with_a_host();
    running.computer.host.shows([
        FakeChat::new("t1", "tab 10")
            .status("done")
            .said("Done", &at("05:00")),
        FakeChat::new("t2", "Release")
            .status("working")
            .said("On it", &at("01:00")),
        FakeChat::new("t3", "Silent"),
        FakeChat::new("t4", "deploy")
            .status("blocked")
            .said("May I?", &at("02:00")),
    ]);
    let office = running.computer.another_host();
    office.shows([
        FakeChat::new("t1", "Tab 2").said("Ready", &at("06:00")),
        FakeChat::new("t2", "Audit")
            .status("blocked")
            .said("Which one?", &at("03:00")),
        FakeChat::new("t3", "Backup")
            .status("working")
            .said("Copying", &at("04:00")),
    ]);
    running.add(&office, "office PC");
    running
}

#[test]
fn chats_can_be_sorted_four_ways() {
    let mut running = two_hosts();
    assert_eq!(running.state().chat_sort, ChatSort::NeedsYouFirst);
    for (sort, names) in [
        (
            ChatSort::NeedsYouFirst,
            [
                "Audit", "deploy", "Release", "Backup", "Tab 2", "tab 10", "Silent",
            ],
        ),
        (
            ChatSort::RecentActivity,
            [
                "Release", "Backup", "Tab 2", "tab 10", "Audit", "deploy", "Silent",
            ],
        ),
        (
            ChatSort::Host,
            [
                "Tab 2", "Audit", "Backup", "tab 10", "Release", "Silent", "deploy",
            ],
        ),
        (
            ChatSort::Name,
            [
                "Audit", "Backup", "deploy", "Release", "Silent", "Tab 2", "tab 10",
            ],
        ),
    ] {
        running.apply(Action::SortChats(sort));
        assert_eq!(running.chat_names(), names, "{sort:?}");
    }
}

#[test]
fn names_are_ordered_the_way_the_language_does() {
    let mut running = Running::with_a_host();
    running.computer.host.shows([
        FakeChat::new("t1", "整理退款"),
        FakeChat::new("t2", "更新說明"),
        FakeChat::new("t3", "補上測試"),
        FakeChat::new("t4", "Zebra"),
        FakeChat::new("t5", "Éclair 10"),
        FakeChat::new("t6", "eclair 9"),
    ]);
    running.settle();
    running.apply(Action::SortChats(ChatSort::Name));
    let (chinese, latin) = (
        ["更新說明", "補上測試", "整理退款"],
        ["eclair 9", "Éclair 10", "Zebra"],
    );
    let in_language = |language| Action::ChooseLanguage(LanguageChoice::Fixed(language));
    running.apply(in_language(Language::TraditionalChinese));
    assert_eq!(running.chat_names(), [chinese, latin].concat());
    running.apply(in_language(Language::English));
    assert_eq!(running.chat_names()[..3], latin);
}

fn host(running: &Running, name: &str) -> HostId {
    let mut hosts = running.state().hosts.iter();
    let host = hosts.find(|host| host.name == name).expect("主機");
    host.id.clone()
}

fn show_only(running: &mut Running, name: &str) {
    let host = host(running, name);
    running.apply(Action::ShowHost(Some(host)));
}

#[test]
fn only_one_host_is_shown_but_a_chat_that_needs_you_stays() {
    let mut running = two_hosts();
    show_only(&mut running, "office PC");
    assert_eq!(running.chat_names(), ["Audit", "deploy", "Backup", "Tab 2"]);
    running.apply(Action::SortChats(ChatSort::Name));
    assert_eq!(running.chat_names(), ["Audit", "Backup", "deploy", "Tab 2"]);
    running.apply(Action::ShowHost(None));
    assert_eq!(running.chats().len(), 7);
}

#[test]
fn another_hosts_chat_is_listed_only_while_it_needs_you() {
    let mut running = two_hosts();
    show_only(&mut running, "office PC");
    for (status, is_listed) in [("done", false), ("blocked", true), ("working", false)] {
        let deploy = FakeChat::new("t4", "deploy").status(status);
        running.computer.host.shows([deploy]);
        running.settle();
        let listed = running.chat_names().contains(&"deploy");
        assert_eq!(listed, is_listed, "{status}");
    }
}

#[test]
fn pinned_chats_stay_as_they_are_however_the_list_is_arranged() {
    let mut running = two_hosts();
    for name in ["Silent", "Audit", "deploy"] {
        running.apply(Action::TogglePin(running.key(name)));
    }
    for shown in ["Studio Mac", "office PC"] {
        show_only(&mut running, shown);
        for sort in ChatSort::ALL {
            running.apply(Action::SortChats(sort));
            assert_eq!(running.pinned_names(), ["Silent", "Audit", "deploy"]);
        }
    }
    assert_eq!(running.chat_names(), ["Backup", "Tab 2"]);
}

#[test]
fn searching_stays_within_what_is_shown() {
    let mut running = two_hosts();
    running.apply(Action::TogglePin(running.key("Silent")));
    show_only(&mut running, "office PC");
    for (typed, found) in [
        ("tab", &["Tab 2"][..]),
        ("may i", &["deploy"]),
        ("silent", &["Silent"]),
        ("release", &[]),
    ] {
        running.apply(Action::SearchChats(Typed::new(typed)));
        assert_eq!(running.chat_names(), found, "{typed}");
    }
}

#[test]
fn the_list_is_arranged_the_same_way_after_reopening() {
    let mut running = two_hosts();
    show_only(&mut running, "office PC");
    running.apply(Action::SortChats(ChatSort::Name));
    let running = running.reopen();
    assert_eq!(running.state().chat_sort, ChatSort::Name);
    assert_eq!(running.chat_names(), ["Audit", "Backup", "deploy", "Tab 2"]);
}

#[test]
fn every_host_is_shown_again_once_the_shown_one_is_removed() {
    let mut running = two_hosts();
    show_only(&mut running, "office PC");
    let studio = host(&running, "Studio Mac");
    running.apply(Action::RemoveHost(studio));
    assert_eq!(running.chat_names(), ["Audit", "Backup", "Tab 2"]);
    let office = host(&running, "office PC");
    assert_eq!(running.state().shown_host.as_ref(), Some(&office));

    let mut running = two_hosts();
    let studio = host(&running, "Studio Mac");
    show_only(&mut running, "Studio Mac");
    running.remove_first();
    assert_eq!(running.state().shown_host, None);
    assert_eq!(running.chat_names(), ["Audit", "Backup", "Tab 2"]);
    let mut running = running.reopen();
    assert_eq!(running.state().shown_host, None);

    running.apply(Action::ShowHost(Some(studio)));
    assert_eq!(running.state().shown_host, None);
}

#[test]
fn the_keyboard_follows_the_order_that_is_shown() {
    let mut running = two_hosts();
    running.apply(Action::TogglePin(running.key("Silent")));
    show_only(&mut running, "office PC");
    running.apply(Action::SortChats(ChatSort::Name));
    for opened in ["Silent", "Audit", "Backup", "deploy", "Tab 2", "Silent"] {
        running.apply(Action::StepChat(Step::Next));
        assert_eq!(running.opened(), Some(opened));
    }
}

#[test]
fn chats_that_need_you_are_opened_in_turn_in_the_order_shown() {
    let mut running = two_hosts();
    let office = running.state().hosts[1].id.clone();
    running.apply(Action::TogglePin(running.key("deploy")));
    running.apply(Action::ShowHost(Some(running.state().hosts[0].id.clone())));
    for opened in ["deploy", "Audit", "deploy"] {
        running.apply(Action::OpenNextNeedingYou);
        assert_eq!(running.opened(), Some(opened));
    }
    running.apply(Action::ShowHost(Some(office)));
    running.apply(Action::OpenChat(running.key("Tab 2")));
    running.apply(Action::OpenNextNeedingYou);
    assert_eq!(running.opened(), Some("deploy"));
    running.apply(Action::SearchChats(Typed::new("silent")));
    running.apply(Action::OpenNextNeedingYou);
    assert_eq!(running.opened(), Some("Audit"));
}

#[test]
fn nothing_opens_when_no_chat_needs_you() {
    let mut running = Running::with_a_host();
    running
        .computer
        .host
        .shows([FakeChat::new("t1", "Release").status("working")]);
    running.settle();
    assert!(running.state().next_needing_you().is_none());
    running.apply(Action::OpenNextNeedingYou);
    assert_eq!(running.opened(), None);
}
