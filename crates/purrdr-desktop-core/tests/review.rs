use crate::support;

use std::fs;
use std::path::Path;

use purrdr_desktop_core::{
    Action, Blocked, Comment, LineIssue, NotSent, OutgoingStatus, Review, ReviewAct, ReviewBlocked,
    ReviewTold, Step, Typed, Viewer,
};
use purrdr_desktop_testing::{FakeChat, FakeFile, FakeMessage};
use support::Running;
use support::writing::{id, open, opened, outgoing, send, send_again, talking};

const EXPORT: &str = "Sources/CSVExport.swift";
const TESTS: &str = "Tests/CSVExportTests.swift";
const DIFF: &str = "\
@@ -18,4 +18,5 @@ struct CSV
 func row() {
-    old()
+    let day = day()
+    new(day)
 }
 
";
const MOVED: &str = "\
@@ -21,4 +21,5 @@ struct CSV
 func row() {
-    old()
+    let day = day()
+    new(day)
 }
 
";
const REWRITTEN: &str = "\
@@ -18,4 +18,5 @@ struct CSV
 func row() {
-    old()
+    let day = day()
+    newer(day, zone)
 }
 
";
const OLD_LINE: usize = 2;
const NEW_LINE: usize = 4;

fn files(export: &str) -> [FakeFile; 2] {
    [
        FakeFile::new("modified", EXPORT, export),
        FakeFile::new("untracked", TESTS, "@@ -0,0 +1,2 @@\n+one\n+two\n"),
    ]
}

fn becomes(running: &Running, files: impl IntoIterator<Item = FakeFile>) {
    running.computer.host.changes().are("csv-dates", files);
}

fn looking() -> Running {
    let mut running = talking();
    becomes(&running, files(DIFF));
    running.apply(Action::ToggleChatPanel);
    running.apply(Action::OpenDiff(EXPORT.into()));
    running
}

fn on(running: &mut Running, act: ReviewAct) {
    running.apply(Action::OnReview(act));
}

fn comment(running: &mut Running, row: usize, text: &str) {
    on(running, ReviewAct::StartAt(row));
    on(running, ReviewAct::Write(Typed::new(text)));
    on(running, ReviewAct::Save);
}

fn commented() -> Running {
    let mut running = looking();
    comment(&mut running, NEW_LINE, "Use UTC.");
    running
}

fn review(running: &Running) -> &Review {
    running.state().review()
}

fn only(running: &Running) -> &Comment {
    let [comment] = &*review(running).comments else {
        panic!("應該只有一則評論");
    };
    comment
}

fn texts(running: &Running) -> Vec<&str> {
    let comments = review(running).comments.iter();
    comments.map(|comment| &*comment.text).collect()
}

fn prompts(running: &Running) -> Vec<String> {
    running.computer.host.agent().prompts()
}

fn try_to_send(running: &mut Running) {
    on(running, ReviewAct::List);
    on(running, ReviewAct::Send);
}

#[test]
fn a_comment_stays_with_its_line_while_files_are_switched() {
    let mut running = commented();
    let kept = only(&running);
    assert_eq!((&*kept.path, kept.line.number()), (EXPORT, Some(20)));
    assert_eq!(&*kept.text, "Use UTC.");
    assert_eq!(review(&running).here, [(kept.id, Some(NEW_LINE))]);

    running.apply(Action::StepFile(Step::Next));
    assert_eq!(texts(&running), ["Use UTC."]);
    assert!(review(&running).here.is_empty());
    comment(&mut running, 1, "Say more.");
    assert_eq!(texts(&running), ["Use UTC.", "Say more."]);
    assert_eq!(review(&running).files(), 2);
    assert_eq!(review(&running).count_in(EXPORT), 1);

    running.apply(Action::LeavePage);
    open(&mut running, "Release notes");
    assert_eq!(texts(&running), [""; 0]);
    open(&mut running, "Refund retries");
    assert_eq!(texts(&running), ["Use UTC.", "Say more."]);
}

