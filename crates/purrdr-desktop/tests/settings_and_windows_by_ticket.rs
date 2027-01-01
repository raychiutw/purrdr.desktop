use crate::support;

use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Background, OwnedMenuItem, TestAppContext, rgb,
};
use purrdr_desktop::{Links, MenuLine, System, listen_for_links};
use purrdr_desktop_core::{SettingsPage, TerminalColors, Typed};
use purrdr_desktop_testing::{Certificate, Computer, FakeChat, FakePlan};
use support::{
    Notices, Screen, add_host, is_tall, names_host, open_host_page, pair, strike, there, with_files,
};

const EACH: [System; 3] = [System::Mac, System::Windows, System::Linux];
const ME: &str = "demo@example.com";
const NOON: &str = "2025-12-05T04:00:00Z";
const LATER: &str = "2999-01-01T00:00:00Z";
const REFUNDS: &str = "Refund retries, Idle, Studio Mac";

fn opens_link(screen: &mut Screen, link: &str) {
    let (links, opened) = Links::new();
    screen.cx.update(|cx| listen_for_links(opened, cx));
    links.open(Typed::new(link));
    screen.settle();
}

fn settings(screen: &mut Screen, page: &'static str) -> AnyWindowHandle {
    let known = screen.cx.windows();
    let main = screen.main;
    let keys = match screen.system {
        System::Mac => "cmd-,",
        System::Windows | System::Linux => "ctrl-,",
    };
    screen.press_in(main, keys);
    let settings = screen.opened_since(&known).expect("設定視窗");
    screen.click(settings, page);
    is_tall(screen, settings);
    settings
}

fn read(screen: &mut Screen, window: AnyWindowHandle) -> String {
    screen.read_by_screen_reader(window).join("\n")
}

fn in_front(screen: &Screen) -> Option<AnyWindowHandle> {
    screen.cx.read(App::active_window)
}

fn directly(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    let address = "https://192.0.2.20:47821";
    computer.host.answers_at(address, Certificate::SelfSigned);
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    screen.resize(1080.);
    pair(&mut screen);
    screen.computer.host.approve();
    screen.computer.wait(Duration::from_secs(3));
    screen.settle();
    names_host(&mut screen, "Studio Mac");
    screen
}

fn in_chat(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    screen
        .computer
        .host
        .shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, REFUNDS);
    screen
}

fn sizes(screen: &Screen) -> (u8, u32) {
    let saved = screen.saved();
    let state = saved.state();
    (
        state.terminal_text.points(),
        state.text_size.percent().into(),
    )
}

#[gpui_kit::test]
fn a_link_brings_the_window_that_is_already_open_to_the_front(cx: &mut TestAppContext) {
    let mut screen = in_chat(System::CURRENT, cx);
    let page = settings(&mut screen, "category-usage");
    screen.come_back(page);
    assert_eq!(in_front(&screen), Some(page));
    let windows = screen.cx.windows().len();
    let link = screen.computer.another_host().link();
    opens_link(&mut screen, &link);
    assert_eq!(in_front(&screen), Some(screen.main));
    assert_eq!(screen.cx.windows().len(), windows);
}

#[gpui_kit::test]
fn settings_pages_come_in_the_agreed_order(cx: &mut TestAppContext) {
    for system in EACH {
        let mut screen = Screen::open_as(system, cx);
        let page = settings(&mut screen, "category-usage");
        let place = |screen: &mut Screen, id: &'static str| {
            let bounds = screen.find(page, id).bounds();
            (f32::from(bounds.origin.y), f32::from(bounds.origin.x))
        };
        let mut wanted = vec![
            "category-general",
            "category-appearance",
            "category-notifications",
            "category-hosts",
            "category-usage",
        ];
        if system == System::Mac {
            assert!(!screen.has(page, "category-about"));
        } else {
            wanted.push("category-about");
        }
        let places: Vec<_> = wanted.iter().map(|id| place(&mut screen, id)).collect();
        assert!(
            places.windows(2).all(|pair| pair[0] < pair[1]),
            "{system:?}:{places:?}"
        );
        close_all(&mut screen);
    }
}

fn menu_on(screen: &mut Screen, files: AnyWindowHandle, name: &str) -> Vec<(String, bool)> {
    screen.right_click(files, there(name));
    let lines = screen.panels.menu().expect("系統選單").into_iter();
    let lines = lines.filter_map(|line| match line {
        MenuLine::Choice {
            name, is_disabled, ..
        } => Some((name, !is_disabled)),
        _ => None,
    });
    lines.collect()
}

fn can(menu: &[(String, bool)], wanted: &str) -> bool {
    menu.iter()
        .any(|(name, enabled)| name == wanted && *enabled)
}

#[gpui_kit::test]
fn downloading_is_always_in_the_menu(cx: &mut TestAppContext) {
    let names = ["a.txt", "b.txt", "src/main.rs"];
    let (mut screen, files) = with_files(System::Mac, &names, cx);
    for name in ["a.txt", "src"] {
        let menu = menu_on(&mut screen, files, name);
        assert!(can(&menu, "Download…"), "{menu:?}");
    }
    screen.press_in(files, "cmd-a");
    let menu = menu_on(&mut screen, files, "a.txt");
    assert!(can(&menu, "Download…") && !can(&menu, "Rename"), "{menu:?}");
}

