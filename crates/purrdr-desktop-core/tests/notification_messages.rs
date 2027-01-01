use crate::support;

use purrdr_desktop_core::{Action, Language, LanguageChoice, NotificationKind};
use purrdr_desktop_testing::{FakeChat, approval};
use support::Running;

const BEFORE: &str = "2026-12-28T01:00:00.000Z";
const NOW: &str = "2026-12-28T01:05:00.000Z";
const NEEDS_YOU: &str = "Studio Mac · payments\nClaude Code needs you.";
const DONE: &str = "Studio Mac · payments\nClaude Code is done.";

fn refunds(status: &'static str) -> FakeChat {
    FakeChat::new("t1", "Refund retries").status(status)
}

fn shows(running: &mut Running, refunds: FakeChat) {
    let notes = FakeChat::new("t2", "Release notes").status("working");
    running.computer.host.shows([refunds, notes]);
    running.settle();
}

fn at_work() -> Running {
    let mut running = Running::with_a_host();
    shows(&mut running, refunds("working").said("Looking.", BEFORE));
    running.wait(40);
    running.apply(Action::TurnNotifications(true));
    let host = running.state().hosts[0].id.clone();
    let done = NotificationKind::Done;
    running.apply(Action::TurnNotificationKind(host, done, true));
    running
}

fn at_work_with_messages() -> Running {
    let mut running = at_work();
    running.apply(Action::ShowMessageInNotifications(true));
    running
}

fn bodies(running: &Running) -> Vec<&str> {
    let told = running.state().notifications().iter();
    told.map(|told| told.body.as_str()).collect()
}

#[test]
fn both_kinds_show_the_last_message_when_i_choose_so() {
    let mut running = at_work();
    assert!(!running.state().notifies_with_message);
    shows(&mut running, refunds("blocked").said("May I?", NOW));
    running.wait(10);
    assert_eq!(bodies(&running), [NEEDS_YOU]);

    let mut running = at_work_with_messages();
    shows(&mut running, refunds("blocked").said("May I?", NOW));
    running.wait(10);
    let needs_you = "Studio Mac · payments\nClaude Code needs you: May I?";
    assert_eq!(bodies(&running), [needs_you]);
    shows(&mut running, refunds("done").said("All good.", NOW));
    running.wait(10);
    let done = "Studio Mac · payments\nClaude Code is done: All good.";
    assert_eq!(bodies(&running), [done]);
}

fn asks(running: &mut Running, id: &str) {
    let request = approval(id, "t1", "command", "ls");
    running.computer.host.agent_requests().opens(request);
    running.settle();
}

#[test]
fn a_request_waits_for_the_message_that_came_with_it() {
    let mut running = at_work_with_messages();
    asks(&mut running, "a");
    assert_eq!(bodies(&running), [""; 0]);
    shows(&mut running, refunds("blocked").said("May I?", NOW));
    let needs_you = "Studio Mac · payments\nClaude Code needs you: May I?";
    assert_eq!(bodies(&running), [needs_you]);
    let first = running.state().notifications().to_vec();
    running.wait(60);
    assert_eq!(running.state().notifications(), first);
}

#[test]
fn a_request_without_a_new_message_is_told_after_a_few_seconds() {
    let mut running = at_work_with_messages();
    asks(&mut running, "a");
    running.wait(2);
    assert_eq!(bodies(&running), [""; 0]);
    running.wait(2);
    let needs_you = "Studio Mac · payments\nClaude Code needs you: Looking.";
    assert_eq!(bodies(&running), [needs_you]);
}

#[test]
fn nothing_is_told_when_it_is_over_before_the_message_came() {
    let mut running = at_work_with_messages();
    asks(&mut running, "a");
    let requests = running.computer.host.agent_requests();
    requests.closes("a", "answered");
    running.settle();
    running.wait(10);
    assert_eq!(bodies(&running), [""; 0]);

    asks(&mut running, "b");
    running.apply(Action::ToggleMute(running.key("Refund retries")));
    running.wait(10);
    assert_eq!(bodies(&running), [""; 0]);
}

#[test]
fn a_chat_i_open_before_the_message_came_is_not_told() {
    let mut running = at_work_with_messages();
    asks(&mut running, "a");
    running.apply(Action::OpenChat(running.key("Refund retries")));
    running.wait(10);
    assert_eq!(bodies(&running), [""; 0]);
}

fn told_with(last: FakeChat) -> String {
    let mut running = at_work_with_messages();
    shows(&mut running, last);
    running.wait(10);
    running.wait(10);
    bodies(&running).concat()
}

fn told_saying(message: &str) -> String {
    told_with(refunds("done").said(message, NOW))
}

fn shown(message: &str) -> String {
    format!("Studio Mac · payments\nClaude Code is done: {message}")
}

#[test]
fn whether_a_message_holds_a_secret_is_up_to_the_host_when_it_says() {
    let said = |message: &str, judged| {
        told_with(
            refunds("done")
                .said(message, NOW)
                .may_contain_secret(judged),
        )
    };
    assert_eq!(said("All good.", true), DONE);
    let password = "password: hunter2-hunter2";
    assert_eq!(told_saying(password), DONE);
    assert_eq!(said(password, false), shown(password));
}

