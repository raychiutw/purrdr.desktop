use crate::support;

use std::time::Duration;

use jiff::Timestamp;
use purrdr_desktop_core::{
    Action, Caret, ChatStatus, Columns, CommandSource, Composer, Language, LanguageChoice,
    RowContent, SlashAct, SlashList, ToAttach, Typed,
};
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage, command};
use serde_json::{Value, json};
use support::writing::{id, open, opened, outgoing, send, two_chats, write};
use support::{Running, opened_at_noon};

const LIST: &str = "slash.list";
const REFUNDS: &str = "Refund retries";

fn commands() -> Vec<Value> {
    let mut report = command("refund-report", "project", "Summarize a month's refunds");
    report["argument_hint"] = "<month>".into();
    let mut kit = command("kit:review", "plugin", "Look at the diff");
    kit["plugin"] = "kit".into();
    vec![
        kit,
        command("notes", "user", "Write a refund note"),
        report,
        command("review-style", "project", "Check writing style"),
    ]
}

fn talking_when(prepare: impl FnOnce(&Running)) -> Running {
    talking_on(Computer::new(), prepare)
}

fn talking_on(computer: Computer, prepare: impl FnOnce(&Running)) -> Running {
    let running = Running::with_the_host_of(computer);
    let host = running.computer.host.clone();
    host.has_commands(commands());
    host.shows(two_chats());
    prepare(&running);
    let mut running = running.reopen();
    open(&mut running, REFUNDS);
    running.settle();
    running
}

fn chat_with(agent: &str) -> FakeChat {
    let mut chat = FakeChat::new("t1", REFUNDS);
    chat.agent = agent.into();
    chat
}

fn talking() -> Running {
    talking_when(|_| {})
}

fn says_hello(running: &Running) {
    let hello = FakeMessage::agent("m0", "Hello");
    running.computer.host.writes("t1", [hello]);
}

fn talking_with_messages() -> Running {
    talking_when(says_hello)
}

fn talking_to_codex() -> Running {
    talking_when(|running| {
        let host = &running.computer.host;
        let mut skill = command("release-check", "project", "Pre-release check");
        skill["prefix"] = "$".into();
        host.has_commands([skill, command("release", "user", "Ship it")]);
        host.shows([chat_with("codex")]);
    })
}

fn write_at(running: &mut Running, text: &str, caret: Caret) {
    let chat = opened(running);
    running.apply(Action::WriteAt(chat, Typed::new(text), caret));
}

fn write_before(running: &mut Running, before: &str, after: &str) {
    write_at(
        running,
        &format!("{before}{after}"),
        Caret::At(before.len()),
    );
}

fn act(running: &mut Running, act: SlashAct) {
    let chat = opened(running);
    running.apply(Action::OnSlashMenu(chat, act));
}

fn composer(running: &Running) -> &Composer {
    running.state().composer()
}

fn list(running: &Running) -> Option<&SlashList> {
    Some(&composer(running).slash_menu.as_ref()?.list)
}

fn names(running: &Running) -> Vec<&str> {
    match list(running) {
        Some(SlashList::Commands { commands, .. }) => {
            commands.iter().map(|command| &*command.name).collect()
        }
        _ => Vec::new(),
    }
}

fn highlighted(running: &Running) -> Option<&str> {
    let menu = composer(running).slash_menu.as_ref()?;
    Some(&menu.highlighted()?.name)
}

fn is_whole(running: &Running) -> bool {
    matches!(
        list(running),
        Some(SlashList::Commands {
            may_be_incomplete: false,
            ..
        })
    )
}

fn named(running: &Running) -> Vec<&str> {
    let composer = composer(running);
    let named = composer.commands.iter();
    named.map(|range| &composer.draft[range.clone()]).collect()
}

fn times_listed(running: &Running) -> usize {
    running.computer.host.asked_to(LIST).len()
}

#[test]
fn a_slash_at_the_start_lists_everything_by_where_it_comes_from() {
    let mut running = talking();
    write(&mut running, "/");
    let Some(SlashList::Commands { commands, .. }) = list(&running) else {
        panic!("沒有清單");
    };
    let from: Vec<_> = commands.iter().map(|command| &command.source).collect();
    assert!(from.is_sorted());
    assert_eq!(from[0], &CommandSource::BuiltIn);
    let listed = names(&running);
    let last = &listed[listed.len() - 4..];
    assert_eq!(
        last,
        ["refund-report", "review-style", "notes", "kit:review"]
    );
    let plugin = &commands[commands.len() - 1].source;
    assert_eq!(*plugin, CommandSource::Plugin(Some("kit".into())));
    assert_eq!(highlighted(&running), Some(listed[0]));
}

