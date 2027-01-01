use crate::support;

use std::time::Duration;

use gpui_kit::test::{TestInput, TestQueryExt as _, TestWindowExt};
use gpui_kit::{ElementId, ElementInputHandler, Pixels, TestAppContext, px};
use purrdr_desktop::MenuLine;
use purrdr_desktop_core::Viewer;
use purrdr_desktop_testing::{FakeChat, FakeHost, FakeMessage};
use support::{PASTE, Screen, add_host, type_text};

const FIELD: &str = "Message Claude Code";
const REFUNDS: &str = "Refund retries, Idle, Studio Mac";
const NOTES: &str = "Release notes, Idle, Studio Mac";
const TOGGLE: &str = if cfg!(target_os = "macos") {
    "ctrl-cmd-t"
} else {
    "ctrl-shift-t"
};
const SEARCH: &str = if cfg!(target_os = "macos") {
    "alt-cmd-f"
} else {
    "ctrl-shift-f"
};

fn chats(status: &'static str) -> [FakeChat; 2] {
    [
        FakeChat::new("t1", "Refund retries").status(status),
        FakeChat::new("t2", "Release notes"),
    ]
}

fn listed(screen: &mut Screen) -> FakeHost {
    screen.resize(1080.);
    add_host(screen, "Studio Mac");
    let host = screen.computer.host.clone();
    let messages = (0..60).map(|at| FakeMessage::agent(&format!("m{at}"), &format!("Line {at}")));
    host.writes("t1", messages);
    host.writes("t2", [FakeMessage::agent("n1", "Shipped.")]);
    host.shows(chats("idle"));
    screen.settle();
    host
}

fn talking(cx: &mut TestAppContext) -> (Screen<'_>, FakeHost) {
    let mut screen = Screen::open(cx);
    let host = listed(&mut screen);
    open(&mut screen, REFUNDS);
    write_here(&mut screen);
    (screen, host)
}

fn open(screen: &mut Screen, chat: &str) {
    let main = screen.main;
    screen.click_label(main, chat);
}

fn write_here(screen: &mut Screen) {
    let main = screen.main;
    let input = screen
        .cx
        .update(|cx| purrdr_desktop::composer_input(&Viewer::Main, cx));
    let id = ("input", input.expect("有輸入框").entity_id());
    screen.click(main, id);
}