#[test]
fn a_message_that_may_hold_a_secret_is_left_out() {
    let samples = [
        concat!(
            "金鑰在這:-----BEGIN OPENSSH ",
            "PRIVATE KEY-----\nb3BlbnNzaC1rZXk=\n-----END OPENSSH ",
            "PRIVATE KEY-----"
        ),
        concat!(
            "我把 token 設成 gh",
            "p_abcdefghijklmnopqrstuvwxyz0123456789 了"
        ),
        "Set password=hunter2 in the config",
        "db PASSWORD: hunter2",
        "\"api_key\": \"abc\"",
        "密碼:hunter2",
        concat!("用 sk-", "ant-api03-abcdefghijklmnopqrstuvwx 呼叫"),
        concat!("AK", "IAIOSFODNN7EXAMPLE 是範例金鑰"),
        "header 是 Authorization: Bearer abc.def",
        concat!(
            "jwt ey",
            "JhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.sig"
        ),
        concat!("連到 postgres://admin", ":s3cret@db.example.test/app"),
        "hash 是 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
        "pass**word**=hunter2",
    ];
    for sample in samples {
        assert_eq!(told_saying(sample), DONE, "{sample}");
    }
}

#[test]
fn a_disguised_secret_is_left_out_too() {
    let samples = [
        "password＝hunter2",
        "PASSWORD：hunter2",
        "pass\u{200B}word=x",
        "pass\u{200D}word = x",
        "to\u{FEFF}ken: abc",
        "pass\u{2060}word=x",
        "ｐａｓｓｗｏｒｄ=hunter2",
        "password﹦hunter2",
        "password﹕hunter2",
        "secret\u{0007}=x",
        "密\u{200B}碼:hunter2",
        "Authorization\u{FF1A} Bearer abc",
        "pass\u{034F}word=x",
        "pass[word](https://example.test)=x",
    ];
    for sample in samples {
        assert_eq!(told_saying(sample), DONE, "{sample:?}");
    }
}

#[test]
fn a_secret_past_the_cut_still_leaves_the_whole_message_out() {
    let message = format!("{} password=hunter2", "好".repeat(80));
    assert_eq!(told_saying(&message), DONE);
}

#[test]
fn ordinary_words_that_merely_look_technical_are_shown() {
    let message = "修好 src/push_preview.rs 的 token 計數(commit abc1234),測試 12 個全綠";
    assert_eq!(told_saying(message), shown(message));
}

#[test]
fn a_long_message_is_cut_after_sixty_whole_letters() {
    let sixty = "好".repeat(60);
    assert_eq!(told_saying(&sixty), shown(&sixty));
    assert_eq!(
        told_saying(&format!("{sixty}了")),
        shown(&format!("{sixty}…"))
    );
    for last in ["👨‍👩‍👧‍👦", "🇹🇼", "👍🏽", "e\u{301}", "1️⃣"] {
        let kept = format!("{}{last}", "好".repeat(59));
        let message = format!("{kept}{last}");
        assert_eq!(told_saying(&message), shown(&format!("{kept}…")), "{last}");
    }
}

#[test]
fn only_what_the_agent_said_is_shown() {
    let mine = refunds("done").i_said("Do it.", NOW);
    assert_eq!(told_with(mine), DONE);
}

#[test]
fn without_a_last_message_the_sentence_stays_the_same() {
    for nothing in [" ", "**", "\u{200b}"] {
        assert_eq!(told_saying(nothing), DONE, "{nothing:?}");
    }
    let mut running = at_work_with_messages();
    let request = approval("a", "t2", "command", "ls");
    running.computer.host.agent_requests().opens(request);
    running.settle();
    running.wait(10);
    assert_eq!(bodies(&running), [NEEDS_YOU]);
}

#[test]
fn the_message_is_one_clean_line_without_marks() {
    for (message, kept) in [
        (
            " All \u{200b}good.\u{2028}\n  Next\u{202e} step\u{7}. ",
            "All good. Next step.",
        ),
        (
            "> **完成** `cargo test` 與 ~~舊的~~ [說明文件](https://example.test/doc)",
            "完成 cargo test 與 舊的 說明文件",
        ),
        (
            "Fill in {name} and {message}.",
            "Fill in {name} and {message}.",
        ),
    ] {
        assert_eq!(told_saying(message), shown(kept));
    }
}

#[test]
fn the_message_is_told_in_my_language() {
    let mut running = at_work_with_messages();
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    running.apply(Action::ChooseLanguage(chinese));
    shows(&mut running, refunds("done").said("改好了。", NOW));
    let done = "Studio Mac · payments\nClaude Code 完成了：改好了。";
    assert_eq!(bodies(&running), [done]);
}

#[test]
fn the_choice_is_kept_after_reopening() {
    let running = at_work_with_messages();
    assert!(running.reopen().state().notifies_with_message);
}

#[test]
fn what_i_said_does_not_end_the_wait_for_the_agent() {
    let mut running = at_work_with_messages();
    asks(&mut running, "a");
    shows(&mut running, refunds("blocked").i_said("Do it.", NOW));
    assert_eq!(bodies(&running), [""; 0]);
    shows(&mut running, refunds("working").said("May I?", NOW));
    let needs_you = "Studio Mac · payments\nClaude Code needs you: May I?";
    assert_eq!(bodies(&running), [needs_you]);
}

#[test]
fn turning_the_message_off_while_waiting_tells_without_it() {
    let mut running = at_work_with_messages();
    asks(&mut running, "a");
    running.apply(Action::ShowMessageInNotifications(false));
    assert_eq!(bodies(&running), [NEEDS_YOU]);
}

#[test]
fn needing_me_still_has_its_sound_after_waiting_for_the_message() {
    let mut running = at_work_with_messages();
    asks(&mut running, "a");
    running.wait(4);
    let told = running.state().notifications();
    assert!(told[0].has_sound);
}
