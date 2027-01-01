use crate::support;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use purrdr_desktop_core::{
    Action, ConversationPhase, HostStatus, HostTrouble, Language, PictureSource, Place, RowContent,
    Token, Update, ViewAct, Viewer, opens_outside, path_in_link, told_moment,
};
use purrdr_desktop_testing::{FakeChat, FakeMessage};
use serde_json::{Value, json};
use support::Running;

fn talking(messages: impl IntoIterator<Item = FakeMessage>) -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.writes("t1", messages);
    host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes"),
    ]);
    running.settle();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    running
}

fn numbered(numbers: std::ops::Range<usize>) -> Vec<FakeMessage> {
    numbers
        .map(|number| FakeMessage::agent(&format!("m{number}"), &format!("Line {number}")))
        .collect()
}

fn phase(running: &Running) -> ConversationPhase {
    running.state().conversation().phase
}

fn shown(running: &Running) -> Vec<String> {
    let rows = &running.state().conversation().rows;
    rows.iter()
        .map(|row| match &row.content {
            RowContent::Time(at) => format!("at {at}"),
            RowContent::Away(_) => "away".to_owned(),
            RowContent::User(said) => format!("me: {}", said.text),
            RowContent::Prose(text) => format!("agent: {text}"),
            RowContent::Code(code) => format!("code: {}", code.text),
            RowContent::Diagram(source) => format!("diagram: {source}"),
            RowContent::Formula(formula) => format!("formula: {}", formula.source),
            RowContent::Table(source) => format!("table: {source}"),
            RowContent::Pictures(pictures) => {
                let pictures = pictures.iter().map(|picture| match picture.told.as_str() {
                    "" => picture.path.clone(),
                    told => format!("{} ({told})", picture.path),
                });
                format!("pictures: {}", pictures.collect::<Vec<_>>().join(", "))
            }
            RowContent::OutsidePicture(picture) => {
                format!("outside: {} {}", picture.told, picture.link)
            }
            RowContent::UndrawablePicture(picture) => {
                format!("undrawable: {} ({})", picture.path, picture.told)
            }
            RowContent::Files(paths) => format!("files: {}", paths.join(", ")),
            RowContent::Steps(steps) => {
                let steps = steps
                    .all
                    .iter()
                    .map(|step| step.title(running.state().language));
                format!("steps: {}", steps.collect::<Vec<_>>().join(", "))
            }
            RowContent::Quiet => "quiet".to_owned(),
            RowContent::AgentLetters(letters) => {
                format!("letters: {}", letters.title(running.state().language))
            }
            RowContent::HostCommand(ran) => format!("host: {}", ran.command),
            RowContent::Notice(notice) => {
                format!("notice: {}", notice.text(running.state().language))
            }
        })
        .collect()
}

#[test]
fn opening_a_chat_shows_what_was_said() {
    let running = talking([
        FakeMessage::user("u1", "Why do refunds fail?"),
        FakeMessage::agent("a1", "The retry was missing."),
    ]);
    assert_eq!(phase(&running), ConversationPhase::Open);
    assert_eq!(
        shown(&running),
        ["me: Why do refunds fail?", "agent: The retry was missing."]
    );
}

#[test]
fn new_messages_are_added_at_the_end() {
    let mut running = talking(numbered(0..1));
    running.computer.host.writes("t1", numbered(1..3));
    running.settle();
    assert_eq!(
        shown(&running),
        ["agent: Line 0", "agent: Line 1", "agent: Line 2"]
    );
}

#[test]
fn only_the_chosen_chat_is_read() {
    let mut running = talking(numbered(0..1));
    let host = running.computer.host.clone();
    host.writes("t2", [FakeMessage::agent("n1", "Notes")]);
    assert_eq!(host.open_conversations(), 1);
    running.apply(Action::OpenChat(running.key("Release notes")));
    assert_eq!(shown(&running), ["agent: Notes"]);
    assert_eq!(host.open_conversations(), 1);
    host.writes("t1", numbered(1..2));
    running.settle();
    assert_eq!(shown(&running), ["agent: Notes"]);
}

#[test]
fn a_new_conversation_in_the_same_chat_takes_over() {
    let mut running = talking(numbered(0..2));
    let host = running.computer.host.clone();
    let mut fresh = FakeChat::new("t1", "Refund retries");
    fresh.conversation = "t9-conversation".into();
    host.writes("t9", [FakeMessage::user("f1", "Start over")]);
    host.shows([fresh]);
    running.settle();
    assert_eq!(shown(&running), ["me: Start over"]);
}

