mod support;

use std::fs;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, px};
use purrdr_desktop::System;
use purrdr_desktop_core::Connections;
use purrdr_desktop_testing::{Certificate, Computer};
use support::{Notices, Screen, add_host};

const HOME: &str = "HTTPS · 192.0.2.20:47821";
const AWAY: &str = "HTTPS · studio.example";
const SSH: &str = "SSH · me@studio.example";
const RELAY: &str = "Relay Service";

fn identified() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer
}

fn connections(screen: &Screen) -> Connections {
    screen.saved().state().hosts[0].connections.clone()
}

fn shown(connections: &Connections) -> Vec<String> {
    let methods = connections.all().iter();
    methods
        .map(|method| method.address.clone().unwrap_or("relay".into()))
        .collect()
}

fn order(screen: &Screen) -> Vec<String> {
    shown(&connections(screen))
}

fn in_use(screen: &Screen) -> Option<String> {
    connections(screen).current().address.clone()
}

fn open_connections(screen: &mut Screen) -> AnyWindowHandle {
    let main = screen.main;
    screen.resize(1080.);
    screen.click(main, "hosts");
    let settings = screen.other_window().expect("設定視窗已開啟");
    screen.click(settings, ("show-connections", 0_usize));
    settings
}

fn add_over_https(screen: &mut Screen, address: &str) {
    let main = screen.main;
    let settings = screen.other_window().expect("設定視窗");
    screen.click(settings, "add-connection");
    screen.step(main, |window, _| window.activate_window());
    screen.click(main, "enter-address");
    let main_types = |screen: &mut Screen, field: &'static str, text: &str| {
        screen.click(main, field);
        screen.cx.simulate_input(main, text);
        screen.settle();
    };
    main_types(screen, "host-address", address);
    main_types(screen, "pairing-code", "K7QM-2XPA");
    screen.click(main, "pair-at-address");
    screen.computer.host.approve();
    screen.computer.wait(std::time::Duration::from_secs(3));
    screen.settle();
    screen.click(main, "add-connection-method");
    screen.click(main, "back-to-connections");
}

fn add_over_ssh(screen: &mut Screen, destination: &str) {
    let main = screen.main;
    let settings = screen.other_window().expect("設定視窗");
    let host = screen.computer.host.clone();
    screen.computer.ssh().leads_to(destination, &host);
    screen.click(settings, "add-connection");
    screen.click(main, "use-ssh");
    screen.click(main, "ssh-destination");
    screen.cx.simulate_input(main, destination);
    screen.click(main, "join-over-ssh");
    screen.click(main, "add-connection-method");
    screen.click(main, "back-to-connections");
}