#[test]
fn what_is_typed_puts_names_that_start_with_it_first() {
    let mut running = talking();
    write(&mut running, "/RE");
    let listed = names(&running);
    let start = [
        "release-notes",
        "resume",
        "review",
        "rewind",
        "refund-report",
        "review-style",
    ];
    assert_eq!(listed[..6], start);
    let place = |name| listed.iter().position(|it| *it == name).expect(name);
    assert!(place("kit:review") < place("notes"));
    write(&mut running, "/refund");
    assert_eq!(names(&running), ["refund-report", "notes"]);
}

#[test]
fn in_the_middle_only_what_works_there_is_listed() {
    let mut running = talking();
    write(&mut running, "Run the tests, then /re");
    assert_eq!(
        names(&running),
        ["refund-report", "review-style", "kit:review", "notes"]
    );
    let menu = composer(&running).slash_menu.as_ref().expect("選單");
    assert!(menu.is_inline);
    write(&mut running, "Run the tests\n/ref");
    assert_eq!(names(&running), ["refund-report", "notes"]);
    write(&mut running, "Run /compact");
    assert!(list(&running).is_none());
}

#[test]
fn nothing_opens_inside_a_word_a_path_or_a_selection() {
    let mut running = talking();
    for text in ["a/re", "~/out/re", "/re view", "https://re", "/re."] {
        write(&mut running, text);
        assert!(list(&running).is_none(), "{text}");
    }
    write_at(&mut running, "/re", Caret::Hidden);
    assert!(list(&running).is_none());
}

#[test]
fn an_input_method_opens_nothing_and_starts_no_host_command() {
    let mut running = talking();
    for text in ["/", "$", "!"] {
        write(&mut running, "");
        write_at(&mut running, text, Caret::Composing);
        assert!(list(&running).is_none(), "{text}");
        assert!(!composer(&running).runs_on_host, "{text}");
    }
    write(&mut running, "!ls ");
    write_at(&mut running, "!ls ㄋ", Caret::Composing);
    assert!(composer(&running).runs_on_host);
}

#[test]
fn choosing_changes_only_what_is_being_typed() {
    let mut running = talking();
    write_before(&mut running, "Tests, then /ref", " to make a table");
    act(&mut running, SlashAct::Choose);
    assert_eq!(
        &*composer(&running).draft,
        "Tests, then /refund-report to make a table"
    );
    assert_eq!(
        composer(&running).caret,
        Some("Tests, then /refund-report ".len())
    );
    assert_eq!(composer(&running).argument_hint, None);
    assert!(list(&running).is_none());
    assert!(outgoing(&running).is_empty());
}

#[test]
fn what_a_command_takes_is_shown_until_something_is_typed() {
    let mut running = talking();
    write(&mut running, "/ref");
    act(&mut running, SlashAct::Choose);
    let draft = "/refund-report ";
    assert_eq!(&*composer(&running).draft, draft);
    let hint = |running: &Running| composer(running).argument_hint.clone();
    assert_eq!(hint(&running).as_deref(), Some("<month>"));
    write_at(&mut running, draft, Caret::At(draft.len()));
    assert_eq!(hint(&running).as_deref(), Some("<month>"));
    write(&mut running, "/refund-report M");
    assert_eq!(hint(&running), None);
}

#[test]
fn keys_move_the_highlight_and_stop_at_the_ends() {
    let mut running = talking();
    write(&mut running, "Then /re");
    act(&mut running, SlashAct::Up);
    assert_eq!(highlighted(&running), Some("refund-report"));
    act(&mut running, SlashAct::Down);
    assert_eq!(highlighted(&running), Some("review-style"));
    for _ in 0..9 {
        act(&mut running, SlashAct::Down);
    }
    assert_eq!(highlighted(&running), Some("notes"));
    write(&mut running, "Then /ref");
    assert_eq!(highlighted(&running), Some("refund-report"));
    act(&mut running, SlashAct::ChooseAt(1));
    assert_eq!(&*composer(&running).draft, "Then /notes ");
}