#[test]
fn earlier_messages_are_added_at_the_start() {
    let mut running = talking(numbered(0..450));
    assert_eq!(shown(&running).len(), 200);
    assert_eq!(shown(&running)[0], "agent: Line 250");
    running
        .desktop
        .apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    assert!(running.state().conversation().loading_older);
    running
        .desktop
        .apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    running.settle();
    assert!(!running.state().conversation().loading_older);
    assert_eq!(shown(&running).len(), 400);
    assert_eq!(shown(&running)[0], "agent: Line 50");
    running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    assert_eq!(shown(&running).len(), 450);
    running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    assert!(!running.state().conversation().loading_older);
    assert_eq!(shown(&running).len(), 450);
}

#[test]
fn after_a_dropped_connection_nothing_is_missing_or_doubled() {
    let mut running = talking(numbered(0..250));
    running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    let host = running.computer.host.clone();
    host.goes_offline();
    running.finish_retries();
    assert_eq!(running.status(), HostStatus::Troubled(HostTrouble::Offline));
    assert_eq!(shown(&running).len(), 250);
    host.writes("t1", numbered(250..253));
    host.comes_back();
    running.finish_retries();
    let expected: Vec<_> = (0..253)
        .map(|number| format!("agent: Line {number}"))
        .collect();
    assert_eq!(shown(&running), expected);
}

#[test]
fn starting_again_from_the_newest_page_keeps_what_was_already_loaded() {
    let mut running = talking(numbered(0..450));
    running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    assert_eq!(shown(&running).len(), 400);
    running.computer.host.rewrites("t1", numbered(0..460));
    running.settle();
    let expected: Vec<_> = (0..460)
        .map(|number| format!("agent: Line {number}"))
        .collect();
    assert_eq!(shown(&running), expected);
}

#[test]
fn a_new_message_does_not_read_earlier_ones_again() {
    let mut running = talking(numbered(0..450));
    running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    running.computer.host.writes("t1", numbered(450..453));
    running.settle();
    let expected: Vec<_> = (50..453)
        .map(|number| format!("agent: Line {number}"))
        .collect();
    assert_eq!(shown(&running), expected);
    assert!(running.state().conversation().can_load_older());
}

fn retold(numbers: std::ops::Range<usize>) -> Vec<FakeMessage> {
    numbers
        .map(|number| FakeMessage::agent(&format!("m{number}"), &format!("Retold {number}")))
        .collect()
}

#[test]
fn what_was_loaded_earlier_is_told_anew_when_the_host_starts_again() {
    let mut running = talking(numbered(0..900));
    for _ in 0..2 {
        running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    }
    assert_eq!(shown(&running)[0], "agent: Line 300");
    running.computer.host.rewrites("t1", retold(0..910));
    running.settle();
    while running.state().conversation().can_load_older() {
        running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    }
    let expected: Vec<_> = (0..910)
        .map(|number| format!("agent: Retold {number}"))
        .collect();
    assert_eq!(shown(&running), expected);
}

#[test]
fn what_was_loaded_earlier_is_told_anew_after_the_host_was_away() {
    let mut running = talking(numbered(0..450));
    for _ in 0..2 {
        running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    }
    assert_eq!(shown(&running).len(), 450);
    let host = running.computer.host.clone();
    host.goes_offline();
    running.finish_retries();
    host.rewrites("t1", retold(0..450));
    host.comes_back();
    running.finish_retries();
    let expected: Vec<_> = (0..450)
        .map(|number| format!("agent: Retold {number}"))
        .collect();
    assert_eq!(shown(&running), expected);
    assert!(!running.state().conversation().loading_older);
}

#[test]
fn a_message_only_the_new_version_shows_does_not_drop_what_was_loaded_earlier() {
    let mut running = talking(numbered(0..900));
    for _ in 0..2 {
        running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    }
    let place = running.state().conversation().rows[0].id.clone();
    let mut told = retold(0..900);
    told.insert(701, FakeMessage::agent("x1", "Shown at last"));
    told.insert(502, FakeMessage::agent("x2", "Shown as well"));
    running.computer.host.rewrites("t1", told);
    running.settle();
    let shown = shown(&running);
    let conversation = running.state().conversation();
    let first = conversation.position(&place).expect("還在");
    let expected: Vec<_> = (300..900)
        .flat_map(|number| {
            let new = match number {
                502 => Some("agent: Shown as well".to_owned()),
                701 => Some("agent: Shown at last".to_owned()),
                _ => None,
            };
            new.into_iter().chain([format!("agent: Retold {number}")])
        })
        .collect();
    assert_eq!(shown[first..], expected);
}

