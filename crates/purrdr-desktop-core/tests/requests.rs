use crate::support;

use purrdr_desktop_core::{
    Action, ApprovalAsked, Asked, Blocked, ChatStatus, Hindrance, Language, LookElsewhere, Problem,
    QuestionsAsked, RequestAct, RequestCard, RequestKey, RequestNotice, StopTold, Stopping, Typed,
    Verdict, ViewAct, Viewer, Withheld,
};
use purrdr_desktop_testing::{
    Computer, FakeChat, FakeReply, FakeRequests, Herdr, REQUEST_FEATURES, approval, questions,
    screen_approval,
};
use serde_json::{Value, json};
use support::Running;

const WAIT_TO_ANSWER: u64 = 1;

const OLD_FEATURES: &[&str] = REQUEST_FEATURES.split_at(4).0;

fn waiting() -> Running {
    waiting_on(&REQUEST_FEATURES)
}

fn waiting_on(features: &[&'static str]) -> Running {
    let computer = Computer::new();
    computer.host.agent_requests().can_only(features);
    let mut running = Running::with_the_host_of(computer);
    running.computer.host.shows([
        FakeChat::new("t1", "Refund retries").status("working"),
        FakeChat::new("t2", "Release notes").status("working"),
    ]);
    running.settle();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    running
}

fn host(running: &Running) -> &FakeRequests {
    running.computer.host.agent_requests()
}

fn asks(running: &mut Running, id: &str, command: &str) {
    host(running).opens(approval(id, "t1", "command", command));
    running.settle();
}

fn asked_to(command: &str) -> Running {
    let mut running = waiting();
    asks(&mut running, "a", command);
    running.wait(WAIT_TO_ANSWER);
    running
}

fn card(running: &Running) -> &RequestCard {
    running.state().request().expect("有請求")
}

fn asked(running: &Running) -> &ApprovalAsked {
    match &card(running).asked {
        Asked::Approval(approval) => approval,
        _ => panic!("應該是核准"),
    }
}

fn asked_questions(running: &Running) -> &QuestionsAsked {
    match &card(running).asked {
        Asked::Questions(questions) => questions,
        _ => panic!("應該是提問"),
    }
}

fn command(running: &Running) -> &str {
    asked(running).text.as_deref().expect("內容")
}

fn shows(running: &mut Running, request: Value) {
    host(running).opens(request);
    running.settle();
    running.wait(WAIT_TO_ANSWER);
}

fn with_options(options: Value) -> Running {
    let mut running = waiting();
    let mut request = approval("a", "t1", "command", "ls");
    request["permission"]["options"] = options;
    shows(&mut running, request);
    running
}

fn on_screen(says: &Value) -> Running {
    let mut running = waiting();
    shows(
        &mut running,
        screen_approval("a", "t1", "Bash command", says),
    );
    running
}

fn two_questions() -> Value {
    json!([
        {"question": "Which fruits?", "header": "Fruit", "multi_select": true, "options": [
            {"label": "Apple", "description": "red"}, {"label": "Ban\u{202e}ana"},
        ]},
        {"question": "Which drink?", "multi_select": false, "options": [
            {"label": "Tea"}, {"label": "Coffee"},
        ]},
    ])
}

fn typed(text: &str) -> Typed {
    Typed::new(text)
}

fn pick(question: usize, option: usize) -> RequestAct {
    RequestAct::Pick { question, option }
}

fn write(question: usize, text: &str) -> RequestAct {
    let text = typed(text);
    RequestAct::Write { question, text }
}

fn act(running: &mut Running, key: &RequestKey, act: RequestAct) {
    running.apply(Action::OnRequest(*key, act));
}

fn on_card(running: &mut Running, does: RequestAct) {
    let key = card(running).key;
    act(running, &key, does);
}

fn status(running: &Running, name: &str) -> ChatStatus {
    let chats = running.chats();
    chats
        .iter()
        .find(|chat| chat.name == name)
        .expect("聊天")
        .status
}

fn decisions(running: &Running) -> Vec<String> {
    let answers = host(running).answers();
    let told = answers.iter().map(|answer| {
        let [id, decision] =
            ["agent_request_id", "decision"].map(|name| answer[name].as_str().unwrap_or("?"));
        format!("{id} {decision}")
    });
    told.collect()
}

#[test]
fn a_waiting_approval_shows_in_its_chat_and_in_the_list() {
    let mut running = asked_to("cargo test");
    assert_eq!(command(&running), "cargo test");
    assert_eq!(status(&running, "Refund retries"), ChatStatus::NeedsYou);
    assert_eq!(status(&running, "Release notes"), ChatStatus::Working);
    running.apply(Action::OpenChat(running.key("Release notes")));
    assert!(running.state().request().is_none());
}

#[test]
fn an_answer_goes_to_the_request_on_the_card_once() {
    let mut running = asked_to("cargo test");
    let key = card(&running).key;
    let allow = Action::OnRequest(key, RequestAct::Answer(Verdict::AllowOnce));
    running.desktop.apply(allow.clone());
    assert!(card(&running).is_sending());
    assert!(!card(&running).can_answer());
    running.desktop.apply(allow.clone());
    running.settle();
    assert!(running.state().request().is_none());
    assert!(running.state().request_notices().is_empty());
    assert_eq!(status(&running, "Refund retries"), ChatStatus::Working);
    running.apply(allow);
    assert_eq!(decisions(&running), ["a allow_once"]);
}

#[test]
fn an_answer_never_reaches_a_request_that_took_the_place_of_the_one_on_screen() {
    let mut running = asked_to("cargo test");
    let old = card(&running).key;
    host(&running).closes("a", "answered_on_terminal");
    asks(&mut running, "b", "rm -rf build");
    act(&mut running, &old, RequestAct::Answer(Verdict::AllowOnce));
    assert_eq!(decisions(&running), [""; 0]);

    asks(&mut running, "b", "rm -rf /");
    assert_eq!(command(&running), "rm -rf /");
    running.wait(WAIT_TO_ANSWER);
    let old = card(&running).key;
    asks(&mut running, "b", "rm -rf ~");
    act(&mut running, &old, RequestAct::Answer(Verdict::AllowOnce));
    assert_eq!(decisions(&running), [""; 0]);
}

#[test]
fn a_request_that_just_appeared_cannot_be_answered_yet() {
    let mut running = waiting();
    asks(&mut running, "a", "cargo test");
    assert!(!card(&running).can_answer());
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    assert_eq!(decisions(&running), [""; 0]);
    running.wait(WAIT_TO_ANSWER);
    assert!(card(&running).can_answer());

    host(&running).closes("a", "answered_on_terminal");
    asks(&mut running, "b", "rm -rf build");
    assert!(!card(&running).can_answer());
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    assert_eq!(decisions(&running), [""; 0]);
}

#[test]
fn a_newer_request_waits_behind_the_one_on_screen() {
    let mut running = asked_to("cargo test");
    asks(&mut running, "b", "cargo fmt");
    assert_eq!(command(&running), "cargo test");
    assert_eq!(card(&running).more, 1);
    assert!(card(&running).can_answer());
    on_card(&mut running, RequestAct::Answer(Verdict::Deny));
    assert_eq!(command(&running), "cargo fmt");
    assert_eq!(card(&running).more, 0);
    assert!(!card(&running).can_answer());
    assert_eq!(decisions(&running), ["a deny"]);
}

#[test]
fn an_answer_whose_line_breaks_is_unknown_and_never_sent_again() {
    let mut running = asked_to("cargo test");
    host(&running).replies(FakeReply::Silence);
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    assert!(card(&running).is_sending());
    running.computer.host.goes_offline();
    running.wait(40);
    assert!(running.state().request().is_none());
    assert_eq!(
        running.state().request_notices(),
        [RequestNotice::Unconfirmed]
    );
    host(&running).forgets("a");
    running.computer.host.comes_back();
    running.finish_retries();
    running.finish_retries();
    assert_eq!(decisions(&running), ["a allow_once"]);
}

#[test]
fn the_card_goes_away_and_says_what_happened_when_the_answer_did_not_count() {
    for (reply, notice) in [
        (FakeReply::Outcome("delivered"), None),
        (
            FakeReply::TextNotDelivered,
            Some(RequestNotice::TextNotDelivered),
        ),
        (
            FakeReply::Outcome("accepted"),
            Some(RequestNotice::HandedOver),
        ),
        (
            FakeReply::Outcome("answered_elsewhere"),
            Some(RequestNotice::AnsweredElsewhere),
        ),
        (
            FakeReply::Outcome("timed_out"),
            Some(RequestNotice::Unconfirmed),
        ),
        (
            FakeReply::Outcome("unconfirmed"),
            Some(RequestNotice::Unconfirmed),
        ),
        (
            FakeReply::Refused("agent_request_unknown"),
            Some(RequestNotice::Gone),
        ),
    ] {
        let mut running = asked_to("cargo test");
        host(&running).replies(reply);
        on_card(&mut running, RequestAct::Answer(Verdict::Deny));
        assert!(running.state().request().is_none(), "{reply:?}");
        let notices: Vec<_> = notice.into_iter().collect();
        assert_eq!(running.state().request_notices(), notices, "{reply:?}");
    }
}

#[test]
fn a_request_that_ends_without_an_answer_here_says_why() {
    for (outcome, notice) in [
        ("answered", Some(RequestNotice::AnsweredElsewhere)),
        ("answered_on_terminal", None),
        ("gone", Some(RequestNotice::Gone)),
        ("timed_out", Some(RequestNotice::TooLate)),
        ("unconfirmed", Some(RequestNotice::Unconfirmed)),
    ] {
        let mut running = asked_to("cargo test");
        host(&running).closes("a", outcome);
        running.settle();
        assert!(running.state().request().is_none(), "{outcome}");
        let notices: Vec<_> = notice.into_iter().collect();
        assert_eq!(running.state().request_notices(), notices, "{outcome}");
    }
}

#[test]
fn a_passing_notice_leaves_by_itself_and_the_others_wait_for_you() {
    let mut running = asked_to("cargo test");
    host(&running).closes("a", "answered");
    running.settle();
    running.wait(15);
    assert!(running.state().request_notices().is_empty());

    asks(&mut running, "b", "cargo test");
    host(&running).closes("b", "timed_out");
    running.settle();
    running.wait(60);
    assert_eq!(running.state().request_notices(), [RequestNotice::TooLate]);
    running.apply(Action::InView(Viewer::Main, ViewAct::DismissRequestNotices));
    assert!(running.state().request_notices().is_empty());
}

#[test]
fn a_changed_screen_sends_nothing_and_waits_for_the_new_request() {
    let mut running = asked_to("cargo test");
    host(&running).replies(FakeReply::Refused("pane_changed"));
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    assert_eq!(card(&running).hindrance, Some(Hindrance::Changed));
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    assert_eq!(decisions(&running).len(), 1);
    asks(&mut running, "a", "cargo test --all");
    running.wait(WAIT_TO_ANSWER);
    assert_eq!(command(&running), "cargo test --all");
    assert!(card(&running).can_answer());
}

#[test]
fn an_answer_the_host_did_not_take_can_be_changed_and_sent_again() {
    let mut running = asked_to("cargo test");
    host(&running).replies(FakeReply::Refused("invalid_message"));
    on_card(&mut running, RequestAct::StartNote(Verdict::Deny));
    on_card(&mut running, RequestAct::WriteNote(typed("Use make")));
    on_card(&mut running, RequestAct::SendNote);
    assert_eq!(card(&running).problem, Some(Problem::NotAccepted));
    let note = card(&running).draft.note.as_ref();
    assert_eq!(note.expect("理由").text, "Use make");
    on_card(&mut running, RequestAct::SendNote);
    let answers = host(&running).answers();
    assert_eq!(answers.len(), 2);
    assert_eq!(answers[1]["message"], "Use make");
    assert!(running.state().request().is_none());
}

#[test]
fn an_answer_the_host_refused_stays_and_says_why() {
    for (code, hindrance, problem) in [
        ("read_only_device", Some(Hindrance::ReadOnly), None),
        (
            "protocol_version_unsupported",
            Some(Hindrance::HostTooOld),
            None,
        ),
        ("transcript_absent", None, Some(Problem::NotSent)),
    ] {
        let mut running = asked_to("cargo test");
        host(&running).replies(FakeReply::Refused(code));
        on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
        assert_eq!(card(&running).hindrance, hindrance, "{code}");
        assert_eq!(card(&running).problem, problem, "{code}");
        assert_eq!(decisions(&running).len(), 1, "{code}");
    }
}

#[test]
fn an_answer_that_may_have_arrived_is_never_sent_again_by_itself() {
    for code in ["request_interrupted", "internal_error", "herdr_error"] {
        let mut running = asked_to("cargo test");
        host(&running).replies(FakeReply::Refused(code));
        on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
        assert!(running.state().request().is_none(), "{code}");
        let told = running.state().request_notices();
        assert_eq!(told, [RequestNotice::Unconfirmed], "{code}");
        running.finish_retries();
        assert_eq!(decisions(&running).len(), 1, "{code}");
    }
}

#[test]
fn an_unknown_answer_can_be_given_again_only_when_the_host_still_waits() {
    let mut running = asked_to("cargo test");
    host(&running).replies(FakeReply::Silence);
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    running.computer.host.goes_offline();
    running.wait(40);
    running.computer.host.comes_back();
    running.finish_retries();
    running.finish_retries();
    assert_eq!(card(&running).problem, Some(Problem::MaybeNotReceived));
    assert_eq!(decisions(&running), ["a allow_once"]);
}

#[test]
fn a_reason_goes_with_the_denial() {
    let mut running = asked_to("cargo test");
    assert!(asked(&running).can_explain);
    on_card(&mut running, RequestAct::StartNote(Verdict::Deny));
    on_card(
        &mut running,
        RequestAct::WriteNote(typed(&"x".repeat(2001))),
    );
    assert!(!card(&running).can_send_note());
    on_card(&mut running, RequestAct::SendNote);
    assert_eq!(host(&running).answers().len(), 0);
    on_card(
        &mut running,
        RequestAct::WriteNote(typed(" 請用 make\n不要刪 ")),
    );
    on_card(&mut running, RequestAct::SendNote);
    let answer = &host(&running).answers()[0];
    assert_eq!(answer["decision"], "deny");
    assert_eq!(answer["message"], "請用 make 不要刪");
}

#[test]
fn a_note_can_never_turn_into_a_permission() {
    let mut running = asked_to("cargo test");
    on_card(&mut running, RequestAct::StartNote(Verdict::AllowOnce));
    assert!(card(&running).draft.note.is_none());
    on_card(&mut running, RequestAct::SendNote);
    assert_eq!(decisions(&running), [""; 0]);
}

#[test]
fn choices_the_fixed_buttons_already_cover_are_not_listed_twice() {
    let mut running = on_screen(&json!({"content": ["ls"]}));
    let approval = asked(&running);
    assert!(approval.can_allow_once && approval.can_deny && approval.can_explain);
    let choices = approval.choices.iter();
    let choices: Vec<_> = choices
        .map(|choice| (choice.label(Language::English), choice.is_remembered))
        .collect();
    assert_eq!(
        choices,
        [("Yes, and don't ask again for ls commands", true)]
    );
    on_card(&mut running, RequestAct::Answer(Verdict::Choose(1)));
    let answer = &host(&running).answers()[0];
    assert_eq!(answer["decision"], "claude_option");
    assert_eq!(answer["option_index"], 1);
}

#[test]
fn only_what_the_host_can_do_is_offered() {
    let mut request = screen_approval("a", "t1", "Bash command", &json!({"content": ["ls"]}));
    request["permission"]["options"] = json!([
        {"index": 0, "suggestion_json": "{}", "label": "Always", "semantic": "allow",
         "persistent": true},
        {"index": 1, "suggestion_json": "{}", "label": "Stop", "semantic": "other"},
    ]);
    let mut running = waiting();
    shows(&mut running, request);
    assert!(!asked(&running).can_allow_once && !asked(&running).can_deny);
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    on_card(&mut running, RequestAct::Answer(Verdict::Choose(7)));
    assert_eq!(decisions(&running), [""; 0]);
}

#[test]
fn a_choice_nobody_can_explain_is_not_offered() {
    let running = with_options(json!([{"index": 0, "suggestion_json": "{}"}]));
    assert!(asked(&running).choices.is_empty());
    assert!(asked(&running).has_unexplained_choices);
    assert!(asked(&running).can_allow_once);
}

#[test]
fn nothing_in_the_action_is_hidden_without_saying_so() {
    let running = asked_to("cargo test\n\tls");
    assert!(asked(&running).is_all_shown());
    let running = asked_to("ls \u{202e}fdp.sh\u{1b}[8m; rm -rf ~");
    assert_eq!(command(&running), "ls fdp.sh; rm -rf ~");
    assert!(asked(&running).hid_letters);
}

fn every_choice(says: &Value) -> Value {
    let mut request = screen_approval("a", "t1", "Bash command", says);
    let options = request["permission"]["options"].as_array_mut();
    options.expect("選項").extend([
        json!({"index": 3, "suggestion_json": "{}", "label": "Something else",
            "semantic": "other"}),
        json!({"index": 4, "suggestion_json": "{}", "label": "Yes, but carefully",
            "semantic": "allow", "accepts_text": true}),
    ]);
    request
}

fn can_only_be_denied(mut running: Running, request: Value) -> Running {
    let ways = [0, 1, 3, 4].map(|number| RequestAct::Answer(Verdict::Choose(number)));
    shows(&mut running, request);
    let approval = asked(&running);
    assert!(!approval.is_all_shown() && !approval.can_allow_once);
    assert!(approval.choices.is_empty() && approval.can_deny && approval.can_explain);
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    for way in ways {
        on_card(&mut running, way);
    }
    on_card(&mut running, RequestAct::StartNote(Verdict::Choose(4)));
    on_card(&mut running, RequestAct::WriteNote(typed("ok")));
    on_card(&mut running, RequestAct::SendNote);
    assert_eq!(decisions(&running), [""; 0]);
    running
}

fn withheld(running: Running, request: Value) -> Option<Withheld> {
    let mut running = can_only_be_denied(running, request);
    let withheld = asked(&running).withheld;
    on_card(&mut running, RequestAct::StartNote(Verdict::Deny));
    on_card(&mut running, RequestAct::WriteNote(typed("show me")));
    on_card(&mut running, RequestAct::SendNote);
    assert_eq!(decisions(&running), ["a deny"]);
    withheld
}

fn judged(mut request: Value, completeness: Option<&str>) -> Value {
    request["permission"]["completeness"] = completeness.into();
    request
}

#[test]
fn what_the_host_says_is_not_everything_cannot_be_allowed_here() {
    for (completeness, reason) in [
        (Some("truncated"), Withheld::Collapsed { lines: None }),
        (Some("offscreen"), Withheld::PartlyOffscreen),
        (Some("missing"), Withheld::Unreadable),
        (Some("from_a_newer_host"), Withheld::Unrecognized),
        (None, Withheld::Unrecognized),
    ] {
        let request = every_choice(&json!({"content": ["ls -la"], "question": "Proceed?"}));
        let request = judged(request, completeness);
        assert_eq!(
            withheld(waiting(), request),
            Some(reason),
            "{completeness:?}"
        );
    }
    let mut running = waiting();
    let request = judged(approval("a", "t1", "command", "ls"), Some("truncated"));
    shows(&mut running, request);
    assert_eq!(asked(&running).withheld, Some(Withheld::Shortened));
    assert!(!asked(&running).can_allow_once && asked(&running).can_deny);
}

#[test]
fn what_the_agent_collapsed_is_told_apart_from_the_rest() {
    for (last, lines) in [
        ("… +12 lines (ctrl+o to expand)", Some(12)),
        ("⎿  … +3 lines", Some(3)),
        ("⋯ (28 lines hidden)", Some(28)),
        ("@@ 14 lines hidden @@", Some(14)),
    ] {
        let says = json!({"content": ["echo 1", "echo 2", last]});
        let request = judged(every_choice(&says), Some("truncated"));
        let running = can_only_be_denied(waiting(), request);
        let approval = asked(&running);
        assert_eq!(approval.withheld, Some(Withheld::Collapsed { lines }));
        assert_eq!(approval.text.as_deref(), Some("echo 1\necho 2"));
        assert_eq!(approval.tail.as_deref(), Some(last));
    }
    let says = json!({"content": ["echo 1", "… +12 lines"]});
    let running = {
        let mut running = waiting();
        shows(&mut running, every_choice(&says));
        running
    };
    assert_eq!(command(&running), "echo 1\n… +12 lines");
    assert!(asked(&running).can_allow_once && asked(&running).tail.is_none());
}

#[test]
fn what_the_host_says_is_everything_can_be_allowed() {
    for says in [
        json!({"question": "Trust /work?"}),
        json!({"content": [format!("{}…", "x".repeat(2000))]}),
    ] {
        let mut running = waiting();
        shows(&mut running, every_choice(&says));
        assert!(asked(&running).is_all_shown() && asked(&running).can_allow_once);
        on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
        assert_eq!(decisions(&running), ["a allow_once"]);
    }
}

#[test]
fn nothing_to_see_cannot_be_allowed_even_when_the_host_says_it_is_everything() {
    for says in [
        json!({}),
        json!("ls"),
        json!({"question": " ", "summary": "", "content": ["", "  "], "note": "\n"}),
    ] {
        let reason = withheld(waiting(), every_choice(&says));
        assert_eq!(reason, Some(Withheld::NothingSaid), "{says}");
    }
}

#[test]
fn a_choice_that_denies_stays_when_not_everything_is_shown() {
    let mut request = every_choice(&json!({"content": ["ls"]}));
    let options = request["permission"]["options"].as_array_mut();
    options.expect("選項").push(json!({
        "index": 5, "suggestion_json": "{}", "label": "Never", "semantic": "deny",
        "persistent": true,
    }));
    let mut running = waiting();
    shows(&mut running, judged(request, Some("offscreen")));
    let numbers: Vec<_> = asked(&running).choices.iter().map(|it| it.number).collect();
    assert_eq!(numbers, [5]);
    on_card(&mut running, RequestAct::Answer(Verdict::Choose(5)));
    assert_eq!(host(&running).answers()[0]["option_index"], 5);
}

#[test]
fn only_a_path_is_told_apart_from_what_is_written_there() {
    for (kind, only_paths) in [("path", true), ("paths", true), ("command", false)] {
        let mut running = waiting();
        shows(&mut running, approval("a", "t1", kind, "/work/a.rs"));
        assert_eq!(asked(&running).shows_only_paths(), only_paths, "{kind}");
        assert!(asked(&running).can_allow_once);
    }
}

#[test]
fn allowing_what_changed_in_the_meantime_says_it_was_not_sent() {
    let mut running = asked_to("cargo test");
    let before = card(&running).key;
    let changed = judged(
        approval("a", "t1", "command", "cargo test --all"),
        Some("truncated"),
    );
    shows(&mut running, changed.clone());
    assert_eq!(card(&running).problem, None);
    act(&mut running, &before, RequestAct::Answer(Verdict::Deny));
    assert_eq!(card(&running).problem, None);
    act(
        &mut running,
        &before,
        RequestAct::Answer(Verdict::AllowOnce),
    );
    assert_eq!(card(&running).problem, Some(Problem::ChangedBeforeAllowing));
    assert_eq!(decisions(&running), [""; 0]);

    for (verdict, problem) in [
        (Verdict::AllowOnce, Some(Problem::ChangedBeforeAllowing)),
        (Verdict::Deny, None),
    ] {
        let mut running = asked_to("cargo test");
        host(&running).replies(FakeReply::Refused("pane_changed"));
        on_card(&mut running, RequestAct::Answer(verdict));
        shows(&mut running, changed.clone());
        assert_eq!(card(&running).problem, problem);
    }
}

#[test]
fn allowing_what_changed_is_told_on_the_request_that_takes_its_place() {
    let changed = |completeness| {
        let next = approval("b", "t1", "command", "cargo test --all");
        judged(next, Some(completeness))
    };
    for (verdict, completeness, problem) in [
        (
            Verdict::AllowOnce,
            "truncated",
            Some(Problem::ChangedBeforeAllowing),
        ),
        (Verdict::AllowOnce, "complete", None),
        (Verdict::Deny, "truncated", None),
    ] {
        let mut running = asked_to("cargo test");
        host(&running).replies(FakeReply::Refused("pane_changed"));
        on_card(&mut running, RequestAct::Answer(verdict));
        host(&running).closes("a", "gone");
        shows(&mut running, changed(completeness));
        assert_eq!(card(&running).problem, problem);
        assert!(card(&running).can_answer());
    }
}

#[test]
fn an_old_host_keeps_the_stricter_look_at_what_is_shown() {
    let old = || waiting_on(OLD_FEATURES);
    let unjudged = |request| judged(request, None);
    for says in [
        json!({"question": "Proceed?", "content": ["ls -la"], "details_offscreen": true}),
        json!({"question": "Trust /work?", "content": [" "]}),
        json!({}),
    ] {
        let reason = withheld(old(), unjudged(every_choice(&says)));
        assert_eq!(reason, Some(Withheld::HostTooOld), "{says}");
    }
    let cut = format!("{}…", "x".repeat(2000));
    let mut running = old();
    shows(&mut running, unjudged(approval("a", "t1", "command", &cut)));
    assert_eq!(asked(&running).withheld, Some(Withheld::HostTooOld));
    assert!(!asked(&running).can_allow_once);

    for command in ["ls".to_owned(), "x".repeat(2000), "echo …".to_owned()] {
        let mut running = old();
        shows(
            &mut running,
            unjudged(every_choice(&json!({"content": [command]}))),
        );
        assert!(asked(&running).is_all_shown() && asked(&running).can_allow_once);
        on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
        assert_eq!(decisions(&running), ["a allow_once"]);
    }
}

#[test]
fn hidden_letters_anywhere_on_the_screen_keep_it_from_being_allowed() {
    let hidden = "ls \u{202e}fdp.sh";
    for says in [
        json!({"content": ["ls", hidden]}),
        json!({"content": ["ls"], "summary": hidden}),
        json!({"content": ["ls"], "note": hidden}),
        json!({"content": ["ls"], "question": hidden}),
    ] {
        let running = can_only_be_denied(waiting(), every_choice(&says));
        assert!(asked(&running).hid_letters && asked(&running).withheld.is_none());
    }
}

#[test]
fn a_request_the_host_did_not_explain_cannot_be_allowed_here() {
    for preview in [
        json!(null),
        json!({"state": "unknown"}),
        json!({"state": "found", "kind": "command"}),
        json!({"state": "found", "kind": "command", "text": " \n"}),
    ] {
        let mut request = approval("a", "t1", "command", "");
        request["permission"]["preview"] = preview.clone();
        let suggestion = json!({"type": "setMode", "mode": "plan", "destination": "session"});
        request["permission"]["options"] = suggested(&suggestion);
        let mut running = waiting();
        shows(&mut running, request);
        assert_eq!(
            asked(&running).withheld,
            Some(Withheld::NothingSaid),
            "{preview}"
        );
        assert!(asked(&running).choices.is_empty());
        on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
        on_card(&mut running, RequestAct::Answer(Verdict::Choose(0)));
        assert_eq!(decisions(&running), [""; 0], "{preview}");
        on_card(&mut running, RequestAct::Answer(Verdict::Deny));
        assert_eq!(decisions(&running), ["a deny"]);
    }
}

#[test]
fn a_tool_that_needs_nothing_can_still_be_allowed() {
    let mut request = approval("a", "t1", "command", "");
    request["permission"]["tool_name"] = "EnterWorktree".into();
    request["permission"]["preview"] = json!({"state": "none"});
    let mut running = waiting();
    shows(&mut running, request);
    let approval = asked(&running);
    assert!(approval.says_nothing() && approval.is_all_shown());
    assert!(approval.can_allow_once);
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    assert_eq!(decisions(&running), ["a allow_once"]);
}

#[test]
fn a_request_from_the_screen_shows_what_the_screen_says() {
    let running = on_screen(&json!({
        "question": "Make this edit?", "summary": "src/cache.ts",
        "content": ["12  fn key() {", "13 -    city", "", "13 +    city.trim()"],
        "note": "Outside the folder",
    }));
    let approval = asked(&running);
    assert_eq!(approval.tool, "Bash command");
    assert_eq!(approval.summary.as_deref(), Some("src/cache.ts"));
    let content = "12  fn key() {\n13 -    city\n\n13 +    city.trim()";
    assert_eq!(approval.text.as_deref(), Some(content));
    assert_eq!(approval.note.as_deref(), Some("Outside the folder"));
    assert_eq!(approval.question.as_deref(), Some("Make this edit?"));

    let running = on_screen(&json!({"question": "Trust /work?"}));
    let approval = asked(&running);
    assert!(approval.summary.is_none() && approval.text.is_none() && approval.note.is_none());
    assert!(!approval.says_nothing());
}

#[test]
fn every_question_needs_an_answer_and_they_go_together() {
    let mut running = waiting();
    shows(&mut running, questions("q", "t1", two_questions()));
    assert_eq!(
        asked_questions(&running).questions[0].options[1].label,
        "Banana"
    );
    assert!(asked_questions(&running).hid_letters);
    for act in [
        pick(0, 1),
        pick(0, 0),
        write(0, "kiwi"),
        RequestAct::SendAnswers,
    ] {
        assert!(!card(&running).can_send_answers());
        on_card(&mut running, act);
    }
    assert_eq!(host(&running).answers().len(), 0);
    on_card(&mut running, pick(1, 0));
    on_card(&mut running, write(1, "water"));
    assert!(card(&running).draft.answers[1].picked.is_empty());
    on_card(&mut running, pick(1, 1));
    assert_eq!(card(&running).draft.answers[1].text, "");
    on_card(&mut running, RequestAct::SendAnswers);
    let answer = &host(&running).answers()[0];
    assert_eq!(
        answer["answers"],
        json!([
            {"selected": ["Apple", "Ban\u{202e}ana"], "text": "kiwi"},
            {"selected": ["Coffee"]},
        ])
    );
    assert!(running.state().request().is_none());
}

#[test]
fn answers_you_have_not_sent_stay_while_you_look_at_another_chat() {
    let mut running = waiting();
    shows(&mut running, questions("q", "t1", two_questions()));
    on_card(&mut running, pick(0, 1));
    on_card(&mut running, write(0, "kiwi"));
    on_card(&mut running, RequestAct::ShowQuestion(1));
    let draft = card(&running).draft.clone();
    running.apply(Action::OpenChat(running.key("Release notes")));
    running.apply(Action::OpenChat(running.key("Refund retries")));
    assert!(card(&running).draft == draft);
    assert_eq!(card(&running).draft.question, 1);
    shows(
        &mut running,
        questions(
            "q",
            "t1",
            json!([{"question": "Now what?", "options": [], "multi_select": false}]),
        ),
    );
    assert_eq!(card(&running).draft.question, 0);
    assert_eq!(card(&running).draft.answers[0].text, "");
}

#[test]
fn questions_can_be_talked_over_first_when_the_agent_allows_it() {
    let mut running = waiting();
    shows(&mut running, questions("q", "t1", two_questions()));
    on_card(&mut running, RequestAct::Discuss);
    assert_eq!(host(&running).answers()[0]["action"], "discuss");

    let mut request = questions("r", "t1", two_questions());
    request["question"]["discuss_available"] = false.into();
    shows(&mut running, request);
    on_card(&mut running, RequestAct::Discuss);
    assert_eq!(host(&running).answers().len(), 1);
}

#[test]
fn some_requests_can_only_be_answered_in_the_terminal() {
    let mut only_there = questions("q", "t1", two_questions());
    only_there["question"]["terminal_only"] = true.into();
    let mut newer = approval("n", "t1", "command", "ls");
    newer["kind"] = "poem".into();
    let nothing_to_pick =
        json!([{"question": "?", "options": [], "multi_select": false, "allow_other": false}]);
    for request in [only_there, newer, questions("e", "t1", nothing_to_pick)] {
        let mut running = waiting();
        shows(&mut running, request);
        assert_eq!(card(&running).hindrance, Some(Hindrance::OnlyInTerminal));
        for act in [pick(0, 0), pick(1, 0), RequestAct::SendAnswers] {
            on_card(&mut running, act);
        }
        assert_eq!(host(&running).answers().len(), 0);
        assert_eq!(status(&running, "Refund retries"), ChatStatus::NeedsYou);
    }
}

#[test]
fn a_read_only_computer_sees_the_request_but_cannot_answer() {
    let mut running = Running::new();
    running.computer.host.terminal().is_read_only();
    running.pair();
    running.computer.host.approve();
    running.settle();
    running
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    asks(&mut running, "a", "cargo test");
    running.wait(WAIT_TO_ANSWER);
    assert_eq!(command(&running), "cargo test");
    assert_eq!(card(&running).hindrance, Some(Hindrance::ReadOnly));
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    assert_eq!(decisions(&running), [""; 0]);
}

#[test]
fn a_lost_line_keeps_the_request_but_takes_no_answer() {
    let mut running = asked_to("cargo test");
    running.computer.host.goes_offline();
    running.wait(2);
    assert_eq!(card(&running).hindrance, Some(Hindrance::Offline));
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    assert!(!card(&running).is_sending());
    host(&running).closes("a", "gone");
    running.computer.host.comes_back();
    running.finish_retries();
    running.finish_retries();
    assert!(running.state().request().is_none());
    assert_eq!(decisions(&running), [""; 0]);
}

#[test]
fn a_chat_that_waits_without_a_request_says_where_to_look() {
    for (features, look) in [
        (&REQUEST_FEATURES[..], LookElsewhere::Terminal),
        (&REQUEST_FEATURES[..3], LookElsewhere::UpdateHost),
        (&[], LookElsewhere::UpdateHost),
    ] {
        let mut running = Running::new();
        host(&running).can_only(features);
        running.pair();
        running.computer.host.approve();
        running.settle();
        let blocked = FakeChat::new("t1", "Refund retries").status("blocked");
        running.computer.host.shows([blocked]);
        running.settle();
        running.apply(Action::OpenChat(running.key("Refund retries")));
        assert_eq!(status(&running, "Refund retries"), ChatStatus::NeedsYou);
        running.wait(6);
        assert_eq!(running.state().look_elsewhere(), Some(look));
        let working = FakeChat::new("t1", "Refund retries").status("working");
        running.computer.host.shows([working]);
        running.settle();
        assert_eq!(running.state().look_elsewhere(), None);
    }
}

#[test]
fn a_chat_you_just_answered_does_not_ask_for_you_until_the_list_catches_up() {
    let mut running = waiting();
    let blocked = FakeChat::new("t1", "Refund retries").status("blocked");
    running.computer.host.shows([blocked]);
    asks(&mut running, "a", "cargo test");
    running.wait(WAIT_TO_ANSWER);
    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    assert_eq!(status(&running, "Refund retries"), ChatStatus::Working);
    assert_eq!(running.state().look_elsewhere(), None);
    running.wait(6);
    assert_eq!(status(&running, "Refund retries"), ChatStatus::NeedsYou);
    assert_eq!(
        running.state().look_elsewhere(),
        Some(LookElsewhere::Terminal)
    );
}

#[test]
fn a_request_arrives_while_the_terminal_is_open_without_closing_it() {
    let mut running = waiting();
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowTerminal));
    asks(&mut running, "a", "cargo test");
    running.wait(WAIT_TO_ANSWER);
    assert!(running.state().terminal().is_some());
    assert_eq!(status(&running, "Refund retries"), ChatStatus::NeedsYou);
    assert!(!card(&running).can_answer());
    running.apply(Action::InView(Viewer::Main, ViewAct::ShowConversation));
    assert!(!card(&running).can_answer());
    running.wait(WAIT_TO_ANSWER);
    assert!(card(&running).can_answer());
}

