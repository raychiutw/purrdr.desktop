use crate::support;

use std::time::Duration;

use gpui_kit::component::input::InputState;
use gpui_kit::test::{TestInput, TestWindowExt};
use gpui_kit::{
    App, ElementInputHandler, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext, Window, px, size,
};
use purrdr_desktop::request_input;
use purrdr_desktop_core::Viewer;
use purrdr_desktop_testing::{
    FakeChat, FakeReply, FakeRequests, REQUEST_FEATURES, approval, questions, screen_approval,
};
use serde_json::{Value, json};
use support::{Screen, add_host, strike, type_text};

const REFUNDS: &str = "Refund retries, Working, Studio Mac";
const REFUNDS_WAITING: &str = "Refund retries, Needs You, Studio Mac";
const NOTES: &str = "Release notes, Working, Studio Mac";
const ALLOW: &str = "Allow Once";
const DENY: &str = "Deny";
const DENY_WITH_NOTE: &str = "Deny with Note…";
const NOTE: &str = "What should the agent do instead?";
const SEND: &str = "Send Answers";
const OWN_ANSWER: &str = "Your own answer";
const LASTING: &str = "Yes, and don't ask again for ls commands. This choice is remembered.";

fn with_chats(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    show_chats(&mut screen);
    screen
}

fn show_chats(screen: &mut Screen) {
    screen.computer.host.shows([
        FakeChat::new("t1", "Refund retries").status("working"),
        FakeChat::new("t2", "Release notes").status("working"),
    ]);
    screen.settle();
    click(screen, REFUNDS);
}

fn requests<'a>(screen: &'a Screen) -> &'a FakeRequests {
    screen.computer.host.agent_requests()
}

fn arrives(screen: &mut Screen, request: Value) {
    requests(screen).opens(request);
    screen.settle();
}

fn look(screen: &mut Screen) {
    screen.computer.wait(Duration::from_secs(1));
    screen.settle();
}

fn asked(cx: &mut TestAppContext, request: Value) -> Screen<'_> {
    let mut screen = with_chats(cx);
    arrives(&mut screen, request);
    look(&mut screen);
    screen
}

fn command(id: &str, text: &str) -> Value {
    approval(id, "t1", "command", text)
}