#[test]
fn closing_lasts_until_another_command_is_started() {
    let mut running = talking();
    write(&mut running, "/re");
    act(&mut running, SlashAct::Close);
    assert!(list(&running).is_none());
    write(&mut running, "/ref");
    assert!(list(&running).is_none());
    write(&mut running, "/ref /");
    assert!(!names(&running).is_empty());
    write(&mut running, "/ref");
    assert!(!names(&running).is_empty());
}

#[test]
fn nothing_found_is_said_only_at_the_start() {
    let mut running = talking();
    write(&mut running, "/refnd");
    assert!(matches!(list(&running), Some(SlashList::NoMatches)));
    write(&mut running, "Then /refnd");
    assert!(list(&running).is_none());
}

#[test]
fn the_host_says_which_sign_starts_a_skill() {
    let mut running = talking_to_codex();
    write(&mut running, "When done, use $re");
    assert_eq!(names(&running), ["release-check"]);
    act(&mut running, SlashAct::Choose);
    assert_eq!(&*composer(&running).draft, "When done, use $release-check ");
    write(&mut running, "/release");
    assert_eq!(names(&running), ["release"]);
    let mut running = talking();
    write(&mut running, "Costs $re");
    assert!(list(&running).is_none());
}

#[test]
fn an_agent_without_a_list_has_no_menu() {
    let mut running = talking_when(|running| {
        let host = &running.computer.host;
        host.shows([chat_with("pi")]);
    });
    write(&mut running, "/");
    assert!(list(&running).is_none());
    write(&mut running, "!ls");
    assert!(!composer(&running).runs_on_host);
}

#[test]
fn the_list_is_read_before_a_slash_is_typed() {
    let mut running = talking_when(|running| running.computer.host.does_not_answer(LIST));
    assert_eq!(times_listed(&running), 1);
    write(&mut running, "/");
    assert!(matches!(list(&running), Some(SlashList::Loading)));
    write(&mut running, "$");
    assert!(list(&running).is_none());
}

#[test]
fn a_list_that_fails_is_read_three_more_times_and_again_when_typing() {
    let mut running = talking_when(|running| {
        let refusal = json!({"type": "error", "code": "internal", "message": "?"});
        running.computer.host.refuses_to(LIST, Some(refusal));
    });
    write(&mut running, "/re");
    assert_eq!(times_listed(&running), 1);
    assert_eq!(
        names(&running)[..4],
        ["release-notes", "resume", "review", "rewind"]
    );
    assert!(!is_whole(&running));
    for (seconds, times) in [(2, 2), (5, 3), (15, 4), (60, 4)] {
        running.wait(seconds);
        assert_eq!(times_listed(&running), times, "{seconds}");
    }
    running.computer.host.refuses_to(LIST, None);
    write(&mut running, "/re again /");
    running.settle();
    assert_eq!(times_listed(&running), 5);
    write(&mut running, "/re");
    assert!(is_whole(&running));
    assert!(names(&running).contains(&"refund-report"));
}

#[test]
fn a_list_cut_short_is_shown_as_incomplete() {
    let mut running = talking_when(|running| {
        running.computer.host.lists_only_some_commands(true);
    });
    write(&mut running, "/ref");
    assert_eq!(names(&running), ["refund-report", "notes"]);
    assert!(!is_whole(&running));
    running.computer.host.lists_only_some_commands(false);
    running.wait(2);
    assert!(is_whole(&running));
}

#[test]
fn a_list_older_than_a_minute_is_read_again_behind_the_menu() {
    let mut running = talking();
    write(&mut running, "/");
    assert_eq!(times_listed(&running), 1);
    running.wait(61);
    let new = command("brand-new", "project", "Just added");
    running.computer.host.has_commands([new]);
    write(&mut running, "");
    write(&mut running, "/brand");
    running.settle();
    assert_eq!(times_listed(&running), 2);
    assert_eq!(names(&running), ["brand-new"]);
}

#[test]
fn an_old_host_is_told_to_update() {
    let mut running = talking_when(|running| {
        running.computer.host.lacks("slash_list_agents");
    });
    assert_eq!(times_listed(&running), 0);
    write(&mut running, "/re");
    assert!(matches!(list(&running), Some(SlashList::HostTooOld)));
    write(&mut running, "Then /");
    assert!(matches!(list(&running), Some(SlashList::HostTooOld)));
    write(&mut running, "Look in /tmp");
    assert!(list(&running).is_none());
    send(&mut running, "/compact");
    assert_eq!(running.computer.host.agent().prompts(), ["/compact"]);
}

