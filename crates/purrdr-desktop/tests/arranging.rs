mod support;

use gpui_kit::{OwnedMenu, OwnedMenuItem, TestAppContext};
use purrdr_desktop::{MenuLine, System};
use purrdr_desktop_core::{Action, ChatSort, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakeChat, Herdr};
use support::{Notices, Screen, add_host, strike};

const BUTTON: &str = "sort-and-filter";
const SHOW_ALL: &str = "show-all-hosts";
const REFUNDS: &str = "Refund retries, Needs You, Studio Mac";
const NOTES: &str = "Release notes, Idle, Studio Mac";
const BACKUP: &str = "Backup, Working, Office PC";
const AUDIT: &str = "Audit, Idle, Office PC";
const ONLY_OFFICE: &str = "Showing chats on Office PC";

fn two_hosts(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    screen.computer.host.shows([
        FakeChat::new("t1", "Refund retries").status("blocked"),
        FakeChat::new("t2", "Release notes"),
    ]);
    screen.computer.host = screen.computer.another_host();
    add_host(&mut screen, "Office PC");
    screen.computer.host.shows([
        FakeChat::new("t1", "Backup").status("working"),
        FakeChat::new("t2", "Audit"),
    ]);
    screen.settle();
    let main = screen.main;
    screen.come_back(main);
    screen
}

fn listed(screen: &mut Screen) -> Vec<&'static str> {
    let main = screen.main;
    let mut shown: Vec<_> = [REFUNDS, NOTES, BACKUP, AUDIT]
        .into_iter()
        .filter(|chat| screen.shows(main, chat))
        .map(|chat| (chat, screen.look_up(chat).bounds().top()))
        .collect();
    shown.sort_by(|one, other| f32::from(one.1).total_cmp(&f32::from(other.1)));
    shown.into_iter().map(|(chat, _)| chat).collect()
}

fn pick(screen: &mut Screen, wanted: &str) {
    let main = screen.main;
    screen.click(main, BUTTON);
    screen.pick(main, wanted);
}

fn line(name: &str, is_checked: bool) -> MenuLine {
    MenuLine::Choice {
        name: name.to_owned(),
        detail: None,
        is_checked,
        is_disabled: false,
    }
}

fn heading(name: &str) -> MenuLine {
    MenuLine::Heading(name.to_owned())
}

fn the_button_sorts_and_filters(system: System, cx: &mut TestAppContext) {
    let mut screen = two_hosts(system, cx);
    let main = screen.main;
    assert_eq!(listed(&mut screen), [REFUNDS, BACKUP, NOTES, AUDIT]);
    pick(&mut screen, "Name");
    assert_eq!(listed(&mut screen), [AUDIT, BACKUP, REFUNDS, NOTES]);
    assert!(!screen.shows(main, ONLY_OFFICE));
    pick(&mut screen, "Office PC");
    assert_eq!(listed(&mut screen), [AUDIT, BACKUP, REFUNDS]);
    assert_eq!(screen.times_read(main, ONLY_OFFICE), 1);
    assert_eq!(screen.times_read(main, "Sort and Filter"), 1);
    screen.click(main, SHOW_ALL);
    assert_eq!(listed(&mut screen), [AUDIT, BACKUP, REFUNDS, NOTES]);
    assert!(!screen.shows(main, ONLY_OFFICE));
    assert_eq!(screen.saved().state().chat_sort, ChatSort::Name);
}

#[gpui_kit::test]
fn the_button_sorts_and_filters_on_a_mac(cx: &mut TestAppContext) {
    the_button_sorts_and_filters(System::Mac, cx);
}

#[gpui_kit::test]
fn the_button_sorts_and_filters_on_windows(cx: &mut TestAppContext) {
    the_button_sorts_and_filters(System::Windows, cx);
}

#[gpui_kit::test]
fn the_button_sorts_and_filters_on_linux(cx: &mut TestAppContext) {
    the_button_sorts_and_filters(System::Linux, cx);
}