fn from_screen(says: &Value) -> Value {
    screen_approval("a", "t1", "Bash command", says)
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn click(screen: &mut Screen, label: &str) {
    let main = screen.main;
    screen.click_label(main, label);
}

fn decisions(screen: &Screen) -> Vec<String> {
    let answers = requests(screen).answers();
    let told = answers.iter().map(|answer| {
        let [id, decision] =
            ["agent_request_id", "decision"].map(|name| answer[name].as_str().unwrap_or("?"));
        format!("{id} {decision}")
    });
    told.collect()
}

fn mouse(screen: &mut Screen, place: Point<Pixels>, goes_down: bool) {
    let mut window = VisualTestContext::from_window(screen.main, screen.cx);
    if goes_down {
        window.simulate_mouse_down(place, MouseButton::Left, Modifiers::default());
    } else {
        window.simulate_mouse_up(place, MouseButton::Left, Modifiers::default());
    }
    screen.settle();
}

fn input(screen: &mut Screen) -> Entity<InputState> {
    screen
        .cx
        .update(|cx| request_input(&Viewer::Main, cx))
        .expect("文字框")
}

fn with_ime<R>(screen: &mut Screen, action: impl FnOnce(&mut TestInput, &mut App) -> R) -> R {
    let (main, input) = (screen.main, input(screen));
    screen.step(main, |window, cx| {
        let handler = ElementInputHandler::new(window.bounds(), input);
        action(&mut TestInput::new(handler, window), cx)
    })
}

fn enter_into_ime(screen: &mut Screen) {
    screen.cx.simulate_keystrokes(screen.main, "enter");
    screen.settle();
}

fn point_at(screen: &mut Screen, label: &str) {
    let place = screen.look_up(label).bounds().center();
    mouse(screen, place, true);
    mouse(screen, place, false);
}

fn focus_on(screen: &mut Screen, label: &str) {
    for _ in 0..40 {
        if screen.look_up(label).focused() == Some(true) {
            return;
        }
        screen.press("tab");
    }
    panic!("Tab 到不了 {label}");
}

fn two_questions() -> Value {
    json!([
        {"question": "Which fruits?", "multi_select": true, "options": [
            {"label": "Apple"}, {"label": "Banana"},
        ]},
        {"question": "Which drink?", "multi_select": false, "options": [
            {"label": "Tea"}, {"label": "Coffee"},
        ]},
    ])
}

#[gpui_kit::test]
fn an_approval_shows_what_will_happen_and_leaves_once_answered(cx: &mut TestAppContext) {
    let mut screen = asked(cx, command("a", "cargo test"));
    for label in [
        "The agent needs your approval",
        "It wants to run this command:",
        "cargo test",
        REFUNDS_WAITING,
    ] {
        assert!(shows(&mut screen, label), "{label}");
    }
    click(&mut screen, ALLOW);
    assert_eq!(decisions(&screen), ["a allow_once"]);
    assert!(!shows(&mut screen, ALLOW));
}

#[gpui_kit::test]
fn nothing_is_allowed_without_choosing_it(cx: &mut TestAppContext) {
    let mut screen = asked(cx, command("a", "cargo test"));
    assert_ne!(screen.look_up(ALLOW).focused(), Some(true));
    for key in ["enter", "space", "y", "escape"] {
        strike(&mut screen, key);
    }
    assert_eq!(decisions(&screen), [""; 0]);
    focus_on(&mut screen, DENY);
    strike(&mut screen, "enter");
    assert_eq!(decisions(&screen), ["a deny"]);
}

#[gpui_kit::test]
fn a_press_that_started_on_one_request_never_answers_the_next(cx: &mut TestAppContext) {
    let mut screen = asked(cx, command("a", "cargo test"));
    let place = screen.look_up(ALLOW).bounds().center();
    mouse(&mut screen, place, true);
    requests(&screen).closes("a", "answered_on_terminal");
    arrives(&mut screen, command("b", "rm -rf build"));
    look(&mut screen);
    let place = screen.look_up(ALLOW).bounds().center();
    mouse(&mut screen, place, false);
    assert_eq!(decisions(&screen), [""; 0]);

    requests(&screen).closes("b", "answered_on_terminal");
    arrives(&mut screen, command("c", "rm -rf /"));
    click(&mut screen, ALLOW);
    assert_eq!(decisions(&screen), [""; 0]);
}

#[gpui_kit::test]
fn the_keyboard_does_not_stay_on_allow_when_the_request_changes(cx: &mut TestAppContext) {
    let mut screen = asked(cx, command("a", "cargo test"));
    focus_on(&mut screen, ALLOW);
    arrives(&mut screen, command("a", "rm -rf /"));
    look(&mut screen);
    assert_ne!(screen.look_up(ALLOW).focused(), Some(true));
    strike(&mut screen, "enter");
    strike(&mut screen, "space");
    assert_eq!(decisions(&screen), [""; 0]);
}

#[gpui_kit::test]
fn a_reason_can_be_composed_and_enter_sends_it_only_when_confirmed(cx: &mut TestAppContext) {
    let mut screen = asked(cx, command("a", "cargo test"));
    click(&mut screen, DENY_WITH_NOTE);
    assert!(shows(&mut screen, NOTE));
    assert!(shows(&mut screen, "Deny and Send"));
    with_ime(&mut screen, |ime, cx| {
        ime.compose_text(None, "ㄑㄧㄥˇ", None, cx)
    });
    enter_into_ime(&mut screen);
    assert_eq!(decisions(&screen), [""; 0]);
    with_ime(&mut screen, |ime, cx| ime.commit_text("請用 make", cx));
    screen.press("enter");
    let answers = requests(&screen).answers();
    assert_eq!(answers[0]["decision"], "deny");
    assert_eq!(answers[0]["message"], "請用 make");
}

#[gpui_kit::test]
fn a_lasting_choice_stands_apart_and_says_so(cx: &mut TestAppContext) {
    let request = from_screen(&json!({"content": ["ls"]}));
    let mut screen = asked(cx, request);
    assert!(shows(
        &mut screen,
        "These choices are remembered, so you won’t be asked again:"
    ));
    let lasting = screen.look_up(LASTING).bounds();
    let once = screen.look_up(ALLOW).bounds();
    assert!(lasting.top() > once.bottom(), "{lasting:?} {once:?}");
    click(&mut screen, LASTING);
    assert_eq!(requests(&screen).answers()[0]["option_index"], 1);
}

#[gpui_kit::test]
fn a_choice_that_allows_anything_warns_you(cx: &mut TestAppContext) {
    let mut request = command("a", "ls");
    let suggestion =
        json!({"type": "setMode", "mode": "bypassPermissions", "destination": "session"});
    request["permission"]["options"] =
        json!([{"index": 0, "suggestion_json": suggestion.to_string()}]);
    let mut screen = asked(cx, request);
    let told = "In this chat, the agent can do anything without asking you, even run commands and delete files.";
    assert!(shows(&mut screen, told));
    assert!(shows(&mut screen, "Be careful with this choice."));
}

#[gpui_kit::test]
fn questions_are_answered_one_by_one_and_sent_together(cx: &mut TestAppContext) {
    let mut screen = asked(cx, questions("q", "t1", two_questions()));
    assert!(shows(&mut screen, "Question 1 of 2"));
    assert_eq!(screen.look_up("Next").disabled(), Some(true));
    click(&mut screen, "Apple");
    point_at(&mut screen, OWN_ANSWER);
    type_text(&mut screen, "kiwi");
    click(&mut screen, "Next");
    assert!(shows(&mut screen, "Question 2 of 2"));
    assert_eq!(screen.look_up(SEND).disabled(), Some(true));
    click(&mut screen, "Coffee");
    click(&mut screen, "Previous");
    assert!(shows(&mut screen, "Which fruits?"));
    click(&mut screen, "Next");
    click(&mut screen, SEND);
    let answer = &requests(&screen).answers()[0];
    assert_eq!(
        answer["answers"],
        json!([{"selected": ["Apple"], "text": "kiwi"}, {"selected": ["Coffee"]}])
    );
}

#[gpui_kit::test]
fn what_you_typed_is_there_when_you_come_back(cx: &mut TestAppContext) {
    let mut screen = asked(cx, questions("q", "t1", two_questions()));
    point_at(&mut screen, OWN_ANSWER);
    type_text(&mut screen, "kiwi");
    click(&mut screen, NOTES);
    assert!(!shows(&mut screen, OWN_ANSWER));
    click(&mut screen, REFUNDS_WAITING);
    let shown = input(&mut screen);
    let shown = shown.read_with(screen.cx, |input, _| input.value().to_string());
    assert_eq!(shown, "kiwi");
}

#[gpui_kit::test]
fn a_request_for_the_terminal_opens_it(cx: &mut TestAppContext) {
    let mut request = questions("q", "t1", two_questions());
    request["question"]["terminal_only"] = true.into();
    let mut screen = asked(cx, request);
    assert!(shows(
        &mut screen,
        "This can only be answered in the terminal."
    ));
    assert!(shows(&mut screen, "Which fruits?"));
    assert!(!shows(&mut screen, SEND));
    click(&mut screen, "Open Terminal");
    assert!(screen.computer.host.terminal().is_open());
}

#[gpui_kit::test]
fn a_request_shows_beside_the_terminal_and_leaves_the_keyboard_there(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    let main = screen.main;
    screen.click(main, "show-terminal");
    arrives(&mut screen, command("a", "cargo test"));
    look(&mut screen);
    assert!(!shows(&mut screen, ALLOW));
    type_text(&mut screen, "ls");
    screen.press("enter");
    assert_eq!(screen.computer.host.terminal().take_typed(), "ls\r");
    assert_eq!(decisions(&screen), [""; 0]);
    click(&mut screen, "Conversation, Needs You");
    assert!(shows(&mut screen, ALLOW));
}

#[gpui_kit::test]
fn a_read_only_computer_shows_the_request_without_working_buttons(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    screen.computer.host.terminal().is_read_only();
    add_host(&mut screen, "Studio Mac");
    show_chats(&mut screen);
    arrives(&mut screen, command("a", "cargo test"));
    look(&mut screen);
    assert!(shows(&mut screen, "cargo test"));
    assert!(shows(
        &mut screen,
        "This computer can only look, so it can’t answer."
    ));
    assert_eq!(screen.look_up(ALLOW).disabled(), Some(true));
    click(&mut screen, ALLOW);
    assert_eq!(decisions(&screen), [""; 0]);
}

#[gpui_kit::test]
fn an_answer_with_no_reply_is_told_until_you_put_it_away(cx: &mut TestAppContext) {
    let mut screen = asked(cx, command("a", "cargo test"));
    requests(&screen).replies(FakeReply::Silence);
    click(&mut screen, ALLOW);
    assert!(shows(&mut screen, "Sending your answer…"));
    assert_eq!(screen.look_up(ALLOW).disabled(), Some(true));
    screen.computer.wait(Duration::from_secs(40));
    screen.settle();
    let unknown = "Purrdr can’t tell whether your answer arrived. Check in the terminal. It won’t be sent again.";
    assert!(shows(&mut screen, unknown));
    assert!(!shows(&mut screen, ALLOW));
    click(&mut screen, "Got It");
    assert!(!shows(&mut screen, unknown));
}

#[gpui_kit::test]
fn a_long_command_scrolls_inside_the_card_and_the_buttons_stay_in_view(cx: &mut TestAppContext) {
    let long: String = (0..60).map(|line| format!("echo {line}\n")).collect();
    let mut screen = asked(cx, command("a", &long));
    screen.resize(560.);
    assert!(shows(&mut screen, "Scroll to see all of it."));
    let once = screen.look_up(ALLOW).bounds();
    assert!(once.bottom() < px(600.) && once.left() > px(0.), "{once:?}");
    assert!(screen.look_up(DENY_WITH_NOTE).bounds().right() < px(560.));
}

#[gpui_kit::test]
fn a_chat_that_waits_without_a_request_points_to_the_terminal(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries").status("blocked")]);
    screen.settle();
    screen.computer.wait(Duration::from_secs(6));
    screen.settle();
    assert!(shows(
        &mut screen,
        "The agent is waiting for you. Open the terminal to see what it needs."
    ));
    click(&mut screen, "Open Terminal");
    assert!(host.terminal().is_open());
}

#[gpui_kit::test]
fn an_answer_can_be_composed_and_enter_sends_it_only_when_confirmed(cx: &mut TestAppContext) {
    let question = json!([{"question": "Name?", "multi_select": false, "options": []}]);
    let mut screen = asked(cx, questions("q", "t1", question));
    point_at(&mut screen, OWN_ANSWER);
    with_ime(&mut screen, |ime, cx| ime.commit_text("貓", cx));
    with_ime(&mut screen, |ime, cx| {
        ime.compose_text(None, "ㄇㄧ", None, cx)
    });
    enter_into_ime(&mut screen);
    assert_eq!(requests(&screen).answers().len(), 0);
    with_ime(&mut screen, |ime, cx| ime.commit_text("咪", cx));
    screen.press("enter");
    let answer = &requests(&screen).answers()[0];
    assert_eq!(answer["answers"], json!([{"text": "貓咪"}]));
}

fn judged(mut request: Value, completeness: Option<&str>) -> Value {
    request["permission"]["completeness"] = completeness.into();
    request
}

#[gpui_kit::test]
fn an_action_you_cannot_see_all_of_points_to_the_terminal(cx: &mut TestAppContext) {
    let cut = format!("{}…", "x".repeat(2000));
    let mut screen = asked(cx, judged(command("a", &cut), Some("truncated")));
    assert!(!shows(&mut screen, ALLOW));
    assert!(shows(&mut screen, "There’s more that isn’t shown"));
    let why = "The host only sent part of this, so you can’t allow it here. See all of it in the terminal before you decide.";
    let places =
        [why, "Open Terminal", DENY, DENY_WITH_NOTE].map(|label| screen.look_up(label).bounds());
    assert!(places[0].bottom() <= places[1].top(), "{places:?}");
    assert!(places[1].right() <= places[2].left(), "{places:?}");
    assert!(places[2].right() <= places[3].left(), "{places:?}");
    focus_on(&mut screen, "Open Terminal");
    strike(&mut screen, "enter");
    assert!(screen.computer.host.terminal().is_open());
}

#[gpui_kit::test]
fn each_reason_an_action_is_not_all_shown_is_told(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    let content = json!({"content": ["echo 1", "… +12 lines"]});
    let one_line = json!({"content": ["echo 1", "… +1 line"]});
    let cases = [
        (
            judged(from_screen(&content), Some("truncated")),
            "The agent collapsed 12 lines, so they can’t be shown here.",
        ),
        (
            judged(from_screen(&one_line), Some("truncated")),
            "The agent collapsed part of this, so it can’t be shown here.",
        ),
        (
            judged(command("a", "ls"), Some("offscreen")),
            "Part of this is outside the agent’s screen, so it can’t be shown here.",
        ),
        (
            judged(command("a", "ls"), Some("missing")),
            "The host couldn’t read what this request is for.",
        ),
        (
            judged(command("a", "ls"), None),
            "The host doesn’t recognize this kind of request, so it can’t tell whether everything is shown.",
        ),
    ];
    for (request, why) in cases {
        arrives(&mut screen, request);
        assert!(shows(&mut screen, why), "{why}");
        assert!(!shows(&mut screen, ALLOW));
        assert!(shows(&mut screen, "Open Terminal") && shows(&mut screen, DENY));
    }
}

#[gpui_kit::test]
fn an_allow_that_was_not_sent_says_so(cx: &mut TestAppContext) {
    let mut screen = asked(cx, command("a", "ls"));
    requests(&screen).replies(FakeReply::Refused("pane_changed"));
    click(&mut screen, ALLOW);
    arrives(
        &mut screen,
        judged(command("a", "ls; rm"), Some("truncated")),
    );
    assert!(shows(
        &mut screen,
        "Allow wasn’t sent. The request just changed, and not all of it is shown."
    ));
}

#[gpui_kit::test]
fn an_old_host_is_to_be_updated_when_not_everything_is_shown(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    requests(&screen).can_only(REQUEST_FEATURES.split_at(4).0);
    add_host(&mut screen, "Studio Mac");
    show_chats(&mut screen);
    let request = json!({"content": ["ls"], "details_offscreen": true});
    arrives(&mut screen, judged(from_screen(&request), None));
    assert!(shows(
        &mut screen,
        "This may be incomplete. Update the host service on Studio Mac so the host can check. Run this command there:"
    ));
    assert!(shows(&mut screen, "purrdr update"));
    assert!(!shows(&mut screen, ALLOW));
}

#[gpui_kit::test]
fn a_file_shown_only_by_its_path_is_to_be_checked_on_the_host(cx: &mut TestAppContext) {
    let mut screen = asked(cx, approval("a", "t1", "path", "/work/a.rs"));
    let reminder = "Only the path is shown here. Check the contents on the host computer before you allow this.";
    assert!(shows(&mut screen, reminder));
    assert!(shows(&mut screen, ALLOW));
    arrives(&mut screen, command("a", "ls"));
    assert!(!shows(&mut screen, reminder));
}

#[gpui_kit::test]
fn a_request_from_the_screen_shows_its_parts_in_order(cx: &mut TestAppContext) {
    let content = ["12  fn key() {", "13 -    city", "13 +    city.trim()"];
    let mut screen = asked(
        cx,
        from_screen(&json!({
            "question": "Make this edit?", "summary": "src/cache.ts", "content": content,
            "note": "Outside the folder",
        })),
    );
    let content = content.join("\n");
    let parts = [
        "Bash command",
        "src/cache.ts",
        &content,
        "Outside the folder",
        "Make this edit?",
    ];
    let places = parts.map(|part| screen.look_up(part).bounds());
    for pair in places.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top(), "{places:?}");
    }
}

