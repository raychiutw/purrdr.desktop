use crate::support;

use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Background, TestAppContext, rgb};
use purrdr_desktop::System;
use purrdr_desktop_core::TerminalColors;
use purrdr_desktop_testing::FakeChat;
use support::{Screen, add_host};

const REFUNDS: &str = "Refund retries, Idle, Studio Mac";

fn in_terminal(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, REFUNDS);
    screen.click(main, "show-terminal");
    screen
}

fn columns(screen: &Screen) -> u16 {
    screen.computer.wait(Duration::from_secs(1));
    let sizes = screen.computer.host.terminal().sizes();
    sizes.last().expect("終端機大小").0
}

fn points(screen: &Screen) -> u8 {
    screen.saved().state().terminal_text.points()
}

fn appearance(screen: &mut Screen) -> AnyWindowHandle {
    let known = screen.cx.windows();
    let main = screen.main;
    let keys = match screen.system {
        System::Mac => "cmd-,",
        System::Windows | System::Linux => "ctrl-,",
    };
    screen.press_in(main, keys);
    let settings = screen.opened_since(&known).expect("設定視窗");
    screen.click(settings, "category-appearance");
    let tall = gpui_kit::size(gpui_kit::px(720.), gpui_kit::px(1400.));
    screen.cx.simulate_window_resize(settings, tall);
    screen.settle();
    settings
}

fn has_background(
    screen: &mut Screen,
    window: AnyWindowHandle,
    id: &'static str,
    color: u32,
) -> bool {
    screen.step(window, |window, _| {
        let shown = window.find(id).bounds().scale(window.scale_factor());
        let wanted = Background::from(rgb(color));
        let quads = window.painted_quads().into_iter();
        quads
            .filter(|quad| shown.contains(&quad.bounds.center()))
            .any(|quad| quad.background == wanted)
    })
}

fn keys_change_the_text_size(
    system: System,
    [bigger, smaller, usual]: [&str; 3],
    cx: &mut TestAppContext,
) {
    let mut screen = in_terminal(system, cx);
    let main = screen.main;
    let before = columns(&screen);
    screen.press_in(main, bigger);
    assert_eq!(points(&screen), 14);
    assert!(columns(&screen) < before, "主機端的大小要跟著變");
    screen.press_in(main, usual);
    assert_eq!(points(&screen), 13);
    assert_eq!(columns(&screen), before);
    screen.press_in(main, smaller);
    assert_eq!(points(&screen), 12);
    assert!(columns(&screen) > before);
    assert_eq!(screen.computer.host.terminal().take_typed(), "");
}

#[gpui_kit::test]
fn keys_change_the_text_size_on_a_mac(cx: &mut TestAppContext) {
    keys_change_the_text_size(System::Mac, ["cmd-=", "cmd--", "cmd-0"], cx);
}

#[gpui_kit::test]
fn keys_change_the_text_size_on_windows(cx: &mut TestAppContext) {
    let keys = ["ctrl-shift-=", "ctrl-shift--", "ctrl-shift-0"];
    keys_change_the_text_size(System::Windows, keys, cx);
}

#[gpui_kit::test]
fn the_settings_change_the_open_terminal_at_once(cx: &mut TestAppContext) {
    let mut screen = in_terminal(System::Mac, cx);
    let main = screen.main;
    let before = columns(&screen);
    let settings = appearance(&mut screen);
    let size = |screen: &mut Screen| {
        let shown = screen.find(settings, "terminal-text-size");
        shown.label().map(str::to_owned)
    };
    assert_eq!(size(&mut screen).as_deref(), Some("13 pt"));
    screen.click(settings, "bigger-terminal-text");
    screen.click(settings, "bigger-terminal-text");
    assert_eq!(size(&mut screen).as_deref(), Some("15 pt"));
    assert!(screen.has(main, "terminal"));
    assert!(columns(&screen) < before);
    screen.click(settings, "default-terminal-text");
    assert_eq!(size(&mut screen).as_deref(), Some("13 pt"));

    let light = TerminalColors::SolarizedLight;
    screen.click(settings, "colors-solarized-light");
    assert!(has_background(
        &mut screen,
        main,
        "terminal",
        light.background()
    ));
    assert!(has_background(
        &mut screen,
        settings,
        "terminal-preview",
        light.background()
    ));
    assert_eq!(screen.saved().state().terminal_colors, light);

    screen.click(settings, "show-status-bar");
    assert!(screen.saved().state().status_bar_hidden);
}

#[gpui_kit::test]
fn the_view_menu_has_the_terminal_only_while_it_is_seen(cx: &mut TestAppContext) {
    let mut screen = in_terminal(System::Mac, cx);
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen.choose("Make Terminal Text Bigger");
    assert_eq!(points(&screen), 14);
    assert!(screen.can_choose("Default Terminal Size"));
    let known = screen.cx.windows();
    screen.choose("Terminal Colors…");
    let settings = screen.opened_since(&known).expect("設定視窗");
    assert!(screen.has(settings, "terminal-preview"));
}

#[gpui_kit::test]
fn a_hidden_status_bar_is_not_read(cx: &mut TestAppContext) {
    let mut screen = in_terminal(System::Mac, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    let terminal = host.terminal();
    let rows = terminal.sizes().last().expect("終端機大小").1;
    terminal.has_status_bar(1, rows);
    terminal.shows(format!("\x1b[2J\x1b[1;1HDone\x1b[{rows};1HOpus 40%"));
    screen.settle();
    let read = |screen: &mut Screen| screen.lines_read_in(main, "Terminal screen").join("");
    assert_eq!(read(&mut screen), "DoneOpus 40%");
    let settings = appearance(&mut screen);
    screen.click(settings, "show-status-bar");
    screen.computer.wait(Duration::from_secs(2));
    screen.settle();
    assert_eq!(read(&mut screen), "Done");
}