#[test]
fn a_comment_being_written_is_kept_only_once_it_is_saved() {
    let mut running = looking();
    on(&mut running, ReviewAct::StartAt(NEW_LINE));
    on(&mut running, ReviewAct::Write(Typed::new("Use")));
    let editing = review(&running).editing.as_ref().expect("正在寫的評論");
    assert_eq!((&*editing.text, editing.at), ("Use", Some(NEW_LINE)));
    assert!(review(&running).comments.is_empty());
    on(&mut running, ReviewAct::Cancel);
    assert_eq!(review(&running).editing, None);
    assert!(review(&running).comments.is_empty());

    comment(&mut running, NEW_LINE, "   ");
    assert!(review(&running).comments.is_empty());
}

#[test]
fn starting_another_comment_keeps_the_one_being_written() {
    let mut running = looking();
    on(&mut running, ReviewAct::StartAt(NEW_LINE));
    on(&mut running, ReviewAct::Write(Typed::new("Use UTC.")));
    on(&mut running, ReviewAct::StartAt(OLD_LINE));
    assert_eq!(texts(&running), ["Use UTC."]);
    let editing = review(&running).editing.as_ref();
    assert_eq!(editing.and_then(|editing| editing.at), Some(OLD_LINE));
}

#[test]
fn a_line_has_one_comment_that_can_be_changed_and_deleted() {
    let mut running = commented();
    let first = only(&running).id;
    on(&mut running, ReviewAct::StartAt(NEW_LINE));
    let editing = review(&running).editing.as_ref().expect("正在改的評論");
    assert_eq!((editing.id, &*editing.text), (Some(first), "Use UTC."));
    on(
        &mut running,
        ReviewAct::Write(Typed::new("Use local time.")),
    );
    on(&mut running, ReviewAct::Save);
    assert_eq!(texts(&running), ["Use local time."]);

    on(&mut running, ReviewAct::Edit(first));
    on(&mut running, ReviewAct::Cancel);
    assert_eq!(texts(&running), ["Use local time."]);
    on(&mut running, ReviewAct::Delete(first));
    assert!(review(&running).comments.is_empty());
}

#[test]
fn only_lines_can_be_commented_on() {
    let mut running = looking();
    on(&mut running, ReviewAct::StartAt(0));
    assert_eq!(review(&running).editing, None);
    on(&mut running, ReviewAct::StartAt(99));
    assert_eq!(review(&running).editing, None);
}

#[test]
fn reloading_keeps_a_comment_being_written() {
    let mut running = looking();
    on(&mut running, ReviewAct::StartAt(NEW_LINE));
    on(&mut running, ReviewAct::Write(Typed::new("Use UTC.")));
    becomes(&running, files(REWRITTEN));
    running.apply(Action::ReloadChanges);
    let editing = review(&running).editing.as_ref().expect("正在寫的評論");
    assert_eq!((&*editing.text, editing.at), ("Use UTC.", None));
}

#[test]
fn every_comment_goes_as_one_message_in_the_order_of_the_files() {
    let mut running = looking();
    running.apply(Action::OpenDiff(TESTS.into()));
    comment(&mut running, 2, "Also test leap years.");
    running.apply(Action::OpenDiff(EXPORT.into()));
    comment(&mut running, NEW_LINE, "Use UTC.");
    comment(&mut running, OLD_LINE, "Why was this wrong?");

    on(&mut running, ReviewAct::List);
    assert!(review(&running).is_listed);
    assert!(prompts(&running).is_empty());
    on(&mut running, ReviewAct::Send);
    let message = "\
Sources/CSVExport.swift:19
> -    old()
Why was this wrong?

Sources/CSVExport.swift:20
> +    new(day)
Use UTC.

Tests/CSVExportTests.swift:2
> +two
Also test leap years.";
    assert_eq!(prompts(&running), [message]);
    assert_eq!(review(&running), &Review::default());
}

#[test]
fn closing_the_list_sends_nothing() {
    let mut running = commented();
    on(&mut running, ReviewAct::List);
    on(&mut running, ReviewAct::Close);
    assert!(!review(&running).is_listed);
    assert_eq!(texts(&running), ["Use UTC."]);
    assert!(prompts(&running).is_empty());
}