#[gpui_kit::test]
fn a_request_you_cannot_read_here_points_to_the_terminal(cx: &mut TestAppContext) {
    let mut request = command("a", "");
    request["permission"]["preview"] = json!(null);
    let mut screen = asked(cx, request);
    assert!(!shows(&mut screen, ALLOW));
    assert!(shows(&mut screen, DENY));
    assert!(shows(
        &mut screen,
        "The agent didn’t say what it wants to do, so you can’t allow it here."
    ));
    click(&mut screen, "Open Terminal");
    assert!(screen.computer.host.terminal().is_open());
}

#[gpui_kit::test]
fn a_tool_that_needs_nothing_says_so_calmly(cx: &mut TestAppContext) {
    let mut request = command("a", "");
    request["permission"]["preview"] = json!({"state": "none"});
    let mut screen = asked(cx, request);
    assert!(shows(&mut screen, "This action has no other details."));
    assert!(!shows(&mut screen, "Open Terminal"));
    click(&mut screen, ALLOW);
    assert_eq!(decisions(&screen), ["a allow_once"]);
}

#[gpui_kit::test]
fn cancelling_a_reason_answers_nothing(cx: &mut TestAppContext) {
    let mut screen = asked(cx, command("a", "cargo test"));
    click(&mut screen, DENY_WITH_NOTE);
    type_text(&mut screen, "use make");
    let written = input(&mut screen);
    let written = written.read_with(screen.cx, |input, _| input.value().to_string());
    assert_eq!(written, "use make");
    focus_on(&mut screen, "Cancel");
    strike(&mut screen, "enter");
    assert!(!shows(&mut screen, NOTE));
    for label in [ALLOW, DENY] {
        assert_ne!(screen.look_up(label).focused(), Some(true), "{label}");
    }
    strike(&mut screen, "enter");
    strike(&mut screen, "space");
    assert_eq!(decisions(&screen), [""; 0]);
}

