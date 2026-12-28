mod support;

use gpui_kit::{TestAppContext, VisualTestContext};
use purrdr_desktop_testing::{Computer, Error, ThisComputer};
use support::{ADD_HOST, Screen, add_host, pair, strike};

fn beside_a_host_service() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.here().runs(&computer.host);
    computer
}

#[gpui_kit::test]
fn this_computer_is_added_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(beside_a_host_service(), cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    assert!(screen.shows(
        main,
        "Purrdr will use the host service on this computer. You can read the chats here, reply, and use the terminal. No link or code needed."
    ));
    screen.computer.here().answers(false);
    for _ in 0..5 {
        if screen.find(main, "join-this-computer").focused() == Some(true) {
            break;
        }
        screen.press("shift-tab");
    }
    strike(&mut screen, "enter");
    assert!(screen.shows(main, "Adding This Computer…"));
    assert!(!screen.shows(main, "Keep that screen open on the host."));
    screen.computer.here().answers(true);
    screen.settle();
    assert!(screen.shows(main, "Host Added"));
    screen.press("enter");
    screen.resize(1080.);
    screen.click(main, "hosts");
    let settings = screen.other_window().expect("設定視窗已開啟");
    assert!(screen.shows(settings, "This Computer"));
    assert!(screen.shows(settings, "Connected · On this computer"));
}

#[gpui_kit::test]
fn a_computer_without_the_host_service_only_offers_the_link(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    assert!(screen.shows(main, "purrdr pair --computer"));
    assert!(!screen.shows(main, "This Computer"));
}

#[gpui_kit::test]
fn a_stopped_host_service_says_how_to_start_it(cx: &mut TestAppContext) {
    let computer = beside_a_host_service();
    computer.here().is(ThisComputer::NotRunning);
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    assert!(screen.shows(main, "purrdr install --yes"));
    assert!(!screen.shows(main, "Add This Computer"));

    screen.computer.here().is(ThisComputer::Ready);
    screen.computer.here().answers(false);
    screen.click(main, "look-for-this-computer");
    let button = screen.find(main, "look-for-this-computer");
    assert_eq!(button.label(), Some("Checking…"));
    assert_eq!(button.disabled(), Some(true));
    screen.computer.here().answers(true);
    screen.settle();
    assert!(!screen.shows(main, "purrdr install --yes"));
    assert!(screen.shows(main, "Add This Computer"));
}

#[gpui_kit::test]
fn a_failure_offers_to_try_again_without_a_link(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(beside_a_host_service(), cx);
    let main = screen.main;
    let here = screen.computer.here().clone();
    here.refuses_to_join(Error::ConnectionFailed);
    screen.press(ADD_HOST);
    screen.click(main, "join-this-computer");
    assert!(screen.shows(main, "The Host Couldn't Be Added"));
    assert!(screen.shows(main, "purrdr status"));
    assert!(!screen.shows(main, "Paste a New Link"));
    here.refuses_to_join(None);
    screen.click(main, "join-again");
    assert!(screen.shows(main, "Host Added"));
}

#[gpui_kit::test]
fn the_same_host_is_asked_about_before_it_gets_another_way(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(beside_a_host_service(), cx);
    let main = screen.main;
    add_host(&mut screen, "Studio Mac");
    screen.press(ADD_HOST);
    screen.click(main, "join-this-computer");
    assert!(screen.shows(main, "This Host Is Already Here"));
    assert!(screen.shows(
        main,
        "This is the same host as Studio Mac. Add This Computer as another way to connect to it? Its name, pinned chats, and current connection stay the same."
    ));
    screen.click(main, "add-connection-method");
    assert!(screen.shows(main, "Connection Added"));
    assert!(screen.shows(
        main,
        "Studio Mac now has another way to connect. It still uses the same one as before."
    ));
    screen.click(main, "show-chats");
    let saved = screen.saved();
    assert_eq!(saved.state().hosts.len(), 1);
    assert_eq!(saved.state().hosts[0].connections.all().len(), 2);
}

#[gpui_kit::test]
fn a_link_to_a_host_added_here_is_asked_about_too(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(beside_a_host_service(), cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    screen.click(main, "join-this-computer");
    screen.click(main, "show-chats");
    pair(&mut screen);
    screen.computer.host.approve();
    screen.settle();
    assert!(screen.shows(
        main,
        "This is the same host as This Computer. Add Relay Service as another way to connect to it? Its name, pinned chats, and current connection stay the same."
    ));
    screen.click(main, "cancel-adding-host");
    assert_eq!(screen.computer.host.devices(), 1);
}

#[gpui_kit::test]
fn coming_back_to_the_window_checks_again(cx: &mut TestAppContext) {
    let computer = beside_a_host_service();
    computer.here().is(ThisComputer::NotRunning);
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    assert!(!screen.shows(main, "Add This Computer"));
    VisualTestContext::from_window(main, screen.cx).deactivate_window();
    screen.computer.here().is(ThisComputer::Ready);
    screen.settle();
    assert!(!screen.shows(main, "Add This Computer"));
    screen.step(main, |window, _| window.activate_window());
    screen.settle();
    assert!(screen.shows(main, "Add This Computer"));
}