#[test]
fn what_was_asked_and_answered_stays_out_of_settings_and_debug_text() {
    let mut running = asked_to("secret-command");
    on_card(&mut running, RequestAct::StartNote(Verdict::Deny));
    let key = card(&running).key;
    let writing = Action::OnRequest(key, RequestAct::WriteNote(typed("secret-reason")));
    let mut told = format!("{writing:?}");
    let on_the_screen = on_screen(&json!({
        "question": "secret-ask", "summary": "secret-summary", "content": ["secret-line"],
        "note": "secret-remark",
    }));
    assert!(on_the_screen.state().request().is_some());
    told += &format!("{:?}{}", on_the_screen.state(), on_the_screen.settings());
    running.apply(writing);
    told += &format!("{:?}", running.state());
    on_card(&mut running, RequestAct::SendNote);
    let secret = json!([{"question": "secret-question", "multi_select": false, "options": [
        {"label": "secret-label", "description": "secret-note", "preview": "secret-preview"},
    ]}]);
    shows(&mut running, questions("q", "t1", secret));
    on_card(&mut running, write(0, "secret-answer"));
    told += &format!("{:?}", running.state());
    on_card(&mut running, RequestAct::SendAnswers);
    let other = running.key("Release notes");
    running.apply(Action::OpenChat(other));
    told += &running.settings();
    assert!(!told.contains("secret"), "{told}");
}