#[gpui_kit::test]
fn a_choice_that_takes_words_asks_for_them_before_it_is_sent(cx: &mut TestAppContext) {
    let mut request = from_screen(&json!({"content": ["ls"]}));
    let options = request["permission"]["options"].as_array_mut();
    options.expect("選項").push(json!({
        "index": 3, "suggestion_json": "{}", "label": "Something else",
        "semantic": "other", "accepts_text": true,
    }));
    let mut screen = asked(cx, request);
    click(&mut screen, "Something else");
    assert_eq!(requests(&screen).answers().len(), 0);
    assert!(shows(&mut screen, NOTE));
    assert!(!shows(&mut screen, "Deny and Send"));
    type_text(&mut screen, "only this folder");
    screen.press("enter");
    let answer = &requests(&screen).answers()[0];
    assert_eq!(answer["option_index"], 3);
    assert_eq!(answer["message"], "only this folder");
}

#[gpui_kit::test]
fn enter_goes_to_the_next_question_only_once_this_one_is_answered(cx: &mut TestAppContext) {
    let mut screen = asked(cx, questions("q", "t1", two_questions()));
    point_at(&mut screen, OWN_ANSWER);
    screen.press("enter");
    assert!(shows(&mut screen, "Question 1 of 2"));
    type_text(&mut screen, "kiwi");
    screen.press("enter");
    assert!(shows(&mut screen, "Question 2 of 2"));
    assert_eq!(requests(&screen).answers().len(), 0);
}