#[test]
fn a_page_of_messages_only_the_new_version_shows_does_not_drop_the_ones_before_it() {
    let mut running = talking(numbered(0..900));
    for _ in 0..2 {
        running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    }
    let place = running.state().conversation().rows[0].id.clone();
    let hidden = |number| FakeMessage::agent(&format!("x{number}"), &format!("Shown {number}"));
    let mut told = retold(0..700);
    told.extend((0..200).map(hidden));
    told.extend(retold(700..900));
    running.computer.host.rewrites("t1", told);
    running.settle();
    let shown = shown(&running);
    let conversation = running.state().conversation();
    let first = conversation.position(&place).expect("還在");
    let expected: Vec<_> = (300..700)
        .map(|number| format!("agent: Retold {number}"))
        .chain((0..200).map(|number| format!("agent: Shown {number}")))
        .chain((700..900).map(|number| format!("agent: Retold {number}")))
        .collect();
    assert_eq!(shown[first..], expected);
}

#[test]
fn a_conversation_that_was_replaced_shows_only_the_new_one() {
    let mut running = talking(numbered(0..5));
    running
        .computer
        .host
        .rewrites("t1", [FakeMessage::agent("x1", "Rewritten")]);
    running.settle();
    assert_eq!(shown(&running), ["agent: Rewritten"]);
}

#[test]
fn a_host_that_cannot_show_conversations_asks_for_an_update() {
    let mut running = Running::new();
    running.computer.host.cannot_read_conversations();
    running.pair();
    running.computer.host.approve();
    running.settle();
    running.apply(Action::FinishAddingHost {
        name: "Studio Mac".into(),
    });
    running
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    assert_eq!(phase(&running), ConversationPhase::HostTooOld);
}

#[test]
fn a_conversation_the_host_refuses_says_why() {
    for (code, says) in [
        ("transcript_absent", ConversationPhase::NothingYet),
        ("invalid_message", ConversationPhase::HostTooOld),
        (
            "protocol_version_unsupported",
            ConversationPhase::HostTooOld,
        ),
        ("internal_error", ConversationPhase::Unreadable),
        ("read_only_device", ConversationPhase::Unreadable),
    ] {
        let mut running = Running::with_a_host();
        let host = running.computer.host.clone();
        host.refuses("conversation.open", code);
        host.shows([FakeChat::new("t1", "Refund retries")]);
        running.settle();
        running.apply(Action::OpenChat(running.key("Refund retries")));
        assert_eq!(phase(&running), says, "{code}");
    }
}

#[test]
fn a_conversation_the_host_cannot_find_yet_appears_later() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    assert_eq!(phase(&running), ConversationPhase::NothingYet);
    host.writes("t1", numbered(0..1));
    running.finish_retries();
    assert_eq!(phase(&running), ConversationPhase::Open);
    assert_eq!(shown(&running), ["agent: Line 0"]);
}

#[test]
fn reopening_opens_the_same_conversation() {
    let running = talking(numbered(0..2)).reopen();
    assert_eq!(running.opened(), Some("Refund retries"));
    assert_eq!(shown(&running), ["agent: Line 0", "agent: Line 1"]);
}

#[test]
fn tool_steps_in_a_row_are_one_folded_group_with_their_results() {
    let mut running = talking([
        FakeMessage::new("a1", "assistant").calls("c1", "Read", "retry.rs"),
        FakeMessage::new("r1", "user").returned("c1", "fn retry() {}"),
        FakeMessage::new("a2", "assistant").calls("c2", "Read", "main.rs"),
        FakeMessage::new("a3", "assistant").calls("c3", "GitHub issue", "#7"),
        FakeMessage::agent("a4", "Fixed."),
    ]);
    assert_eq!(
        shown(&running),
        ["steps: Read, Read, GitHub issue", "agent: Fixed."]
    );
    let row = running.state().conversation().rows[0].clone();
    let RowContent::Steps(steps) = &row.content else {
        panic!("工具步驟")
    };
    assert!(!steps.unfolded);
    assert_eq!(
        steps.summary(running.state().language),
        "Read ×2, GitHub issue"
    );
    assert_eq!(steps.all[0].input(), "retry.rs");
    assert_eq!(
        steps.all[0].result().map(|result| result.text.as_str()),
        Some("fn retry() {}")
    );
    assert!(steps.all[1].result().is_none());

    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::ToggleSteps(row.id.clone()),
    ));
    let unfolded = |running: &Running| {
        let rows = &running.state().conversation().rows;
        matches!(&rows[0].content, RowContent::Steps(steps) if steps.unfolded)
    };
    assert!(unfolded(&running));
    running.computer.host.writes(
        "t1",
        [FakeMessage::new("r2", "user").returned("c2", "fn main() {}")],
    );
    running.settle();
    assert!(unfolded(&running));
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::ToggleSteps(row.id.clone()),
    ));
    assert!(!unfolded(&running));
}