#[test]
fn a_line_that_only_moved_is_sent_with_its_new_number() {
    let mut running = commented();
    becomes(&running, files(MOVED));
    try_to_send(&mut running);
    let sent = "Sources/CSVExport.swift:23\n> +    new(day)\nUse UTC.";
    assert_eq!(prompts(&running), [sent]);
}

#[test]
fn a_changed_line_is_pointed_out_and_nothing_is_sent() {
    let mut running = commented();
    becomes(&running, files(REWRITTEN));
    try_to_send(&mut running);
    assert!(prompts(&running).is_empty());
    let now = "    newer(day, zone)".to_owned();
    let changed = LineIssue::Changed { now: Some(now) };
    assert!(only(&running).issue == Some(changed));
    assert!(review(&running).is_listed);
    assert_eq!(review(&running).undecided, 1);

    on(&mut running, ReviewAct::SendAsIs);
    let sent = "Sources/CSVExport.swift (originally line 20)\n> +    new(day)\nUse UTC.";
    assert_eq!(prompts(&running), [sent]);
}

#[test]
fn a_changed_line_can_be_settled_by_editing_its_comment() {
    let mut running = commented();
    becomes(&running, files(REWRITTEN));
    try_to_send(&mut running);
    let id = only(&running).id;
    on(&mut running, ReviewAct::Edit(id));
    on(&mut running, ReviewAct::Write(Typed::new("Keep UTC.")));
    on(&mut running, ReviewAct::Save);
    assert_eq!(review(&running).undecided, 0);
    on(&mut running, ReviewAct::Send);
    assert_eq!(prompts(&running).len(), 1);
}

#[test]
fn sending_as_is_covers_only_what_was_pointed_out() {
    let mut running = commented();
    running.apply(Action::OpenDiff(TESTS.into()));
    becomes(&running, files(REWRITTEN));
    try_to_send(&mut running);
    on(&mut running, ReviewAct::Close);
    comment(&mut running, 1, "Say more.");
    let changed = "@@ -0,0 +1,2 @@\n+uno\n+two\n";
    let now = [
        FakeFile::new("modified", EXPORT, REWRITTEN),
        FakeFile::new("untracked", TESTS, changed),
    ];
    becomes(&running, now);
    on(&mut running, ReviewAct::List);
    assert_eq!(review(&running).undecided, 1);
    on(&mut running, ReviewAct::SendAsIs);
    assert!(prompts(&running).is_empty());
    let pointed_out = review(&running).comments.iter();
    let pointed_out = pointed_out.filter(|comment| comment.needs_decision);
    let pointed_out: Vec<_> = pointed_out.map(|comment| &*comment.text).collect();
    assert_eq!(pointed_out, ["Say more."]);

    on(&mut running, ReviewAct::SendAsIs);
    let sent = "\
Sources/CSVExport.swift (originally line 20)
> +    new(day)
Use UTC.

Tests/CSVExportTests.swift (originally line 1)
> +one
Say more.";
    assert_eq!(prompts(&running), [sent]);
}

#[test]
fn an_unreadable_file_is_sent_as_is_only_when_told_to() {
    let mut running = commented();
    let too_large = FakeFile::omitted("modified", EXPORT, "too_large");
    becomes(&running, [too_large]);
    try_to_send(&mut running);
    on(&mut running, ReviewAct::Send);
    assert!(prompts(&running).is_empty());
    assert_eq!(review(&running).undecided, 1);
    on(&mut running, ReviewAct::SendAsIs);
    assert_eq!(prompts(&running).len(), 1);
}

#[test]
fn a_changed_line_stays_settled_when_the_file_cannot_be_read() {
    let mut running = commented();
    becomes(&running, files(REWRITTEN));
    try_to_send(&mut running);
    let id = only(&running).id;
    on(&mut running, ReviewAct::Edit(id));
    on(&mut running, ReviewAct::Write(Typed::new("Keep UTC.")));
    on(&mut running, ReviewAct::Save);
    let too_large = FakeFile::omitted("modified", EXPORT, "too_large");
    becomes(&running, [too_large]);
    on(&mut running, ReviewAct::Send);
    let sent = "Sources/CSVExport.swift (originally line 20)\n> +    new(day)\nKeep UTC.";
    assert_eq!(prompts(&running), [sent]);
}