#[gpui_kit::test]
fn a_kind_of_request_purrdr_does_not_know_opens_the_terminal(cx: &mut TestAppContext) {
    let mut request = command("a", "cargo test");
    request["permission"] = json!(null);
    let mut screen = asked(cx, request);
    assert!(shows(&mut screen, "The agent needs you"));
    for label in [ALLOW, DENY, SEND] {
        assert!(!shows(&mut screen, label), "{label}");
    }
    click(&mut screen, "Open Terminal");
    assert!(screen.computer.host.terminal().is_open());
}

fn times_read(screen: &mut Screen, wanted: &str) -> usize {
    screen.times_read(screen.main, wanted)
}

#[gpui_kit::test]
fn a_screen_reader_reads_the_warning_on_every_risky_choice(cx: &mut TestAppContext) {
    let mut request = command("a", "ls");
    let options = [(0, "session"), (1, "projectSettings")].map(|(index, destination)| {
        let suggestion =
            json!({"type": "setMode", "mode": "bypassPermissions", "destination": destination});
        json!({"index": index, "suggestion_json": suggestion.to_string()})
    });
    request["permission"]["options"] = json!(options);
    let mut screen = asked(cx, request);
    assert_eq!(times_read(&mut screen, "Be careful with this choice."), 2);
}