fn draft(screen: &mut Screen) -> String {
    let field = screen.look_up(FIELD);
    field.value().unwrap_or_default().to_owned()
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn click(screen: &mut Screen, label: &str) {
    let main = screen.main;
    screen.click_label(main, label);
}

fn height(screen: &mut Screen) -> Pixels {
    screen.look_up(FIELD).bounds().size.height
}

fn with_ime(screen: &mut Screen, action: impl FnOnce(&mut TestInput, &mut gpui_kit::App)) {
    let main = screen.main;
    let field = |cx: &gpui_kit::App| purrdr_desktop::composer_input(&Viewer::Main, cx);
    screen.step(main, |window, cx| {
        let input = field(cx).expect("有輸入框");
        let id: ElementId = ("input", input.entity_id()).into();
        let bounds = window.find(id).bounds();
        let handler = ElementInputHandler::new(bounds, input);
        action(&mut TestInput::new(handler, window), cx);
    });
}

fn compose(screen: &mut Screen, text: &str) {
    with_ime(screen, |ime, cx| ime.compose_text(None, text, None, cx));
}

fn is_composing(screen: &mut Screen) -> bool {
    let mut marked = false;
    with_ime(screen, |ime, cx| {
        marked = ime.marked_text_range(cx).is_some()
    });
    marked
}

#[gpui_kit::test]
fn enter_sends_and_shift_or_alt_enter_starts_a_new_line(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    type_text(&mut screen, "one");
    screen.press("shift-enter");
    type_text(&mut screen, "two");
    screen.press("alt-enter");
    type_text(&mut screen, "three");
    assert_eq!(host.agent().times_asked(), 0);
    assert_eq!(draft(&mut screen), "one\ntwo\nthree");
    screen.press("enter");
    assert_eq!(host.agent().prompts(), ["one\ntwo\nthree"]);
    assert_eq!(draft(&mut screen), "");
    screen.press("enter");
    assert_eq!(host.agent().times_asked(), 1);
}

#[gpui_kit::test]
fn the_send_button_waits_for_something_to_send(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    assert_eq!(screen.look_up("Send").disabled(), Some(true));
    type_text(&mut screen, "hello");
    assert_ne!(screen.look_up("Send").disabled(), Some(true));
    click(&mut screen, "Send");
    assert_eq!(host.agent().prompts(), ["hello"]);
    type_text(&mut screen, "again");
    assert_eq!(draft(&mut screen), "again");
}

#[gpui_kit::test]
fn keys_that_belong_to_the_input_method_do_nothing_else(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    compose(&mut screen, "ㄋㄧˇ");
    screen.press("enter");
    screen.press("alt-enter");
    screen.press("shift-enter");
    screen.press("tab");
    screen.press("pageup");
    assert_eq!(host.agent().times_asked(), 0);
    assert!(is_composing(&mut screen));
    assert_eq!(draft(&mut screen), "ㄋㄧˇ");
    assert!(shows(&mut screen, "Claude Code: Line 59"));
    with_ime(&mut screen, |ime, cx| ime.commit_text("你", cx));
    screen.press("enter");
    assert_eq!(host.agent().prompts(), ["你"]);
}

#[gpui_kit::test]
fn news_from_the_host_does_not_disturb_what_is_being_composed(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    type_text(&mut screen, "a");
    compose(&mut screen, "ㄋㄧˇ");
    host.writes("t1", [FakeMessage::agent("x1", "News")]);
    host.shows(chats("working"));
    screen.settle();
    assert!(is_composing(&mut screen));
    with_ime(&mut screen, |ime, cx| ime.commit_text("你", cx));
    assert_eq!(draft(&mut screen), "a你");
}

#[gpui_kit::test]
fn the_first_enter_after_coming_back_from_another_field_sends_once(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    compose(&mut screen, "ㄋㄧˇ");
    screen.press(SEARCH);
    write_here(&mut screen);
    assert!(!is_composing(&mut screen));
    screen.press("enter");
    assert_eq!(host.agent().prompts(), ["ㄋㄧˇ"]);
    assert_eq!(draft(&mut screen), "");
}

#[gpui_kit::test]
fn each_chat_shows_its_own_draft(cx: &mut TestAppContext) {
    let (mut screen, _) = talking(cx);
    type_text(&mut screen, "for ");
    compose(&mut screen, "ㄋㄧˇ");
    screen.press("ctrl-tab");
    assert_eq!(draft(&mut screen), "");
    assert!(!is_composing(&mut screen));
    type_text(&mut screen, "notes");
    screen.press("ctrl-shift-tab");
    assert_eq!(draft(&mut screen), "for ㄋㄧˇ");
    screen.press("ctrl-tab");
    assert_eq!(draft(&mut screen), "notes");
}

#[gpui_kit::test]
fn what_i_send_shows_up_at_once_and_only_once(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    screen.press("pageup pageup");
    assert!(!shows(&mut screen, "Claude Code: Line 59"));
    host.agent().holds_answers();
    type_text(&mut screen, "Go on");
    screen.press("enter");
    assert!(shows(&mut screen, "You: Go on"));
    assert!(shows(&mut screen, "Sending…"));
    assert!(shows(&mut screen, "Claude Code: Line 59"));
    host.agent().answers();
    screen.settle();
    assert!(shows(&mut screen, "Delivered"));
    host.writes("t1", [FakeMessage::user("u1", "Go on")]);
    screen.settle();
    assert!(shows(&mut screen, "You: Go on"));
    assert!(!shows(&mut screen, "Delivered"));
}

#[gpui_kit::test]
fn a_first_message_is_shown_in_a_chat_without_a_conversation(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let host = listed(&mut screen);
    host.shows([FakeChat::new("t9", "Fresh start")]);
    screen.settle();
    open(&mut screen, "Fresh start, Idle, Studio Mac");
    write_here(&mut screen);
    type_text(&mut screen, "Hello");
    screen.press("enter");
    assert!(shows(&mut screen, "You: Hello"));
    assert!(!shows(
        &mut screen,
        "Nothing here yet. Messages show up once the agent starts."
    ));
}

#[gpui_kit::test]
fn a_message_that_failed_can_be_sent_again_or_put_back(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    host.agent().refuses("pane_changed", None);
    type_text(&mut screen, "Keep me");
    screen.press("enter");
    assert!(shows(&mut screen, "You: Keep me"));
    let why = "Not sent. Something else is running in this chat now.";
    assert!(shows(&mut screen, why));
    click(&mut screen, "Put Back in Message Box");
    assert!(!shows(&mut screen, why));
    assert_eq!(draft(&mut screen), "Keep me");
    type_text(&mut screen, "!");
    assert_eq!(draft(&mut screen), "Keep me!");
    screen.press("enter");
    host.agent().accepts();
    click(&mut screen, "Send Again");
    assert!(shows(&mut screen, "Delivered"));
    assert_eq!(host.agent().prompts(), ["Keep me!"]);
}

#[gpui_kit::test]
fn an_unknown_outcome_leaves_the_choice_to_me(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    host.agent().refuses("request_interrupted", None);
    type_text(&mut screen, "Maybe");
    screen.press("enter");
    let unsure = "This may or may not have arrived. Check the conversation, then decide.";
    assert!(shows(&mut screen, unsure));
    assert!(!shows(&mut screen, "Put Back in Message Box"));
    assert!(shows(&mut screen, "Send Again"));
    click(&mut screen, "Hide");
    assert!(!shows(&mut screen, unsure));
    assert!(!shows(&mut screen, "You: Maybe"));
}

fn uncertain_after_reopening<'a>(
    forget: impl Fn(&mut serde_json::Value),
    cx: &'a mut TestAppContext,
) -> (Screen<'a>, FakeHost) {
    let (mut screen, host) = talking(cx);
    screen.computer.wait(Duration::from_secs(6));
    host.agent().refuses("request_interrupted", None);
    type_text(&mut screen, "Maybe");
    screen.press("enter");
    host.agent().accepts();
    let main = screen.main;
    screen.step(main, |window, _| window.remove_window());
    let Screen { cx, computer, .. } = screen;
    let file = computer.local_folder().join("unsent").join("messages.json");
    let kept = std::fs::read(&file).expect("保存的訊息");
    let mut kept = serde_json::from_slice(&kept).expect("JSON");
    forget(&mut kept);
    std::fs::write(file, kept.to_string()).expect("改寫");
    let mut screen = Screen::open_on(computer, cx);
    screen.resize(1080.);
    screen.computer.finish_retries();
    screen.settle();
    if !shows(&mut screen, "You: Maybe") {
        open(&mut screen, REFUNDS);
    }
    (screen, host)
}

