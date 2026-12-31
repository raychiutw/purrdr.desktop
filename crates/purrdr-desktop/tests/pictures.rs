mod support;

use gpui_kit::TestAppContext;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeChat, FakeMessage};
use support::{OpenedBy, Screen, add_host, drawn, strike};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const MB: usize = 1024 * 1024;

fn talking<'a>(
    computer: Computer,
    messages: Vec<FakeMessage>,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    open_chat(computer, messages, CHAT, cx)
}

fn open_chat<'a>(
    computer: Computer,
    messages: Vec<FakeMessage>,
    chat: &str,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let mut screen = Screen::open_on(computer, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.writes("t1", messages);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, chat);
    screen.settle();
    screen
}

fn two_pictures() -> (Computer, Vec<FakeMessage>) {
    let computer = Computer::new();
    computer.host.files().has("/work/one.png", drawn(400, 200));
    computer.host.files().has("/work/two.png", drawn(400, 200));
    let text = "Here:\n\n![Sales chart](/work/one.png)\n\n![](/work/two.png)";
    (computer, vec![FakeMessage::agent("a1", text)])
}

fn shows(screen: &mut Screen, label: &str) -> bool {
    let main = screen.main;
    screen.shows(main, label)
}

#[gpui_kit::test]
fn a_picture_the_agent_made_is_shown_in_the_conversation(cx: &mut TestAppContext) {
    let (computer, messages) = two_pictures();
    let mut screen = talking(computer, messages, cx);
    assert!(shows(&mut screen, "Image: Sales chart"));
    assert!(shows(&mut screen, "Image: two.png"));
    assert!(shows(&mut screen, "View Sales chart"));
    assert!(shows(&mut screen, "View two.png"));
}

#[gpui_kit::test]
fn a_picture_opens_large_and_steps_to_the_ones_beside_it(cx: &mut TestAppContext) {
    let (computer, messages) = two_pictures();
    let mut screen = talking(computer, messages, cx);
    let main = screen.main;
    screen.click_label(main, "View Sales chart");
    assert!(shows(&mut screen, "Sales chart, 1 of 2"));
    let place = screen.find(main, "picture-place");
    assert_eq!(place.label(), Some("1 / 2"));
    assert_eq!(screen.find(main, "zoom").label(), Some("100%"));
    screen.click(main, "zoom-in");
    assert_eq!(screen.find(main, "zoom").label(), Some("125%"));
    screen.press("- -");
    assert_eq!(screen.find(main, "zoom").label(), Some("75%"));
    screen.press("right");
    assert!(shows(&mut screen, "two.png, 2 of 2"));
    assert_eq!(screen.find(main, "zoom").label(), Some("100%"));
    screen.press("left");
    assert!(shows(&mut screen, "Sales chart, 1 of 2"));
    screen.press("escape");
    assert!(!screen.has(main, "zoom"));
    assert!(shows(&mut screen, "Image: Sales chart"));
}

#[gpui_kit::test]
fn a_large_picture_says_it_uses_the_quota_while_loading(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.files().has("/work/big.png", vec![0; 12 * MB]);
    computer.host.files().pauses_after(Some(MB as u64));
    let messages = vec![FakeMessage::agent("a1", "![](/work/big.png)")];
    let mut screen = talking(computer, messages, cx);
    assert!(shows(
        &mut screen,
        "Loading image · 13 MB. Uses Cloudflare quota through the relay."
    ));
}

#[gpui_kit::test]
fn a_picture_that_cannot_be_shown_says_why(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let files = computer.host.files();
    files.says("/work/denied.png", "denied");
    files.says("/work/large.png", "too_large");
    files.is_too_large("/work/film.png", 41_943_040);
    files.has("/work/broken.png", "not a picture");
    let text = "![](/work/gone.png)\n\n![](/work/denied.png)\n\n![](/work/large.png)\n\n![](/work/film.png)\n\n![](/work/broken.png)";
    let mut screen = talking(computer, vec![FakeMessage::agent("a1", text)], cx);
    for told in [
        "This file is no longer on the host.",
        "The host doesn’t allow Purrdr to read this location.",
        "Too large to preview here (over 26 MB).",
        "This file is 42 MB, too large to preview here (over 26 MB).",
        "Couldn’t load the image.",
    ] {
        assert!(shows(&mut screen, told), "{told}");
    }
    let host = screen.computer.host.clone();
    host.files().has("/work/broken.png", drawn(20, 20));
    let main = screen.main;
    screen.click_label(main, "Try Again");
    assert!(shows(&mut screen, "View broken.png"));
}

