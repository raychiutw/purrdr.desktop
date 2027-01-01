use crate::support;

use gpui_kit::test::{TestInput, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{App, ElementInputHandler, Pixels, TestAppContext, px};
use purrdr_desktop::{System, find_input};
use purrdr_desktop_core::Viewer;
use purrdr_desktop_testing::{FakeChat, FakeMessage};
use support::{Screen, add_host};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const COMPOSER: &str = "Message Claude Code";

fn reading(system: System, messages: Vec<FakeMessage>, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", messages);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.click_label(main, CHAT);
    screen
}

fn lines(count: usize) -> Vec<FakeMessage> {
    let words = |number| match number % 20 {
        3 => format!("The invoice {number}"),
        _ => format!("Line {number}"),
    };
    let lines = (0..count).map(|number| FakeMessage::agent(&format!("m{number}"), &words(number)));
    lines.collect()
}

fn count(screen: &mut Screen) -> Option<String> {
    let main = screen.main;
    screen.step(main, |window, _| {
        let count = window.try_find("find-count")?;
        count.label().map(str::to_owned)
    })
}

fn type_in(screen: &mut Screen, text: &str) {
    let main = screen.main;
    screen.cx.simulate_input(main, text);
    screen.settle();
}

#[gpui_kit::test]
fn finding_goes_to_each_result(cx: &mut TestAppContext) {
    let mut screen = reading(System::Mac, lines(60), cx);
    let main = screen.main;
    assert!(!screen.shows(main, "Claude Code: The invoice 3"));
    screen.press("cmd-f");
    assert_eq!(screen.look_up("Find").focused(), Some(true));
    assert_eq!(count(&mut screen), None);
    type_in(&mut screen, "invoice");
    assert_eq!(count(&mut screen).as_deref(), Some("3 of 3"));
    assert!(screen.shows(main, "Claude Code: The invoice 43"));
    screen.press("enter");
    assert_eq!(count(&mut screen).as_deref(), Some("1 of 3"));
    assert!(screen.shows(main, "Claude Code: The invoice 3"));
    screen.press("cmd-g");
    assert_eq!(count(&mut screen).as_deref(), Some("2 of 3"));
    screen.press("shift-enter");
    assert_eq!(count(&mut screen).as_deref(), Some("1 of 3"));
    screen.click_label(main, "Find Previous");
    assert_eq!(count(&mut screen).as_deref(), Some("3 of 3"));
    screen.press("escape");
    assert!(!screen.has(main, "find-in-chat"));
    assert_eq!(screen.look_up(COMPOSER).focused(), Some(true));
}

fn with_ime(screen: &mut Screen, action: impl FnOnce(&mut TestInput, &mut App)) {
    let main = screen.main;
    screen.step(main, |window, cx| {
        let input = find_input(&Viewer::Main, cx).expect("有輸入框");
        let handler = ElementInputHandler::new(window.bounds(), input);
        action(&mut TestInput::new(handler, window), cx);
    });
}

#[gpui_kit::test]
fn keys_stay_with_the_input_method_while_composing(cx: &mut TestAppContext) {
    let mut screen = reading(System::Mac, lines(60), cx);
    let main = screen.main;
    screen.press("cmd-f");
    type_in(&mut screen, "invoice");
    with_ime(&mut screen, |ime, cx| {
        ime.compose_text(None, "ㄋㄧˇ", None, cx)
    });
    for keys in ["enter", "shift-enter", "escape", "pageup"] {
        screen.press(keys);
        assert!(screen.has(main, "find-in-chat"), "{keys}");
        assert_eq!(count(&mut screen).as_deref(), Some("3 of 3"), "{keys}");
        assert!(screen.shows(main, "Claude Code: The invoice 43"), "{keys}");
    }
    with_ime(&mut screen, |ime, cx| ime.commit_text("", cx));
    screen.press("enter");
    assert_eq!(count(&mut screen).as_deref(), Some("1 of 3"));
}

#[gpui_kit::test]
fn nothing_found_is_told(cx: &mut TestAppContext) {
    let mut screen = reading(System::Mac, lines(3), cx);
    screen.choose("Find…");
    type_in(&mut screen, "refund");
    let main = screen.main;
    assert_eq!(count(&mut screen).as_deref(), Some("No results"));
    assert!(screen.shows(
        main,
        "No Results for “refund”, The whole conversation was searched. Try another word."
    ));
    assert!(!screen.can_choose("Find Next"));
    screen.click(main, "find-done");
    assert!(!screen.has(main, "find-in-chat"));
}

#[gpui_kit::test]
fn a_result_in_a_folded_step_is_shown(cx: &mut TestAppContext) {
    let messages = vec![
        FakeMessage::new("a1", "assistant").calls("c1", "Read", "retry.rs"),
        FakeMessage::new("r1", "user").returned("c1", "fn refund() {}"),
    ];
    let mut screen = reading(System::Mac, messages, cx);
    let main = screen.main;
    assert!(!screen.shows(main, "Result: fn refund() {}"));
    screen.press("cmd-f");
    type_in(&mut screen, "refund()");
    assert!(screen.shows(main, "Result: fn refund() {}"));
}

#[gpui_kit::test]
fn a_lost_host_says_only_part_was_searched(cx: &mut TestAppContext) {
    let mut screen = reading(System::Mac, lines(650), cx);
    let main = screen.main;
    screen.computer.host.goes_offline();
    screen.settle();
    screen.computer.finish_retries();
    screen.settle();
    screen.press("cmd-f");
    type_in(&mut screen, "nowhere");
    assert!(screen.shows(main, "Earlier messages weren’t searched."));
    assert!(!screen.shows(main, "Searching earlier messages"));
    assert!(!screen.shows(main, "Stop"));
}

#[gpui_kit::test]
fn other_systems_find_with_their_keys(cx: &mut TestAppContext) {
    let mut screen = reading(System::Windows, lines(60), cx);
    let main = screen.main;
    screen.press("ctrl-f");
    type_in(&mut screen, "invoice");
    screen.press("f3");
    assert_eq!(count(&mut screen).as_deref(), Some("1 of 3"));
    screen.press("shift-f3");
    assert_eq!(count(&mut screen).as_deref(), Some("3 of 3"));
    screen.press("ctrl-shift-f");
    assert!(screen.has(main, "find-in-chat"));
    assert_eq!(screen.look_up("Search Chats").focused(), Some(true));
}

#[gpui_kit::test]
fn the_terminal_keeps_its_keys(cx: &mut TestAppContext) {
    let mut screen = reading(System::Linux, lines(3), cx);
    let main = screen.main;
    screen.click(main, "show-terminal");
    let host = screen.computer.host.clone();
    host.terminal().take_typed();
    screen.press("ctrl-f");
    assert_eq!(host.terminal().take_typed(), "\u{6}");
    screen.click(main, "show-conversation");
    assert!(!screen.has(main, "find-in-chat"));
}

fn height(screen: &mut Screen, label: &str) -> Pixels {
    screen.look_up(label).bounds().size.height
}

#[gpui_kit::test]
fn the_conversation_can_be_read_larger(cx: &mut TestAppContext) {
    let text = "Because.\n\n```rust\nfn main() {}\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |";
    let messages = vec![
        FakeMessage::user("u1", "Why?"),
        FakeMessage::agent("a1", text),
    ];
    let mut screen = reading(System::Mac, messages, cx);
    let labels = ["You: Why?", "Claude Code: Because.", "Code: rust", "Table"];
    let heights = |screen: &mut Screen| labels.map(|label| height(screen, label));
    let usual = heights(&mut screen);
    assert!(!screen.can_choose("Default Size"));
    screen.press("cmd-+ cmd-=");
    let larger = heights(&mut screen);
    for (label, (usual, larger)) in labels.iter().zip(usual.iter().zip(&larger)) {
        assert!(larger > usual, "{label}");
    }
    assert_eq!(screen.saved().state().text_size.percent(), 125);
    screen.press("cmd-0");
    assert_eq!(heights(&mut screen), usual);
    screen.press("cmd-- cmd-- cmd--");
    assert_eq!(screen.saved().state().text_size.percent(), 80);
    assert!(!screen.can_choose("Make Text Smaller"));
    assert!(screen.can_choose("Make Text Bigger"));
}

fn every_text_size_fits(system: System, cx: &mut TestAppContext) {
    let steps = "Read, Bash, 2 steps";
    let long = "a".repeat(160);
    let mine = format!("Why does {long} happen?");
    let said = format!("Because of {long} and 發票金額不對，所以要重新計算一次。");
    let code = format!("```rust\nfn main() {{ let {long} = 1; }}\n```");
    let table = format!("| Name | Detail | Amount |\n|---|---|---|\n| {long} | {long} | 200 |");
    let messages = vec![
        FakeMessage::user("u1", &mine),
        FakeMessage::agent("a1", &format!("{said}\n\n{code}\n\n{table}")),
        FakeMessage::new("a2", "assistant").calls("c1", "Read", &long),
        FakeMessage::new("r1", "user").returned("c1", &long),
        FakeMessage::new("a3", "assistant").calls("c2", "Bash", &long),
    ];
    let mut screen = reading(system, messages, cx);
    let labels = [
        format!("You: {mine}"),
        format!("Claude Code: {said}"),
        "Code: rust".to_owned(),
        "Table".to_owned(),
        steps.to_owned(),
        format!("Read: {long}"),
        format!("Bash: {long}"),
    ];
    let main = screen.main;
    screen.click_label(main, steps);
    let (bigger, smaller) = match system {
        System::Mac => ("cmd-+", "cmd--"),
        System::Windows | System::Linux => ("ctrl-+", "ctrl--"),
    };
    for (key, percent) in [(bigger, 200), (smaller, 80)] {
        for _ in 0..8 {
            screen.press(key);
        }
        assert_eq!(screen.saved().state().text_size.percent(), percent);
        for width in [1400., 1080., 480.] {
            screen.resize_to(width, 6000.);
            screen.settle();
            let field = screen.look_up(COMPOSER).bounds();
            let rows = labels
                .each_ref()
                .map(|label| screen.look_up(label).bounds());
            for (label, row) in labels.iter().zip(&rows) {
                assert!(
                    row.left() >= field.left() - px(40.) && row.right() <= field.right() + px(40.),
                    "{percent}% {width} {label}: {row:?} {field:?}"
                );
                assert!(row.size.width <= px(840.), "{percent}% {width} {label}");
            }
            for pair in rows.windows(2) {
                assert!(pair[0].bottom() <= pair[1].top(), "{percent}% {width}");
            }
        }
    }
}

#[gpui_kit::test]
fn every_text_size_fits_on_macos(cx: &mut TestAppContext) {
    every_text_size_fits(System::Mac, cx);
}

#[gpui_kit::test]
fn every_text_size_fits_on_windows(cx: &mut TestAppContext) {
    every_text_size_fits(System::Windows, cx);
}

#[gpui_kit::test]
fn every_text_size_fits_on_linux(cx: &mut TestAppContext) {
    every_text_size_fits(System::Linux, cx);
}

#[gpui_kit::test]
fn the_text_size_stays_while_the_terminal_is_shown(cx: &mut TestAppContext) {
    let mut screen = reading(System::Linux, lines(3), cx);
    let main = screen.main;
    screen.click(main, "show-terminal");
    screen.press("ctrl-+");
    assert!(screen.saved().state().text_size.is_default());
}

fn outlined(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.step(main, |window, _| {
        let shown = window.find_by_label(label).bounds();
        let shown = shown.scale(window.scale_factor());
        let quads = window.painted_quads().into_iter();
        let mut inside = quads.filter(|quad| {
            shown.contains(&quad.bounds.center()) && quad.bounds.size.width < shown.size.width / 2.
        });
        inside.any(|quad| quad.border_widths.left.0 > 0. && quad.border_color.a > 0.)
    })
}

fn filled(screen: &mut Screen, label: &str) -> Vec<gpui_kit::Background> {
    let main = screen.main;
    screen.step(main, |window, _| {
        let shown = window.find_by_label(label).bounds();
        let shown = shown.scale(window.scale_factor());
        let quads = window.painted_quads().into_iter();
        let inside = quads.filter(|quad| {
            shown.contains(&quad.bounds.center()) && quad.bounds.size.width < shown.size.width / 2.
        });
        let filled = inside.filter(|quad| !quad.background.is_transparent());
        filled.map(|quad| quad.background).collect()
    })
}

#[gpui_kit::test]
fn the_current_result_has_an_edge_and_the_others_do_not(cx: &mut TestAppContext) {
    let messages = vec![
        FakeMessage::agent("m1", "An invoice, 發票 **invoice** and invoice"),
        FakeMessage::agent("m2", "| A | B |\n|---|---|\n| invoice | 2 |"),
    ];
    let mut screen = reading(System::Mac, messages, cx);
    let said = "Claude Code: An invoice, 發票 **invoice** and invoice";
    screen.press("cmd-f");
    type_in(&mut screen, "invoice");
    assert_eq!(count(&mut screen).as_deref(), Some("4 of 4"));
    assert!(!outlined(&mut screen, said));
    assert!(outlined(&mut screen, "Table"));
    screen.press("shift-enter");
    assert_eq!(count(&mut screen).as_deref(), Some("3 of 4"));
    assert!(outlined(&mut screen, said));
    assert!(!outlined(&mut screen, "Table"));
    screen.press("shift-enter");
    assert!(outlined(&mut screen, said));
    screen.press("escape");
    assert!(!outlined(&mut screen, said));
}

#[gpui_kit::test]
fn a_result_on_an_outside_picture_is_marked(cx: &mut TestAppContext) {
    let text = "![The invoice chart](https://example.com/a.png)";
    let messages = vec![
        FakeMessage::agent("m1", text),
        FakeMessage::agent("m2", "Another invoice"),
    ];
    let mut screen = reading(System::Mac, messages, cx);
    let card = "The invoice chart, External image, not loaded";
    screen.press("cmd-f");
    type_in(&mut screen, "invoice");
    assert_eq!(count(&mut screen).as_deref(), Some("2 of 2"));
    let other = filled(&mut screen, card);
    assert!(!other.is_empty());
    screen.press("shift-enter");
    let current = filled(&mut screen, card);
    assert!(!current.is_empty());
    assert_ne!(other, current);
    screen.press("escape");
    assert!(filled(&mut screen, card).is_empty());
}