const NOT_CHECKED: &str = "This may have arrived, but that can no longer be checked. Look at the conversation before sending it again.";

#[gpui_kit::test]
fn a_message_that_cannot_be_checked_is_only_sent_as_a_new_one(cx: &mut TestAppContext) {
    let forget = |kept: &mut serde_json::Value| {
        kept[0].as_object_mut().expect("訊息").remove("sent");
    };
    let (mut screen, host) = uncertain_after_reopening(forget, cx);
    assert!(shows(&mut screen, NOT_CHECKED));
    assert!(!shows(&mut screen, "Send Again"));
    assert!(shows(&mut screen, "Hide"));
    let asked = host.agent().times_asked();
    screen.computer.wait(Duration::from_secs(600));
    screen.settle();
    assert_eq!(host.agent().times_asked(), asked);
    click(&mut screen, "Send as New Message");
    assert_eq!(host.agent().prompts(), ["Maybe"]);
    assert!(shows(&mut screen, "Delivered"));
}

#[gpui_kit::test]
fn a_message_whose_files_are_gone_goes_back_to_the_message_box(cx: &mut TestAppContext) {
    let forget = |kept: &mut serde_json::Value| {
        kept[0].as_object_mut().expect("訊息").remove("sent");
        kept[0]["files"] = serde_json::json!(["notes.txt"]);
    };
    let (mut screen, _) = uncertain_after_reopening(forget, cx);
    let gone = "The attachments weren’t kept. Put the message back, then add them again.";
    assert!(shows(&mut screen, &format!("{NOT_CHECKED} {gone}")));
    assert!(!shows(&mut screen, "Send as New Message"));
    click(&mut screen, "Put Back in Message Box");
    assert_eq!(draft(&mut screen), "Maybe");
}