#[gpui_kit::test]
fn the_menu_marks_what_is_chosen(cx: &mut TestAppContext) {
    let mut screen = two_hosts(System::Mac, cx);
    let main = screen.main;
    pick(&mut screen, "Office PC");
    pick(&mut screen, "Recent Activity");
    screen.click(main, BUTTON);
    assert_eq!(
        screen.panels.menu(),
        Some(vec![
            heading("Show"),
            line("All Hosts", false),
            line("Studio Mac", false),
            line("Office PC", true),
            MenuLine::Separator,
            heading("Sort"),
            line("Needs You First", false),
            line("Recent Activity", true),
            line("Host", false),
            line("Name", false),
        ])
    );
}

#[gpui_kit::test]
fn the_button_stands_out_while_filtering(cx: &mut TestAppContext) {
    let mut screen = two_hosts(System::Mac, cx);
    let main = screen.main;
    assert!(screen.is_see_through(main, BUTTON));
    pick(&mut screen, "Office PC");
    assert!(!screen.is_see_through(main, BUTTON));
}

#[gpui_kit::test]
fn the_list_can_be_arranged_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = two_hosts(System::Linux, cx);
    let main = screen.main;
    let reach = |screen: &mut Screen, id: &'static str| {
        for _ in 0..20 {
            screen.press("tab");
            if screen.find(main, id).focused() == Some(true) {
                return;
            }
        }
        panic!("到不了 {id}");
    };
    reach(&mut screen, BUTTON);
    strike(&mut screen, "enter");
    screen.press("down down down enter");
    assert!(screen.shows(main, ONLY_OFFICE));
    reach(&mut screen, SHOW_ALL);
    strike(&mut screen, "enter");
    assert!(!screen.shows(main, ONLY_OFFICE));
}

#[gpui_kit::test]
fn another_hosts_trouble_is_left_out_while_filtering(cx: &mut TestAppContext) {
    let mut screen = two_hosts(System::CURRENT, cx);
    let main = screen.main;
    let retry = "Try Office PC again";
    screen.computer.host.herdr(Herdr::NotInstalled);
    screen.settle();
    assert!(screen.shows(main, retry));
    pick(&mut screen, "Studio Mac");
    assert!(!screen.shows(main, retry));
}

#[gpui_kit::test]
fn a_shown_host_without_chats_says_so(cx: &mut TestAppContext) {
    const NONE_YET: &str =
        "No chats yet. Start an agent in herdr on the host, and it will appear here.";
    let mut screen = two_hosts(System::CURRENT, cx);
    let main = screen.main;
    screen.computer.host.shows([]);
    screen.settle();
    pick(&mut screen, "Office PC");
    assert_eq!(listed(&mut screen), [REFUNDS]);
    assert!(!screen.shows(main, NONE_YET));
    screen.right_click_label(main, REFUNDS);
    screen.pick(main, "Pin");
    assert!(screen.shows(main, NONE_YET));
    screen.click(main, SHOW_ALL);
    assert!(!screen.shows(main, NONE_YET));
}

#[gpui_kit::test]
fn arranging_is_in_chinese_too(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let screen = two_hosts(System::Linux, cx);
    let Screen { cx, computer, .. } = screen;
    let computer: Computer = computer;
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    let mut screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    screen.resize(1080.);
    let main = screen.main;
    assert_eq!(screen.find(main, BUTTON).label(), Some("排序與篩選"));
    pick(&mut screen, "Office PC");
    assert!(screen.shows(main, "只顯示 Office PC 的聊天"));
    screen.click(main, BUTTON);
    assert_eq!(
        screen.panels.menu(),
        Some(vec![
            heading("顯示"),
            line("所有主機", false),
            line("Studio Mac", false),
            line("Office PC", true),
            MenuLine::Separator,
            heading("排序"),
            line("需要你優先", true),
            line("最近活動", false),
            line("主機", false),
            line("名稱", false),
        ])
    );
}

