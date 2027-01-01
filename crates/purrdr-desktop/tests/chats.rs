use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{FakeChat, Herdr, Timers};
use support::{Screen, add_host, type_text};

const SEARCH: &str = if cfg!(target_os = "macos") {
    "alt-cmd-f"
} else {
    "ctrl-shift-f"
};
const REFUNDS: &str = "Refund retries, Needs You, May I run it?, Studio Mac";
const NOTES: &str = "Release notes, Working, Section three, Studio Mac";
const BRANCHES: &str = "Old branches, Idle, Studio Mac";
const NOTHING: &str = "Nothing here yet. Messages show up once the agent starts.";

fn with_chats(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([
        FakeChat::new("t1", "Refund retries")
            .status("blocked")
            .said("May I run it?", "2026-12-24T01:00:00.000Z"),
        FakeChat::new("t2", "Release notes")
            .workspace("docs")
            .status("working")
            .said("Section three", "2026-12-24T02:00:00.000Z"),
        FakeChat::new("t3", "Old branches").workspace("catalog"),
    ]);
    screen.settle();
    screen
}

fn selected(screen: &mut Screen, label: &str) -> bool {
    screen.look_up(label).selected() == Some(true)
}

fn title(screen: &mut Screen) -> String {
    let main = screen.main;
    let title = screen.find(main, "chat-title");
    title.label().unwrap_or_default().to_owned()
}

#[gpui_kit::test]
fn a_chat_is_opened_with_a_click_and_shown_in_the_title_bar(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    let main = screen.main;
    assert!(screen.shows(main, "Choose a chat on the left"));
    assert!(screen.look_up(REFUNDS).bounds().top() < screen.look_up(NOTES).bounds().top());
    assert!(screen.shows(main, BRANCHES));
    screen.click_label(main, NOTES);
    assert!(selected(&mut screen, NOTES));
    assert_eq!(title(&mut screen), "Release notes");
    assert!(screen.shows(main, "Studio Mac · docs · Claude Code"));
    assert!(screen.shows(main, NOTHING));
}

#[gpui_kit::test]
fn the_keyboard_moves_and_opens_in_a_narrow_window(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    let main = screen.main;
    screen.resize(500.);
    assert!(screen.shows(main, REFUNDS));
    screen.press("down");
    assert!(selected(&mut screen, REFUNDS));
    screen.press("down down up");
    assert!(selected(&mut screen, NOTES));
    screen.press("enter");
    assert!(!screen.shows(main, NOTES));
    assert_eq!(title(&mut screen), "Release notes");
    screen.press("ctrl-tab");
    assert_eq!(title(&mut screen), "Old branches");
    screen.press("ctrl-tab");
    assert_eq!(title(&mut screen), "Refund retries");
    screen.press("ctrl-shift-tab");
    assert_eq!(title(&mut screen), "Old branches");
}

#[gpui_kit::test]
fn searching_narrows_the_list_and_opens_the_first_result(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    let main = screen.main;
    screen.click(main, "toggle-sidebar");
    screen.press(SEARCH);
    type_text(&mut screen, "section");
    assert!(screen.shows(main, "1 result"));
    assert!(screen.shows(main, NOTES));
    assert!(!screen.shows(main, REFUNDS));
    screen.press("enter");
    assert_eq!(title(&mut screen), "Release notes");
    screen.press(SEARCH);
    screen.press("escape");
    assert!(screen.shows(main, REFUNDS));
    type_text(&mut screen, "nowhere");
    assert!(screen.shows(main, "No results"));
}

#[gpui_kit::test]
fn a_chat_can_be_pinned_and_unpinned(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    let main = screen.main;
    screen.right_click_label(main, BRANCHES);
    screen.pick(main, "Pin");
    assert!(screen.look_up(BRANCHES).bounds().top() < screen.look_up(REFUNDS).bounds().top());
    screen.right_click_label(main, BRANCHES);
    screen.pick(main, "Unpin");
    assert!(screen.look_up(BRANCHES).bounds().top() > screen.look_up(REFUNDS).bounds().top());
}

