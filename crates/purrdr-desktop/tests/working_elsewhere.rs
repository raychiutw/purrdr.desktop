use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{FakeChat, FakeMessage, FakeOtherChat, FakeSource};
use serde_json::json;
use support::{Screen, add_host};

fn ledger() -> FakeOtherChat {
    let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
    chat.status("working").can(&["read", "stop"])
}

fn showing(chat: FakeOtherChat, language: Language, cx: &mut TestAppContext) -> Screen<'_> {
    showing_with(chat, None, language, cx)
}

fn showing_with(
    chat: FakeOtherChat,
    said: Option<FakeMessage>,
    language: Language,
    cx: &mut TestAppContext,
) -> Screen<'_> {
    let choice = Action::ChooseLanguage(LanguageChoice::Fixed(language));
    let mut screen = Screen::open_after(Some(choice), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    host.has_sources([FakeSource::new("nestor", "Nestor")]);
    host.shows_elsewhere([chat]);
    host.writes("nestor:a1", said);
    screen.settle();
    let main = screen.main;
    screen.click_label(
        main,
        match language {
            Language::English => "Ledger totals, Working, Studio Mac, Nestor",
            Language::TraditionalChinese => "Ledger totals, 工作中, Studio Mac, Nestor",
        },
    );
    screen
}

fn card(screen: &mut Screen) -> String {
    let main = screen.main;
    let card = screen.find(main, "stopping-card");
    card.label().unwrap_or_default().to_owned()
}

