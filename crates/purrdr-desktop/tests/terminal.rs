use crate::support;

#[cfg(target_os = "macos")]
use gpui_kit::OwnedMenuItem;
use gpui_kit::test::{ClickOptions, TestInput, TestWindowExt as _};
use gpui_kit::{
    App, Bounds, ClipboardItem, ElementInputHandler, Entity, InputHandler as _, Pixels, Point,
    ScrollDelta, TestAppContext, WindowVisibility, point, px,
};
use purrdr_desktop::{TerminalView, terminal_view};
use purrdr_desktop_core::Viewer;
use purrdr_desktop_testing::{FakeChat, FakeTerminal};
use support::{Screen, add_host, type_text};

const TERMINAL: &str = "terminal";
const REFUNDS: &str = "Refund retries, Idle, Studio Mac";
const NOTES: &str = "Release notes, Idle, Studio Mac";
const TOGGLE: &str = keys("ctrl-cmd-t", "ctrl-shift-t");
const COPY: &str = keys("cmd-c", "ctrl-shift-c");
const PASTE: &str = keys("cmd-v", "ctrl-shift-v");
const SEARCH: &str = keys("alt-cmd-f", "ctrl-shift-f");

const fn keys(macos: &'static str, others: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        macos
    } else {
        others
    }
}

fn with_chats(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes").workspace("docs"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, REFUNDS);
    screen
}

fn in_terminal(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = with_chats(cx);
    enter(&mut screen);
    screen
}

fn enter(screen: &mut Screen) {
    let main = screen.main;
    screen.click(main, "show-terminal");
}

fn remote<'a>(screen: &'a Screen) -> &'a FakeTerminal {
    screen.computer.host.terminal()
}

fn show(screen: &mut Screen, output: &str) {
    remote(screen).shows(output);
    screen.settle();
    screen.settle();
}

fn view(screen: &mut Screen) -> Entity<TerminalView> {
    screen
        .cx
        .update(|cx| terminal_view(&Viewer::Main, cx))
        .expect("終端機")
}

fn composing(screen: &mut Screen) -> Option<String> {
    let view = view(screen);
    view.read_with(screen.cx, |view, _| view.composing().map(str::to_owned))
}

fn with_ime<R>(screen: &mut Screen, action: impl FnOnce(&mut TestInput, &mut App) -> R) -> R {
    let (main, view) = (screen.main, view(screen));
    screen.step(main, |window, cx| {
        let bounds = window.find(TERMINAL).bounds();
        let handler = ElementInputHandler::new(bounds, view);
        action(&mut TestInput::new(handler, window), cx)
    })
}

fn compose(screen: &mut Screen, text: &str) {
    with_ime(screen, |ime, cx| ime.compose_text(None, text, None, cx));
}

fn commit(screen: &mut Screen, text: &str) {
    with_ime(screen, |ime, cx| ime.commit_text(text, cx));
}

fn candidates(screen: &mut Screen) -> Bounds<Pixels> {
    let (main, view) = (screen.main, view(screen));
    screen.step(main, |window, cx| {
        let bounds = window.find(TERMINAL).bounds();
        let mut handler = ElementInputHandler::new(bounds, view);
        let place = handler.bounds_for_range(0..0, window, cx);
        place.expect("插入點有位置")
    })
}

fn cell(screen: &mut Screen, row: usize, column: usize) -> Point<Pixels> {
    show(screen, "\x1b[1;1H");
    let first = candidates(screen);
    first.origin
        + point(
            first.size.width * (column as f32 + 0.25),
            first.size.height * (row as f32 + 0.5),
        )
}

fn clipboard(screen: &Screen) -> Option<String> {
    screen.cx.read_from_clipboard().and_then(|item| item.text())
}

fn copy_to_clipboard(screen: &mut Screen, text: &str) {
    let item = ClipboardItem::new_string(text.into());
    screen.cx.update(|cx| cx.write_to_clipboard(item));
}

#[gpui_kit::test]
fn a_chat_switches_between_its_conversation_and_its_terminal(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    let main = screen.main;
    assert!(screen.shows(main, "Studio Mac · payments · Claude Code"));
    enter(&mut screen);
    assert!(screen.shows(main, "Studio Mac · payments · Terminal"));
    assert!(remote(&screen).is_open());
    let (columns, rows) = remote(&screen).sizes()[0];
    assert!(columns > 60 && rows > 20, "{columns}×{rows}");
    type_text(&mut screen, "ls");
    screen.press("enter");
    assert_eq!(remote(&screen).take_typed(), "ls\r");

    screen.click(main, "show-conversation");
    assert!(!remote(&screen).is_open());
    assert!(screen.shows(main, "Studio Mac · payments · Claude Code"));
    screen.press("down");
    assert_eq!(screen.look_up(REFUNDS).selected(), Some(true));

    screen.press(TOGGLE);
    assert!(remote(&screen).is_open());
    screen.press(TOGGLE);
    assert!(!remote(&screen).is_open());
}

