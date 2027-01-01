use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, AppearanceChoice, Language, LanguageChoice, Viewer};
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage};
use support::{Notices, Screen, add_host, strike, type_text};

const REFUNDS: &str = "Refund retries, Idle, Studio Mac";
const TITLE: &str = "Message May Contain a Secret";

fn sending_a_token(cx: &mut TestAppContext) -> Screen<'_> {
    sending_a_token_on(Screen::open(cx), REFUNDS)
}

fn sending_a_token_on<'a>(mut screen: Screen<'a>, chat: &str) -> Screen<'a> {
    screen.resize(1080.);
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("m1", "Hello")]);
    add_host(&mut screen, "Studio Mac");
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, chat);
    let input = screen
        .cx
        .update(|cx| purrdr_desktop::composer_input(&Viewer::Main, cx));
    let id = ("input", input.expect("有輸入框").entity_id());
    screen.click(main, id);
    type_text(&mut screen, &message());
    screen.press("enter");
    screen
}

fn message() -> String {
    ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat()
}

fn draft(screen: &mut Screen) -> String {
    let field = screen.look_up("Message Claude Code");
    field.value().unwrap_or_default().to_owned()
}

fn is_asking(screen: &mut Screen) -> bool {
    let main = screen.main;
    screen.has(main, "back-to-editing")
}

#[gpui_kit::test]
fn enter_goes_back_to_editing(cx: &mut TestAppContext) {
    let mut screen = sending_a_token(cx);
    let main = screen.main;
    for told in [
        TITLE,
        "Checked only on this computer. Nothing was sent anywhere.",
        "GitHub token, Line 1",
    ] {
        assert!(screen.shows(main, told), "{told}");
    }
    assert_eq!(screen.times_read(main, "GitHub token, Line 1"), 1);
    assert_eq!(screen.find(main, "back-to-editing").focused(), Some(true));
    strike(&mut screen, "enter");
    screen.settle();
    assert!(!is_asking(&mut screen));
    assert_eq!(draft(&mut screen), message());
    assert!(screen.computer.host.agent().prompts().is_empty());
    type_text(&mut screen, "!");
    assert_eq!(draft(&mut screen), message() + "!");
}

#[gpui_kit::test]
fn escape_goes_back_to_editing(cx: &mut TestAppContext) {
    let mut screen = sending_a_token(cx);
    screen.press("escape");
    screen.settle();
    assert!(!is_asking(&mut screen));
    assert_eq!(draft(&mut screen), message());
}

#[gpui_kit::test]
fn it_can_be_sent_anyway_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = sending_a_token(cx);
    let main = screen.main;
    screen.press("shift-tab");
    assert_eq!(screen.find(main, "send-anyway").focused(), Some(true));
    strike(&mut screen, "enter");
    screen.settle();
    assert!(!is_asking(&mut screen));
    assert_eq!(screen.computer.host.agent().prompts(), [message()]);
}

#[gpui_kit::test]
fn it_is_asked_in_chinese(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let computer = Computer::new();
    let language = Action::ChooseLanguage(chinese);
    computer.open("en-US").apply(language);
    let screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    let mut screen = sending_a_token_on(screen, "Refund retries, 閒置, Studio Mac");
    let main = screen.main;
    for told in [
        "訊息裡有像密鑰的內容",
        "只在這台電腦檢查，內容沒有送到任何地方。",
        "GitHub token, 第 1 行",
        "仍要送出",
        "返回編輯",
    ] {
        assert!(screen.shows(main, told), "{told}");
    }
}

fn is_drawn_like_the_design(
    system: System,
    appearance: AppearanceChoice,
    dialog: u32,
    cx: &mut TestAppContext,
) {
    let computer = Computer::new();
    let chosen = Action::ChooseAppearance(appearance);
    computer.open("en-US").apply(chosen);
    let screen = Screen::open_with(computer, system, Notices::default(), cx);
    let mut screen = sending_a_token_on(screen, REFUNDS);
    let main = screen.main;
    assert!(screen.is_painted(main, "surface", dialog), "對話框");
    assert!(screen.has_edge(main, "found-secrets"), "清單");
}

#[gpui_kit::test]
fn it_is_drawn_like_the_design_on_light_mac(cx: &mut TestAppContext) {
    is_drawn_like_the_design(System::Mac, AppearanceChoice::Light, 0xFF_FF_FF, cx);
}

#[gpui_kit::test]
fn it_is_drawn_like_the_design_on_dark_mac(cx: &mut TestAppContext) {
    is_drawn_like_the_design(System::Mac, AppearanceChoice::Dark, 0x1C_1C_1E, cx);
}

#[gpui_kit::test]
fn it_is_drawn_like_the_design_on_light_windows(cx: &mut TestAppContext) {
    is_drawn_like_the_design(System::Windows, AppearanceChoice::Light, 0xFF_FF_FF, cx);
}

#[gpui_kit::test]
fn it_is_drawn_like_the_design_on_dark_windows(cx: &mut TestAppContext) {
    is_drawn_like_the_design(System::Windows, AppearanceChoice::Dark, 0x1C_1C_1E, cx);
}

#[gpui_kit::test]
fn it_is_drawn_like_the_design_on_light_linux(cx: &mut TestAppContext) {
    is_drawn_like_the_design(System::Linux, AppearanceChoice::Light, 0xFF_FF_FF, cx);
}

#[gpui_kit::test]
fn it_is_drawn_like_the_design_on_dark_linux(cx: &mut TestAppContext) {
    is_drawn_like_the_design(System::Linux, AppearanceChoice::Dark, 0x1C_1C_1E, cx);
}
