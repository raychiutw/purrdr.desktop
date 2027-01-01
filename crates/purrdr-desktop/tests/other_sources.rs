mod support;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Role, TestAppContext, px};
use purrdr_desktop::MenuLine;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{
    FakeChat, FakeMessage, FakeOtherChat, FakeSource, Herdr, approval, asked_elsewhere,
};
use serde_json::json;
use support::{Screen, add_host, strike, type_text};

const LEDGER: &str = "Ledger totals, Working, Studio Mac, Nestor";
const REFUNDS: &str = "Refund retries, Idle, Studio Mac, herdr";
const SEARCH: &str = if cfg!(target_os = "macos") {
    "alt-cmd-f"
} else {
    "ctrl-shift-f"
};
const FIND: &str = if cfg!(target_os = "macos") {
    "cmd-f"
} else {
    "ctrl-f"
};
const BIGGER: &str = if cfg!(target_os = "macos") {
    "cmd-+"
} else {
    "ctrl-+"
};

fn with_two_sources(cx: &mut TestAppContext) -> Screen<'_> {
    shows_two_sources(Screen::open(cx))
}

fn shows_two_sources(mut screen: Screen<'_>) -> Screen<'_> {
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    host.has_sources([FakeSource::new("nestor", "Nestor")]);
    host.shows_elsewhere([FakeOtherChat::new("nestor", "a1", "Ledger totals")
        .status("working")
        .folder("/Users/me/payments")]);
    host.writes("nestor:a1", [FakeMessage::agent("m1", "Adding them up")]);
    screen.settle();
    screen
}

fn menu_names(screen: &mut Screen) -> Vec<String> {
    let Some(lines) = screen.panels.menu() else {
        let main = screen.main;
        let items = screen.step(main, |window, _| window.find_all_by_role(Role::MenuItem));
        screen.press("escape");
        let names = items.iter().filter_map(|item| item.label());
        return names.map(str::to_owned).collect();
    };
    lines
        .into_iter()
        .filter_map(|line| match line {
            MenuLine::Choice { name, .. } => Some(name),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn the_list_names_the_source_only_when_there_is_more_than_one(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    assert!(screen.shows(main, LEDGER));
    assert!(screen.shows(main, REFUNDS));
    screen.press(SEARCH);
    type_text(&mut screen, "ledger");
    assert!(screen.has(main, "chat-source"));
    screen.press("escape");
    screen.computer.host.shows([]);
    screen.settle();
    assert!(screen.shows(main, "Ledger totals, Working, Studio Mac"));
    assert!(!screen.has(main, "chat-source"));
}

#[gpui_kit::test]
fn the_keyboard_opens_a_chat_that_only_shows_what_it_can_do(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    screen.click_label(main, REFUNDS);
    assert!(screen.has(main, "show-terminal"));
    assert!(screen.has(main, "send"));
    screen.press("ctrl-shift-tab");
    assert!(screen.shows(main, "Studio Mac · payments · Claude Code"));
    assert!(screen.shows(main, "Claude Code: Adding them up"));
    assert!(!screen.has(main, "show-terminal"));
    assert!(!screen.has(main, "send"));
    screen.right_click_label(main, LEDGER);
    let elsewhere = menu_names(&mut screen);
    assert!(elsewhere.contains(&"Pin".to_owned()));
    assert!(!elsewhere.contains(&"Close Tab…".to_owned()));
    screen.right_click_label(main, REFUNDS);
    assert!(menu_names(&mut screen).contains(&"Close Tab…".to_owned()));
}

#[gpui_kit::test]
fn a_source_that_is_away_says_so_in_the_chat(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    screen.click_label(main, LEDGER);
    assert!(!screen.has(main, "conversation-banner"));
    screen.computer.host.source_is("nestor", "not_running");
    screen.settle();
    let away = "Nestor isn’t running. Open it on the host to get new messages.";
    assert!(screen.shows(main, away));
    screen.computer.host.source_is("nestor", "available");
    screen.settle();
    assert!(!screen.has(main, "conversation-banner"));
}

#[gpui_kit::test]
fn a_chat_of_another_tool_is_told_in_chinese_too(cx: &mut TestAppContext) {
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    let mut screen = shows_two_sources(Screen::open_after(Some(chinese), cx));
    let main = screen.main;
    screen.click_label(main, "Ledger totals, 工作中, Studio Mac, Nestor");
    screen.computer.host.source_is("nestor", "not_running");
    screen.settle();
    let away = "Nestor 沒在執行。在主機上打開 Nestor，就會繼續收到新訊息。";
    assert!(screen.shows(main, away));
}

#[gpui_kit::test]
fn only_a_host_without_any_working_tool_is_troubled(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    let help = "Get one tool working first, and your chats will appear here.";
    let warning = format!("No working tool on Studio Mac. {help}");
    screen.computer.host.herdr(Herdr::NotRunning);
    screen.settle();
    assert!(!screen.shows(main, &warning));
    screen.computer.host.source_is("nestor", "not_running");
    screen.settle();
    assert!(screen.shows(main, &warning));
}

fn can_do<'a>(can: &[&'static str], cx: &'a mut TestAppContext) -> Screen<'a> {
    let mut screen = with_two_sources(cx);
    let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
    let chat = chat.status("working").group("Release crew").can(can);
    screen.computer.host.shows_elsewhere([chat]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, LEDGER);
    screen
}

#[gpui_kit::test]
fn a_group_says_who_will_see_the_message(cx: &mut TestAppContext) {
    let mut screen = can_do(&["read", "post_to_group"], cx);
    let main = screen.main;
    assert!(screen.shows(main, "Message Release crew"));
    assert!(screen.shows(main, "Everyone in Release crew will see this"));
    assert!(!screen.has(main, "stop"));
    type_text(&mut screen, "Shipping today");
    screen.press("enter");
    let host = screen.computer.host.clone();
    assert_eq!(host.agent().prompts(), ["Shipping today"]);
}

#[gpui_kit::test]
fn a_message_that_was_not_taken_stays_in_the_field(cx: &mut TestAppContext) {
    let mut screen = can_do(&["read", "send"], cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.agent().refuses("agent_action_refused", None);
    type_text(&mut screen, "Check March too");
    screen.press("enter");
    assert!(screen.has(main, "not-sent"));
    host.agent().accepts();
    screen.press("enter");
    assert_eq!(host.agent().prompts(), ["Check March too"]);
    assert!(!screen.has(main, "not-sent"));
}

#[gpui_kit::test]
fn stopping_says_that_background_work_ends_too(cx: &mut TestAppContext) {
    let mut screen = can_do(&["read", "stop"], cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    assert!(!screen.has(main, "send"));
    screen.click(main, "stop");
    assert!(screen.is_asked(main, "Stop Claude Code?"));
    screen.answer(main, false);
    assert_eq!(host.agent().stops(), 0);
    screen.click(main, "stop");
    screen.answer(main, true);
    assert_eq!(host.agent().stops(), 1);
}

#[gpui_kit::test]
fn stopping_in_herdr_asks_nothing(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries").status("working")]);
    screen.settle();
    screen.click_label(main, "Refund retries, Working, Studio Mac, herdr");
    screen.click(main, "stop");
    assert_eq!(host.agent().stops(), 1);
}

fn asks_to_run<'a>(can: &[&'static str], cx: &'a mut TestAppContext) -> Screen<'a> {
    let mut screen = can_do(can, cx);
    let mut request = approval("r", "t1", "command", "ls");
    request["permission"]["options"] = json!([
        {"index": 4, "suggestion_json": "{}", "label": "Never", "semantic": "deny"},
        {"index": 7, "suggestion_json": "{}", "label": "Always", "semantic": "allow",
         "persistent": true},
    ]);
    let host = screen.computer.host.clone();
    let request = asked_elsewhere(request, "nestor:a1");
    host.agent_requests().opens(request);
    screen.settle();
    screen.computer.wait(std::time::Duration::from_secs(1));
    screen.settle();
    screen
}

#[gpui_kit::test]
fn a_request_shows_only_the_choices_of_the_host(cx: &mut TestAppContext) {
    let mut screen = asks_to_run(&["read", "answer"], cx);
    let main = screen.main;
    assert!(!screen.shows(main, "Allow Once"));
    assert!(!screen.shows(main, "Deny"));
    assert!(!screen.has(main, "request-open-terminal"));
    let host = screen.computer.host.clone();
    screen.click_label(main, "Never");
    assert_eq!(host.agent_requests().answers()[0]["option_index"], 4);
}

#[gpui_kit::test]
fn a_request_that_cannot_be_answered_here_names_the_tool(cx: &mut TestAppContext) {
    let mut screen = asks_to_run(&["read"], cx);
    let main = screen.main;
    assert!(!screen.shows(main, "Never"));
    let told = "The agent is waiting for you. Answer it in Nestor on the host.";
    assert!(screen.shows(main, told));
    assert!(!screen.has(main, "request-open-terminal"));
}

#[gpui_kit::test]
fn the_terminal_says_whose_size_it_uses(cx: &mut TestAppContext) {
    let mut screen = can_do(&["read", "terminal"], cx);
    let main = screen.main;
    screen.click(main, "show-terminal");
    let fits = "The terminal is sized to fit this window. When you leave, Nestor on the host goes back to its own size.";
    assert!(screen.shows(main, fits));
    let host = screen.computer.host.clone();
    let size = host.terminal().sizes()[0];
    host.terminal()
        .shows_at((size.0 + 20, size.1 + 5), "taken back");
    screen.settle();
    screen.computer.wait(std::time::Duration::from_secs(1));
    screen.settle();
    assert!(screen.shows(main, "This is the size Nestor uses on the host."));
    screen.click_label(main, "Fit This Window");
    assert_eq!(host.terminal().asked_by_user(), [true, true]);
}

#[gpui_kit::test]
fn a_terminal_that_ended_is_named_in_the_title(cx: &mut TestAppContext) {
    let mut screen = can_do(&["read", "terminal"], cx);
    let main = screen.main;
    screen.click(main, "show-terminal");
    let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals").folder("/Users/me/payments");
    screen.computer.host.shows_elsewhere([chat]);
    screen.settle();
    assert!(screen.shows(main, "The program in this terminal has ended."));
    assert!(!screen.has(main, "open-again"));
    screen.click(main, "show-conversation");
    assert!(screen.shows(main, "Studio Mac · payments · Ended"));
    assert!(!screen.has(main, "show-terminal"));
}

#[gpui_kit::test]
fn an_agent_message_opens_with_the_keyboard_and_can_be_copied(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    let checked = ("Review Bot", "Check finished", "All 214 tests pass.");
    host.writes(
        "nestor:a1",
        [
            FakeMessage::letters("m2", "received", &[checked]).at("2026-01-05T01:54:00Z"),
            FakeMessage::quiet("m3"),
        ],
    );
    screen.settle();
    screen.click_label(main, LEDGER);
    assert!(screen.shows(main, "Nothing to report"));
    assert!(!screen.shows(main, "All 214 tests pass."));
    for _ in 0..40 {
        if screen.find(main, "m2#0-toggle").focused() == Some(true) {
            break;
        }
        screen.press("tab");
    }
    strike(&mut screen, "space");
    assert!(screen.shows(main, "All 214 tests pass."));
    screen.click(main, "m2#0-0-copy-letter");
    let copied = screen.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(
        copied.as_deref(),
        Some("Check finished\n\nAll 214 tests pass.")
    );
    screen.click(main, "m2#0-toggle");
    assert!(!screen.shows(main, "All 214 tests pass."));
}

#[gpui_kit::test]
fn a_message_that_waited_asks_to_be_checked_when_the_chat_went_on(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    let chat = || {
        let chat = FakeOtherChat::new("nestor", "a1", "Ledger totals");
        chat.status("working").can(&["read", "send"])
    };
    host.shows_elsewhere([chat().i_said("Add them up", "2099-01-01T01:00:00.000Z")]);
    screen.settle();
    screen.click_label(
        main,
        "Ledger totals, Working, Add them up, Studio Mac, Nestor",
    );
    host.goes_offline();
    screen.settle();
    type_text(&mut screen, "Check March too");
    screen.press("enter");
    assert!(screen.shows(main, "You: Check March too"));
    host.shows_elsewhere([chat().said("Starting over", "2099-01-01T02:00:00.000Z")]);
    host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    let why = "This chat may have new messages, so this one wasn’t sent. Check the chat, then send it again.";
    assert!(screen.shows(main, why));
    assert!(host.agent().prompts().is_empty());
    screen.right_click_label(main, "You: Check March too");
    let names = menu_names(&mut screen);
    assert!(names.contains(&"Send Again".to_owned()));
    assert!(names.contains(&"Put Back in Message Box".to_owned()));
}

#[gpui_kit::test]
fn the_heads_of_agent_messages_can_be_read_larger(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    let letters = [
        ("Review Bot", "Check finished", "All 214 tests pass."),
        ("Release Bot", "Ready", "Tagged."),
    ];
    let letters = FakeMessage::letters("m2", "received", &letters);
    host.writes("nestor:a1", [letters]);
    host.shows_elsewhere([FakeOtherChat::new("nestor", "a1", "Ledger totals")
        .status("working")
        .can(&["read"])]);
    screen.settle();
    screen.click_label(main, LEDGER);
    screen.click(main, "m2#0-toggle");
    let heads = |screen: &mut Screen| {
        let toggle = screen.find(main, "m2#0-toggle").bounds();
        let body = screen.find(main, "m2#0-0-body").bounds();
        (toggle.size.height, body.top() - toggle.bottom())
    };
    let usual = heads(&mut screen);
    screen.come_back(main);
    for _ in 0..4 {
        screen.press(BIGGER);
    }
    let larger = heads(&mut screen);
    assert!(larger.0 > usual.0, "{larger:?} {usual:?}");
    assert!(larger.1 > usual.1, "{larger:?} {usual:?}");
}

fn reading_letters<'a>(letters: &[(&str, &str, &str)], cx: &'a mut TestAppContext) -> Screen<'a> {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    let letters = FakeMessage::letters("m2", "received", letters).at("2026-01-05T01:54:00Z");
    host.writes("nestor:a1", [letters]);
    host.shows_elsewhere([FakeOtherChat::new("nestor", "a1", "Ledger totals")
        .status("working")
        .can(&["read"])]);
    screen.settle();
    screen.click_label(main, LEDGER);
    screen
}

#[gpui_kit::test]
fn an_agent_message_is_headed_by_its_name_above_its_subject(cx: &mut TestAppContext) {
    let subject =
        "Confirm that refunds are still listed after closing the month, and write it down";
    let mut screen = reading_letters(&[("Review Bot", subject, "Thanks.")], cx);
    let main = screen.main;
    let at = |screen: &mut Screen, part: &str| screen.find(main, format!("m2#0-{part}")).bounds();
    let (fold, mark, who) = (
        at(&mut screen, "fold"),
        at(&mut screen, "mark"),
        at(&mut screen, "who"),
    );
    let (about, time) = (at(&mut screen, "about"), at(&mut screen, "time"));
    assert!(fold.right() <= mark.left(), "{fold:?} {mark:?}");
    assert!(mark.right() <= who.left(), "{mark:?} {who:?}");
    assert!(who.bottom() <= about.top(), "{who:?} {about:?}");
    assert_eq!(who.left(), about.left());
    assert!(about.right() <= time.left(), "{about:?} {time:?}");
    let toggle = at(&mut screen, "toggle");
    assert!(who.top() - toggle.top() >= px(6.), "{who:?} {toggle:?}");
    assert!(
        toggle.bottom() - about.bottom() >= px(6.),
        "{about:?} {toggle:?}"
    );
    screen.come_back(main);
    for _ in 0..4 {
        screen.press(BIGGER);
    }
    let larger = at(&mut screen, "time");
    assert!(larger.size.height > time.size.height, "{larger:?} {time:?}");
    let toggle = at(&mut screen, "toggle");
    let (about, who) = (at(&mut screen, "about"), at(&mut screen, "who"));
    assert!(about.bottom() <= toggle.bottom(), "{about:?} {toggle:?}");
    assert!(about.right() <= larger.left(), "{about:?} {larger:?}");
    assert!(who.bottom() <= about.top(), "{who:?} {about:?}");
    for part in ["fold", "mark", "time"] {
        let middle = at(&mut screen, part).center().y;
        assert!(who.top() <= middle && middle <= who.bottom(), "{part}");
    }
}

#[gpui_kit::test]
fn an_agent_message_fits_a_narrow_window_at_the_largest_size(cx: &mut TestAppContext) {
    let subject =
        "Confirm that refunds are still listed after closing the month, and write it down";
    let letters = [
        ("Review Bot", subject, "All 214 tests pass."),
        ("Release Bot", subject, "Tagged."),
    ];
    let mut screen = reading_letters(&letters, cx);
    let main = screen.main;
    screen.click(main, "m2#0-toggle");
    screen.come_back(main);
    for _ in 0..8 {
        screen.press(BIGGER);
    }
    screen.resize(480.);
    let card = screen.find(main, "m2#0").bounds();
    for part in [
        "time",
        "who",
        "0-time",
        "0-copy-letter",
        "0-body",
        "1-copy-letter",
    ] {
        let shown = screen.find(main, format!("m2#0-{part}")).bounds();
        assert!(card.left() <= shown.left(), "{part} {shown:?} {card:?}");
        assert!(shown.right() <= card.right(), "{part} {shown:?} {card:?}");
    }
    let who = screen.find(main, "m2#0-who").bounds();
    let time = screen.find(main, "m2#0-time").bounds();
    assert!(who.right() <= time.left(), "{who:?} {time:?}");
    let body = screen.find(main, "m2#0-0-body").bounds();
    let told = screen.find(main, "m2#0-0-heading").bounds();
    let time = screen.find(main, "m2#0-0-time").bounds();
    let is_beside = told.right() <= time.left() && told.size.width >= body.size.width * 0.5;
    assert!(
        is_beside || told.bottom() <= time.top(),
        "{told:?} {time:?}"
    );
}

#[gpui_kit::test]
fn copying_one_of_many_agent_messages_is_beside_its_time(cx: &mut TestAppContext) {
    let letters = [
        ("Review Bot", "Check finished", "All 214 tests pass."),
        ("Release Bot", "Ready", "Tagged."),
    ];
    let mut screen = reading_letters(&letters, cx);
    let main = screen.main;
    screen.click(main, "m2#0-toggle");
    for place in 0..2 {
        let at = |screen: &mut Screen, part: &str| {
            screen.find(main, format!("m2#0-{place}-{part}")).bounds()
        };
        let copy = at(&mut screen, "copy-letter");
        let (time, body) = (at(&mut screen, "time"), at(&mut screen, "body"));
        assert!(time.right() <= copy.left(), "{time:?} {copy:?}");
        assert!(copy.bottom() <= body.top(), "{copy:?} {body:?}");
    }
}

#[gpui_kit::test]
fn copying_the_only_agent_message_is_below_it(cx: &mut TestAppContext) {
    let checked = ("Review Bot", "Check finished", "All 214 tests pass.");
    let mut screen = reading_letters(&[checked], cx);
    let main = screen.main;
    screen.click(main, "m2#0-toggle");
    let copy = screen.find(main, "m2#0-0-copy-letter").bounds();
    let body = screen.find(main, "m2#0-0-body").bounds();
    let mark = screen.find(main, "m2#0-mark").bounds();
    assert!(body.bottom() <= copy.top(), "{body:?} {copy:?}");
    assert!(body.left() >= mark.left(), "{body:?} {mark:?}");
}

#[gpui_kit::test]
fn a_chat_without_a_terminal_can_still_be_searched(cx: &mut TestAppContext) {
    let mut screen = can_do(&["read"], cx);
    let main = screen.main;
    assert!(!screen.has(main, "show-terminal"));
    if cfg!(target_os = "macos") {
        assert!(!screen.can_choose("Show Terminal"));
    }
    screen.press(FIND);
    assert!(screen.has(main, "find-in-chat"));
}

#[gpui_kit::test]
fn stopping_and_having_stopped_are_told_in_a_card(cx: &mut TestAppContext) {
    let mut screen = can_do(&["read", "stop"], cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.holds("agent.stop");
    screen.click(main, "stop");
    screen.answer(main, true);
    let card = screen.find(main, "stopping-card");
    assert_eq!(
        card.label(),
        Some("Stopping… Background work may stop too.")
    );
    host.answers_again("agent.stop");
    screen.settle();
    let card = screen.find(main, "stopping-card");
    let unknown = "Stopped. Purrdr can’t tell whether any background work stopped too.";
    assert_eq!(card.label(), Some(unknown));
}

#[gpui_kit::test]
fn a_chat_that_was_removed_on_the_host_is_not_tried_again(cx: &mut TestAppContext) {
    let mut screen = with_two_sources(cx);
    let main = screen.main;
    screen.click_label(main, LEDGER);
    screen.computer.host.shows_elsewhere([]);
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    assert!(screen.shows(main, "This chat was closed on the host."));
    assert!(screen.shows(main, "Claude Code: Adding them up"));
    assert!(!screen.has(main, "conversation-banner"));
}