#[gpui_kit::test]
fn a_muted_chat_says_so_in_the_list_and_among_the_pinned(cx: &mut TestAppContext) {
    const MUTED: &str = "Old branches, Idle, Muted, Studio Mac";
    let mut screen = with_chats(cx);
    let main = screen.main;
    screen.right_click_label(main, BRANCHES);
    screen.pick(main, "Mute");
    assert!(!screen.shows(main, BRANCHES));
    assert_eq!(screen.times_read(main, MUTED), 1);
    screen.right_click_label(main, MUTED);
    screen.pick(main, "Pin");
    assert_eq!(screen.times_read(main, MUTED), 1);
    screen.right_click_label(main, MUTED);
    screen.pick(main, "Unmute");
    assert!(screen.shows(main, BRANCHES));
}

#[gpui_kit::test]
fn an_unread_chat_has_a_dot_and_says_so_until_it_is_opened(cx: &mut TestAppContext) {
    const READ: &str = "Old branches, Done, Nothing left., Studio Mac";
    const UNREAD: &str = "Old branches, Unread, Done, Nothing left., Studio Mac";
    let mut screen = with_chats(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    assert!(!screen.has(main, "unread"));
    let branches = FakeChat::new("t3", "Old branches");
    host.shows([branches.clone().status("working")]);
    screen.settle();
    host.shows([branches
        .status("done")
        .said("Nothing left.", "2099-01-01T01:00:00.000Z")]);
    screen.settle();
    assert_eq!(screen.times_read(main, UNREAD), 1);
    assert!(screen.has(main, "unread"));
    screen.right_click_label(main, UNREAD);
    screen.pick(main, "Pin");
    assert_eq!(screen.times_read(main, UNREAD), 1);
    assert!(screen.has(main, "unread"));
    screen.click_label(main, UNREAD);
    assert_eq!(screen.times_read(main, READ), 1);
    assert!(!screen.has(main, "unread"));
}

#[gpui_kit::test]
fn a_chat_that_replied_while_i_was_away_has_a_tag(cx: &mut TestAppContext) {
    const AWAY: &str =
        "Release notes, Unread, New replies while you were away, Done, Section four, Studio Mac";
    let mut screen = with_chats(cx);
    let main = screen.main;
    screen.click_label(main, NOTES);
    screen.leave(main);
    let hour = std::time::Duration::from_secs(3600);
    screen.computer.sleeps(hour, Timers::Stop);
    let host = screen.computer.host.clone();
    host.shows([
        FakeChat::new("t2", "Release notes")
            .status("done")
            .said("Section four", "2099-01-01T01:00:00.000Z"),
        FakeChat::new("t3", "Old branches"),
    ]);
    screen.settle();
    assert_eq!(screen.times_read(main, AWAY), 1);
    screen.come_back(main);
    assert!(!screen.shows(main, AWAY));
}

#[gpui_kit::test]
fn a_chat_can_be_marked_unread(cx: &mut TestAppContext) {
    const UNREAD: &str = "Old branches, Unread, Idle, Studio Mac";
    let mut screen = with_chats(cx);
    let main = screen.main;
    screen.right_click_label(main, BRANCHES);
    screen.pick(main, "Mark as Unread");
    assert!(screen.shows(main, UNREAD));
    assert!(screen.has(main, "unread"));
    screen.click_label(main, UNREAD);
    assert!(screen.shows(main, BRANCHES));
    assert!(!screen.has(main, "unread"));
}

#[gpui_kit::test]
fn a_troubled_host_says_why_and_can_be_tried_again(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.herdr(Herdr::NotInstalled);
    screen.settle();
    assert!(screen.shows(
        main,
        "Studio Mac doesn’t have herdr. Purrdr shows the agents that run in herdr. \
         Install herdr on the host, and your chats will appear here."
    ));
    host.herdr(Herdr::Running);
    screen.click_label(main, "Try Studio Mac again");
    assert!(!screen.shows(main, "Try Studio Mac again"));
    assert!(screen.shows(main, REFUNDS));
}

#[gpui_kit::test]
fn an_unread_chat_says_so_in_chinese(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let mut screen = Screen::open_after(Some(Action::ChooseLanguage(chinese)), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t3", "Old branches")]);
    screen.settle();
    let main = screen.main;
    screen.right_click_label(main, "Old branches, 閒置, Studio Mac");
    screen.pick(main, "標成未讀");
    let unread = "Old branches, 未讀, 閒置, Studio Mac";
    assert_eq!(screen.times_read(main, unread), 1);
}