#[test]
fn looking_at_a_comment_without_changing_it_settles_nothing() {
    let mut running = commented();
    becomes(&running, files(REWRITTEN));
    try_to_send(&mut running);
    let id = only(&running).id;
    on(&mut running, ReviewAct::Edit(id));
    on(&mut running, ReviewAct::Close);
    assert_eq!(review(&running).undecided, 1);
    try_to_send(&mut running);
    assert!(prompts(&running).is_empty());
}

#[test]
fn a_deleted_file_that_is_still_deleted_is_not_called_gone() {
    let deleted = "@@ -1,2 +0,0 @@\n-one\n-two\n";
    let expected = [
        ("binary", LineIssue::Changed { now: None }),
        ("too_large", LineIssue::Unreadable),
    ];
    for (left_out, issue) in expected {
        let mut running = talking();
        becomes(&running, [FakeFile::new("deleted", EXPORT, deleted)]);
        running.apply(Action::ToggleChatPanel);
        running.apply(Action::OpenDiff(EXPORT.into()));
        comment(&mut running, 1, "Keep this.");
        becomes(&running, [FakeFile::omitted("deleted", EXPORT, left_out)]);
        try_to_send(&mut running);
        assert_eq!(only(&running).issue, Some(issue), "{left_out}");
    }
}

#[test]
fn a_settled_line_that_changes_once_more_is_pointed_out_again() {
    let mut running = commented();
    becomes(&running, files(REWRITTEN));
    try_to_send(&mut running);
    let id = only(&running).id;
    on(&mut running, ReviewAct::Edit(id));
    on(&mut running, ReviewAct::Write(Typed::new("Keep UTC.")));
    on(&mut running, ReviewAct::Save);
    becomes(&running, files(&REWRITTEN.replace("zone", "place")));
    on(&mut running, ReviewAct::Send);
    assert!(prompts(&running).is_empty());
    assert_eq!(review(&running).undecided, 1);
}

#[test]
fn deleting_the_changed_one_lets_the_others_go() {
    let mut running = commented();
    running.apply(Action::OpenDiff(TESTS.into()));
    comment(&mut running, 1, "Say more.");
    becomes(&running, files(REWRITTEN));
    try_to_send(&mut running);
    assert_eq!(review(&running).undecided, 1);
    let changed = review(&running).comments[0].id;
    on(&mut running, ReviewAct::Delete(changed));
    on(&mut running, ReviewAct::Send);
    let sent = "Tests/CSVExportTests.swift:1\n> +one\nSay more.";
    assert_eq!(prompts(&running), [sent]);
}

#[test]
fn a_file_that_is_gone_or_cannot_be_read_is_pointed_out() {
    let gone = [FakeFile::new("untracked", TESTS, "@@ -0,0 +1 @@\n+one\n")];
    let deleted = [FakeFile::new("deleted", EXPORT, "@@ -1 +0,0 @@\n-one\n")];
    let too_large = [FakeFile::omitted("modified", EXPORT, "too_large")];
    let binary = [FakeFile::omitted("modified", EXPORT, "binary")];
    let expected = [
        (gone, LineIssue::FileGone),
        (deleted, LineIssue::FileGone),
        (too_large, LineIssue::Unreadable),
        (binary, LineIssue::Changed { now: None }),
    ];
    for (now, issue) in expected {
        let mut running = commented();
        becomes(&running, now);
        try_to_send(&mut running);
        assert!(prompts(&running).is_empty());
        assert_eq!(only(&running).issue, Some(issue));
    }
}

#[test]
fn a_line_that_looks_like_others_is_not_guessed() {
    let twice = "@@ -1,0 +1,3 @@\n+a\n+same()\n+b\n@@ -9,0 +12,3 @@\n+c\n+same()\n+d\n";
    let moved = "@@ -1,0 +2,3 @@\n+a\n+same()\n+b\n@@ -9,0 +13,3 @@\n+c\n+same()\n+d\n";
    let mut running = looking();
    becomes(&running, [FakeFile::new("modified", EXPORT, twice)]);
    running.apply(Action::ReloadChanges);
    comment(&mut running, 2, "Which one?");
    becomes(&running, [FakeFile::new("modified", EXPORT, moved)]);
    try_to_send(&mut running);
    assert!(prompts(&running).is_empty());
    assert_eq!(review(&running).undecided, 1);
}