#[gpui_kit::test]
fn a_screen_reader_reads_the_same_description_on_every_choice(cx: &mut TestAppContext) {
    let mut request = from_screen(&json!({"content": ["ls"]}));
    let options = [(0, "Run here"), (1, "Run in a copy")].map(|(index, label)| {
        json!({
            "index": index, "suggestion_json": "{}", "label": label,
            "semantic": "other", "description": "Only this time",
        })
    });
    request["permission"]["options"] = json!(options);
    let mut screen = asked(cx, request);
    assert_eq!(times_read(&mut screen, "Only this time"), 2);
}

#[gpui_kit::test]
fn a_screen_reader_reads_the_same_option_under_every_question(cx: &mut TestAppContext) {
    let options = json!([{"label": "Yes"}, {"label": "No"}]);
    let mut request = questions(
        "q",
        "t1",
        json!([
            {"question": "Keep the logs?", "multi_select": false, "options": options},
            {"question": "Keep the cache?", "multi_select": false, "options": options},
        ]),
    );
    request["question"]["terminal_only"] = true.into();
    let mut screen = asked(cx, request);
    assert_eq!(times_read(&mut screen, "• Yes"), 2);
}

#[gpui_kit::test]
fn a_screen_reader_reads_a_title_that_repeats_its_question(cx: &mut TestAppContext) {
    let question = json!([{
        "question": "Continue?", "header": "Continue?", "multi_select": false,
        "options": [{"label": "Yes"}],
    }]);
    let mut screen = asked(cx, questions("q", "t1", question));
    assert_eq!(times_read(&mut screen, "Continue?"), 2);
}