#[gpui_kit::test]
fn an_agent_at_work_can_be_stopped(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    assert!(!shows(&mut screen, "Stop"));
    host.shows(chats("working"));
    screen.settle();
    assert!(shows(&mut screen, "Working"));
    host.agent().holds_answers();
    click(&mut screen, "Stop");
    assert!(shows(&mut screen, "Stopping…"));
    assert!(!shows(&mut screen, "Working"));
    assert_eq!(screen.look_up("Stop").disabled(), Some(true));
    host.agent().answers_at_once();
    host.shows(chats("idle"));
    screen.settle();
    assert!(!shows(&mut screen, "Stop"));
    assert!(shows(&mut screen, "Stopped."));

    host.shows(chats("working"));
    screen.settle();
    assert!(!shows(&mut screen, "Stopped."));
    host.agent().stops_with("stopped", Some(2), None);
    click(&mut screen, "Stop");
    let left = "Stopped, but 2 background tasks are still running.";
    assert!(shows(&mut screen, left));
}

#[gpui_kit::test]
fn a_computer_that_can_only_watch_says_so(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    screen.computer.host.terminal().is_read_only();
    let host = listed(&mut screen);
    open(&mut screen, REFUNDS);
    write_here(&mut screen);
    assert!(shows(&mut screen, "This computer can only watch"));
    let why = "To change this, pair again on Studio Mac without choosing read-only.";
    assert!(shows(&mut screen, why));
    type_text(&mut screen, "a");
    let field = screen.look_up("This computer can only watch");
    assert_eq!(field.value().unwrap_or_default(), "");
    host.shows(chats("working"));
    screen.settle();
    assert!(!shows(&mut screen, "Stop"));
}

const OFFLINE: &str = "Messages you send offline wait in line and go out when you reconnect. You can’t attach files or change the model offline.";

fn reconnects(screen: &mut Screen) {
    screen.computer.host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
}

#[gpui_kit::test]
fn messages_wait_in_line_while_the_host_is_offline(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    let main = screen.main;
    type_text(&mut screen, "La");
    host.goes_offline();
    screen.settle();
    assert!(shows(&mut screen, OFFLINE));
    assert_eq!(screen.find(main, "attach").disabled(), Some(true));
    type_text(&mut screen, "ter");
    assert_ne!(screen.look_up("Send").disabled(), Some(true));
    screen.press("enter");
    type_text(&mut screen, "Never mind");
    click(&mut screen, "Send");
    assert_eq!(draft(&mut screen), "");
    assert!(shows(&mut screen, "You: Later"));
    screen.click(main, "outgoing-2-cancel");
    assert!(!shows(&mut screen, "You: Never mind"));
    assert!(shows(&mut screen, "Queued · Sends when reconnected"));

    reconnects(&mut screen);
    assert_eq!(host.agent().prompts(), ["Later"]);
    assert!(!shows(&mut screen, OFFLINE));
}