fn suggested(suggestion: &Value) -> Value {
    json!([{"index": 0, "suggestion_json": suggestion.to_string()}])
}

#[test]
fn a_choice_without_words_tells_everything_it_allows_and_for_how_long() {
    let rule = |destination| {
        json!({"type": "addRules", "behavior": "allow", "destination": destination,
            "rules": [{"toolName": "Bash", "ruleContent": "cargo test:*"}, {"toolName": "Read"}]})
    };
    let mode =
        |mode, destination| json!({"type": "setMode", "mode": mode, "destination": destination});
    let folders = |destination| {
        json!({"type": "addDirectories", "directories": ["/work/a", "/work/b"],
            "destination": destination})
    };
    type Case<'a> = (Value, &'a str, &'a [&'a str], &'a str, &'a [&'a str]);
    let cases: [Case; 12] = [
        (
            rule("session"),
            "Allow in This Chat",
            &[
                "In this chat, Bash won’t ask again for: cargo test:*",
                "In this chat, Read won’t ask again, whatever it does.",
            ],
            "這個聊天都允許",
            &[
                "這個聊天裡，Bash 做這件事不再問你：cargo test:*",
                "這個聊天裡，Read 不管做什麼都不再問你。",
            ],
        ),
        (
            rule("localSettings"),
            "Always Allow in This Project",
            &[
                "In this project from now on, Bash won’t ask again for: cargo test:*",
                "In this project from now on, Read won’t ask again, whatever it does.",
            ],
            "這個專案以後都允許",
            &[
                "這個專案以後，Bash 做這件事不再問你：cargo test:*",
                "這個專案以後，Read 不管做什麼都不再問你。",
            ],
        ),
        (
            rule("userSettings"),
            "Always Allow in Every Project",
            &[
                "In every project from now on, Bash won’t ask again for: cargo test:*",
                "In every project from now on, Read won’t ask again, whatever it does.",
            ],
            "所有專案以後都允許",
            &[
                "所有專案以後，Bash 做這件事不再問你：cargo test:*",
                "所有專案以後，Read 不管做什麼都不再問你。",
            ],
        ),
        (
            mode("acceptEdits", "session"),
            "Allow in This Chat",
            &["In this chat, files can be changed without asking you."],
            "這個聊天都允許",
            &["這個聊天裡，修改檔案不再問你。"],
        ),
        (
            mode("acceptEdits", "projectSettings"),
            "Always Allow in This Project",
            &["In this project from now on, files can be changed without asking you."],
            "這個專案以後都允許",
            &["這個專案以後，修改檔案不再問你。"],
        ),
        (
            mode("acceptEdits", "userSettings"),
            "Always Allow in Every Project",
            &["In every project from now on, files can be changed without asking you."],
            "所有專案以後都允許",
            &["所有專案以後，修改檔案不再問你。"],
        ),
        (
            mode("bypassPermissions", "session"),
            "Allow Everything in This Chat",
            &[
                "In this chat, the agent can do anything without asking you, even run commands and delete files.",
            ],
            "這個聊天什麼都允許",
            &["這個聊天裡，Agent 做任何事都不再問你，包括執行指令和刪除檔案。"],
        ),
        (
            mode("bypassPermissions", "projectSettings"),
            "Always Allow Everything in This Project",
            &[
                "In this project from now on, the agent can do anything without asking you, even run commands and delete files.",
            ],
            "這個專案以後什麼都允許",
            &["這個專案以後，Agent 做任何事都不再問你，包括執行指令和刪除檔案。"],
        ),
        (
            mode("bypassPermissions", "userSettings"),
            "Always Allow Everything in Every Project",
            &[
                "In every project from now on, the agent can do anything without asking you, even run commands and delete files.",
            ],
            "所有專案以後什麼都允許",
            &["所有專案以後，Agent 做任何事都不再問你，包括執行指令和刪除檔案。"],
        ),
        (
            folders("session"),
            "Allow in This Chat",
            &[
                "In this chat, the agent can use this folder: /work/a",
                "In this chat, the agent can use this folder: /work/b",
            ],
            "這個聊天都允許",
            &[
                "這個聊天裡，Agent 可以使用這個資料夾：/work/a",
                "這個聊天裡，Agent 可以使用這個資料夾：/work/b",
            ],
        ),
        (
            folders("projectSettings"),
            "Always Allow in This Project",
            &[
                "In this project from now on, the agent can use this folder: /work/a",
                "In this project from now on, the agent can use this folder: /work/b",
            ],
            "這個專案以後都允許",
            &[
                "這個專案以後，Agent 可以使用這個資料夾：/work/a",
                "這個專案以後，Agent 可以使用這個資料夾：/work/b",
            ],
        ),
        (
            folders("userSettings"),
            "Always Allow in Every Project",
            &[
                "In every project from now on, the agent can use this folder: /work/a",
                "In every project from now on, the agent can use this folder: /work/b",
            ],
            "所有專案以後都允許",
            &[
                "所有專案以後，Agent 可以使用這個資料夾：/work/a",
                "所有專案以後，Agent 可以使用這個資料夾：/work/b",
            ],
        ),
    ];
    for (suggestion, label, told, chinese_label, chinese) in cases {
        let running = with_options(suggested(&suggestion));
        let choice = asked(&running).choices.first().expect("選項");
        let (english, hant) = (Language::English, Language::TraditionalChinese);
        assert_eq!(choice.label(english), label, "{suggestion}");
        assert_eq!(choice.label(hant), chinese_label, "{suggestion}");
        assert_eq!(choice.told(english), told, "{suggestion}");
        assert_eq!(choice.told(hant), chinese, "{suggestion}");
        assert!(choice.is_remembered);
        assert_eq!(
            choice.allows_anything(),
            suggestion["mode"] == "bypassPermissions"
        );
        assert!(!asked(&running).has_unexplained_choices);
    }
}

