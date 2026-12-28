mod support;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop::{System, has_tray};
use purrdr_desktop_core::Action;
use purrdr_desktop_testing::{Computer, FakeChat, approval};
use support::{Notices, Screen, TrayArea, add_host, strike};

fn with_a_host(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    screen
}

fn open_settings(screen: &mut Screen) -> AnyWindowHandle {
    screen.press(match screen.system {
        System::Mac => "cmd-,",
        System::Windows | System::Linux => "ctrl-,",
    });
    screen.other_window().expect("設定視窗已開啟")
}

fn waiting(tab: &str, name: &str, minute: u8) -> FakeChat {
    let at = format!("2026-12-24T01:{minute:02}:00.000Z");
    FakeChat::new(tab, name)
        .status("blocked")
        .said("May I?", &at)
}

fn shows(screen: &mut Screen, chats: impl IntoIterator<Item = FakeChat>) {
    screen.computer.host.shows(chats);
    screen.settle();
}

#[gpui_kit::test]
fn the_menu_lists_the_chats_that_need_me_above_the_rest(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, cx);
    shows(
        &mut screen,
        [
            waiting("t1", "Rework refund flow", 2),
            FakeChat::new("t2", "Release notes").status("working"),
            waiting("t3", "Import customer list", 1),
        ],
    );
    assert!(screen.tray.has_dot());
    assert_eq!(
        screen.tray.menu(),
        [
            "[Needs You]",
            "Rework refund flow · Studio Mac",
            "Import customer list · Studio Mac",
            "-",
            "Open Purrdr",
            "Settings…",
            "-",
            "Quit Purrdr",
        ]
    );
    shows(&mut screen, [FakeChat::new("t2", "Release notes")]);
    assert!(!screen.tray.has_dot());
    assert_eq!(
        screen.tray.menu(),
        ["Open Purrdr", "Settings…", "-", "Quit Purrdr"]
    );
}

#[gpui_kit::test]
fn the_tray_works_while_notifications_are_off(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, cx);
    shows(&mut screen, [waiting("t1", "Rework refund flow", 1)]);
    assert!(screen.tray.has_dot());
    assert_eq!(screen.tray.menu()[1], "Rework refund flow · Studio Mac");
    assert_eq!(screen.notices.times_asked(), 0);
    assert!(screen.notices.shown().is_empty());
}

#[gpui_kit::test]
fn a_muted_chat_still_counts_in_the_icon_and_the_menu(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, cx);
    let settings = open_notifications(&mut screen);
    screen.click(settings, "notify");
    screen.step(settings, |window, _| window.remove_window());
    let working = |tab, name| FakeChat::new(tab, name).status("working");
    let main = screen.main;
    let chats = [
        working("t1", "Refund retries"),
        working("t2", "Release notes"),
    ];
    shows(&mut screen, chats);
    screen.right_click_label(main, "Refund retries, Working, Studio Mac · payments");
    screen.click_label(main, "Mute");
    let request = approval("a", "t1", "command", "ls");
    screen.computer.host.agent_requests().opens(request);
    screen.settle();
    assert!(screen.notices.shown().is_empty());
    assert!(screen.tray.has_dot());
    let told = screen.tray.look().expect("圖示").told;
    assert_eq!(told, "Purrdr · Needs You");
    assert_eq!(
        screen.tray.menu()[..3],
        ["[Needs You]", "Refund retries · Studio Mac", "-"]
    );
    pick(&mut screen, "Refund retries · Studio Mac");
    assert_eq!(opened(&mut screen), "Refund retries");
}

#[gpui_kit::test]
fn five_chats_are_listed_and_the_total_is_told(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, cx);
    let chat = |minute: u8| waiting(&format!("t{minute}"), &format!("Chat {minute}"), minute);
    shows(&mut screen, (1..=5).map(chat));
    assert_eq!(screen.tray.menu()[0], "[Needs You]");
    shows(&mut screen, (1..=7).map(chat));
    assert_eq!(
        screen.tray.menu()[..7],
        [
            "[7 Chats Need You]",
            "Chat 7 · Studio Mac",
            "Chat 6 · Studio Mac",
            "Chat 5 · Studio Mac",
            "Chat 4 · Studio Mac",
            "Chat 3 · Studio Mac",
            "-",
        ]
    );
}