#[gpui_kit::test]
fn a_message_that_waited_too_long_has_a_menu(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    host.goes_offline();
    screen.settle();
    type_text(&mut screen, "Too old");
    screen.press("enter");
    screen.computer.wait(Duration::from_mins(11));
    screen.settle();
    reconnects(&mut screen);
    let why = "This message waited more than 10 minutes, so it wasn’t sent.";
    assert!(shows(&mut screen, why));
    assert!(host.agent().prompts().is_empty());
    let main = screen.main;
    screen.right_click_label(main, "You: Too old");
    let choices = screen.panels.menu().map(|lines| {
        let names = lines.iter().map(|line| match line {
            MenuLine::Choice { name, .. } => name.clone(),
            _ => "-".into(),
        });
        names.collect::<Vec<_>>()
    });
    if let Some(choices) = choices {
        let expected = [
            "Send Again",
            "Put Back in Message Box",
            "Copy",
            "-",
            "Delete",
        ];
        assert_eq!(choices, expected);
    }
    screen.pick(main, "Put Back in Message Box");
    assert_eq!(draft(&mut screen), "Too old");
    assert!(!shows(&mut screen, "You: Too old"));
}

#[gpui_kit::test]
fn a_full_line_says_so_and_keeps_what_i_wrote(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    host.goes_offline();
    screen.settle();
    for _ in 0..30 {
        type_text(&mut screen, "Same");
        screen.press("enter");
    }
    type_text(&mut screen, "One more");
    screen.press("enter");
    let main = screen.main;
    assert!(screen.has(main, "cannot-queue"));
    assert!(shows(
        &mut screen,
        "30 Messages Are Already Waiting for This Host"
    ));
    assert_eq!(draft(&mut screen), "One more");
    assert_eq!(screen.look_up("Send").disabled(), Some(true));
}

#[gpui_kit::test]
fn a_closed_chat_keeps_what_i_wrote(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    type_text(&mut screen, "Too late");
    host.shows([FakeChat::new("t2", "Release notes")]);
    screen.settle();
    assert!(shows(&mut screen, "This chat was closed on the host."));
    assert_eq!(draft(&mut screen), "Too late");
    assert!(shows(&mut screen, "Claude Code: Line 59"));
}

#[gpui_kit::test]
fn the_field_grows_to_a_limit_and_then_scrolls(cx: &mut TestAppContext) {
    let (mut screen, _) = talking(cx);
    let one = height(&mut screen);
    screen.press("shift-enter");
    let two = height(&mut screen);
    assert!(two > one);
    for _ in 0..12 {
        screen.press("shift-enter");
    }
    let most = height(&mut screen);
    screen.press("shift-enter");
    assert_eq!(height(&mut screen), most);
    assert!(most > two && most < px(220.));
    assert!(shows(&mut screen, "Claude Code: Line 59"));
}

#[gpui_kit::test]
fn the_keyboard_goes_to_the_field_when_i_open_or_return_to_a_chat(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let host = listed(&mut screen);
    open(&mut screen, REFUNDS);
    type_text(&mut screen, "a");
    assert_eq!(draft(&mut screen), "a");
    screen.press(TOGGLE);
    type_text(&mut screen, "b");
    assert_eq!(host.terminal().take_typed(), "b");
    screen.press(TOGGLE);
    type_text(&mut screen, "c");
    assert_eq!(draft(&mut screen), "ac");

    screen.press(SEARCH);
    screen.press("down");
    assert_eq!(screen.look_up(NOTES).selected(), Some(true));
    screen.press("up");
    assert_eq!(screen.look_up(REFUNDS).selected(), Some(true));
    screen.press("down");
    assert_eq!(draft(&mut screen), "");
    screen.press("enter");
    type_text(&mut screen, "d");
    assert_eq!(draft(&mut screen), "d");
}