#[gpui_kit::test]
fn the_host_hears_about_a_new_window_size_once(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    for width in [1000., 940., 900., 860.] {
        screen.resize(width);
        screen.settle();
    }
    assert_eq!(remote(&screen).sizes().len(), 1);
    screen.computer.wait(std::time::Duration::from_secs(1));
    let sizes = remote(&screen).sizes();
    assert_eq!(sizes.len(), 2);
    assert!(sizes[1].0 < sizes[0].0);
}

#[gpui_kit::test]
fn the_terminal_gets_its_keys_and_the_app_keeps_its_own(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    for (key, sent) in [
        ("tab", "\t"),
        ("shift-tab", "\x1b[Z"),
        ("escape", "\x1b"),
        ("up", "\x1b[A"),
        ("shift-down", "\x1b[1;2B"),
        ("ctrl-left", "\x1b[1;5D"),
        ("home", "\x1b[H"),
        ("delete", "\x1b[3~"),
        ("backspace", "\x7f"),
        ("ctrl-c", "\x03"),
        ("ctrl-a", "\x01"),
        ("ctrl-space", "\0"),
        ("ctrl-[", "\x1b"),
        ("alt-b", "\x1bb"),
        ("alt-enter", "\x1b\r"),
        ("f1", "\x1bOP"),
        ("f5", "\x1b[15~"),
        ("ctrl-r", "\x12"),
        ("f11", "\x1b[23~"),
        ("shift-f10", "\x1b[21;2~"),
    ] {
        screen.press(key);
        assert_eq!(remote(&screen).take_typed(), sent, "{key}");
    }
    screen.press("ctrl-tab");
    assert_eq!(screen.look_up(NOTES).selected(), Some(true));
    assert_eq!(remote(&screen).typed(), "");
    assert!(!remote(&screen).is_open());
}

#[gpui_kit::test]
fn composing_text_is_sent_only_when_it_is_confirmed(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    compose(&mut screen, "ㄋ");
    compose(&mut screen, "ㄋㄧˇ");
    assert_eq!(composing(&mut screen).as_deref(), Some("ㄋㄧˇ"));
    for key in ["enter", "up", "left", "escape", "backspace", "ctrl-c"] {
        screen.press(key);
    }
    assert_eq!(remote(&screen).typed(), "");
    assert_eq!(composing(&mut screen).as_deref(), Some("ㄋㄧˇ"));
    commit(&mut screen, "你");
    assert_eq!(composing(&mut screen), None);
    assert_eq!(remote(&screen).take_typed(), "你");
    screen.press("enter");
    assert_eq!(remote(&screen).take_typed(), "\r");

    compose(&mut screen, "ㄏ");
    compose(&mut screen, "");
    assert_eq!(composing(&mut screen), None);
    assert_eq!(remote(&screen).typed(), "");
}

#[gpui_kit::test]
fn text_the_input_method_ends_itself_is_sent_once(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    compose(&mut screen, "ㄋㄧˇ");
    with_ime(&mut screen, |ime, cx| ime.unmark_text(cx));
    assert_eq!(composing(&mut screen), None);
    assert_eq!(remote(&screen).typed(), "ㄋㄧˇ");
    with_ime(&mut screen, |ime, cx| {
        ime.compose_text(None, "ㄏㄠˇ", None, cx);
        ime.unmark_text(cx);
        ime.commit_text("好", cx);
    });
    assert_eq!(remote(&screen).typed(), "ㄋㄧˇㄏㄠˇ好");
}

#[gpui_kit::test]
fn leaving_while_composing_drops_it_and_the_next_enter_is_sent(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    compose(&mut screen, "ㄏㄠˇ");
    screen.press(SEARCH);
    assert_eq!(composing(&mut screen), None);
    let main = screen.main;
    screen.click(main, TERMINAL);
    assert_eq!(remote(&screen).typed(), "");
    screen.press("enter");
    assert_eq!(remote(&screen).typed(), "\r");
}

