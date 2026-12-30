mod support;

use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::Computer;
use support::{Screen, add_host, open_tall_hosts, strike};

const MEGA: usize = 1_000_000;

fn open_with(computer: Computer, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    screen.computer.host.moves(214 * MEGA, 18 * MEGA);
    let settings = open_tall_hosts(&mut screen);
    screen.come_back(settings);
    screen.click(settings, "category-usage");
    (screen, settings)
}

fn open(cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    open_with(Computer::new(), cx)
}

fn chosen(screen: &mut Screen, window: AnyWindowHandle) -> String {
    let found = screen.find(window, "chosen-day");
    found.label().expect("那一天").to_owned()
}

#[gpui_kit::test]
fn traffic_is_shown_by_host_and_by_day(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(cx);
    let host = screen.find(settings, ("traffic-of", 0_usize));
    assert_eq!(
        host.label(),
        Some("Studio Mac, received 214 MB, sent 18 MB")
    );
    assert!(chosen(&mut screen, settings).ends_with("received 214 MB, sent 18 MB"));
    assert!(screen.has(settings, ("traffic-day", 6_usize)));
    assert!(!screen.has(settings, ("traffic-day", 7_usize)));
}

#[gpui_kit::test]
fn a_day_is_chosen_with_the_keyboard(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(cx);
    while screen.find(settings, ("traffic-day", 5_usize)).focused() != Some(true) {
        screen.press("tab");
    }
    strike(&mut screen, "space");
    assert!(chosen(&mut screen, settings).ends_with("received 0 B, sent 0 B"));
}

#[gpui_kit::test]
fn thirty_days_and_one_host_can_be_shown(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(cx);
    screen.step(settings, |window, cx| {
        window.within("traffic-periods").click(1_usize, cx);
    });
    assert!(screen.has(settings, ("traffic-day", 29_usize)));
    screen.click(settings, "traffic-host");
    screen.pick(settings, "Studio Mac");
    let shown = screen.find(settings, "traffic-host");
    assert_eq!(shown.label(), Some("Hosts shown: Studio Mac"));
}

#[gpui_kit::test]
fn resetting_is_asked_first(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(cx);
    screen.click(settings, "reset-traffic");
    assert!(screen.is_asked(settings, "Reset Statistics?"));
    screen.answer(settings, false);
    assert!(screen.has(settings, "chosen-day"));
    screen.click(settings, "reset-traffic");
    screen.answer(settings, true);
    assert!(!screen.has(settings, "chosen-day"));
    assert!(screen.shows(
        settings,
        "Daily traffic shows up here after you connect to a host."
    ));
}

#[gpui_kit::test]
fn how_traffic_is_counted_is_told_in_chinese_too(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    computer.open("en-US").apply(chinese);
    let (mut screen, settings) = open_with(computer, cx);
    assert!(chosen(&mut screen, settings).ends_with("收到 214 MB，送出 18 MB"));
    assert!(screen.shows(
        settings,
        "計算的是訊息本身的大小，不含網路傳輸額外的資料；經過中繼時是加密後的大小。配對與連線測試不計算。每日的數字保留 30 天。"
    ));
}