fn with_four<'a>(cx: &'a mut TestAppContext) -> (Screen<'a>, AnyWindowHandle) {
    let mut screen = Screen::open_on(identified(), cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_connections(&mut screen);
    let studio = screen.computer.host.clone();
    studio.answers_at("https://192.0.2.20:47821", Certificate::Trusted);
    studio.answers_at("https://studio.example", Certificate::Trusted);
    add_over_https(&mut screen, "192.0.2.20:47821");
    add_over_https(&mut screen, "studio.example");
    add_over_ssh(&mut screen, "me@studio.example");
    let expected = [
        "relay",
        "192.0.2.20:47821",
        "studio.example",
        "me@studio.example",
    ];
    assert_eq!(order(&screen), expected);
    (screen, settings)
}

fn choose(screen: &mut Screen, window: AnyWindowHandle, method: &str, item: &str) {
    screen.click_label(window, &format!("More for {method}"));
    screen.pick(window, item);
}

#[gpui_kit::test]
fn every_method_is_listed_and_another_one_can_be_used(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_four(cx);
    assert!(screen.shows(settings, "Studio Mac"));
    assert!(screen.shows(settings, "Relay Service, In Use"));
    for method in [HOME, AWAY, SSH] {
        assert!(screen.shows(settings, method), "{method}");
    }
    assert!(!screen.shows(settings, "Use Relay Service"));

    screen.click_label(settings, &format!("Use {SSH}"));
    assert!(screen.shows(settings, &format!("{SSH}, In Use")));
    assert!(screen.shows(settings, "Connected · Over SSH"));
    assert_eq!(in_use(&screen).as_deref(), Some("me@studio.example"));

    screen
        .computer
        .host
        .is_reachable_at("https://studio.example", false);
    screen.click_label(settings, &format!("Use {AWAY}"));
    assert!(screen.shows(settings, &format!("{AWAY}, In Use")));
    assert!(screen.shows(settings, "Try Studio Mac again"));
    assert!(!screen.shows(settings, "Connected · Over SSH"));

    screen.click(settings, "leave-connections");
    assert!(screen.shows(settings, "Connections for Studio Mac: HTTPS, 4 in total"));
}

#[gpui_kit::test]
fn a_mac_uses_a_plain_button_to_switch(cx: &mut TestAppContext) {
    let mut screen = Screen::open_with(identified(), System::Mac, Notices::default(), cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_connections(&mut screen);
    let studio = screen.computer.host.clone();
    studio.answers_at("https://studio.example", Certificate::Trusted);
    add_over_https(&mut screen, "studio.example");
    let other = connections(&screen).all()[1].id.as_str().to_owned();
    let id = format!("use-connection-{other}");
    assert!(screen.looks_the_same(settings, &id, "add-connection"));
}

fn goes_back_from_the_title_bar(system: System, cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(system, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_connections(&mut screen);
    let back = screen.find(settings, "leave-connections");
    assert_eq!(back.label(), Some("Back to Hosts"));
    let name = screen.find(settings, "host-name").bounds();
    assert!(back.bounds().bottom() <= px(50.), "{:?}", back.bounds());
    assert!(name.left() > back.bounds().right());
    assert!(name.bottom() <= px(50.));
    let reached = |screen: &mut Screen, id: &'static str| {
        (0..40).find(|_| {
            screen.step(settings, |window, _| window.activate_window());
            screen.press("tab");
            screen.find(settings, id).focused() == Some(true)
        })
    };
    assert!(reached(&mut screen, "category-about").is_some());
    let back = reached(&mut screen, "leave-connections");
    let rest = reached(&mut screen, "add-connection");
    assert!(back.is_some() && back < Some(3), "{back:?}");
    assert!(rest < Some(3), "{rest:?}");
    screen.click(settings, "leave-connections");
    assert!(screen.shows(settings, "Connections for Studio Mac: Relay Service"));
}

#[gpui_kit::test]
fn a_mac_goes_back_from_the_title_bar(cx: &mut TestAppContext) {
    goes_back_from_the_title_bar(System::Mac, cx);
}

#[gpui_kit::test]
fn windows_goes_back_from_the_title_bar(cx: &mut TestAppContext) {
    goes_back_from_the_title_bar(System::Windows, cx);
}

#[gpui_kit::test]
fn the_order_changes_with_the_menu_the_keyboard_and_by_dragging(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_four(cx);
    let (home, away, ssh) = ("192.0.2.20:47821", "studio.example", "me@studio.example");
    choose(&mut screen, settings, RELAY, "Move Down");
    assert_eq!(order(&screen), [home, "relay", away, ssh]);
    choose(&mut screen, settings, SSH, "Move Up");
    assert_eq!(order(&screen), [home, "relay", ssh, away]);
    assert_eq!(in_use(&screen), None);

    let ids: Vec<_> = connections(&screen)
        .all()
        .iter()
        .map(|method| method.id.as_str().to_owned())
        .collect();
    let more = format!("connection-menu-{}", ids[0]);
    for _ in 0..30 {
        if screen.find(settings, more.clone()).focused() == Some(true) {
            break;
        }
        screen.press("tab");
    }
    screen.press("alt-down");
    screen.press("alt-down");
    assert_eq!(order(&screen), ["relay", ssh, home, away]);
    screen.press("alt-up");
    assert_eq!(order(&screen), ["relay", home, ssh, away]);

    let from = format!("drag-connection-{}", ids[3]);
    let to = format!("connection-{}", ids[1]);
    screen.step(settings, |window, cx| window.drag_to(from, to, cx));
    assert_eq!(order(&screen), [away, "relay", home, ssh]);
    let from = format!("drag-connection-{}", ids[3]);
    let to = format!("connection-{}", ids[0]);
    screen.step(settings, |window, cx| window.drag_to(from, to, cx));
    assert_eq!(order(&screen), ["relay", home, away, ssh]);
    assert_eq!(in_use(&screen), None);
}

#[gpui_kit::test]
fn removing_a_method_says_what_happens_first(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_four(cx);
    choose(&mut screen, settings, HOME, "Remove…");
    assert!(screen.is_asked(settings, "Remove This Connection?"));
    assert!(screen.is_asked(
        settings,
        "Studio Mac will no longer be reached through HTTPS · 192.0.2.20:47821. Its other connections stay."
    ));
    screen.answer(settings, false);
    assert_eq!(order(&screen).len(), 4);

    choose(&mut screen, settings, RELAY, "Remove…");
    assert!(screen.is_asked(
        settings,
        "You're using Relay Service now. After you remove it, Purrdr connects to Studio Mac through HTTPS · 192.0.2.20:47821 right away."
    ));
    screen.answer(settings, true);
    assert!(screen.shows(settings, &format!("{HOME}, In Use")));
    assert_eq!(order(&screen).len(), 3);
    for method in [AWAY, SSH] {
        choose(&mut screen, settings, method, "Remove…");
        screen.answer(settings, true);
    }
    choose(&mut screen, settings, HOME, "Remove…");
    assert!(screen.is_asked(settings, "Remove Studio Mac?"));
    assert!(screen.is_asked(
        settings,
        "HTTPS · 192.0.2.20:47821 is the only connection left, so removing it removes the host. This computer will no longer be able to connect to it. If the host is offline, it may still list this computer."
    ));
    screen.answer(settings, true);
    assert!(screen.shows(settings, "No hosts yet."));
    assert!(screen.saved().state().hosts.is_empty());
}

#[gpui_kit::test]
fn a_change_that_cannot_be_saved_is_told_and_not_shown(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_four(cx);
    let file = screen.computer.settings_file();
    screen.computer.wait(std::time::Duration::from_secs(1));
    fs::remove_file(&file).expect("設定檔");
    fs::create_dir(&file).expect("擋住設定檔");
    screen.click_label(settings, &format!("Use {HOME}"));
    assert!(screen.shows(settings, "Relay Service, In Use"));
    assert!(screen.shows(
        settings,
        "This change couldn't be saved, so the connections stay as they were. Make sure the disk isn't full, then try again."
    ));
    fs::remove_dir(&file).expect("放開設定檔");
    screen.click_label(settings, &format!("Use {HOME}"));
    assert!(screen.shows(settings, &format!("{HOME}, In Use")));
}

#[gpui_kit::test]
fn adding_another_host_by_mistake_is_explained(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(identified(), cx);
    let main = screen.main;
    add_host(&mut screen, "Studio Mac");
    let settings = open_connections(&mut screen);
    screen.click(settings, "add-connection");
    assert!(screen.shows(main, "Add a Connection to Studio Mac"));
    screen.click(main, "cancel-adding-host");
    assert!(screen.shows(settings, "Relay Service, In Use"));

    screen.click(settings, "add-connection");
    let office = screen.computer.another_host();
    office.identifies_as("office");
    screen.computer.host = office;
    screen.click(main, "pairing-link");
    let link = screen.computer.host.link();
    screen.cx.simulate_input(main, &link);
    screen.click(main, "pair-host");
    screen.computer.host.approve();
    screen.settle();
    assert!(screen.shows(main, "Host Added"));
    assert!(screen.shows(
        main,
        "Purrdr couldn't tell that this is Studio Mac, so it was added as a new host. Studio Mac hasn't changed. If you reinstalled Studio Mac, remove the old one and keep this one."
    ));
}

#[gpui_kit::test]
fn a_screen_reader_reads_a_host_named_like_the_heading(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    add_host(&mut screen, "Connections");
    let settings = open_connections(&mut screen);
    assert_eq!(screen.times_read(settings, "Connections"), 2);
}

#[gpui_kit::test]
fn a_screen_reader_reads_an_address_named_like_its_method(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(identified(), cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_connections(&mut screen);
    add_over_ssh(&mut screen, "SSH");
    assert_eq!(screen.times_read(settings, "SSH"), 2);
}
