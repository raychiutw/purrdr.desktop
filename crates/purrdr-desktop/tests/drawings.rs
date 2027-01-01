use crate::support;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestQueryExt as _;
use purrdr_desktop::System;
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage};
use support::{Notices, Screen, add_host};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const FLOW: &str = "flowchart LR\n  A[Read rows] --> B[CSV]";

fn talking<'a>(text: &str, cx: &'a mut TestAppContext) -> Screen<'a> {
    let mut screen = Screen::open_with(Computer::new(), System::Mac, Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a1", text)]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, CHAT);
    screen.settle();
    screen
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

fn copied(screen: &mut Screen) -> Option<String> {
    screen.cx.read_from_clipboard()?.text()
}

#[gpui_kit::test]
fn a_diagram_is_drawn_and_read_as_its_source(cx: &mut TestAppContext) {
    let mut screen = talking(&format!("```mermaid\n{FLOW}\n```"), cx);
    let main = screen.main;
    assert!(shows(&mut screen, &format!("Mermaid: {FLOW}")));
    assert!(shows(&mut screen, "Enlarge Diagram"));
    screen.click_label(main, "Copy Source");
    assert_eq!(copied(&mut screen).as_deref(), Some(FLOW));
}

#[gpui_kit::test]
fn a_diagram_opens_large(cx: &mut TestAppContext) {
    let mut screen = talking(&format!("```mermaid\n{FLOW}\n```"), cx);
    let main = screen.main;
    screen.click_label(main, "Enlarge Diagram");
    screen.settle();
    assert!(shows(&mut screen, &format!("Diagram: {FLOW}")));
    let percent = |screen: &mut Screen| {
        let told = screen
            .find(main, "zoom")
            .label()
            .unwrap_or_default()
            .to_owned();
        told.trim_end_matches('%').parse::<f32>().expect("比例")
    };
    let before = percent(&mut screen);
    screen.press("+");
    assert!(percent(&mut screen) > before);
    screen.press("0");
    assert_eq!(percent(&mut screen), before);
    screen.press("escape");
    assert!(!screen.has(main, "zoom"));
}

#[gpui_kit::test]
fn a_diagram_that_cannot_be_drawn_shows_its_source(cx: &mut TestAppContext) {
    let text = "```mermaid\nflowchart LR\n  A --> B[quote\n```\n\n```mermaid\nsomeFuture\n  A\n```";
    let mut screen = talking(text, cx);
    let main = screen.main;
    assert!(shows(
        &mut screen,
        "The diagram has a mistake, so here is the source."
    ));
    assert!(shows(&mut screen, "This kind of diagram isn’t supported."));
    assert!(!shows(&mut screen, "Enlarge Diagram"));
    let copies = screen.step(main, |window, _| {
        window.find_all_by_label("Copy Source").len()
    });
    assert_eq!(copies, 2);
}

#[gpui_kit::test]
fn a_formula_on_its_own_is_typeset_and_can_be_copied(cx: &mut TestAppContext) {
    let mut screen = talking("$$T = \\frac{a}{b}$$", cx);
    let main = screen.main;
    assert!(shows(&mut screen, "Formula: T = \\frac{a}{b}"));
    assert!(!shows(&mut screen, "Couldn’t typeset this formula."));
    screen.click_label(main, "Copy Source");
    assert_eq!(copied(&mut screen).as_deref(), Some("T = \\frac{a}{b}"));
}

#[gpui_kit::test]
fn a_formula_that_cannot_be_typeset_shows_its_source(cx: &mut TestAppContext) {
    let mut screen = talking("$$T = \\sum_{i=1}^{n (a_i$$", cx);
    assert!(shows(&mut screen, "Couldn’t typeset this formula."));
}

#[gpui_kit::test]
fn a_formula_in_the_text_is_read_as_it_was_written(cx: &mut TestAppContext) {
    let mut screen = talking("Each amount $a_i$ counts, not $5.", cx);
    assert!(shows(
        &mut screen,
        "Claude Code: Each amount $a_i$ counts, not $5."
    ));
}

#[gpui_kit::test]
fn a_formula_grows_with_the_text(cx: &mut TestAppContext) {
    let mut screen = talking("$$\\frac{a}{b}$$", cx);
    let label = "Formula: \\frac{a}{b}";
    let before = screen.look_up(label).bounds().size.height;
    screen.press("cmd-+ cmd-+ cmd-+");
    screen.settle();
    assert!(screen.look_up(label).bounds().size.height > before);
}

#[gpui_kit::test]
fn a_mistaken_diagram_leaves_the_others_and_all_stay_in_another_appearance(
    cx: &mut TestAppContext,
) {
    let mistaken = "```mermaid\nflowchart LR\n  A --> B[quote\n```";
    let text = format!("{mistaken}\n\n```mermaid\n{FLOW}\n```\n\n$$a^2$$");
    let mut screen = talking(&text, cx);
    let told = "The diagram has a mistake, so here is the source.";
    let drawn = ["Enlarge Diagram", "Formula: a^2", told];
    for label in drawn {
        assert!(shows(&mut screen, label), "{label}");
    }
    screen.press("cmd-,");
    let settings = screen.other_window().expect("設定視窗");
    screen.click(settings, "category-appearance");
    for appearance in ["appearance-dark", "appearance-light"] {
        screen.click(settings, appearance);
        screen.settle();
        for label in drawn {
            assert!(shows(&mut screen, label), "{appearance} {label}");
        }
        assert!(!shows(&mut screen, "Couldn’t typeset this formula."));
    }
}

#[gpui_kit::test]
fn a_message_with_formulas_is_copied_as_it_was_written(cx: &mut TestAppContext) {
    let text = "Each amount \\(a_i\\) counts, not \\$5.\n\n$$\nT = \\frac{a}{b}\n$$";
    let mut screen = talking(text, cx);
    let main = screen.main;
    screen.click_label(main, "Copy message");
    assert_eq!(copied(&mut screen).as_deref(), Some(text));
}