#[test]
fn changing_a_comment_while_the_lines_are_checked_stops_the_sending() {
    let mut running = commented();
    running.computer.host.holds("git.diff");
    try_to_send(&mut running);
    assert!(review(&running).is_checking);
    let id = only(&running).id;
    on(&mut running, ReviewAct::Edit(id));
    assert!(!review(&running).is_checking);
    running.computer.host.answers_again("git.diff");
    running.settle();
    assert!(prompts(&running).is_empty());
    assert_eq!(texts(&running), ["Use UTC."]);
}

#[test]
fn losing_the_line_while_checking_stops_the_sending() {
    let mut running = commented();
    running.computer.host.holds("git.diff");
    try_to_send(&mut running);
    running.computer.host.goes_offline();
    running.settle();
    let shown = review(&running);
    assert!(!shown.is_checking);
    assert_eq!(shown.blocked, Some(ReviewBlocked::Chat(Blocked::Offline)));
    assert!(!shown.may_send());
    assert!(shown.may_write());
    assert_eq!(texts(&running), ["Use UTC."]);
}

#[test]
fn comments_stay_until_they_are_known_to_have_arrived() {
    let mut running = commented();
    running.computer.host.agent().holds_answers();
    try_to_send(&mut running);
    assert_eq!(review(&running).told, Some(ReviewTold::Sending));
    assert!(!review(&running).is_listed);
    assert!(!review(&running).may_send());
    assert_eq!(texts(&running), ["Use UTC."]);
    running.computer.host.agent().answers();
    running.settle();
    assert_eq!(review(&running), &Review::default());
}

#[test]
fn the_list_closes_as_soon_as_every_comment_has_arrived() {
    let mut running = commented();
    let host = running.computer.host.clone();
    host.agent()
        .refuses("herdr_error", Some("agent_prompt_blocked"));
    try_to_send(&mut running);
    on(&mut running, ReviewAct::List);
    assert!(review(&running).is_listed);
    host.agent().accepts();
    let text = running.state().composer().outgoing[0].text.to_string();
    send_again(&mut running, &text);
    assert!(texts(&running).is_empty());
    assert!(!review(&running).is_listed);
}

#[test]
fn the_list_does_not_open_while_its_comments_are_being_sent() {
    let mut running = commented();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    try_to_send(&mut running);
    on(&mut running, ReviewAct::List);
    assert_eq!(review(&running).told, Some(ReviewTold::Sending));
    assert!(!review(&running).is_listed);
    host.agent().answers();
    running.settle();
    assert_eq!(review(&running), &Review::default());
}

#[test]
fn a_lost_connection_while_sending_delivers_the_comments_once() {
    let mut running = commented();
    let host = running.computer.host.clone();
    host.agent().holds_answers();
    try_to_send(&mut running);
    host.goes_offline();
    running.settle();
    assert_eq!(review(&running).told, Some(ReviewTold::Sending));
    assert_eq!(texts(&running), ["Use UTC."]);
    host.agent().answers_at_once();
    host.comes_back();
    running.wait(30);
    assert_eq!(host.agent().prompts().len(), 1);
    assert_eq!(review(&running), &Review::default());
}

#[test]
fn an_unknown_outcome_keeps_the_comments_and_sends_nothing_again() {
    let mut running = commented();
    let host = running.computer.host.clone();
    host.agent().refuses("request_interrupted", None);
    try_to_send(&mut running);
    assert_eq!(review(&running).told, Some(ReviewTold::Unsure));
    assert_eq!(texts(&running), ["Use UTC."]);
    let asked = host.agent().times_asked();
    host.agent().accepts();
    host.goes_offline();
    running.settle();
    host.comes_back();
    running.finish_retries();
    running.settle();
    assert_eq!(running.computer.host.agent().times_asked(), asked);
    assert_eq!(review(&running).told, Some(ReviewTold::Unsure));

    try_to_send(&mut running);
    assert_eq!(running.computer.host.agent().times_asked(), asked + 1);
    assert!(outgoing(&running).len() <= 1);
    assert_eq!(review(&running), &Review::default());
}