#[test]
fn a_group_cut_by_a_page_is_whole_once_the_earlier_page_is_there() {
    let mut messages = numbered(0..10);
    messages.push(FakeMessage::new("a1", "assistant").calls("c1", "Read", "retry.rs"));
    messages.push(FakeMessage::new("r1", "user").returned("c1", "fn retry() {}"));
    messages.push(FakeMessage::new("a2", "assistant").calls("c2", "Bash", "cargo test"));
    messages.extend(numbered(10..208));
    let mut running = talking(messages);
    assert_eq!(shown(&running)[0], "steps: Result, Bash");
    let cut = running.state().conversation().rows[0].id.clone();
    running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    assert_eq!(shown(&running)[10], "steps: Read, Bash");
    assert_eq!(running.state().conversation().position(&cut), Some(10));
}

#[test]
fn a_pause_shows_the_time() {
    let running = talking([
        FakeMessage::user("u1", "One").at("2026-12-24T01:00:00.000Z"),
        FakeMessage::agent("a1", "Two").at("2026-12-24T01:05:00.000Z"),
        FakeMessage::user("u2", "Three").at("2026-12-24T03:00:00.000Z"),
    ]);
    assert_eq!(
        shown(&running),
        [
            "at 2026-12-24T01:00:00Z",
            "me: One",
            "agent: Two",
            "at 2026-12-24T03:00:00Z",
            "me: Three"
        ]
    );
}

fn said(text: &str) -> Vec<String> {
    shown(&talking([FakeMessage::agent("a1", text)]))
}

#[test]
fn code_and_tables_stand_on_their_own_between_the_words() {
    let text = "# Plan\n\nFirst **fix** it:\n\n```rust\nfn main() {}\n```\n\nThen compare.\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n- done\n- next";
    assert_eq!(
        said(text),
        [
            "agent: # Plan\n\nFirst **fix** it:",
            "code: fn main() {}",
            "agent: Then compare.",
            "table: | A | B |\n|---|---|\n| 1 | 2 |",
            "agent: - done\n- next"
        ]
    );
}

#[test]
fn html_is_shown_as_it_was_written() {
    let text = "<b>bold</b> <script>alert(1)</script>";
    assert_eq!(said(text), [format!("agent: {text}")]);
}

#[test]
fn pictures_become_links_so_nothing_is_fetched() {
    assert_eq!(
        said(
            "See ![the chart](https://example.com/a.png \"x\") and ![](https://example.com/b.png)."
        ),
        [
            "agent: See [the chart](https://example.com/a.png \"x\") and <https://example.com/b.png>."
        ]
    );
    assert_eq!(
        said("[![badge](https://example.com/b.svg)](https://example.com/ci)"),
        ["agent: [badge](https://example.com/ci)"]
    );
    assert_eq!(
        said("Look: ![chart][c]\n\n[c]: https://example.com/c.png"),
        ["agent: Look: [chart][c]\n\n[c]: https://example.com/c.png"]
    );
    assert_eq!(said("`![kept](as code)`"), ["agent: `![kept](as code)`"]);
}

#[test]
fn a_picture_on_its_own_becomes_a_card_and_an_outside_one_is_only_told() {
    assert_eq!(
        said("Before\n\n![](/tmp/shots/one.png)\n\n![Two](/tmp/shots/two.png)\n\nAfter"),
        [
            "agent: Before",
            "pictures: /tmp/shots/one.png, /tmp/shots/two.png (Two)",
            "agent: After"
        ]
    );
    assert_eq!(
        said("![Sales chart](https://example.com/a.png)"),
        ["outside: Sales chart https://example.com/a.png"]
    );
    assert_eq!(
        said("![](https://example.com/a.png)"),
        ["outside:  https://example.com/a.png"]
    );
}

fn file(origin: &str, path: &str) -> Value {
    json!({"type": "agentFile", "origin": origin, "path": path})
}

#[test]
fn pictures_the_agent_made_or_read_stand_beside_each_other() {
    let running = talking([
        FakeMessage::new("a1", "assistant")
            .part(file("readImage", "/tmp/shots/one.png"))
            .part(file("generatedImage", "/tmp/shots/two.png"))
            .part(json!({"type": "text", "text": "Both look right."}))
            .part(file("created", "/tmp/shots/three.png")),
        FakeMessage::agent("a2", "![](/tmp/shots/other.png)"),
    ]);
    assert_eq!(
        shown(&running),
        [
            "pictures: /tmp/shots/one.png, /tmp/shots/two.png",
            "agent: Both look right.",
            "pictures: /tmp/shots/three.png",
            "pictures: /tmp/shots/other.png"
        ]
    );
    let conversation = running.state().conversation();
    assert_eq!(
        conversation
            .pictures_beside(&conversation.rows[2].id)
            .iter()
            .map(|picture| picture.path.as_str())
            .collect::<Vec<_>>(),
        [
            "/tmp/shots/one.png",
            "/tmp/shots/two.png",
            "/tmp/shots/three.png"
        ]
    );
}