#[test]
fn known_commands_stand_out_and_paths_do_not() {
    let mut running = talking();
    write(&mut running, "/anything then /notes and /tmp or /usr/bin ");
    assert_eq!(named(&running), ["/anything", "/notes"]);
    write(&mut running, "/Users/ada ");
    assert!(named(&running).is_empty());
    write(&mut running, "😀 你好 /notes ");
    assert_eq!(named(&running), ["/notes"]);
    write(&mut running, "Then /re");
    assert_eq!(named(&running), ["/re"]);
}

#[test]
fn built_in_commands_are_described_in_the_language_in_use() {
    let mut running = talking();
    running.apply(Action::ChooseLanguage(LanguageChoice::Fixed(
        Language::TraditionalChinese,
    )));
    write(&mut running, "/review");
    let menu = composer(&running).slash_menu.as_ref().expect("選單");
    assert_eq!(menu.highlighted().expect("指令").summary, "檢查一個 PR");
}

#[test]
fn a_draft_with_an_exclamation_mark_runs_on_the_host() {
    let mut running = talking();
    write(&mut running, "!git status --short");
    assert!(composer(&running).runs_on_host);
    write(&mut running, "Hello!");
    assert!(!composer(&running).runs_on_host);
    write(&mut running, " !ls");
    assert!(composer(&running).runs_on_host);
    send(&mut running, "!git status --short");
    let prompts = running.computer.host.agent().prompts();
    assert_eq!(prompts, ["!git status --short"]);
    assert!(!composer(&running).runs_on_host);
}

fn shell_input(id: &str, command: &str, at: &str) -> FakeMessage {
    FakeMessage::new(id, "user")
        .at(at)
        .part(json!({"type": "shellInput", "command": command}))
}

fn shell_output(id: &str, stdout: &str, stderr: &str) -> FakeMessage {
    let output = json!({"type": "shellOutput", "stdout": stdout, "stderr": stderr,
        "isTruncated": false});
    FakeMessage::new(id, "user").part(output)
}

fn ran(running: &Running) -> Vec<(&str, Option<&str>)> {
    let rows = running.state().conversation().rows.iter();
    let ran = rows.filter_map(|row| match &row.content {
        RowContent::HostCommand(ran) => Some((
            &*ran.command,
            ran.output.as_ref().map(|output| &*output.text),
        )),
        _ => None,
    });
    ran.collect()
}

#[test]
fn what_a_host_command_printed_is_shown_with_it() {
    let mut running = talking_with_messages();
    let host = running.computer.host.clone();
    let at = "2026-12-20T08:00:00Z";
    host.writes("t1", [shell_input("c1", "git status --short", at)]);
    running.settle();
    assert_eq!(ran(&running), [("git status --short", None)]);
    host.writes("t1", [shell_output("c2", " M a.rs\n", "warning: x\n")]);
    running.settle();
    let printed = Some(" M a.rs\nwarning: x");
    assert_eq!(ran(&running), [("git status --short", printed)]);
    host.writes(
        "t1",
        [
            shell_input("c3", "swift tset", at),
            FakeMessage::agent("a1", "Hm."),
            shell_output("c4", "", "unknown command"),
        ],
    );
    running.settle();
    assert_eq!(ran(&running)[1], ("swift tset", None));
}

#[test]
fn a_host_command_counts_while_it_runs() {
    let mut running = talking_on(opened_at_noon(), says_hello);
    running.apply(Action::LookAtMainWindow(Some(Columns::Two)));
    let host = running.computer.host.clone();
    host.shows([FakeChat::new("t1", REFUNDS).status("working")]);
    let opened = running.computer.opens_at.expect("固定的時鐘");
    let started = opened - Duration::from_millis(20_500);
    let started = Timestamp::try_from(started).expect("時間");
    host.writes(
        "t1",
        [shell_input("c1", "swift test", &started.to_string())],
    );
    running.settle();
    let time = |running: &Running| {
        let time = running.state().host_command_runs_for();
        time.map(|time| time.as_secs())
    };
    assert_eq!(time(&running), Some(20));
    for _ in 0..3 {
        running.wait(1);
    }
    assert_eq!(time(&running), Some(23));
    running.apply(Action::LookAtMainWindow(None));
    for _ in 0..3 {
        running.wait(1);
    }
    assert_eq!(time(&running), Some(26));
    assert_eq!(running.chats()[0].status, ChatStatus::Working);
    host.writes("t1", [shell_output("c2", "ok", "")]);
    running.settle();
    assert_eq!(time(&running), None);
}