#[test]
fn a_refused_message_keeps_the_comments_with_the_reason() {
    let mut running = commented();
    let agent = running.computer.host.clone();
    agent
        .agent()
        .refuses("herdr_error", Some("agent_prompt_blocked"));
    try_to_send(&mut running);
    let told = review(&running).told;
    assert!(matches!(told, Some(ReviewTold::NotSent(_))), "{told:?}");
    assert_ne!(told, Some(ReviewTold::NotSent(NotSent::ReadOnly)));
    assert_eq!(texts(&running), ["Use UTC."]);

    agent.agent().accepts();
    let text = running.state().composer().outgoing[0].text.to_string();
    send_again(&mut running, &text);
    assert_eq!(review(&running), &Review::default());
}

fn refused_then_delivered_while_editing(meanwhile: &str) -> Running {
    let mut running = commented();
    let host = running.computer.host.clone();
    host.agent()
        .refuses("herdr_error", Some("agent_prompt_blocked"));
    try_to_send(&mut running);
    let comment = only(&running).id;
    on(&mut running, ReviewAct::Edit(comment));
    on(&mut running, ReviewAct::Write(Typed::new(meanwhile)));
    host.agent().accepts();
    let text = running.state().composer().outgoing[0].text.to_string();
    send_again(&mut running, &text);
    assert_eq!(prompts(&running), [text]);
    assert!(texts(&running).is_empty());
    running
}

#[test]
fn saving_a_delivered_comment_unchanged_does_not_bring_it_back() {
    for act in [ReviewAct::Save, ReviewAct::List, ReviewAct::Send] {
        let mut running = refused_then_delivered_while_editing("Use UTC.");
        on(&mut running, act);
        assert_eq!(review(&running), &Review::default());
        assert_eq!(prompts(&running).len(), 1);
    }
}

#[test]
fn a_delivered_comment_changed_back_does_not_return() {
    let mut running = refused_then_delivered_while_editing("Use UTC. Please.");
    on(&mut running, ReviewAct::Write(Typed::new("Use UTC.")));
    on(&mut running, ReviewAct::Save);
    assert_eq!(review(&running), &Review::default());
}

#[test]
fn what_is_changed_in_a_delivered_comment_is_not_lost() {
    let mut running = refused_then_delivered_while_editing("Use UTC. Please.");
    on(&mut running, ReviewAct::Save);
    assert_eq!(texts(&running), ["Use UTC. Please."]);
    try_to_send(&mut running);
    let sent = prompts(&running);
    assert_eq!(sent.len(), 2);
    assert!(sent[1].ends_with("Use UTC. Please."));

    let mut running = refused_then_delivered_while_editing("Use UTC.");
    on(
        &mut running,
        ReviewAct::Write(Typed::new("Use local time.")),
    );
    on(&mut running, ReviewAct::Save);
    assert_eq!(texts(&running), ["Use local time."]);
}

#[test]
fn comments_waiting_in_line_are_being_sent_and_are_not_sent_once_more() {
    let mut running = commented();
    let host = running.computer.host.clone();
    host.agent()
        .refuses("herdr_error", Some("agent_prompt_blocked"));
    try_to_send(&mut running);
    let text = running.state().composer().outgoing[0].text.to_string();
    host.agent().accepts();
    host.goes_offline();
    running.finish_retries();
    send(&mut running, "Look at this first");
    send_again(&mut running, &text);
    let waits = (&*text, OutgoingStatus::Queued);
    let first = "Look at this first";
    assert_eq!(outgoing(&running), [(first, OutgoingStatus::Queued), waits]);
    assert_eq!(review(&running).told, Some(ReviewTold::Sending));
    assert!(!review(&running).may_write());
    on(&mut running, ReviewAct::List);
    assert!(!review(&running).is_listed);

    host.agent().holds_answers();
    host.comes_back();
    running.finish_retries();
    let in_order = [(first, OutgoingStatus::Sending), waits];
    assert_eq!(outgoing(&running), in_order);
    assert_eq!(review(&running).blocked, None);
    let waiting = id(&running, &text);
    on(&mut running, ReviewAct::Send);
    assert_eq!(outgoing(&running), in_order);
    assert_eq!(id(&running, &text), waiting);

    host.agent().answers_at_once();
    running.settle();
    assert_eq!(prompts(&running), [first, &text]);
    assert_eq!(review(&running), &Review::default());
}