#[gpui_kit::test]
fn the_candidates_follow_the_cursor(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    show(&mut screen, "\x1b[1;1H");
    let start = candidates(&mut screen);
    show(&mut screen, "\x1b[3;1Hab");
    let place = start.origin + point(start.size.width * 2., start.size.height * 2.);
    assert_eq!(candidates(&mut screen).origin, place);
    compose(&mut screen, "ㄋㄧˇ");
    assert_eq!(candidates(&mut screen).origin, place);
}

#[gpui_kit::test]
fn text_is_selected_copied_and_pasted(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    let main = screen.main;
    show(&mut screen, "\x1b[1;1Hsay 你好 again");
    let (from, to) = (cell(&mut screen, 0, 4), cell(&mut screen, 0, 8));
    screen.step(main, |window, cx| window.drag(from, to, cx));
    screen.press(COPY);
    assert_eq!(clipboard(&screen).as_deref(), Some("你好"));
    assert_eq!(remote(&screen).typed(), "");

    let terminal = screen.find(main, TERMINAL).bounds();
    let offset = cell(&mut screen, 0, 10) - terminal.origin;
    screen.step(main, |window, cx| {
        let twice = ClickOptions::new().with_offset(offset).with_count(2);
        window.click_with_options(TERMINAL, twice, cx);
    });
    screen.press(COPY);
    assert_eq!(clipboard(&screen).as_deref(), Some("again"));

    copy_to_clipboard(&mut screen, "one\ntwo\x1b[201~");
    screen.press(PASTE);
    assert_eq!(
        remote(&screen).take_typed(),
        "\x1b[200~one\rtwo[201~\x1b[201~"
    );
    copy_to_clipboard(&mut screen, &"a".repeat(60 * 1024));
    screen.press(PASTE);
    assert_eq!(remote(&screen).typed(), "");
    let long = "That’s too much to paste at once, so nothing was sent. Paste it in smaller parts.";
    assert!(screen.shows(main, long));
    type_text(&mut screen, "a");
    assert!(!screen.shows(main, long));
}

#[gpui_kit::test]
fn a_right_click_offers_copy_and_paste(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    copy_to_clipboard(&mut screen, "pasted");
    screen.right_click_label(screen.main, "Terminal screen");
    let main = screen.main;
    screen.pick(main, "Paste");
    assert_eq!(remote(&screen).typed(), "\x1b[200~pasted\x1b[201~");
}

#[gpui_kit::test]
fn the_host_can_not_change_the_clipboard(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    copy_to_clipboard(&mut screen, "mine");
    show(&mut screen, "\x1b]52;c;dGhlaXJz\x07\x1b]0;other title\x07");
    assert_eq!(clipboard(&screen).as_deref(), Some("mine"));
}

#[gpui_kit::test]
fn another_device_can_be_replaced_from_here(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    let main = screen.main;
    remote(&screen).ends("closed", Some("taken_over"));
    screen.settle();
    assert!(screen.shows(main, "Another device is using this terminal."));
    screen.click_label(main, "Use It Here");
    assert_eq!(remote(&screen).taken_over(), 1);
    assert!(remote(&screen).is_open());
    type_text(&mut screen, "a");
    assert_eq!(remote(&screen).typed(), "a");

    remote(&screen).ends("closed", Some("exited"));
    screen.settle();
    assert!(screen.shows(main, "The program in this terminal has ended."));
    screen.click_label(main, "Connect Again");
    assert_eq!(remote(&screen).taken_over(), 1);
    assert!(remote(&screen).is_open());
}

#[gpui_kit::test]
fn a_lost_connection_is_said_above_the_terminal(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    let main = screen.main;
    screen.computer.host.goes_offline();
    screen.computer.finish_retries();
    screen.settle();
    let lost = "The connection was lost. Reconnecting… What you type now isn’t sent.";
    assert!(screen.shows(main, lost));
}

#[gpui_kit::test]
fn a_read_only_device_is_told_so(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    remote(&screen).is_read_only();
    let main = screen.main;
    main.update(screen.cx, |_, window, _| window.remove_window())
        .unwrap();
    screen.settle();
    let Screen { cx, computer, .. } = screen;
    let mut screen = Screen::open_on(computer, cx);
    screen.resize(1080.);
    let main = screen.main;
    enter(&mut screen);
    assert!(screen.shows(main, "This computer can only watch."));
    type_text(&mut screen, "a");
    screen.press("enter");
    assert_eq!(remote(&screen).typed(), "");
    assert_eq!(remote(&screen).sizes().len(), 1);
}