fn view_menu(screen: &mut Screen) -> Vec<OwnedMenuItem> {
    screen.cx.run_until_parked();
    let menus = screen.cx.update(|cx| cx.get_menus()).expect("選單列");
    let mut menus = menus.into_iter();
    menus.find(|menu| menu.name == "View").expect("選單").items
}

fn submenu(screen: &mut Screen, wanted: &str) -> OwnedMenu {
    let mut items = view_menu(screen).into_iter();
    let found = items.find_map(|item| match item {
        OwnedMenuItem::Submenu(menu) if menu.name == wanted => Some(menu),
        _ => None,
    });
    found.expect("子選單")
}

fn marked(screen: &mut Screen, wanted: &str) -> Vec<String> {
    let items = submenu(screen, wanted).items.into_iter();
    let names = items.map(|item| match item {
        OwnedMenuItem::Action { name, checked, .. } if checked => format!("✓ {name}"),
        OwnedMenuItem::Action { name, .. } => name,
        _ => "-".to_owned(),
    });
    names.collect()
}

fn choose_from(screen: &mut Screen, menu: &str, wanted: &str) {
    let mut items = submenu(screen, menu).items.into_iter();
    let action = items.find_map(|item| match item {
        OwnedMenuItem::Action { name, action, .. } if name == wanted => Some(action),
        _ => None,
    });
    let action = action.expect("選單項目");
    assert!(screen.cx.update(|cx| cx.is_action_available(&*action)));
    screen.cx.update(|cx| cx.dispatch_action(&*action));
    screen.settle();
}

#[gpui_kit::test]
fn the_view_menu_agrees_with_the_button(cx: &mut TestAppContext) {
    let mut screen = two_hosts(System::Mac, cx);
    let main = screen.main;
    choose_from(&mut screen, "Show Host", "Office PC");
    choose_from(&mut screen, "Sort By", "Name");
    assert_eq!(listed(&mut screen), [AUDIT, BACKUP, REFUNDS]);
    assert!(screen.shows(main, ONLY_OFFICE));
    pick(&mut screen, "Studio Mac");
    pick(&mut screen, "Host");
    assert_eq!(
        marked(&mut screen, "Show Host"),
        ["All Hosts", "✓ Studio Mac", "Office PC"]
    );
    assert_eq!(
        marked(&mut screen, "Sort By"),
        ["Needs You First", "Recent Activity", "✓ Host", "Name"]
    );
}

#[gpui_kit::test]
fn the_view_menu_follows_the_hosts(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    assert!(submenu(&mut screen, "Show Host").disabled);
    assert!(submenu(&mut screen, "Sort By").disabled);
    add_host(&mut screen, "Studio Mac");
    assert!(!submenu(&mut screen, "Sort By").disabled);
    assert_eq!(
        marked(&mut screen, "Show Host"),
        ["✓ All Hosts", "Studio Mac"]
    );
}

fn the_window_menu_arranges_with_the_keyboard(system: System, cx: &mut TestAppContext) {
    let mut screen = two_hosts(system, cx);
    let main = screen.main;
    for (keys, chosen) in [
        ("down down down down right", "Name"),
        ("down down down down down right", "Office PC"),
    ] {
        screen.click(main, "menu");
        screen.press(keys);
        assert!(screen.shows(main, chosen), "{chosen}");
        screen.click_label(main, chosen);
    }
    assert_eq!(listed(&mut screen), [AUDIT, BACKUP, REFUNDS]);
    assert!(screen.shows(main, ONLY_OFFICE));
}

#[gpui_kit::test]
fn the_window_menu_arranges_on_windows(cx: &mut TestAppContext) {
    the_window_menu_arranges_with_the_keyboard(System::Windows, cx);
}

#[gpui_kit::test]
fn the_window_menu_arranges_on_linux(cx: &mut TestAppContext) {
    the_window_menu_arranges_with_the_keyboard(System::Linux, cx);
}