#[gpui_kit::test]
fn a_picture_from_the_web_is_only_told(cx: &mut TestAppContext) {
    let text = "![Sales](https://example.com/a.png)\n\n![](https://example.com/b.png)";
    let messages = vec![FakeMessage::agent("a1", text)];
    let mut screen = talking(Computer::new(), messages, cx);
    assert!(shows(&mut screen, "Sales, External image, not loaded"));
    assert!(shows(
        &mut screen,
        "Image without a description, External image, not loaded. Loading it would tell the site you opened it."
    ));
    assert!(screen.computer.host.files().looked().is_empty());
}

#[gpui_kit::test]
fn an_old_host_service_is_asked_to_be_updated(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.is_version("0.3.0");
    let messages = vec![FakeMessage::agent("a1", "![](/work/one.png)")];
    let mut screen = talking(computer, messages, cx);
    assert!(shows(
        &mut screen,
        "Update the host service to see images. Run this on the host:"
    ));
}

#[gpui_kit::test]
fn a_picture_i_sent_stands_above_what_i_said(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.files().has("/tmp/a.png", drawn(400, 200));
    let messages =
        vec![FakeMessage::user("u1", "What is this?").uploads(1, &[("image", "/tmp/a.png")])];
    let mut screen = talking(computer, messages, cx);
    let picture = screen.look_up("Image: a.png").bounds();
    let said = screen.look_up("You: What is this?").bounds();
    assert!(picture.bottom() <= said.top());
    assert_eq!(picture.right(), said.right());
}

#[gpui_kit::test]
fn a_picture_that_cannot_be_drawn_opens_in_its_app(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.files().has("/tmp/a.heic", "a picture");
    let messages =
        vec![FakeMessage::user("u1", "What is this?").uploads(1, &[("image", "/tmp/a.heic")])];
    let mut screen = talking(computer, messages, cx);
    let main = screen.main;
    assert!(shows(
        &mut screen,
        "a.heic, Image · 9 bytes · This format can’t be previewed here"
    ));
    assert!(shows(&mut screen, "You: What is this?"));
    screen.click_label(main, "Open a.heic");
    assert_eq!(screen.opened.take()[0].0, OpenedBy::App);
    assert!(shows(&mut screen, "Open a.heic"));
    assert!(!shows(&mut screen, "Try Again"));
}

