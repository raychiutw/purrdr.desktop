mod support;

use gpui_kit::{ClipboardItem, TestAppContext};
use purrdr_desktop_testing::{Certificate, Computer};
use support::{ADD_HOST, PASTE, Screen, pair};

const HOME: &str = "https://192.0.2.20:47821";

fn reachable() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.host.answers_at(HOME, Certificate::SelfSigned);
    computer
}

fn unreachable() -> Computer {
    let computer = reachable();
    computer.host.is_reachable_at(HOME, false);
    computer
}

fn paste(screen: &mut Screen, text: String) {
    screen
        .cx
        .update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text)));
    screen.press(PASTE);
}

#[gpui_kit::test]
fn everything_the_host_shows_can_be_pasted_at_once(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    assert!(screen.shows(main, "purrdr pair --computer"));
    assert!(screen.shows(
        main,
        "If that shows an error, Purrdr on the host is an older version. Run purrdr update there, then try again."
    ));
    let link = screen.computer.host.link();
    let (start, end) = link.split_at(80);
    let pasted = format!(
        "paste this whole link:\n\n{start}\n{end}\n\n  Pairing code: K7QM-2XPA  (full access)\n"
    );
    paste(&mut screen, pasted);
    screen.press("enter");
    let code = screen.computer.host.code().expect("驗證碼");
    assert!(screen.shows(main, &format!("Verification code: {code}")));
    screen.computer.host.approve();
    screen.computer.wait(std::time::Duration::from_secs(3));
    screen.settle();
    screen.click(main, "show-chats");
    screen.resize(1080.);
    screen.click(main, "hosts");
    let settings = screen.other_window().expect("設定視窗已開啟");
    assert!(screen.shows(settings, "Connected · Over HTTPS"));
}

#[gpui_kit::test]
fn two_different_links_are_pointed_out(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    let link = screen.computer.host.link();
    let another = link.replace("K7QM", "9TRW");
    paste(&mut screen, format!("{link}\n\n{another}"));
    screen.press("enter");
    assert!(screen.shows(
        main,
        "There is more than one pairing link here. Clear the field and paste only the newest one."
    ));
}

#[gpui_kit::test]
fn the_relay_is_offered_only_when_the_host_cannot_be_reached(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(unreachable(), cx);
    let main = screen.main;
    pair(&mut screen);
    assert!(screen.shows(main, "Can't Connect Directly"));
    assert!(screen.shows(
        main,
        "This computer can't reach the host's address. The two may be on different networks."
    ));
    assert_eq!(screen.computer.host.dials(), 0);
    screen.click(main, "use-relay");
    assert!(screen.shows(main, "Enter These 6 Digits on the Host"));
    assert_eq!(screen.computer.host.dials(), 1);
    screen.click(main, "cancel-adding-host");

    pair(&mut screen);
    screen.click(main, "cancel-adding-host");
    assert!(screen.shows(main, "Watch Your Agents Work from Your Computer"));
    assert_eq!(screen.computer.host.dials(), 1);
}

#[gpui_kit::test]
fn failures_without_a_relay_do_not_mention_one(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(unreachable(), cx);
    let main = screen.main;
    let link = screen.computer.host.link_without_a_relay();
    screen.press(ADD_HOST);
    paste(&mut screen, link);
    screen.press("enter");
    assert!(screen.shows(main, "Can't Reach the Host"));
    assert!(screen.shows(main, "purrdr pair --computer"));
    screen.click(main, "paste-new-link");

    screen.computer.host.is_reachable_at(HOME, true);
    screen
        .computer
        .host
        .refuses_the_code((503, "internal_error"));
    pair(&mut screen);
    assert!(screen.shows(main, "The Host Service Isn't Running"));
    assert!(screen.shows(main, "purrdr install --yes"));
}

#[gpui_kit::test]
fn quitting_while_waiting_for_approval_withdraws_the_request(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    pair(&mut screen);
    let host = screen.computer.host.clone();
    assert!(host.is_waiting());
    screen.cx.update(|cx| cx.shutdown());
    screen.computer.wait(std::time::Duration::from_secs(3));
    assert!(!host.is_waiting());
}