#[test]
fn a_message_taken_back_from_the_chat_leaves_the_comments() {
    let mut running = commented();
    let host = running.computer.host.clone();
    host.agent()
        .refuses("herdr_error", Some("agent_prompt_blocked"));
    try_to_send(&mut running);
    let text = running.state().composer().outgoing[0].text.to_string();
    let dismiss = Action::DismissOutgoing(opened(&running), id(&running, &text));
    running.apply(dismiss);
    assert_eq!(review(&running).told, None);
    assert_eq!(texts(&running), ["Use UTC."]);
}

#[test]
fn what_is_written_while_sending_is_not_lost() {
    let mut running = commented();
    running.computer.host.agent().holds_answers();
    try_to_send(&mut running);
    comment(&mut running, OLD_LINE, "And this?");
    running.computer.host.agent().answers();
    running.settle();
    assert_eq!(texts(&running), ["And this?"]);
}

#[test]
fn a_watching_computer_cannot_comment_and_is_told_why() {
    let mut running = talking();
    becomes(&running, files(DIFF));
    let host = running.computer.host.clone();
    host.terminal().is_read_only();
    host.goes_offline();
    running.settle();
    host.comes_back();
    running.finish_retries();
    running.settle();
    running.apply(Action::ToggleChatPanel);
    running.apply(Action::OpenDiff(EXPORT.into()));
    let blocked = Some(ReviewBlocked::Chat(Blocked::ReadOnly));
    assert_eq!(review(&running).blocked, blocked);
    assert!(!review(&running).may_write());
    comment(&mut running, NEW_LINE, "Use UTC.");
    assert!(review(&running).comments.is_empty());
}

#[test]
fn comments_are_not_sent_to_another_conversation() {
    let mut running = commented();
    let host = running.computer.host.clone();
    host.writes("t9", [FakeMessage::user("f1", "Start over")]);
    let mut fresh = FakeChat::new("t1", "Refund retries");
    fresh.conversation = "t9-conversation".into();
    host.shows([fresh]);
    running.settle();
    let shown = review(&running);
    assert_eq!(shown.blocked, Some(ReviewBlocked::ConversationChanged));
    assert!(!shown.may_send());
    try_to_send(&mut running);
    assert!(prompts(&running).is_empty());
    assert_eq!(texts(&running), ["Use UTC."]);
}

#[test]
fn a_removed_host_takes_its_comments_along() {
    let mut running = commented();
    let host = opened(&running).host().clone();
    running.apply(Action::RemoveHost(host));
    running.settle();
    assert_eq!(review(&running), &Review::default());
}

#[test]
fn what_is_written_never_reaches_a_log() {
    let mut running = commented();
    on(&mut running, ReviewAct::StartAt(OLD_LINE));
    on(&mut running, ReviewAct::Write(Typed::new("private words")));
    let written = format!("{:?}", review(&running));
    for secret in ["Use UTC", "private words", "new(day)", "CSVExport"] {
        assert!(!written.contains(secret), "{written}");
    }
}

#[test]
fn stopping_while_the_lines_are_checked_decides_nothing() {
    let mut running = commented();
    becomes(&running, files(REWRITTEN));
    try_to_send(&mut running);
    running.computer.host.holds("git.diff");
    on(&mut running, ReviewAct::SendAsIs);
    assert!(review(&running).is_checking);
    assert_eq!(review(&running).undecided, 1);
    on(&mut running, ReviewAct::Close);
    running.computer.host.answers_again("git.diff");
    running.settle();
    try_to_send(&mut running);
    assert!(prompts(&running).is_empty());
    assert_eq!(review(&running).undecided, 1);
}