#[gpui_kit::test]
fn page_keys_and_tab_leave_the_field_alone(cx: &mut TestAppContext) {
    let (mut screen, _) = talking(cx);
    type_text(&mut screen, "ab");
    screen.press("pageup pageup");
    assert!(!shows(&mut screen, "Claude Code: Line 59"));
    screen.press("home");
    screen.press("end");
    type_text(&mut screen, "c");
    assert_eq!(draft(&mut screen), "abc");
    assert!(!shows(&mut screen, "Claude Code: Line 59"));
    screen.press("backspace backspace backspace end");
    assert!(shows(&mut screen, "Claude Code: Line 59"));
    screen.press("tab");
    type_text(&mut screen, "x");
    assert_eq!(draft(&mut screen), "");
}

#[gpui_kit::test]
fn pasting_takes_only_the_words(cx: &mut TestAppContext) {
    let (mut screen, _) = talking(cx);
    let words = gpui_kit::ClipboardItem::new_string("one\ntwo".into());
    screen.cx.update(|cx| cx.write_to_clipboard(words));
    screen.press(PASTE);
    assert_eq!(draft(&mut screen), "one\ntwo");
}

fn keeps_working(cx: &mut TestAppContext) -> (Screen<'_>, FakeHost) {
    let (mut screen, host) = talking(cx);
    host.shows(chats("working"));
    screen.settle();
    host.agent().stops_with("not_stopped", None, None);
    click(&mut screen, "Stop");
    let offered = "Claude Code Didn’t Stop. Stop was sent, but the agent didn’t stop.";
    assert!(shows(&mut screen, offered));
    (screen, host)
}

#[gpui_kit::test]
fn an_agent_that_did_not_stop_is_force_quit_after_asking(cx: &mut TestAppContext) {
    let (mut screen, host) = keeps_working(cx);
    let main = screen.main;
    screen.find(main, "force-quit-agent");
    click(&mut screen, "Force Quit…");
    let asked = screen.panels.question();
    if let Some(asked) = &asked {
        assert!(asked.is_destructive);
        assert_eq!(asked.yes, "Force Quit");
    }
    assert!(screen.is_asked(main, "Force Quit Claude Code?"));
    let told = "The agent’s process may end right away, and work in progress won’t be saved. Chat history stays on the host.";
    assert!(screen.is_asked(main, told));
    screen.answer(main, false);
    assert!(host.agent().keys().is_empty());
    click(&mut screen, "Force Quit…");
    screen.answer(main, true);
    screen.settle();
    assert_eq!(host.agent().keys(), ["ctrl+c"]);
    assert!(shows(&mut screen, "Force quitting Claude Code…"));
    assert_eq!(screen.look_up("Stop").disabled(), Some(true));

    host.loses_the_agent_in("t1");
    screen.settle();
    let quit = "Claude Code Has Quit. The tab is still open. You can start again in the terminal.";
    assert!(shows(&mut screen, quit));
    click(&mut screen, "Open Terminal");
    screen.settle();
    assert!(!shows(&mut screen, quit));
    assert!(screen.has(main, "terminal"));
}

#[gpui_kit::test]
fn the_offer_to_force_quit_can_be_closed_with_the_keyboard(cx: &mut TestAppContext) {
    let (mut screen, _host) = keeps_working(cx);
    let main = screen.main;
    let focus = |screen: &mut Screen, id: &'static str| {
        for _ in 0..12 {
            if screen.find(main, id).focused() == Some(true) {
                return;
            }
            screen.press("shift-tab");
        }
        panic!("鍵盤到不了 {id}");
    };
    focus(&mut screen, "dismiss-force-quit");
    focus(&mut screen, "force-quit-agent");
    screen.press("tab");
    support::strike(&mut screen, "space");
    assert!(!screen.has(main, "force-quit"));
}