#[gpui_kit::test]
fn history_is_read_with_the_wheel_and_left_with_a_button(cx: &mut TestAppContext) {
    let mut screen = with_chats(cx);
    let main = screen.main;
    let lines: Vec<_> = (1..=200).map(|line| format!("line {line}")).collect();
    remote(&screen).remembers((80, 24), lines.join("\r\n"));
    enter(&mut screen);
    assert!(!screen.shows(main, "Back to Latest"));
    screen.step(main, |window, cx| {
        let up = ScrollDelta::Pixels(point(px(0.), px(400.)));
        window.scroll(TERMINAL, up, cx);
    });
    assert!(screen.shows(main, "Back to Latest"));
    let before = view(&mut screen).read_with(screen.cx, |view, cx| view.row_text(0, cx));
    screen.click_label(main, "Back to Latest");
    let after = view(&mut screen).read_with(screen.cx, |view, cx| view.row_text(0, cx));
    assert_ne!(before, after);
    assert!(!screen.shows(main, "Back to Latest"));
    screen.press("shift-pageup");
    assert!(screen.shows(main, "Back to Latest"));
}

#[gpui_kit::test]
fn a_hidden_or_closed_window_lets_the_terminal_go(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    let main = screen.main;
    let visibility = |screen: &mut Screen, visibility| {
        let main = screen.main;
        screen
            .cx
            .simulate_window_visibility_change(main, visibility);
        screen.settle();
    };
    visibility(&mut screen, WindowVisibility::Hidden);
    assert!(!remote(&screen).is_open());
    visibility(&mut screen, WindowVisibility::Visible);
    screen.step(main, |_, _| {});
    assert!(remote(&screen).is_open());
    main.update(screen.cx, |_, window, _| window.remove_window())
        .unwrap();
    screen.settle();
    assert!(!remote(&screen).is_open());
}

#[gpui_kit::test]
fn a_narrow_window_lets_go_while_it_shows_the_list(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    let main = screen.main;
    screen.resize(500.);
    screen.settle();
    assert!(remote(&screen).is_open());
    screen.click(main, "toggle-sidebar");
    assert!(!remote(&screen).is_open());
    assert!(screen.shows(main, REFUNDS));
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_chat_menu_switches_to_the_terminal(cx: &mut TestAppContext) {
    fn item(screen: &mut Screen, wanted: &str) -> Option<bool> {
        screen.cx.run_until_parked();
        let menus = screen.cx.update(|cx| cx.get_menus()).expect("選單列");
        let items = menus.into_iter().flat_map(|menu| menu.items);
        items.into_iter().find_map(|item| match item {
            OwnedMenuItem::Action { name, disabled, .. } if name == wanted => Some(!disabled),
            _ => None,
        })
    }
    let mut screen = with_chats(cx);
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    assert_eq!(item(&mut screen, "Show Terminal"), Some(true));
    enter(&mut screen);
    assert_eq!(item(&mut screen, "Show Terminal"), None);
    assert_eq!(item(&mut screen, "Show Conversation"), Some(true));
}

#[gpui_kit::test]
fn a_screen_reader_reads_the_terminal_line_by_line(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    let main = screen.main;
    show(&mut screen, "\x1b[2J\x1b[1;1Hls\r\n注音 README.md\r\n$ ");
    let read = screen.lines_read_in(main, "Terminal screen");
    assert_eq!(read[..3], ["ls", "注音 README.md", "$ "]);
    assert!(read[3..].iter().all(String::is_empty), "{read:?}");
    let rows = remote(&screen).sizes()[0].1;
    assert_eq!(read.len(), usize::from(rows));

    show(&mut screen, "cat notes");
    let read = screen.lines_read_in(main, "Terminal screen");
    assert_eq!(read[2], "$ cat notes");
}

#[gpui_kit::test]
fn a_screen_reader_reads_a_long_line_whole(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    let main = screen.main;
    screen.resize(4000.);
    screen.computer.wait(std::time::Duration::from_secs(1));
    screen.settle();
    let columns = remote(&screen).sizes().last().expect("終端機大小").0;
    assert!(columns > 300, "{columns}");
    let long = "ab ".repeat(100);
    show(&mut screen, &format!("\x1b[2J\x1b[1;1H{long}end"));
    let read = screen.lines_read_in(main, "Terminal screen");
    assert_eq!(read[0], format!("{long}end"));
}

#[gpui_kit::test]
fn a_letter_with_too_many_marks_is_cut_short(cx: &mut TestAppContext) {
    let mut screen = in_terminal(cx);
    let main = screen.main;
    let marks = |count| "\u{301}".repeat(count);
    show(&mut screen, &format!("\x1b[2J\x1b[1;1He{}x", marks(200)));
    let read = screen.lines_read_in(main, "Terminal screen");
    assert_eq!(read[0], format!("e{}x", marks(127)));
}