#[test]
fn a_choice_that_cannot_be_told_in_full_is_left_to_the_terminal() {
    let hidden = "/work/\u{202e}a";
    for suggestion in [
        json!({"type": "setMode", "mode": "newMode", "destination": "session"}),
        json!({"type": "setMode", "mode": "plan", "destination": "session"}),
        json!({"type": "addDirectories", "directories": ["/work/b", hidden], "destination": "session"}),
        json!({"type": "removeRules"}),
    ] {
        let mut running = with_options(suggested(&suggestion));
        assert!(asked(&running).choices.is_empty(), "{suggestion}");
        assert!(asked(&running).has_unexplained_choices, "{suggestion}");
        on_card(&mut running, RequestAct::Answer(Verdict::Choose(0)));
        assert_eq!(decisions(&running), [""; 0]);
    }
}

#[test]
fn an_agent_you_just_answered_can_be_stopped_before_the_list_catches_up() {
    let mut running = waiting();
    let listed = |running: &mut Running, status| {
        let chat = FakeChat::new("t1", "Refund retries").status(status);
        running.computer.host.shows([chat]);
        running.settle();
    };
    listed(&mut running, "blocked");
    asks(&mut running, "a", "cargo test");
    running.wait(WAIT_TO_ANSWER);
    let chat = running.key("Refund retries");
    running.apply(Action::Stop(chat.clone()));
    assert_eq!(running.computer.host.agent().stops(), 0);

    on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
    assert_eq!(status(&running, "Refund retries"), ChatStatus::Working);
    let agent = running.computer.host.clone();
    agent.agent().stops_with("blocked", None, None);
    running.apply(Action::Stop(chat.clone()));
    assert_eq!(agent.agent().stops(), 1);
    let waits = Stopping::Told(StopTold::NeedsAnswer);
    assert_eq!(running.state().composer().stopping, waits);

    listed(&mut running, "working");
    assert_eq!(running.state().composer().stopping, Stopping::Ready);
    agent.agent().stops_with("stopped", None, None);
    running.apply(Action::Stop(chat));
    let stopped = Stopping::Told(StopTold::Stopped { still_running: 0 });
    assert_eq!(running.state().composer().stopping, stopped);
}