#[gpui_kit::test]
fn a_long_name_is_cut_so_the_host_stays_in_sight(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, cx);
    shows(
        &mut screen,
        [
            waiting("t1", "Rewrite the payment failure message", 2),
            waiting("t2", "改寫付款失敗的提示訊息與重試按鈕", 1),
        ],
    );
    assert_eq!(
        screen.tray.menu()[1..3],
        [
            "Rewrite the payment failu… · Studio Mac",
            "改寫付款失敗的提示訊息與… · Studio Mac",
        ]
    );
}

fn in_chinese(system: System, cx: &mut TestAppContext) -> Vec<String> {
    let mut screen = with_a_host(system, cx);
    shows(&mut screen, [waiting("t1", "整理退款流程", 1)]);
    let settings = open_settings(&mut screen);
    screen.click(settings, "language");
    screen.click_label(settings, "繁體中文");
    screen.tray.menu()
}

#[gpui_kit::test]
fn a_mac_uses_its_own_words(cx: &mut TestAppContext) {
    assert_eq!(
        in_chinese(System::Mac, cx),
        [
            "[需要你]",
            "整理退款流程 · Studio Mac",
            "-",
            "打開 Purrdr",
            "設定⋯",
            "-",
            "結束 Purrdr",
        ]
    );
}

const OTHER_WORDS: [&str; 7] = [
    "[需要你]",
    "整理退款流程 · Studio Mac",
    "-",
    "開啟 Purrdr",
    "設定",
    "-",
    "結束 Purrdr",
];

#[gpui_kit::test]
fn windows_uses_its_own_words(cx: &mut TestAppContext) {
    assert_eq!(in_chinese(System::Windows, cx), OTHER_WORDS);
}

#[gpui_kit::test]
fn linux_uses_its_own_words(cx: &mut TestAppContext) {
    assert_eq!(in_chinese(System::Linux, cx), OTHER_WORDS);
}

#[gpui_kit::test]
fn the_waiting_chats_are_told_in_words_beside_the_icon(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, cx);
    let told = |screen: &Screen| screen.tray.look().expect("圖示").told;
    assert_eq!(told(&screen), "Purrdr");
    shows(&mut screen, [waiting("t1", "Refund retries", 1)]);
    assert_eq!(told(&screen), "Purrdr · Needs You");
}

fn opened(screen: &mut Screen) -> String {
    let main = screen.main;
    let title = screen.find(main, "chat-title");
    title.label().expect("聊天名稱").to_owned()
}

fn pick(screen: &mut Screen, name: &str) {
    let choice = screen.tray.choice(name);
    screen.tray.pick(choice);
    screen.settle();
}

fn close_main(screen: &mut Screen) {
    let main = screen.main;
    screen.step(main, |window, _| window.remove_window());
    assert!(screen.cx.windows().is_empty());
}

fn find_main_again(screen: &mut Screen) {
    let [main] = screen.cx.windows()[..] else {
        panic!("只有主視窗");
    };
    screen.main = main;
    screen.resize(1080.);
}

fn in_front(screen: &mut Screen) -> Option<AnyWindowHandle> {
    screen.cx.update(|cx| cx.active_window())
}

#[gpui_kit::test]
fn a_chat_in_the_menu_opens_in_the_main_window(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, cx);
    shows(
        &mut screen,
        [
            waiting("t1", "Refund retries", 1),
            waiting("t2", "Release notes", 2),
        ],
    );
    open_settings(&mut screen);
    pick(&mut screen, "Refund retries · Studio Mac");
    assert_eq!(opened(&mut screen), "Refund retries");
    assert_eq!(in_front(&mut screen), Some(screen.main));
}

#[gpui_kit::test]
fn a_chat_in_the_menu_opens_the_main_window_first(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, cx);
    shows(&mut screen, [waiting("t1", "Refund retries", 1)]);
    close_main(&mut screen);
    pick(&mut screen, "Refund retries · Studio Mac");
    find_main_again(&mut screen);
    assert_eq!(opened(&mut screen), "Refund retries");
}

#[gpui_kit::test]
fn a_chat_closed_while_the_menu_was_open_changes_nothing(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, cx);
    shows(
        &mut screen,
        [
            waiting("t1", "Refund retries", 1),
            waiting("t2", "Release notes", 2),
        ],
    );
    pick(&mut screen, "Refund retries · Studio Mac");
    let gone = screen.tray.choice("Release notes · Studio Mac");
    shows(&mut screen, [waiting("t1", "Refund retries", 1)]);
    screen.tray.pick(gone);
    screen.settle();
    assert_eq!(opened(&mut screen), "Refund retries");
}