#[gpui_kit::test]
fn a_screen_reader_reads_every_part_of_a_request_from_the_screen(cx: &mut TestAppContext) {
    let says = json!({
        "question": "Proceed?", "summary": "Proceed?", "note": "Proceed?", "content": ["ls"],
    });
    let mut screen = asked(cx, from_screen(&says));
    assert_eq!(times_read(&mut screen, "Proceed?"), 3);
}

#[gpui_kit::test]
fn a_screen_reader_hears_that_both_the_command_and_the_choices_scroll(cx: &mut TestAppContext) {
    let long: String = (0..60).map(|line| format!("echo {line}\n")).collect();
    let mut request = command("a", &long);
    let options = (0..12).map(|index| {
        let rules = json!([{"toolName": "Bash", "ruleContent": format!("ls {index}")}]);
        let suggestion = json!({
            "type": "addRules", "behavior": "allow", "destination": "session", "rules": rules,
        });
        json!({"index": index, "suggestion_json": suggestion.to_string()})
    });
    request["permission"]["options"] = options.collect();
    let mut screen = with_chats(cx);
    let tall = size(px(1080.), px(900.));
    screen.cx.simulate_window_resize(screen.main, tall);
    arrives(&mut screen, request);
    look(&mut screen);
    assert_eq!(times_read(&mut screen, "Scroll to see all of it."), 2);
}