#[test]
fn every_letter_that_shows_nothing_keeps_an_action_from_being_allowed() {
    for letter in [
        '\u{ad}',
        '\u{34f}',
        '\u{115f}',
        '\u{17b4}',
        '\u{180e}',
        '\u{200b}',
        '\u{200c}',
        '\u{200d}',
        '\u{2060}',
        '\u{2065}',
        '\u{3164}',
        '\u{fe00}',
        '\u{fe0f}',
        '\u{ffa0}',
        '\u{fff0}',
        '\u{1d173}',
        '\u{e0001}',
        '\u{e0061}',
        '\u{e0100}',
    ] {
        let running = asked_to(&format!("ls{letter} -la"));
        let hidden = letter.escape_unicode();
        assert!(asked(&running).hid_letters, "{hidden}");
        assert!(!asked(&running).can_allow_once, "{hidden}");
    }
}

#[test]
fn emoji_are_not_mistaken_for_hidden_letters() {
    let scotland = "\u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}";
    for emoji in [
        "\u{2764}\u{fe0f}",
        "1\u{fe0f}\u{20e3}",
        "\u{1f44d}\u{1f3fd}",
        "\u{1f469}\u{200d}\u{1f469}\u{200d}\u{1f467}",
        "\u{1f469}\u{1f3fd}\u{200d}\u{1f4bb}",
        "\u{1f3f3}\u{fe0f}\u{200d}\u{1f308}",
        "\u{1f1f9}\u{1f1fc}",
        scotland,
    ] {
        let running = asked_to(&format!("echo {emoji}"));
        assert_eq!(command(&running), format!("echo {emoji}"));
        assert!(!asked(&running).hid_letters, "{emoji}");
        assert!(asked(&running).can_allow_once, "{emoji}");
    }
}