fn token() -> String {
    ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat()
}

#[test]
fn a_comment_with_a_token_waits_until_it_is_sent_anyway() {
    let mut running = looking();
    comment(&mut running, NEW_LINE, &token());
    try_to_send(&mut running);
    assert!(running.state().found_secrets().is_some());
    assert!(!review(&running).is_checking);
    assert!(prompts(&running).is_empty());

    running.apply(Action::BackToEditing(Viewer::Main));
    assert!(running.state().found_secrets().is_none());
    assert_eq!(texts(&running), [token()]);
    on(&mut running, ReviewAct::Send);
    running.apply(Action::SendAnyway(Viewer::Main));
    assert!(running.state().found_secrets().is_none());
    assert_eq!(prompts(&running).len(), 1);
    assert!(prompts(&running)[0].ends_with(&token()));
}

#[test]
fn a_token_in_the_line_or_in_what_is_being_written_is_found_too() {
    let mut running = looking();
    let line = format!("@@ -0,0 +1 @@\n+{}\n", token());
    becomes(&running, [FakeFile::new("untracked", EXPORT, &line)]);
    running.apply(Action::ReloadChanges);
    comment(&mut running, 1, "Take this out.");
    try_to_send(&mut running);
    assert!(running.state().found_secrets().is_some());

    let mut running = commented();
    let id = only(&running).id;
    on(&mut running, ReviewAct::List);
    on(&mut running, ReviewAct::Edit(id));
    on(&mut running, ReviewAct::Write(Typed::new(token())));
    on(&mut running, ReviewAct::Send);
    assert!(running.state().found_secrets().is_some());
    assert!(prompts(&running).is_empty());
}

#[test]
fn a_changed_line_sent_as_is_is_checked_for_secrets_too() {
    let mut running = looking();
    comment(&mut running, NEW_LINE, &token());
    becomes(&running, files(REWRITTEN));
    try_to_send(&mut running);
    running.apply(Action::SendAnyway(Viewer::Main));
    assert_eq!(review(&running).undecided, 1);
    on(&mut running, ReviewAct::SendAsIs);
    assert!(running.state().found_secrets().is_some());
    assert!(prompts(&running).is_empty());
    running.apply(Action::SendAnyway(Viewer::Main));
    assert_eq!(prompts(&running).len(), 1);
}

#[test]
fn comments_that_cannot_be_sent_are_not_asked_about() {
    let mut running = looking();
    comment(&mut running, NEW_LINE, &token());
    running.computer.host.goes_offline();
    running.settle();
    try_to_send(&mut running);
    assert!(running.state().found_secrets().is_none());
}

fn is_inside(folder: &Path, wanted: &str) -> bool {
    let mut entries = fs::read_dir(folder).expect("資料夾").flatten();
    entries.any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            return is_inside(&path, wanted);
        }
        let kept = fs::read(path).unwrap_or_default();
        String::from_utf8_lossy(&kept).contains(wanted)
    })
}

#[test]
fn comments_are_gone_after_starting_again_and_never_on_disk() {
    let mut running = commented();
    running.wait(5);
    running.desktop.finish_saving();
    assert!(!is_inside(running.computer.folder(), "Use UTC."));
    let mut running = running.reopen();
    running.finish_retries();
    open(&mut running, "Refund retries");
    assert!(review(&running).comments.is_empty());
}

#[test]
fn sending_twice_in_a_row_sends_one_message() {
    let mut running = commented();
    on(&mut running, ReviewAct::List);
    for _ in 0..2 {
        running.desktop.apply(Action::OnReview(ReviewAct::Send));
    }
    running.settle();
    on(&mut running, ReviewAct::Send);
    assert_eq!(prompts(&running).len(), 1);
}

#[test]
fn a_list_emptied_by_deleting_sends_nothing() {
    let mut running = commented();
    on(&mut running, ReviewAct::List);
    let id = only(&running).id;
    on(&mut running, ReviewAct::Delete(id));
    assert!(!review(&running).may_send());
    on(&mut running, ReviewAct::Send);
    on(&mut running, ReviewAct::SendAsIs);
    assert!(prompts(&running).is_empty());
}