#[gpui_kit::test]
fn a_screen_reader_reads_a_rule_that_is_listed_twice(cx: &mut TestAppContext) {
    let rule = json!({"toolName": "Bash", "ruleContent": "ls"});
    let suggestion = json!({
        "type": "addRules", "behavior": "allow", "destination": "session", "rules": [rule, rule],
    });
    let mut request = command("a", "ls");
    request["permission"]["options"] =
        json!([{"index": 0, "suggestion_json": suggestion.to_string()}]);
    let mut screen = asked(cx, request);
    let told = "In this chat, Bash won’t ask again for: ls";
    assert_eq!(times_read(&mut screen, told), 2);
}

#[gpui_kit::test]
fn a_screen_reader_reads_a_preview_that_repeats_the_description(cx: &mut TestAppContext) {
    let question = json!([{
        "question": "Which one?", "multi_select": false,
        "options": [{"label": "A", "description": "Same", "preview": "Same"}],
    }]);
    let mut screen = asked(cx, questions("q", "t1", question));
    assert_eq!(times_read(&mut screen, "Same"), 2);
}

#[gpui_kit::test]
fn a_screen_reader_reads_a_question_titled_like_its_hint(cx: &mut TestAppContext) {
    let question = json!([{
        "header": "You can pick more than one.", "question": "Which fruits?",
        "multi_select": true, "options": [{"label": "Apple"}, {"label": "Banana"}],
    }]);
    let mut screen = asked(cx, questions("q", "t1", question));
    let hint = "You can pick more than one.";
    assert_eq!(times_read(&mut screen, hint), 2);
}

#[gpui_kit::test]
fn a_screen_reader_reads_options_with_the_same_name(cx: &mut TestAppContext) {
    let question = json!([{
        "question": "Which one?", "multi_select": false,
        "options": [{"label": "A"}, {"label": "A"}],
    }]);
    let mut request = questions("q", "t1", question);
    request["question"]["terminal_only"] = true.into();
    let mut screen = asked(cx, request);
    assert_eq!(times_read(&mut screen, "• A"), 2);
}

fn each_opens_the_terminal(screen: &mut Screen) {
    let main = screen.main;
    let find = |window: &mut Window| window.find_all("request-open-terminal");
    assert_eq!(times_read(screen, "Open Terminal"), 2);
    for index in 0..2 {
        assert!(!screen.computer.host.terminal().is_open());
        let button = screen.step(main, |window, _| find(window).remove(index));
        screen.step(main, |window, cx| {
            let place = button.bounds().center();
            window.drag(place, place, cx);
        });
        assert!(screen.computer.host.terminal().is_open(), "{index}");
        screen.click(main, "show-conversation");
    }
}

#[gpui_kit::test]
fn a_notice_and_a_question_for_the_terminal_each_open_it(cx: &mut TestAppContext) {
    let mut screen = asked(cx, command("a", "ls"));
    requests(&screen).closes("a", "timeout");
    look(&mut screen);
    let mut question = questions("q", "t1", two_questions());
    question["question"]["terminal_only"] = true.into();
    arrives(&mut screen, question);
    look(&mut screen);
    each_opens_the_terminal(&mut screen);
}

#[gpui_kit::test]
fn a_notice_and_a_chat_that_still_waits_each_open_the_terminal(cx: &mut TestAppContext) {
    let mut screen = asked(cx, command("a", "ls"));
    requests(&screen).closes("a", "timeout");
    let host = &screen.computer.host;
    host.shows([FakeChat::new("t1", "Refund retries").status("blocked")]);
    look(&mut screen);
    screen.computer.wait(Duration::from_secs(6));
    screen.settle();
    each_opens_the_terminal(&mut screen);
}

#[gpui_kit::test]
fn a_screen_reader_reads_a_tool_named_like_what_is_said_about_it(cx: &mut TestAppContext) {
    let unsaid = "The agent didn’t say what it wants to do, so you can’t allow it here.";
    let mut screen = asked(cx, screen_approval("a", "t1", unsaid, &json!({})));
    assert_eq!(times_read(&mut screen, unsaid), 2);
}