#[test]
fn letters_that_belong_to_emoji_are_hidden_anywhere_else() {
    let not_a_country = "\u{1f3f4}\u{e0072}\u{e006d}\u{e007f}";
    for text in [
        "\u{2764}\u{fe0f}\u{fe0f}",
        "1\u{fe0f}",
        "\u{1f469}\u{200d}rm",
        "a\u{200d}\u{1f469}",
        "\u{1f469}\u{200d}\u{200d}\u{1f467}",
        "\u{1f469}\u{e0067}\u{e0062}",
        not_a_country,
    ] {
        let running = asked_to(&format!("echo {text}"));
        assert!(asked(&running).hid_letters, "{}", text.escape_unicode());
    }
}

#[test]
fn a_choice_whose_explanation_hides_letters_is_left_to_the_terminal() {
    let choices = |description: &str| {
        json!([{"index": 0, "suggestion_json": "{}", "label": "Yes, always",
            "description": description, "semantic": "allow", "persistent": true}])
    };
    let mut running = with_options(choices("Only in this folder"));
    assert_eq!(asked(&running).choices.len(), 1);
    host(&running).closes("a", "answered_on_terminal");
    running.settle();
    let running = with_options(choices("Only in this folder\u{3164}\u{202e}"));
    assert!(asked(&running).choices.is_empty());
    assert!(asked(&running).has_unexplained_choices);
}

