use crate::support;

use purrdr_desktop_core::{Action, AlsoStopped, Language, RunningElsewhere, StopTold, Stopping};
use purrdr_desktop_testing::{FakeOtherChat, FakeSource};
use support::Running;
use support::writing::{open, opened};

const SOURCES: [(&str, &str); 2] = [("nestor", "Nestor"), ("quill", "Quill")];

fn ledger(source: &str) -> FakeOtherChat {
    let chat = FakeOtherChat::new(source, "a1", "Ledger totals");
    chat.status("working").can(&["read", "stop"])
}

fn showing((id, name): (&str, &str), chat: FakeOtherChat) -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.has_sources([FakeSource::new(id, name)]);
    host.shows_elsewhere([chat]);
    running.settle();
    open(&mut running, "Ledger totals");
    running
}

fn may_end_more(running: &Running) -> bool {
    let chat = running.state().selected_chat().expect("聊天");
    chat.stopping_may_end_more()
}

fn stop(running: &mut Running) -> Stopping {
    running.apply(Action::Stop(opened(running)));
    running.state().composer().stopping
}

fn also(also: AlsoStopped) -> Stopping {
    Stopping::Told(StopTold::StoppedElsewhere(also))
}

fn work(agents: u64, commands: u64, others: u64) -> RunningElsewhere {
    RunningElsewhere {
        agents,
        commands,
        others,
    }
}

#[test]
fn only_a_host_that_says_nothing_runs_lets_a_chat_stop_without_asking() {
    for source in SOURCES {
        let quiet = showing(source, ledger(source.0).in_background(0, 0, 0));
        assert!(!may_end_more(&quiet));
        let busy = showing(source, ledger(source.0).in_background(0, 0, 1));
        assert!(may_end_more(&busy));
        let unknown = showing(source, ledger(source.0));
        assert!(may_end_more(&unknown));
        let unreadable = showing(source, ledger(source.0).in_background(-1, 0, 0));
        assert!(may_end_more(&unreadable));
    }
}

#[test]
fn what_stopped_along_with_the_chat_is_told_only_as_far_as_the_host_knows() {
    let these = |stopped, more_may_run| AlsoStopped::These {
        stopped,
        more_may_run,
    };
    let cases = [
        (Some((0, 0, 0)), Some((0, 0, 0)), AlsoStopped::NothingElse),
        (Some((0, 0, 0)), None, AlsoStopped::NothingElse),
        (
            Some((2, 1, 0)),
            Some((2, 1, 0)),
            these(work(2, 1, 0), false),
        ),
        (Some((2, 1, 0)), Some((2, 0, 0)), these(work(2, 0, 0), true)),
        (Some((1, 1, 0)), Some((2, 0, 0)), these(work(2, 0, 0), true)),
        (None, Some((1, 0, 0)), these(work(1, 0, 0), true)),
        (Some((2, 0, 0)), Some((0, 0, 0)), AlsoStopped::NoneSeen),
        (None, Some((0, 0, 0)), AlsoStopped::NoneSeen),
        (Some((2, 0, 0)), None, AlsoStopped::CannotTell),
        (None, None, AlsoStopped::CannotTell),
    ];
    for (before, stopped, expected) in cases {
        let chat = ledger("nestor");
        let chat = match before {
            Some((agents, commands, others)) => chat.in_background(agents, commands, others),
            None => chat,
        };
        let mut running = showing(SOURCES[0], chat);
        let host = running.computer.host.clone();
        host.agent().stops_elsewhere_with("stopped", stopped);
        assert_eq!(stop(&mut running), also(expected), "{before:?} {stopped:?}");
        assert_eq!(host.agent().stops(), 1);
    }
}

#[test]
fn what_ran_before_stopping_is_remembered_after_the_list_changes() {
    let mut running = showing(SOURCES[0], ledger("nestor").in_background(2, 0, 0));
    let host = running.computer.host.clone();
    host.agent()
        .stops_elsewhere_with("stopped", Some((1, 0, 0)));
    host.holds("agent.stop");
    stop(&mut running);
    assert!(running.state().composer().stopping_may_end_more);
    host.shows_elsewhere([ledger("nestor").in_background(0, 0, 0)]);
    running.settle();
    assert!(running.state().composer().stopping_may_end_more);
    host.answers_again("agent.stop");
    running.settle();
    let expected = also(AlsoStopped::These {
        stopped: work(1, 0, 0),
        more_may_run: true,
    });
    assert_eq!(running.state().composer().stopping, expected);
}

#[test]
fn a_stop_that_was_only_asked_for_says_nothing_about_background_work() {
    let mut running = showing(SOURCES[0], ledger("nestor").in_background(2, 0, 0));
    let host = running.computer.host.clone();
    host.agent()
        .stops_elsewhere_with("accepted", Some((2, 0, 0)));
    assert_eq!(stop(&mut running), Stopping::Told(StopTold::Requested));
    running.wait(10);
    let stopping = running.state().composer().stopping;
    assert_eq!(stopping, Stopping::Told(StopTold::NotStopped));
    assert_eq!(host.agent().stops(), 1);
}

#[test]
fn what_an_agent_is_doing_is_told_in_the_language_of_the_screen() {
    let cases = [
        (
            "Bash",
            Some("cargo test"),
            "Running cargo test",
            "正在執行 cargo test",
        ),
        ("Bash", None, "Running a command", "正在執行指令"),
        ("exec_command", Some("ls"), "Running ls", "正在執行 ls"),
        (
            "Read",
            Some("src/a.rs"),
            "Reading src/a.rs",
            "正在讀取 src/a.rs",
        ),
        (
            "Edit",
            Some("src/a.rs"),
            "Editing src/a.rs",
            "正在修改 src/a.rs",
        ),
        ("Grep", None, "Searching", "正在搜尋"),
        (
            "Teleport",
            Some("moon"),
            "Using Teleport",
            "正在使用 Teleport",
        ),
    ];
    for (tool, detail, english, chinese) in cases {
        let running = showing(SOURCES[0], ledger("nestor").using(tool, detail));
        let chat = running.state().selected_chat().expect("聊天");
        let doing = chat.doing_now.as_ref().expect("正在做什麼");
        assert_eq!(doing.told(Language::English), english);
        assert_eq!(doing.told(Language::TraditionalChinese), chinese);
    }
    let running = showing(SOURCES[0], ledger("nestor"));
    let chat = running.state().selected_chat().expect("聊天");
    assert_eq!(chat.doing_now, None);
}

#[test]
fn the_size_of_a_group_is_known_only_when_the_host_tells() {
    for source in SOURCES {
        let group = || ledger(source.0).group("Release crew");
        for (chat, expected) in [
            (group().members(3), Some(3)),
            (group(), None),
            (group().members(-1), None),
        ] {
            let running = showing(source, chat);
            let chat = running.state().selected_chat().expect("聊天");
            assert_eq!(chat.group_members, expected);
        }
    }
}