#[test]
fn a_picture_that_cannot_be_drawn_is_a_file() {
    let running = talking([
        FakeMessage::new("a1", "assistant")
            .part(file("readImage", "/tmp/one.png"))
            .part(file("readImage", "/tmp/two.AVIF"))
            .part(file("readImage", "/tmp/three.png")),
        FakeMessage::agent(
            "a2",
            "![Cat](/tmp/four.ico)\n\n![](/tmp/five.svg)\n\n![](/tmp/six)",
        ),
    ]);
    assert_eq!(
        shown(&running),
        [
            "pictures: /tmp/one.png",
            "undrawable: /tmp/two.AVIF ()",
            "pictures: /tmp/three.png",
            "undrawable: /tmp/four.ico (Cat)",
            "undrawable: /tmp/five.svg ()",
            "pictures: /tmp/six"
        ]
    );
}

#[test]
fn a_photo_from_a_phone_is_drawn_only_where_the_system_can() {
    let running = talking([
        FakeMessage::user("u1", "Look").uploads(1, &[("image", "/tmp/IMG_1.HEIC")]),
        FakeMessage::new("a1", "assistant")
            .part(file("readImage", "/tmp/one.png"))
            .part(file("readImage", "/tmp/two.heif")),
    ]);
    let rows = &running.state().conversation().rows;
    let RowContent::User(said) = &rows[0].content else {
        panic!("自己說的話")
    };
    let agents = if cfg!(target_os = "macos") {
        assert_eq!(said.pictures[0].path, "/tmp/IMG_1.HEIC");
        assert!(said.undrawable_pictures.is_empty());
        vec!["pictures: /tmp/one.png, /tmp/two.heif"]
    } else {
        assert!(said.pictures.is_empty());
        assert_eq!(said.undrawable_pictures, ["/tmp/IMG_1.HEIC"]);
        vec!["pictures: /tmp/one.png", "undrawable: /tmp/two.heif ()"]
    };
    assert_eq!(shown(&running)[1..], agents);
}

#[test]
fn files_the_agent_made_get_a_card_only_when_they_open_elsewhere() {
    let running = talking([FakeMessage::new("a1", "assistant")
        .part(file("created", "/work/report.pdf"))
        .part(file("created", "/work/src/main.rs"))
        .part(file("edited", "/work/old.pdf"))]);
    assert_eq!(
        shown(&running),
        [
            "steps: Created a file",
            "files: /work/report.pdf",
            "steps: Created a file, Changed a file"
        ]
    );
}

#[test]
fn pictures_i_sent_are_shown_and_only_the_rest_are_counted() {
    let uploads = [
        ("image", "/tmp/a.png"),
        ("image", "/tmp/b.jpg"),
        ("image", "/tmp/c.avif"),
        ("file", "/tmp/d.pdf"),
        ("file", "/tmp/e.svg"),
    ];
    let running = talking([FakeMessage::user("u1", "Look").uploads(4, &uploads)]);
    let RowContent::User(said) = &running.state().conversation().rows[0].content else {
        panic!("自己說的話")
    };
    let pictures: Vec<_> = said.pictures.iter().map(|it| it.path.as_str()).collect();
    assert_eq!(pictures, ["/tmp/a.png", "/tmp/b.jpg"]);
    assert_eq!(said.undrawable_pictures, ["/tmp/c.avif", "/tmp/e.svg"]);
    assert_eq!(said.files, ["/tmp/d.pdf"]);
    assert_eq!(said.images, 1);
    assert_eq!(said.text, "Look");

    let counted = json!({"type": "images", "count": 2});
    let older = talking([FakeMessage::user("u1", "Look").part(counted)]);
    let RowContent::User(said) = &older.state().conversation().rows[0].content else {
        panic!("自己說的話")
    };
    assert_eq!((said.images, said.pictures.len()), (2, 0));
}

#[test]
fn paths_on_the_host_become_links_like_on_the_phone() {
    assert_eq!(
        said("Saved to /work/報告 v2.pdf and `/work/my notes.txt`, see [docs](/work/a.md)."),
        [
            "agent: Saved to [/work/報告](purrdr-host-path:/work/%E5%A0%B1%E5%91%8A) v2.pdf and [`/work/my notes.txt`](purrdr-host-path:/work/my%20notes.txt), see [docs](/work/a.md)."
        ]
    );
    let cases = include_str!("fixtures/host-path-mentions.json");
    let cases: Value = serde_json::from_str(cases).expect("共用案例");
    let mut looked = 0;
    for case in cases["cases"].as_array().expect("案例") {
        let text = case["text"].as_str().expect("文字");
        if text.contains(['`', '[', '*', '_', '\\', '<', '&', '~']) || text.contains("\n") {
            continue;
        }
        let found: Vec<String> = said(text)
            .iter()
            .flat_map(|row| {
                let links = row.split("](").skip(1);
                let links = links.filter_map(|link| path_in_link(link.split(')').next()?));
                links.collect::<Vec<_>>()
            })
            .collect();
        let expected: Vec<String> = case["paths"]
            .as_array()
            .expect("路徑")
            .iter()
            .map(|path| path.as_str().expect("路徑").to_owned())
            .collect();
        assert_eq!(found, expected, "{text}");
        looked += 1;
    }
    assert!(looked > 10, "{looked}");
}