#[test]
fn an_agent_already_back_at_work_does_not_send_you_elsewhere() {
    for features in [&REQUEST_FEATURES[..], &REQUEST_FEATURES[..3]] {
        let mut running = Running::new();
        host(&running).can_only(features);
        running.pair();
        running.computer.host.approve();
        running.settle();
        let lists = |running: &mut Running, status| {
            let chat = FakeChat::new("t1", "Refund retries").status(status);
            running.computer.host.shows([chat]);
            running.settle();
        };
        lists(&mut running, "blocked");
        running.apply(Action::OpenChat(running.key("Refund retries")));
        asks(&mut running, "a", "cargo test");
        lists(&mut running, "working");
        host(&running).closes("a", "answered_on_terminal");
        running.settle();
        running.wait(6);
        assert_eq!(status(&running, "Refund retries"), ChatStatus::Working);
        assert_eq!(running.state().look_elsewhere(), None);

        lists(&mut running, "blocked");
        assert_eq!(running.state().look_elsewhere(), None);
        running.wait(6);
        assert!(running.state().look_elsewhere().is_some());
    }
}

#[test]
fn a_read_only_computer_that_loses_the_line_is_told_the_same_thing_everywhere() {
    let mut running = Running::new();
    running.computer.host.terminal().is_read_only();
    running.pair();
    running.computer.host.approve();
    running.settle();
    let chat = FakeChat::new("t1", "Refund retries").status("working");
    running.computer.host.shows([chat]);
    running.settle();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    asks(&mut running, "a", "cargo test");
    running.computer.host.goes_offline();
    running.wait(2);
    assert_eq!(running.state().composer().blocked, Some(Blocked::ReadOnly));
    assert_eq!(card(&running).hindrance, Some(Hindrance::ReadOnly));
}

#[test]
fn nothing_is_answered_while_herdr_is_stopped_or_the_host_is_too_old() {
    for (herdr, blocked, hindrance) in [
        (Herdr::NotRunning, Blocked::Herdr, Hindrance::Herdr),
        (Herdr::NotInstalled, Blocked::Herdr, Hindrance::Herdr),
    ] {
        let mut running = asked_to("cargo test");
        running.computer.host.herdr(herdr);
        running.wait(2);
        assert_eq!(running.state().composer().blocked, Some(blocked));
        assert_eq!(card(&running).hindrance, Some(hindrance));
        assert!(!card(&running).can_answer());
        on_card(&mut running, RequestAct::Answer(Verdict::AllowOnce));
        assert!(!card(&running).is_sending());
        assert_eq!(decisions(&running), [""; 0]);
    }
}