#[gpui_kit::test]
fn a_picture_that_cannot_be_drawn_keeps_its_words(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.files().has("/work/a.heic", "a picture");
    computer.host.files().has("/work/b.svg", "a picture");
    let text = "![Cat](/work/a.heic)\n\n![](/work/b.svg)";
    let messages = vec![FakeMessage::agent("a1", text)];
    let mut screen = talking(computer, messages, cx);
    assert!(shows(
        &mut screen,
        "a.heic, Cat · Image · 9 bytes · This format can’t be previewed here"
    ));
    assert!(shows(
        &mut screen,
        "b.svg, Web page · 9 bytes · This format can’t be previewed here"
    ));
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn photos_from_a_phone_are_shown_and_stepped_through_on_macos(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let files = computer.host.files();
    files.has("/tmp/IMG_1.HEIC", include_bytes!("fixtures/landscape.heic"));
    files.has("/tmp/IMG_2.heic", include_bytes!("fixtures/portrait.heic"));
    files.has("/tmp/c.png", drawn(400, 200));
    let uploads = [
        ("image", "/tmp/IMG_1.HEIC"),
        ("image", "/tmp/IMG_2.heic"),
        ("image", "/tmp/c.png"),
    ];
    let messages = vec![FakeMessage::user("u1", "Look").uploads(3, &uploads)];
    let mut screen = talking(computer, messages, cx);
    let main = screen.main;
    for label in ["Image: IMG_1.HEIC", "Image: IMG_2.heic", "Image: c.png"] {
        assert!(shows(&mut screen, label), "{label}");
    }
    screen.click_label(main, "View IMG_1.HEIC");
    assert!(shows(&mut screen, "IMG_1.HEIC, 1 of 3"));
    screen.press("right");
    assert!(shows(&mut screen, "IMG_2.heic, 2 of 3"));
    assert_eq!(screen.find(main, "zoom").label(), Some("100%"));
    screen.press("right");
    assert!(shows(&mut screen, "c.png, 3 of 3"));
}

#[gpui_kit::test]
fn pictures_i_sent_without_words_open_large_and_have_nothing_to_copy(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.files().has("/tmp/a.png", drawn(400, 200));
    computer.host.files().has("/tmp/b.png", drawn(400, 200));
    let uploads = [("image", "/tmp/a.png"), ("image", "/tmp/b.png")];
    let messages = vec![FakeMessage::user("u1", "").uploads(3, &uploads)];
    let mut screen = talking(computer, messages, cx);
    let main = screen.main;
    assert!(shows(&mut screen, "You: Images: 1"));
    assert!(!shows(&mut screen, "Copy message"));
    screen.click_label(main, "View a.png");
    assert!(shows(&mut screen, "a.png, 1 of 2"));
    screen.press("right");
    assert!(shows(&mut screen, "b.png, 2 of 2"));
}

#[gpui_kit::test]
fn a_picture_named_in_the_text_opens_below_it(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.files().has("/work/one.png", drawn(400, 200));
    let messages = vec![FakeMessage::agent("a1", "/work/one.png is ready")];
    let mut screen = talking(computer, messages, cx);
    let main = screen.main;
    let said = "Claude Code: /work/one.png is ready";
    assert!(!shows(&mut screen, "Image: one.png"));
    let click = |screen: &mut Screen| {
        let bubble = screen.look_up(said).bounds();
        let link = bubble.origin + gpui_kit::point(gpui_kit::px(40.), bubble.size.height / 2.);
        let none = gpui_kit::Modifiers::default();
        let mut pointer = gpui_kit::VisualTestContext::from_window(main, screen.cx);
        pointer.simulate_mouse_move(link, None, none);
        pointer.simulate_click(link, none);
        screen.settle();
    };
    click(&mut screen);
    assert!(shows(&mut screen, "Image: one.png"));
    click(&mut screen);
    assert!(!shows(&mut screen, "Image: one.png"));
}

#[gpui_kit::test]
fn many_pictures_side_by_side_all_stay_drawn(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let mut text = String::new();
    for number in 0..45 {
        let path = format!("/work/{number}.png");
        computer.host.files().has(&path, drawn(20, 20));
        text.push_str(&format!("![]({path})\n\n"));
    }
    let mut screen = talking(computer, vec![FakeMessage::agent("a1", &text)], cx);
    for number in 0..45 {
        assert!(
            shows(&mut screen, &format!("View {number}.png")),
            "{number}"
        );
    }
}

#[gpui_kit::test]
fn pictures_of_another_message_are_not_stepped_to(cx: &mut TestAppContext) {
    let (computer, mut messages) = two_pictures();
    computer
        .host
        .files()
        .has("/work/three.png", drawn(400, 200));
    let other = FakeMessage::agent("a2", "![](/work/three.png)");
    messages.push(other);
    let mut screen = talking(computer, messages, cx);
    let main = screen.main;
    screen.click_label(main, "View two.png");
    assert!(shows(&mut screen, "two.png, 2 of 2"));
    screen.press("right");
    assert!(shows(&mut screen, "two.png, 2 of 2"));
}

#[gpui_kit::test]
fn a_computer_that_can_only_watch_sees_pictures(cx: &mut TestAppContext) {
    let (computer, messages) = two_pictures();
    computer.host.terminal().is_read_only();
    let mut screen = talking(computer, messages, cx);
    assert!(shows(&mut screen, "View Sales chart"));
}

#[gpui_kit::test]
fn pictures_and_drawings_are_told_in_chinese(cx: &mut TestAppContext) {
    let (computer, mut messages) = two_pictures();
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    computer.open("en-US").apply(chinese);
    for (id, text) in [
        ("a2", "![](https://example.com/a.png)"),
        ("a3", "![](/work/gone.png)"),
        ("a4", "```mermaid\nflowchart LR\nA --> B\n```"),
        ("a5", "$$\\sum_{i=1}^{n (a_i$$"),
    ] {
        messages.push(FakeMessage::agent(id, text));
    }
    let mut screen = open_chat(computer, messages, "Refund retries, 閒置, Studio Mac", cx);
    screen.resize_to(1080., 1600.);
    screen.settle();
    let main = screen.main;
    let read = screen.read_by_screen_reader(main).join("\n");
    for told in [
        "沒有說明文字的圖片",
        "外部圖片，沒有載入",
        "主機上已沒有這個檔案。",
        "放大圖表",
        if cfg!(target_os = "macos") {
            "拷貝原始內容"
        } else {
            "複製原始內容"
        },
        "無法排版這個數學式。",
    ] {
        assert!(read.contains(told), "{told}: {read}");
    }
}

#[gpui_kit::test]
fn the_keyboard_opens_a_picture_and_zooming_ends_somewhere(cx: &mut TestAppContext) {
    let (computer, messages) = two_pictures();
    let mut screen = talking(computer, messages, cx);
    let main = screen.main;
    let is_reached = |screen: &mut Screen| {
        screen.press("tab");
        screen.look_up("View Sales chart").focused() == Some(true)
    };
    assert!((0..40).any(|_| is_reached(&mut screen)));
    strike(&mut screen, "enter");
    assert!(shows(&mut screen, "Sales chart, 1 of 2"));
    for key in ["-", "+"] {
        let mut percents = Vec::new();
        for _ in 0..12 {
            screen.press(key);
            let zoom = screen.find(main, "zoom");
            percents.push(zoom.label().expect("比例").to_owned());
        }
        assert_eq!(percents[10], percents[11], "{percents:?}");
    }
    screen.press("0");
    assert_eq!(screen.find(main, "zoom").label(), Some("100%"));
}