#[test]
fn a_link_named_elsewhere_in_the_message_still_works_beside_code() {
    assert_eq!(
        said("See [the docs][d].\n\n```\nx\n```\n\n[d]: https://example.com/docs"),
        [
            "agent: See [the docs][d].\n\n[d]: https://example.com/docs",
            "code: x"
        ]
    );
}

#[test]
fn a_long_answer_is_split_between_paragraphs() {
    let paragraph = "word ".repeat(200);
    let text = vec![paragraph.trim_end(); 20].join("\n\n");
    let parts = said(&text);
    assert!(parts.len() > 3, "{}", parts.len());
    assert!(parts.iter().all(|part| part.len() < 4096));
    let joined: Vec<_> = parts
        .iter()
        .map(|part| part.trim_start_matches("agent: "))
        .collect();
    assert_eq!(joined.join("\n\n"), text);
}

#[test]
fn deeply_nested_or_broken_markdown_does_not_harm() {
    for text in [
        ">".repeat(20_000),
        "[".repeat(20_000),
        "- ".repeat(5_000),
        "*a_".repeat(5_000),
    ] {
        assert_eq!(said(&text).len(), 1);
    }
}

#[test]
fn letters_that_hide_or_reorder_text_are_taken_out() {
    assert_eq!(
        said(
            "a\u{202e}b\u{2066}c\u{200f}\u{0}\u{7}d\u{1b}[31mred\u{1b}[0m\u{1b}]0;title\u{7}\r\nnext\u{2028}line"
        ),
        ["agent: abcdred\nnext\nline"]
    );
    let running = talking([
        FakeMessage::user("u1", "me\u{202e}!"),
        FakeMessage::new("a1", "assistant").calls("c1", "Ba\u{202e}sh\n\n", "rm\u{202e} -rf"),
        FakeMessage::agent("a2", "```\nif\u{2066} x\t{}\n```"),
    ]);
    assert_eq!(
        shown(&running),
        ["me: me!", "steps: Bash", "code: if x\t{}"]
    );
    let RowContent::Steps(steps) = &running.state().conversation().rows[1].content else {
        panic!("工具步驟")
    };
    assert_eq!(steps.all[0].input(), "rm -rf");
    let family = "👩\u{200d}👩\u{200d}👧 नमस्\u{200d}ते";
    assert_eq!(said(family), [format!("agent: {family}")]);
}

#[test]
fn only_web_and_mail_links_open() {
    for link in [
        "https://example.com/a?b#c",
        "http://example.com",
        "HTTPS://EXAMPLE.com",
        "mailto:user@example.com",
    ] {
        assert!(opens_outside(link), "{link}");
    }
    for link in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "purrdr://pair",
        "ssh://host",
        "/etc/passwd",
        "example.com",
        "https:",
        "https://",
        " https://example.com",
        "https://a\nb",
        "https://a b",
        "",
    ] {
        assert!(!opens_outside(link), "{link}");
    }
}

#[test]
fn code_gets_the_colors_of_its_language() {
    let colored = |text: &str| {
        let running = talking([FakeMessage::agent("a1", text)]);
        let RowContent::Code(code) = running.state().conversation().rows[0].content.clone() else {
            panic!("程式碼")
        };
        let parts = code.colors.iter();
        parts
            .map(|(range, token)| (code.text[range.clone()].to_owned(), *token))
            .collect::<Vec<_>>()
    };
    let rust = colored("```rust\n// 註解\nlet count = 42; let s = \"text\";\n```");
    for expected in [("let", Token::SyntaxKeyword), ("42", Token::SyntaxNumber)] {
        assert!(
            rust.contains(&(expected.0.to_owned(), expected.1)),
            "{rust:?}"
        );
    }
    let of = |token| {
        rust.iter()
            .filter(|(_, of)| *of == token)
            .map(|(text, _)| text.as_str())
            .collect::<String>()
    };
    assert_eq!(of(Token::SyntaxComment), "// 註解");
    assert_eq!(of(Token::SyntaxString), "\"text\"");
    for language in [
        "ts",
        "tsx",
        "python",
        "bash",
        "sh",
        "json",
        "toml",
        "yaml",
        "swift",
        "go",
        "kotlin",
        "sql",
        "diff",
        "dockerfile",
        "c++",
    ] {
        let text = "import x\n+ \"a\" 1 // SELECT 1\n# c\n- b";
        assert!(
            !colored(&format!("```{language}\n{text}\n```")).is_empty(),
            "{language}"
        );
    }
    assert!(colored("```no-such-language\nlet x = 1\n```").is_empty());
    assert!(colored("```\nlet x = 1\n```").is_empty());
}