fn told_after<'a>(
    cx: &'a mut TestAppContext,
    happens: impl FnOnce(&FakeHost),
    confirms: bool,
    told: &str,
) -> Screen<'a> {
    let (mut screen, host) = keeps_working(cx);
    let main = screen.main;
    if confirms {
        click(&mut screen, "Force Quit…");
        happens(&host);
        screen.answer(main, true);
    } else {
        host.goes_offline();
        screen.settle();
        happens(&host);
        host.comes_back();
        screen.computer.finish_retries();
    }
    screen.settle();
    assert!(shows(&mut screen, told), "{told}");
    assert!(!screen.has(main, "force-quit-agent"), "{told}");
    screen
}

#[gpui_kit::test]
fn force_quitting_is_not_sent_to_an_agent_that_waits_for_me(cx: &mut TestAppContext) {
    let told = "Force Quit Wasn’t Sent. Claude Code has stopped and is waiting for your answer.";
    told_after(cx, |host| host.shows(chats("blocked")), true, told);
}

#[gpui_kit::test]
fn an_unknown_result_says_so(cx: &mut TestAppContext) {
    let told = "Couldn’t Confirm It Quit. The host didn’t reply, so Purrdr can’t tell whether this finished. Purrdr won’t send it again. The real status shows after it reconnects.";
    let unsure = |host: &FakeHost| host.refuses("pane.send_keys", "request_interrupted");
    told_after(cx, unsure, true, told);
}

#[gpui_kit::test]
fn an_agent_that_is_still_running_is_left_to_the_terminal(cx: &mut TestAppContext) {
    let told = "Couldn’t Force Quit. Claude Code is still running. Use the terminal instead.";
    let refused = |host: &FakeHost| host.refuses("pane.send_keys", "internal_error");
    told_after(cx, refused, true, told);
}

#[gpui_kit::test]
fn a_computer_that_can_only_watch_can_not_force_quit(cx: &mut TestAppContext) {
    let told =
        "Claude Code Didn’t Stop. This computer can only watch Studio Mac, so it can’t force quit.";
    told_after(cx, |host| host.terminal().is_read_only(), false, told);
}

#[gpui_kit::test]
fn a_host_that_is_too_old_leads_to_its_page(cx: &mut TestAppContext) {
    let told = "Claude Code Didn’t Stop. Update the host service to force quit from here.";
    let mut screen = told_after(cx, |host| host.is_version("0.6.9"), false, told);
    let main = screen.main;
    screen.click(main, "update-host-service");
    let settings = screen.other_window().expect("設定視窗已開啟");
    let page = screen.find(settings, "host-name");
    assert_eq!(page.label(), Some("Host Service"));
}

fn unsent_words_keep_clear_of_their_buttons(screen: &mut Screen, button: &str) {
    for said in ["Hi", "Do the first one"] {
        type_text(screen, said);
        screen.press("enter");
        screen.settle();
    }
    let word = screen.look_up("You: Hi").bounds();
    let short = screen.look_up("You: Do the first one").bounds();
    assert_eq!(short.size.height, word.size.height);
    let main = screen.main;
    let buttons = screen.step(main, |window, _| window.find_all_by_label(button));
    assert_eq!(buttons.len(), 2);
    for button in buttons {
        for said in [word, short] {
            assert!(!button.bounds().intersects(&said), "{said:?}");
        }
    }
}

#[gpui_kit::test]
fn a_message_that_was_not_sent_stays_on_one_line(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    host.agent().refuses("pane_changed", None);
    unsent_words_keep_clear_of_their_buttons(&mut screen, "Delete");
}

#[gpui_kit::test]
fn a_message_that_waits_stays_on_one_line(cx: &mut TestAppContext) {
    let (mut screen, host) = talking(cx);
    host.goes_offline();
    screen.settle();
    unsent_words_keep_clear_of_their_buttons(&mut screen, "Cancel");
}
