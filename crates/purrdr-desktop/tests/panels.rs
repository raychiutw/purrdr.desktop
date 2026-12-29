mod support;

use gpui_kit::base::Root;
use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, AnyWindowHandle, App, Context, Global, TestAppContext, Window, div, px};
use purrdr_desktop::{Choice, Menu, MenuLine, Question, System, opens_menu};
use support::{Screen, add_host};

#[derive(Default)]
struct Chosen(Vec<&'static str>);

impl Global for Chosen {}

struct Agents;

impl Render for Agents {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = |_: &mut Window, _: &mut App| {
            let choose = |name| {
                move |_: &mut Window, cx: &mut App| {
                    cx.global_mut::<Chosen>().0.push(name);
                }
            };
            Menu::new()
                .heading("Agent")
                .choice(
                    Choice::new("Claude Code")
                        .detail("On Studio Mac")
                        .checked(true)
                        .on_choose(choose("claude")),
                )
                .choice(Choice::new("Codex").detail("Not installed").disabled(true))
                .separator()
                .choice(Choice::new("Terminal").on_choose(choose("terminal")))
        };
        div().size_full().child(opens_menu(
            Button::new("agents").label("Agents"),
            Anchor::TopLeft,
            menu,
            cx,
        ))
    }
}

fn open_agents(screen: &mut Screen) -> AnyWindowHandle {
    screen.cx.update(|cx| {
        cx.set_global(Chosen::default());
        cx.open_window(Default::default(), |window, cx| {
            let view = cx.new(|_| Agents);
            cx.new(|cx| Root::new(view, window, cx))
        })
        .detach();
    });
    screen.settle();
    screen.other_window().expect("視窗已開啟")
}

fn chosen(screen: &Screen) -> Vec<&'static str> {
    screen.cx.read(|cx| cx.global::<Chosen>().0.clone())
}

fn choice(name: &str, detail: Option<&str>, is_checked: bool, is_disabled: bool) -> MenuLine {
    MenuLine::Choice {
        name: name.to_owned(),
        detail: detail.map(str::to_owned),
        is_checked,
        is_disabled,
    }
}

fn open_settings(screen: &mut Screen) -> AnyWindowHandle {
    let main = screen.main;
    screen.click(main, "hosts");
    screen.other_window().expect("設定視窗已開啟")
}

#[gpui_kit::test]
fn a_mac_menu_keeps_both_lines(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let window = open_agents(&mut screen);
    screen.click(window, "agents");
    assert_eq!(
        screen.panels.menu(),
        Some(vec![
            MenuLine::Heading("Agent".to_owned()),
            choice("Claude Code", Some("On Studio Mac"), true, false),
            choice("Codex", Some("Not installed"), false, true),
            MenuLine::Separator,
            choice("Terminal", None, false, false),
        ])
    );
    screen.pick(window, "Terminal");
    assert_eq!(chosen(&screen), ["terminal"]);
}

#[gpui_kit::test]
fn a_menu_drawn_by_purrdr_keeps_both_lines(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Windows, cx);
    let window = open_agents(&mut screen);
    screen.click(window, "agents");
    assert!(screen.shows(window, "Codex, Not installed"));
    assert_eq!(screen.panels.menu(), None);
    screen.pick(window, "Claude Code, On Studio Mac");
    assert_eq!(chosen(&screen), ["claude"]);
}

#[gpui_kit::test]
fn a_mac_pop_up_button_opens_over_itself(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.press("cmd-,");
    let settings = screen.other_window().expect("設定視窗已開啟");
    screen.click(settings, "language");
    assert_eq!(
        screen.panels.menu(),
        Some(vec![
            choice("Same as System", None, true, false),
            choice("English", None, false, false),
            choice("繁體中文", None, false, false),
        ])
    );
    let place = screen.panels.menu_place();
    let button = screen.find(settings, "language").bounds();
    assert_eq!(place.at, button.origin);
    assert!(place.puts_checked_there);
    assert!(place.least_width >= button.size.width.min(px(180.)));
    screen.pick(settings, "繁體中文");
    assert!(screen.shows(settings, "語言: 繁體中文"));
}

#[gpui_kit::test]
fn a_mac_asks_with_the_system_alert(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let settings = open_settings(&mut screen);
    screen.click(settings, ("remove-host", 0_usize));
    let told = "This computer will no longer be able to connect to it. If the host is offline, it may still list this computer.";
    assert_eq!(
        screen.panels.question(),
        Some(Question {
            title: "Remove Studio Mac?".to_owned(),
            told: told.to_owned(),
            yes: "Remove".to_owned(),
            no: Some("Cancel".to_owned()),
            is_destructive: true,
        })
    );
    screen.answer(settings, false);
    assert!(screen.shows(settings, "Studio Mac"));
    screen.click(settings, ("remove-host", 0_usize));
    screen.answer(settings, true);
    assert!(screen.shows(settings, "No hosts yet."));
}

#[gpui_kit::test]
fn other_systems_ask_in_the_window(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Linux, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let settings = open_settings(&mut screen);
    screen.click(settings, ("remove-host", 0_usize));
    assert_eq!(screen.panels.question(), None);
    assert!(screen.shows(settings, "Remove Studio Mac?"));
    screen.answer(settings, true);
    assert!(screen.shows(settings, "No hosts yet."));
}
