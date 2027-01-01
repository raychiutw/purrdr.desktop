use crate::support;

use gpui_kit::{AnyWindowHandle, ElementId, TestAppContext, px};
use purrdr_desktop::{DisplayNeeds, System};
use purrdr_desktop_core::{Action, AppearanceChoice};
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage};
use support::{Notices, Screen, add_host, open_host_page, open_hosts_page, open_tall_hosts};

const LESS_TRANSPARENCY: DisplayNeeds = DisplayNeeds {
    more_contrast: false,
    less_transparency: true,
};
const MORE_CONTRAST: DisplayNeeds = DisplayNeeds {
    more_contrast: true,
    less_transparency: false,
};
const MATERIAL: &str = "sidebar-material";

fn open(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let main = screen.main;
    screen.come_back(main);
    screen
}

fn open_hosts(screen: &mut Screen) -> AnyWindowHandle {
    let settings = open_hosts_page(screen);
    screen.come_back(settings);
    settings
}

fn sides(screen: &mut Screen, id: impl Into<ElementId>) -> (f32, f32) {
    let main = screen.main;
    let shown = screen.find(main, id).bounds();
    (shown.left().as_f32(), shown.right().as_f32())
}

#[gpui_kit::test]
fn a_mac_sidebar_shows_the_system_material_only_in_front(cx: &mut TestAppContext) {
    let mut screen = open(System::Mac, cx);
    let main = screen.main;
    assert!(screen.has(main, MATERIAL));
    let material = screen.find(main, MATERIAL).bounds();
    assert_eq!(material.origin, Default::default());
    assert_eq!(material.size.height, px(600.));
    screen.leave(main);
    assert!(!screen.has(main, MATERIAL));
    screen.come_back(main);
    assert!(screen.has(main, MATERIAL));
    let settings = open_hosts(&mut screen);
    assert!(screen.has(settings, MATERIAL));
}

#[gpui_kit::test]
fn less_transparency_makes_the_sidebar_opaque(cx: &mut TestAppContext) {
    let mut screen = open(System::Mac, cx);
    let main = screen.main;
    screen.needs(main, LESS_TRANSPARENCY);
    assert!(!screen.has(main, MATERIAL));
    screen.needs(main, DisplayNeeds::default());
    assert!(screen.has(main, MATERIAL));
    let settings = open_hosts(&mut screen);
    screen.needs(settings, LESS_TRANSPARENCY);
    assert!(!screen.has(settings, MATERIAL));
}

#[gpui_kit::test]
fn chats_can_still_be_reached_over_the_material(cx: &mut TestAppContext) {
    let mut screen = open(System::Mac, cx);
    let main = screen.main;
    screen.click(main, "search-chats");
    screen.click(main, "new-chat-from-sidebar");
    assert!(screen.has(main, "start-chat"));
}

#[gpui_kit::test]
fn other_systems_keep_an_opaque_sidebar(cx: &mut TestAppContext) {
    let mut screen = open(System::Windows, cx);
    let main = screen.main;
    assert!(!screen.has(main, MATERIAL));
}

#[gpui_kit::test]
fn a_mac_sets_its_tool_bar_buttons_apart(cx: &mut TestAppContext) {
    let mut screen = open(System::Mac, cx);
    let main = screen.main;
    assert!(!screen.has(main, "hosts"));
    let (_, add_end) = sides(&mut screen, "new-chat-from-sidebar");
    let (toggle_start, _) = sides(&mut screen, "toggle-sidebar");
    assert!(toggle_start - add_end >= 8.);
    assert_eq!(
        screen.find(main, "search-chats").bounds().size.height,
        px(30.)
    );
}

#[gpui_kit::test]
fn a_mac_search_field_lets_the_sidebar_through(cx: &mut TestAppContext) {
    let mut screen = open(System::Mac, cx);
    let main = screen.main;
    assert!(screen.is_see_through(main, "search-chats"));
    assert_eq!(
        screen.find(main, "search-chats").label(),
        Some("Search Chats")
    );
}

#[gpui_kit::test]
fn other_systems_keep_an_opaque_search_field(cx: &mut TestAppContext) {
    let mut screen = open(System::Windows, cx);
    let main = screen.main;
    assert!(!screen.is_see_through(main, "search-chats"));
}

#[gpui_kit::test]
fn other_systems_keep_their_tool_bar_together(cx: &mut TestAppContext) {
    let mut screen = open(System::Linux, cx);
    let (_, add_end) = sides(&mut screen, "new-chat-from-sidebar");
    let (toggle_start, _) = sides(&mut screen, "toggle-sidebar");
    assert_eq!(add_end, toggle_start);
}

#[gpui_kit::test]
fn more_contrast_draws_an_edge_around_what_the_agent_says(cx: &mut TestAppContext) {
    let mut screen = open(System::Mac, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("a1", "Hello")]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    screen.click_label(main, "Refund retries, Idle, Studio Mac");
    let said = screen.look_up("Claude Code: Hello");
    let said = said.path().last().expect("元件有識別碼").clone();
    assert!(!screen.has_edge(main, said.clone()));
    screen.needs(main, MORE_CONTRAST);
    assert!(screen.has_edge(main, said));
}

#[gpui_kit::test]
fn more_contrast_draws_an_edge_around_buttons_and_sections(cx: &mut TestAppContext) {
    let mut screen = open(System::Mac, cx);
    let settings = open_tall_hosts(&mut screen);
    let shown: [ElementId; 2] = ["add-host-from-settings".into(), "section".into()];
    for id in shown.clone() {
        assert!(!screen.has_edge(settings, id.clone()), "{id}");
    }
    screen.needs(settings, MORE_CONTRAST);
    for id in shown {
        assert!(screen.has_edge(settings, id.clone()), "{id}");
    }
    screen.click(settings, ("show-host", 0_usize));
    for id in ["rename-host", "remove-host"] {
        assert!(screen.has_edge(settings, id), "{id}");
    }
}

fn question_is_drawn_like_the_design(
    system: System,
    appearance: AppearanceChoice,
    (dialog, button): (u32, u32),
    cx: &mut TestAppContext,
) {
    let computer = Computer::new();
    let chosen = Action::ChooseAppearance(appearance);
    computer.open("en-US").apply(chosen);
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    screen.click(settings, "remove-host");
    assert!(screen.is_painted(settings, "surface", dialog), "對話框");
    for id in ["ok", "cancel"] {
        assert!(screen.is_painted(settings, id, button), "{id}");
    }
}

const LIGHT: (u32, u32) = (0xFF_FF_FF, 0xE3_E3_E8);
const DARK: (u32, u32) = (0x1C_1C_1E, 0x2C_2C_2E);

#[gpui_kit::test]
fn a_question_is_drawn_like_the_design_on_light_windows(cx: &mut TestAppContext) {
    question_is_drawn_like_the_design(System::Windows, AppearanceChoice::Light, LIGHT, cx);
}

#[gpui_kit::test]
fn a_question_is_drawn_like_the_design_on_dark_windows(cx: &mut TestAppContext) {
    question_is_drawn_like_the_design(System::Windows, AppearanceChoice::Dark, DARK, cx);
}

#[gpui_kit::test]
fn a_question_is_drawn_like_the_design_on_light_linux(cx: &mut TestAppContext) {
    question_is_drawn_like_the_design(System::Linux, AppearanceChoice::Light, LIGHT, cx);
}

#[gpui_kit::test]
fn a_question_is_drawn_like_the_design_on_dark_linux(cx: &mut TestAppContext) {
    question_is_drawn_like_the_design(System::Linux, AppearanceChoice::Dark, DARK, cx);
}