#[gpui_kit::test]
fn the_menu_opens_the_main_window_and_the_settings(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Mac, cx);
    close_main(&mut screen);
    pick(&mut screen, "Open Purrdr");
    find_main_again(&mut screen);
    pick(&mut screen, "Settings…");
    let settings = screen.other_window().expect("設定視窗已開啟");
    screen.find(settings, "language");
    pick(&mut screen, "Settings…");
    assert_eq!(in_front(&mut screen), Some(settings));
    assert_eq!(screen.cx.windows().len(), 2);
    pick(&mut screen, "Open Purrdr");
    assert_eq!(in_front(&mut screen), Some(screen.main));
}

#[gpui_kit::test]
fn the_icon_goes_away_when_purrdr_quits(cx: &mut TestAppContext) {
    let screen = Screen::open_as(System::Windows, cx);
    assert!(screen.tray.look().is_some());
    screen.cx.update(|cx| cx.shutdown());
    assert_eq!(screen.tray.look(), None);
}

fn open_notifications(screen: &mut Screen) -> AnyWindowHandle {
    let settings = open_settings(screen);
    screen.click(settings, "category-notifications");
    settings
}

#[gpui_kit::test]
fn the_menu_bar_icon_can_be_hidden_and_stays_hidden(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let settings = open_notifications(&mut screen);
    assert!(screen.tray.look().is_some());
    screen.click(settings, "show-in-menu-bar");
    assert_eq!(screen.tray.look(), None);
    assert!(screen.saved().state().menu_bar_icon_hidden);
    screen.click(settings, "show-in-menu-bar");
    assert!(screen.tray.look().is_some());
    assert!(!screen.saved().state().menu_bar_icon_hidden);
}

#[gpui_kit::test]
fn the_menu_bar_icon_can_be_hidden_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Mac, cx);
    let settings = open_notifications(&mut screen);
    for _ in 0..20 {
        screen.press("tab");
        if screen.find(settings, "show-in-menu-bar").focused() == Some(true) {
            break;
        }
    }
    strike(&mut screen, "space");
    assert_eq!(screen.tray.look(), None);
}

fn can_hide_its_icon(system: System, cx: &mut TestAppContext) -> bool {
    let computer = Computer::new();
    computer.open("en-US").apply(Action::ShowInMenuBar(false));
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    let settings = open_notifications(&mut screen);
    let has_switch = screen.step(settings, |window, _| {
        window.try_find("show-in-menu-bar").is_some()
    });
    assert_eq!(screen.tray.look().is_none(), has_switch);
    has_switch
}

#[gpui_kit::test]
fn only_a_mac_can_hide_its_icon(cx: &mut TestAppContext) {
    assert!(can_hide_its_icon(System::Mac, cx));
}

#[gpui_kit::test]
fn windows_always_shows_its_icon(cx: &mut TestAppContext) {
    assert!(!can_hide_its_icon(System::Windows, cx));
}

#[gpui_kit::test]
fn linux_always_shows_its_icon(cx: &mut TestAppContext) {
    assert!(!can_hide_its_icon(System::Linux, cx));
}

#[gpui_kit::test]
fn everything_else_works_without_a_tray(cx: &mut TestAppContext) {
    let (tray, notices) = (TrayArea::missing(), Notices::default());
    let mut screen = Screen::open_beside(tray, Computer::new(), System::Linux, notices, cx);
    assert!(!screen.cx.update(|cx| has_tray(cx)));
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    shows(&mut screen, [waiting("t1", "Refund retries", 1)]);
    let main = screen.main;
    screen.click_label(
        main,
        "Refund retries, Needs You, May I?, Studio Mac · payments",
    );
    assert_eq!(opened(&mut screen), "Refund retries");
}

#[gpui_kit::test]
fn the_tray_can_be_asked_for(cx: &mut TestAppContext) {
    let screen = Screen::open_as(System::Linux, cx);
    assert!(screen.cx.update(|cx| has_tray(cx)));
}

#[gpui_kit::test]
fn the_icon_is_drawn_again_only_when_it_changes_or_the_system_asks(cx: &mut TestAppContext) {
    let mut screen = with_a_host(System::Windows, cx);
    shows(&mut screen, [waiting("t1", "Refund retries", 1)]);
    let before = screen.tray.times_shown();
    let main = screen.main;
    screen.click(main, "toggle-sidebar");
    assert_eq!(screen.tray.times_shown(), before);
    screen.tray.ask_again();
    screen.settle();
    assert_eq!(screen.tray.times_shown(), before + 1);
    assert!(screen.tray.has_dot());
}