#[gpui_kit::test]
fn the_go_menu_works_only_in_a_file_window(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["src/main.rs"], cx);
    screen.come_back(files);
    assert!(screen.can_choose("Enclosing Folder"));
    screen.choose("Enclosing Folder");
    assert!(screen.has(files, support::LEDGER.to_owned()));
    screen.choose("Back");
    assert!(screen.has(files, there("src")));
    let main = screen.main;
    screen.come_back(main);
    assert!(!screen.can_choose("Enclosing Folder"));
}

fn hosts_in_menu(screen: &mut Screen, wanted: &str) -> Vec<(String, bool)> {
    screen.cx.run_until_parked();
    let menus = screen.cx.update(|cx| cx.get_menus()).expect("選單列");
    let items = menus.into_iter().flat_map(|menu| menu.items);
    let inside = items.filter_map(|item| match item {
        OwnedMenuItem::Submenu(menu) if menu.name == wanted => Some(menu.items),
        _ => None,
    });
    let hosts = inside.flatten().filter_map(|item| match item {
        OwnedMenuItem::Action { name, disabled, .. } => Some((name, !disabled)),
        _ => None,
    });
    hosts.collect()
}

#[gpui_kit::test]
fn an_offline_host_cannot_be_chosen_for_files_or_a_shell(cx: &mut TestAppContext) {
    let mut screen = in_chat(System::Mac, cx);
    for menu in ["Open Files Window", "Open Login Shell"] {
        let hosts = hosts_in_menu(&mut screen, menu);
        assert_eq!(hosts, [("Studio Mac".to_owned(), true)], "{menu}");
    }
    screen.computer.host.goes_offline();
    screen.settle();
    for menu in ["Open Files Window", "Open Login Shell"] {
        let hosts = hosts_in_menu(&mut screen, menu);
        assert_eq!(
            hosts,
            [("Studio Mac (Offline)".to_owned(), false)],
            "{menu}"
        );
    }
}

fn shells_page(screen: &mut Screen) -> AnyWindowHandle {
    let page = open_host_page(screen);
    screen.click(page, "open-shells");
    page
}

fn open_shell(screen: &mut Screen, page: AnyWindowHandle) -> AnyWindowHandle {
    let known = screen.cx.windows();
    screen.click(page, "open-shell");
    screen.opened_since(&known).expect("Shell 視窗")
}

#[gpui_kit::test]
fn a_second_shell_is_numbered_and_the_host_page_counts_them(cx: &mut TestAppContext) {
    let mut screen = directly(System::CURRENT, cx);
    let page = open_host_page(&mut screen);
    assert!(!read(&mut screen, page).contains(" open"));
    screen.click(page, "open-shells");
    for title in ["Shell 1 — Studio Mac", "Shell 2 — Studio Mac"] {
        let shell = open_shell(&mut screen, page);
        assert_eq!(screen.title_of(shell).as_deref(), Some(title));
    }
    screen.click(page, "category-hosts");
    screen.click(page, ("show-host", 0_usize));
    let told = read(&mut screen, page);
    assert!(told.contains("2 open"), "{told}");
}

fn text_size_follows_what_is_in_front(system: System, cx: &mut TestAppContext) {
    let mut screen = in_chat(system, cx);
    let main = screen.main;
    let (chat, terminal) = match system {
        System::Mac => ("cmd-=", "cmd-="),
        System::Windows | System::Linux => ("ctrl-=", "ctrl-shift-="),
    };
    let first = sizes(&screen);
    screen.press_in(main, chat);
    let bigger = sizes(&screen);
    assert_eq!(bigger.0, first.0);
    assert!(bigger.1 > first.1);
    screen.click(main, "show-terminal");
    screen.press_in(main, terminal);
    assert_eq!(sizes(&screen), (first.0 + 1, bigger.1));
    if system != System::Mac {
        screen.press_in(main, "ctrl-=");
        assert_eq!(sizes(&screen), (first.0 + 1, bigger.1), "這個鍵給主機");
    }
}

#[gpui_kit::test]
fn text_size_keys_on_a_mac(cx: &mut TestAppContext) {
    text_size_follows_what_is_in_front(System::Mac, cx);
}

#[gpui_kit::test]
fn text_size_keys_on_windows(cx: &mut TestAppContext) {
    text_size_follows_what_is_in_front(System::Windows, cx);
}

#[gpui_kit::test]
fn text_size_keys_on_linux(cx: &mut TestAppContext) {
    text_size_follows_what_is_in_front(System::Linux, cx);
}