#[test]
fn a_whole_message_can_be_copied_as_it_was_written() {
    let running = talking([
        FakeMessage::user("u1", "Compare them"),
        FakeMessage::agent("a1", "Words\n\n```rust\nfn main() {}\n```\n\nMore"),
    ]);
    let conversation = running.state().conversation();
    let copied: Vec<_> = conversation
        .rows
        .iter()
        .map(|row| conversation.message(&row.id))
        .collect();
    let whole = Some("Words\n\n```rust\nfn main() {}\n```\n\nMore");
    assert_eq!(copied, [Some("Compare them"), whole, whole, whole]);
}

#[test]
fn what_was_said_is_never_written_or_printed() {
    let running = talking([
        FakeMessage::user("u1", "secret-question"),
        FakeMessage::agent(
            "a1",
            "secret-answer\n\n```\nsecret-code\n```\n\n| secret-table |\n|---|\n| x |",
        ),
        FakeMessage::new("a2", "assistant")
            .calls("c1", "secret-tool", "secret-input")
            .returned("c1", "secret-result"),
        FakeMessage::new("s1", "system")
            .part(serde_json::json!({"type": "note", "text": "secret-note"})),
    ]);
    assert_eq!(shown(&running).len(), 6);
    let printed = format!("{:?} {:#?}", running.state(), running.state());
    let rows = &running.state().conversation().rows;
    let rows = format!("{rows:?}");
    for place in [printed, rows, running.settings()] {
        assert!(!place.contains("secret"), "{place}");
    }
}

fn leave_at(running: &mut Running, row: usize) -> Place {
    let place = Place {
        row: running.state().conversation().rows[row].id.clone(),
        offset: 12.5,
    };
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::LeaveAt(running.key("Refund retries"), Some(place.clone())),
    ));
    place
}

#[test]
fn reopening_goes_back_to_where_it_was_left() {
    let mut running = talking(numbered(0..100));
    assert_eq!(running.state().conversation().place, None);
    let place = leave_at(&mut running, 40);
    running.computer.host.writes("t1", numbered(100..120));
    let mut running = running.reopen();
    assert_eq!(phase(&running), ConversationPhase::Open);
    assert_eq!(running.state().conversation().place, Some(place));

    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::LeaveAt(running.key("Refund retries"), None),
    ));
    assert_eq!(running.reopen().state().conversation().place, None);
}

#[test]
fn a_place_in_earlier_messages_is_looked_for_before_showing_anything() {
    let mut running = talking(numbered(0..900));
    running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    let place = leave_at(&mut running, 0);
    let running = running.reopen();
    let conversation = running.state().conversation();
    assert_eq!(conversation.phase, ConversationPhase::Open);
    assert_eq!(conversation.position(&place.row), Some(0));
    assert_eq!(conversation.place, Some(place));
}

fn left_in_earlier_messages() -> (Running, Update, Place) {
    let mut running = talking(numbered(0..900));
    running.apply(Action::InView(Viewer::Main, ViewAct::LoadOlderMessages));
    let place = leave_at(&mut running, 0);
    let (running, copy) = running.reopen_holding_the_copy();
    (running, copy, place)
}

fn is_back_at(running: &Running, place: Place) {
    let conversation = running.state().conversation();
    assert_eq!(conversation.phase, ConversationPhase::Open);
    assert!(!conversation.is_offline() && !conversation.loading_older);
    assert_eq!(conversation.position(&place.row), Some(0));
    assert_eq!(conversation.rows.len(), 400);
    assert_eq!(conversation.place, Some(place));
}

#[test]
fn a_place_is_found_once_when_the_copy_comes_before_the_host_answers() {
    let (mut running, copy, place) = left_in_earlier_messages();
    running.desktop.receive(copy);
    assert!(running.state().conversation().is_offline());
    running.settle();
    is_back_at(&running, place);
}

#[test]
fn a_place_is_found_once_when_the_copy_comes_while_the_host_is_read() {
    let (mut running, copy, place) = left_in_earlier_messages();
    running.take_in_until(|state| state.hosts[0].status == HostStatus::Connected);
    assert_eq!(phase(&running), ConversationPhase::Loading);
    running.computer.settle();
    running.desktop.receive(copy);
    running.settle();
    is_back_at(&running, place);
}

