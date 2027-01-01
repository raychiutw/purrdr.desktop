use crate::support;

use gpui_kit::TestAppContext;
use purrdr_desktop::{Links, System, listen_for_links};
use purrdr_desktop_core::{Action, Language, LanguageChoice, Typed};
use purrdr_desktop_testing::{Certificate, Computer, FailureReason, FakeChat, Reply};
use support::{Screen, add_host, strike};

const HOME: &str = "https://192.0.2.20:47821";
const TITLE: &str = "Add Host with Link";
const NOT_UNDERSTOOD: &str = "Can’t Open This Link";
const ANOTHER: &str = "Use the New Link?";

struct Outside(Links);

impl Outside {
    fn of(screen: &mut Screen) -> Self {
        let (links, opened) = Links::new();
        screen.cx.update(|cx| listen_for_links(opened, cx));
        Self(links)
    }

    fn opens(&self, link: &str, screen: &mut Screen) {
        self.0.open(Typed::new(link));
        screen.settle();
    }
}

fn with_an_address(cx: &mut TestAppContext) -> Screen<'_> {
    let computer = Computer::new();
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    Screen::open_on(computer, cx)
}

#[gpui_kit::test]
fn a_pairing_link_shows_what_it_filled_in_and_connects_only_when_added(cx: &mut TestAppContext) {
    let mut screen = with_an_address(cx);
    let main = screen.main;
    let outside = Outside::of(&mut screen);
    let link = screen.computer.host.link();
    outside.opens(&link, &mut screen);
    assert!(screen.shows(main, TITLE));
    for (id, label) in [
        ("linked-address", "Address: 192.0.2.20:47821"),
        ("linked-code", "Pairing Code: K7QM-2XPA"),
        ("linked-relay", "Use Relay If It Can’t Connect: Allowed"),
    ] {
        assert_eq!(screen.find(main, id).label(), Some(label));
    }
    assert!(screen.computer.host.asked_over_https().is_empty());
    screen.press("enter");
    assert!(screen.shows(main, TITLE));
    screen.click(main, "join-by-link");
    assert!(!screen.shows(main, TITLE));
    assert!(!screen.computer.host.asked_over_https().is_empty());
}

#[gpui_kit::test]
fn a_link_that_only_uses_the_relay_says_so(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    let outside = Outside::of(&mut screen);
    let link = screen.computer.host.link();
    outside.opens(&link, &mut screen);
    let address = screen.find(main, "linked-address");
    assert_eq!(address.label(), Some("Address: Relay Service Only"));
    assert!(!screen.has(main, "linked-relay"));
}

fn reaches(screen: &mut Screen, wanted: &'static str) {
    let main = screen.main;
    for _ in 0..4 {
        screen.press("tab");
        if screen.find(main, wanted).focused() == Some(true) {
            return;
        }
    }
    panic!("按 Tab 走不到 {wanted}");
}

#[gpui_kit::test]
fn the_keyboard_reaches_both_answers(cx: &mut TestAppContext) {
    let mut screen = with_an_address(cx);
    let main = screen.main;
    let outside = Outside::of(&mut screen);
    let link = screen.computer.host.link();
    outside.opens(&link, &mut screen);
    reaches(&mut screen, "join-by-link");
    strike(&mut screen, "space");
    assert!(!screen.shows(main, TITLE));
    assert!(!screen.computer.host.asked_over_https().is_empty());
    screen.click(main, "cancel-adding-host");

    outside.opens(&link, &mut screen);
    reaches(&mut screen, "cancel-adding-host");
    strike(&mut screen, "space");
    assert!(!screen.shows(main, TITLE));
    assert!(screen.has(main, "add-host"));
}

#[gpui_kit::test]
fn an_expired_link_is_explained_on_every_system(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Windows, cx);
    let main = screen.main;
    let outside = Outside::of(&mut screen);
    let refusal = Reply::Refuse(FailureReason::InvalidPairingCode);
    screen.computer.host.replies(refusal);
    let link = screen.computer.host.link();
    outside.opens(&link, &mut screen);
    screen.click(main, "join-by-link");
    assert!(screen.is_asked(main, "This Pairing Link Has Expired"));
    screen.answer(main, true);
    assert!(!screen.is_asked(main, "This Pairing Link Has Expired"));
    assert!(screen.has(main, "pairing-link"));
}

#[gpui_kit::test]
fn a_new_link_asks_before_it_replaces_the_one_shown(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    let outside = Outside::of(&mut screen);
    let link = screen.computer.host.link();
    outside.opens(&link, &mut screen);
    let other = screen.computer.host.link_to_another_host();
    outside.opens(&other, &mut screen);
    assert!(screen.is_asked(main, ANOTHER));
    screen.answer(main, false);
    assert!(!screen.is_asked(main, ANOTHER));
    assert!(screen.shows(main, TITLE));
}

#[gpui_kit::test]
fn a_link_that_makes_no_sense_is_explained_in_the_chosen_language(cx: &mut TestAppContext) {
    let language = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    let mut screen = Screen::open_after(Some(language), cx);
    let main = screen.main;
    let outside = Outside::of(&mut screen);
    outside.opens("purrdr://nonsense", &mut screen);
    assert!(screen.is_asked(main, "看不懂這個連結"));
    screen.answer(main, true);
    assert!(!screen.is_asked(main, "看不懂這個連結"));
}

#[gpui_kit::test]
fn a_host_link_opens_its_page_in_settings(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, "Studio Mac");
    let id = screen.saved().state().hosts[0].id.as_str().to_owned();
    let outside = Outside::of(&mut screen);
    outside.opens(&format!("purrdr://settings/host/{id}"), &mut screen);
    let settings = screen.other_window().expect("設定視窗");
    assert!(screen.has(settings, "test-connection"));

    outside.opens("purrdr://settings/host/elsewhere", &mut screen);
    let main = screen.main;
    assert!(screen.is_asked(main, "This Host Hasn’t Been Added"));
}

#[gpui_kit::test]
fn a_link_opens_the_window_again_after_it_was_closed(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, "Studio Mac");
    let chat = FakeChat::new("t1", "Refund retries");
    screen.computer.host.shows([chat]);
    screen.settle();
    let id = screen.saved().state().hosts[0].id.as_str().to_owned();
    let outside = Outside::of(&mut screen);
    let main = screen.main;
    screen.step(main, |window, _| window.remove_window());
    assert!(screen.cx.windows().is_empty());

    outside.opens("purrdr://nonsense", &mut screen);
    let main = *screen.cx.windows().first().expect("視窗又開了");
    assert!(screen.is_asked(main, NOT_UNDERSTOOD));
    screen.answer(main, true);

    outside.opens(&format!("purrdr://chat?host={id}&tab=t1"), &mut screen);
    let title = screen.find(main, "chat-title");
    assert_eq!(title.label(), Some("Refund retries"));
}