#[gpui_kit::test]
fn a_shell_follows_the_size_of_the_terminal(cx: &mut TestAppContext) {
    let mut screen = directly(System::Mac, cx);
    let page = shells_page(&mut screen);
    let shell = open_shell(&mut screen, page);
    let columns = |screen: &Screen| {
        screen.computer.wait(Duration::from_secs(1));
        screen
            .computer
            .host
            .shells()
            .sizes()
            .last()
            .expect("大小")
            .0
    };
    let before = columns(&screen);
    screen.press_in(shell, "cmd-=");
    assert_eq!(sizes(&screen).0, 14);
    assert!(columns(&screen) < before);
}

#[gpui_kit::test]
fn the_chosen_colours_are_told_to_a_screen_reader(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let page = settings(&mut screen, "category-appearance");
    assert!(screen.has(page, "terminal-preview"));
    let told = read(&mut screen, page);
    assert!(told.contains("Default"), "{told}");
    screen.click(page, "colors-dracula");
    let is_checked = |screen: &mut Screen, id: &'static str| screen.find(page, id).checked();
    assert_eq!(is_checked(&mut screen, "colors-dracula"), Some(true));
    assert_eq!(
        is_checked(&mut screen, "colors-solarized-light"),
        Some(false)
    );
}

#[gpui_kit::test]
fn a_usage_notice_opens_the_usage_page_without_the_main_window(cx: &mut TestAppContext) {
    let notices = Notices::default();
    let mut screen = Screen::open_with(Computer::new(), System::Mac, notices.clone(), cx);
    add_host(&mut screen, "Studio Mac");
    let page = settings(&mut screen, "category-notifications");
    assert_eq!(
        screen.find(page, "notify-about-usage").disabled(),
        Some(true)
    );
    screen.click(page, "notify");
    screen.click(page, "notify-about-usage");
    let plan = FakePlan::of(ME, NOON).used("five_hour", 85., LATER);
    screen.computer.host.usage().is("claude", plan);
    screen.click(page, "category-usage");
    screen.settle();
    let shown = notices.shown();
    assert_eq!(shown.len(), 1, "{shown:?}");
    screen.close(page);
    let main = screen.main;
    screen.close(main);
    let known = screen.cx.windows();
    notices.click(&shown[0].tag);
    screen.settle();
    let windows = screen.cx.windows().into_iter();
    let mut opened = windows.filter(|window| !known.contains(window));
    assert!(opened.any(|window| screen.shows(window, "Plan Usage")));
    assert_eq!(screen.saved().state().settings_page, SettingsPage::Usage);
}

#[gpui_kit::test]
fn numbers_read_on_another_day_tell_the_date(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let plan = FakePlan::of(ME, NOON).used("five_hour", 41., LATER);
    computer.host.usage().is("claude", plan);
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let page = settings(&mut screen, "category-usage");
    let told = read(&mut screen, page);
    assert!(told.contains("Updated 2025/12/5 "), "{told}");
}

#[gpui_kit::test]
fn used_or_left_and_the_email_are_changed_with_the_keyboard(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let plan = FakePlan::of(ME, NOON).used("five_hour", 41., LATER);
    computer.host.usage().is("claude", plan);
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let page = settings(&mut screen, "category-usage");
    let is_reached = |screen: &mut Screen| {
        screen.step(page, |window, _| {
            window.within("used-or-left").find(0_usize).focused() == Some(true)
        })
    };
    for _ in 0..40 {
        if is_reached(&mut screen) {
            break;
        }
        screen.press("tab");
    }
    assert!(is_reached(&mut screen));
    screen.press("right");
    strike(&mut screen, "space");
    assert!(screen.saved().state().shows_usage_left);
    for _ in 0..40 {
        if screen.find(page, "show-account-email").focused() == Some(true) {
            break;
        }
        screen.press("tab");
    }
    strike(&mut screen, "space");
    assert!(screen.saved().state().shows_account_email);
}

#[gpui_kit::test]
fn the_chosen_colours_show_in_an_open_shell_at_once(cx: &mut TestAppContext) {
    let mut screen = directly(System::Mac, cx);
    let page = shells_page(&mut screen);
    let shell = open_shell(&mut screen, page);
    screen.click(page, "category-appearance");
    let light = TerminalColors::SolarizedLight.background();
    let is_light = |screen: &mut Screen| {
        screen.step(shell, |window, _| {
            let shown = window
                .find("terminal")
                .bounds()
                .scale(window.scale_factor());
            let quads = window.painted_quads().into_iter();
            quads
                .filter(|quad| shown.contains(&quad.bounds.center()))
                .any(|quad| quad.background == Background::from(rgb(light)))
        })
    };
    assert!(!is_light(&mut screen));
    screen.click(page, "colors-solarized-light");
    assert!(is_light(&mut screen));
}

#[gpui_kit::test]
fn a_host_that_cannot_hide_the_status_bar_is_named(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.is_version("0.18.2");
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let page = settings(&mut screen, "category-appearance");
    let told = "The host service on Studio Mac is too old, so it’s shown as is.";
    assert!(screen.shows(page, told));
}

fn close_all(screen: &mut Screen) {
    for window in screen.cx.windows() {
        let close = |_, window: &mut gpui_kit::Window, _: &mut App| window.remove_window();
        screen.cx.update_window(window, close).ok();
    }
    screen.cx.run_until_parked();
}