#[test]
fn a_place_is_found_once_when_the_copy_comes_after_the_latest_messages() {
    let (mut running, copy, place) = left_in_earlier_messages();
    running.take_in_until(|state| state.conversation().loading_older);
    assert_eq!(phase(&running), ConversationPhase::Loading);
    running.computer.settle();
    running.desktop.receive(copy);
    running.settle();
    is_back_at(&running, place);
}

#[test]
fn a_place_is_found_with_the_latest_messages_after_a_short_break() {
    let (mut running, copy, place) = left_in_earlier_messages();
    running.take_in_until(|state| state.conversation().loading_older);
    running.computer.host.falls_silent();
    running.take_in_until(|state| !state.hosts[0].is_reached);
    running.desktop.receive(copy);
    assert_eq!(running.state().hosts[0].status, HostStatus::Reconnecting);
    running.computer.host.comes_back();
    running.finish_retries();
    is_back_at(&running, place);
}

#[test]
fn a_place_that_is_gone_is_forgotten() {
    let mut running = talking(numbered(0..5));
    leave_at(&mut running, 2);
    running
        .computer
        .host
        .rewrites("t1", [FakeMessage::agent("x1", "Rewritten")]);
    let running = running.reopen();
    assert_eq!(phase(&running), ConversationPhase::Open);
    assert_eq!(running.state().conversation().place, None);
}

#[test]
fn a_place_belongs_to_the_chat_it_was_left_in() {
    let mut running = talking(numbered(0..5));
    let place = leave_at(&mut running, 2);
    let first = running.key("Refund retries");
    running.apply(Action::OpenChat(running.key("Release notes")));
    assert_eq!(running.state().conversation().place, None);
    running.apply(Action::InView(
        Viewer::Main,
        ViewAct::LeaveAt(first.clone(), Some(place)),
    ));
    assert_eq!(running.state().conversation().place, None);
    running.apply(Action::OpenChat(first));
    assert_eq!(running.state().conversation().place, None);
}

#[test]
fn a_place_is_kept_while_the_host_cannot_be_reached() {
    let mut running = talking(numbered(0..5));
    let host = running.computer.host.clone();
    let place = leave_at(&mut running, 2);
    host.goes_offline();
    let mut running = running.reopen();
    let width = Action::ResizeSidebar(300.);
    running.apply(width);
    host.comes_back();
    let running = running.reopen();
    assert_eq!(running.state().conversation().place, Some(place));
}

#[test]
fn a_time_between_messages_says_the_day_and_the_clock() {
    let zone = TimeZone::get("Asia/Taipei").expect("時區");
    let now = "2026-12-24T01:30:00Z".parse::<Timestamp>().expect("時間");
    let now = now.to_zoned_datetime(zone);
    for (at, english, chinese) in [
        ("2026-12-24T01:12:00Z", "Today 09:12", "今天 09:12"),
        ("2026-12-23T15:59:00Z", "Yesterday 23:59", "昨天 23:59"),
        ("2026-12-20T04:00:00Z", "Sunday 12:00", "星期日 12:00"),
        ("2026-12-17T04:00:00Z", "12/17 12:00", "12/17 12:00"),
        (
            "2025-12-24T04:00:00Z",
            "2025/12/24 12:00",
            "2025/12/24 12:00",
        ),
    ] {
        let at = at.parse().expect("時間");
        assert_eq!(told_moment(at, &now, Language::English), english);
        assert_eq!(told_moment(at, &now, Language::TraditionalChinese), chinese);
    }
}

#[test]
fn a_picture_tells_where_it_came_from() {
    let mut running = Running::with_a_host();
    let host = running.computer.host.clone();
    let file = |id: &str, origin: &str| {
        FakeMessage::new(id, "assistant").part(json!({
            "type": "agentFile", "origin": origin, "path": format!("/work/{id}.png"),
        }))
    };
    host.writes(
        "t1",
        [
            file("p1", "readImage"),
            file("p2", "toolImage"),
            file("p3", "generatedImage"),
            FakeMessage::agent("p4", "![](/work/p4.png)"),
        ],
    );
    host.shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    let chat = running.key("Refund retries");
    running.apply(Action::OpenChat(chat));
    running.settle();
    let rows = running.state().conversation().rows.iter();
    let sources: Vec<_> = rows
        .filter_map(|row| match &row.content {
            RowContent::Pictures(pictures) => Some(pictures.iter().map(|picture| picture.source)),
            _ => None,
        })
        .flatten()
        .collect();
    let expected = [
        Some(PictureSource::Read),
        Some(PictureSource::Captured),
        Some(PictureSource::Generated),
        None,
    ];
    assert_eq!(sources, expected);
}