#[test]
fn a_draft_does_not_change_while_its_files_are_uploaded() {
    let mut running = talking();
    running.computer.host.takes_only_chunks(1);
    let pasted = ToAttach::Pasted {
        name: "Pasted image.png".into(),
        content: vec![7; 2 * 1024 * 1024],
    };
    let chat = opened(&running);
    running.apply(Action::Attach(chat.clone(), pasted));
    write_at(&mut running, "/re", Caret::At(3));
    assert!(!names(&running).is_empty());
    running.apply(Action::Send(chat));
    assert!(composer(&running).attaching.is_uploading);

    act(&mut running, SlashAct::Choose);
    assert_eq!(&*composer(&running).draft, "/re");
    write_at(&mut running, "/re", Caret::At(3));
    assert!(list(&running).is_none());
    act(&mut running, SlashAct::ChooseAt(0));
    assert_eq!(&*composer(&running).draft, "/re");
}

#[test]
fn a_message_brought_back_to_edit_closes_the_menu() {
    let mut running = talking();
    let host = running.computer.host.clone();
    host.agent().refuses("pane_changed", None);
    send(&mut running, "你好嗎");
    write(&mut running, "/re");
    assert!(!names(&running).is_empty());
    let edit = Action::EditOutgoing(opened(&running), id(&running, "你好嗎"));
    running.apply(edit);
    assert_eq!(&*composer(&running).draft, "你好嗎\n/re");
    assert!(list(&running).is_none());
    assert_eq!(composer(&running).caret, None);
}

#[test]
fn a_computer_that_may_only_watch_has_no_menu() {
    let mut running = talking_when(|running| running.computer.host.terminal().is_read_only());
    write(&mut running, "/re");
    assert!(composer(&running).blocked.is_some());
    assert!(list(&running).is_none());
}

fn ended_with(id: &str, code: Option<i64>) -> FakeMessage {
    let mut output =
        json!({"type": "shellOutput", "stdout": "", "stderr": "", "isTruncated": false});
    if let Some(code) = code {
        output["exitCode"] = code.into();
    }
    FakeMessage::new(id, "user").part(output)
}

#[test]
fn a_host_command_keeps_the_code_it_ended_with_whoever_ran_it() {
    for agent in ["claude", "codex"] {
        let mut running = talking_when(|running| {
            let host = &running.computer.host;
            host.shows([chat_with(agent)]);
            let at = "2026-12-20T08:00:00Z";
            host.writes(
                "t1",
                [
                    shell_input("c1", "true", at),
                    ended_with("c2", Some(0)),
                    shell_input("c3", "swift tset", at),
                    ended_with("c4", Some(64)),
                    shell_input("c5", "ls", at),
                    ended_with("c6", None),
                ],
            );
        });
        running.settle();
        let rows = running.state().conversation().rows.iter();
        let codes: Vec<_> = rows
            .filter_map(|row| match &row.content {
                RowContent::HostCommand(ran) => ran.output.as_ref().map(|output| output.exit_code),
                _ => None,
            })
            .collect();
        assert_eq!(codes, [Some(0), Some(64), None], "{agent}");
    }
}

fn writes_a_host_command(agent: &str, is_new_host: bool) -> Running {
    let mut running = talking_when(|running| {
        let host = &running.computer.host;
        host.shows([chat_with(agent)]);
        if is_new_host {
            host.pages().tells_running_output();
        }
    });
    write(&mut running, "!ls");
    running
}

#[test]
fn a_host_command_says_where_its_result_is_read() {
    for (agent, is_new_host, in_terminal) in [
        ("claude", false, false),
        ("claude", true, false),
        ("codex", false, true),
        ("codex", true, false),
        ("agy", false, true),
        ("agy", true, true),
    ] {
        let running = writes_a_host_command(agent, is_new_host);
        assert!(composer(&running).runs_on_host, "{agent}");
        let told = composer(&running).result_in_terminal;
        assert_eq!(told, in_terminal, "{agent} {is_new_host}");
    }
}

#[test]
fn a_host_command_of_codex_is_sent_as_it_is() {
    let mut running = writes_a_host_command("codex", true);
    send(&mut running, "!ls");
    assert_eq!(running.computer.host.agent().prompts(), ["!ls"]);
    assert!(!composer(&running).runs_on_host);
}