#[gpui_kit::test]
fn a_chat_with_nothing_in_the_background_stops_at_once(cx: &mut TestAppContext) {
    let chat = ledger().in_background(0, 0, 0);
    let mut screen = showing(chat, Language::English, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.agent()
        .stops_elsewhere_with("stopped", Some((0, 0, 0)));
    host.holds("agent.stop");
    screen.click(main, "stop");
    assert!(!screen.is_asked(main, "Stop Claude Code?"));
    assert_eq!(card(&mut screen), "Stopping…");
    host.answers_again("agent.stop");
    screen.settle();
    assert_eq!(card(&mut screen), "Stopped.");
    assert_eq!(host.agent().stops(), 1);
}

#[gpui_kit::test]
fn the_question_counts_what_may_stop_too(cx: &mut TestAppContext) {
    let chat = ledger().in_background(2, 1, 0);
    let mut screen = showing(chat, Language::English, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.agent()
        .stops_elsewhere_with("stopped", Some((2, 0, 0)));
    screen.click(main, "stop");
    let told = "This chat was started in Nestor, so its background work may stop too: 2 background agents, 1 background command. Files that were already changed are kept.";
    assert!(screen.is_asked(main, told));
    screen.answer(main, true);
    let stopped =
        "Stopped. 2 background agents stopped too. Other background work may still be running.";
    assert_eq!(card(&mut screen), stopped);
}

#[gpui_kit::test]
fn the_question_and_the_answer_are_in_chinese_too(cx: &mut TestAppContext) {
    let chat = ledger().in_background(2, 0, 1);
    let mut screen = showing(chat, Language::TraditionalChinese, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.agent()
        .stops_elsewhere_with("stopped", Some((2, 0, 1)));
    screen.click(main, "stop");
    let told = "這個聊天是從 Nestor 開的，停止時背景工作可能也會一起停：2 個背景子 Agent、1 件其他背景工作。已經改過的檔案會留著。";
    assert!(screen.is_asked(main, told));
    screen.answer(main, true);
    let stopped = "已停止。2 個背景子 Agent、1 件其他背景工作也停了。";
    assert_eq!(card(&mut screen), stopped);
}

#[gpui_kit::test]
fn what_nobody_knows_is_not_counted(cx: &mut TestAppContext) {
    let mut screen = showing(ledger(), Language::English, cx);
    let main = screen.main;
    screen.click(main, "stop");
    let told = "This chat was started in Nestor. If it has background work, that may stop too. Files that were already changed are kept.";
    assert!(screen.is_asked(main, told));
    screen.answer(main, true);
    let stopped = "Stopped. Purrdr can’t tell whether any background work stopped too.";
    assert_eq!(card(&mut screen), stopped);
}

#[gpui_kit::test]
fn background_work_that_was_not_seen_stopping_is_told(cx: &mut TestAppContext) {
    let chat = ledger().in_background(1, 0, 0);
    let mut screen = showing(chat, Language::English, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.agent()
        .stops_elsewhere_with("stopped", Some((0, 0, 0)));
    screen.click(main, "stop");
    screen.answer(main, true);
    let stopped = "Stopped. No background work was seen stopping. It may still be running.";
    assert_eq!(card(&mut screen), stopped);
}

#[gpui_kit::test]
fn the_working_line_says_what_the_agent_does(cx: &mut TestAppContext) {
    let chat = ledger().using("Bash", Some("cargo test"));
    let mut screen = showing(chat.in_background(2, 3, 0), Language::English, cx);
    let main = screen.main;
    assert_eq!(
        screen.find(main, "doing-now").label(),
        Some("Running cargo test")
    );
    assert_eq!(
        screen.find(main, "working-with").label(),
        Some("2 background agents")
    );
    screen.computer.host.shows_elsewhere([ledger()]);
    screen.settle();
    assert!(screen.has(main, "at-work"));
    assert!(!screen.has(main, "doing-now"));
    assert!(!screen.has(main, "working-with"));
}

fn crew() -> FakeOtherChat {
    let chat = ledger().can(&["read", "post_to_group"]);
    chat.group("Release crew").folder("/Users/me/payments")
}

#[gpui_kit::test]
fn a_group_tells_how_many_bots_will_see_it(cx: &mut TestAppContext) {
    let mut screen = showing(crew().members(3), Language::English, cx);
    let main = screen.main;
    let place = "Studio Mac · payments · 3 bots · Claude Code";
    assert!(screen.shows(main, place));
    let told = "This goes to all 3 bots in Release crew. Everyone there will see it";
    assert!(screen.shows(main, told));
    screen.computer.host.shows_elsewhere([crew().members(1)]);
    screen.settle();
    assert!(screen.shows(main, "Studio Mac · payments · 1 bot · Claude Code"));
    let told = "This goes to the 1 bot in Release crew. Everyone there will see it";
    assert!(screen.shows(main, told));
}

#[gpui_kit::test]
fn the_size_of_a_group_is_left_out_when_nobody_knows_it(cx: &mut TestAppContext) {
    let mut screen = showing(crew().members(3), Language::TraditionalChinese, cx);
    let main = screen.main;
    let place = "Studio Mac · payments · 3 個 Bot · Claude Code";
    assert!(screen.shows(main, place));
    let told = "會傳給「Release crew」的 3 個 Bot，整個群組都看得到";
    assert!(screen.shows(main, told));
    screen.computer.host.shows_elsewhere([crew()]);
    screen.settle();
    assert!(screen.shows(main, "Studio Mac · payments · Claude Code"));
    assert!(screen.shows(main, "「Release crew」整個群組都看得到"));
}

#[gpui_kit::test]
fn stopping_at_a_command_on_the_host_asks_the_same(cx: &mut TestAppContext) {
    let command = json!({"type": "shellInput", "command": "swift test"});
    let command = FakeMessage::new("c1", "user").part(command);
    let command = command.at("2026-01-05T01:00:00Z");
    let chat = ledger().in_background(2, 1, 0);
    let mut screen = showing_with(chat, Some(command), Language::English, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    screen.click(main, "c1#0-stop");
    assert!(screen.is_asked(main, "Stop Claude Code?"));
    assert_eq!(host.agent().stops(), 0);
    screen.answer(main, true);
    assert_eq!(host.agent().stops(), 1);
}
