use crate::support;

use gpui_kit::{AnyWindowHandle, TestAppContext};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{CLOUDFLARE_TOKEN, Computer};
use support::{Screen, add_host, open_hosts_page, open_tall_hosts, strike, type_text};

const AGAIN: (&str, usize) = ("read-relay-usage-again", 0);

fn today() -> String {
    Timestamp::now()
        .to_zoned_datetime(TimeZone::UTC)
        .date()
        .to_string()
}

fn resets_at() -> String {
    let tomorrow = (Timestamp::now().as_second() / 86_400 + 1) * 86_400;
    let at = Timestamp::from_second(tomorrow).expect("時間");
    let at = at.to_zoned_datetime(TimeZone::system());
    at.strftime("%H:%M").to_string()
}

fn used(messages: u64) -> Computer {
    let computer = Computer::new();
    computer.host.relay().used(&today(), messages, 0);
    computer
}

fn open_usage(computer: Computer, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_tall_hosts(&mut screen);
    screen.come_back(settings);
    screen.click(settings, "category-usage");
    (screen, settings)
}

fn label(screen: &mut Screen, window: AnyWindowHandle, id: &'static str) -> String {
    let found = screen.find(window, (id, 0_usize));
    found.label().expect("名稱").to_owned()
}

fn host(screen: &mut Screen, window: AnyWindowHandle) -> String {
    let found = screen.find(window, "relay-usage-0-0".to_owned());
    found.label().expect("名稱").to_owned()
}

#[gpui_kit::test]
fn todays_quota_and_each_host_are_shown(cx: &mut TestAppContext) {
    let (mut screen, settings) = open_usage(used(412_600), cx);
    assert_eq!(
        label(&mut screen, settings, "relay-quota"),
        format!(
            "Free Quota Today, 21%, About 412,600 of 2,000,000 messages · Resets at {}",
            resets_at()
        )
    );
    assert!(label(&mut screen, settings, "relay-quota-of").contains(", Updated "));
    assert_eq!(host(&mut screen, settings), "Studio Mac, 412,600");
    assert!(screen.shows(settings, "Counts only the hosts on this computer."));
}

#[gpui_kit::test]
fn a_quota_that_is_nearly_used_is_told_in_words(cx: &mut TestAppContext) {
    let (mut screen, settings) = open_usage(used(1_680_000), cx);
    assert!(screen.shows(
        settings,
        "Your relay has used 84% of Cloudflare’s free daily limit."
    ));
}

#[gpui_kit::test]
fn a_quota_that_is_used_up_says_when_it_resets(cx: &mut TestAppContext) {
    let (mut screen, settings) = open_usage(used(2_000_000), cx);
    let told = format!(
        "Today’s free quota is used up. Connections may fail until it resets at {}.",
        resets_at()
    );
    assert!(screen.shows(settings, &told));
}

#[gpui_kit::test]
fn the_usage_is_read_again_with_the_keyboard(cx: &mut TestAppContext) {
    let (mut screen, settings) = open_usage(used(1_000), cx);
    screen.computer.host.relay().used(&today(), 2_000, 0);
    assert_eq!(
        screen.find(settings, AGAIN).label(),
        Some("Reload relay usage")
    );
    while screen.find(settings, AGAIN).focused() != Some(true) {
        screen.press("tab");
    }
    strike(&mut screen, "space");
    assert_eq!(host(&mut screen, settings), "Studio Mac, 2,000");
}

#[gpui_kit::test]
fn a_failure_keeps_the_last_numbers_and_can_be_tried_again(cx: &mut TestAppContext) {
    let (mut screen, settings) = open_usage(used(1_000), cx);
    screen.computer.host.relay().fails(true);
    screen.click(settings, AGAIN);
    assert!(screen.shows(
        settings,
        "Couldn’t Refresh Just Now. Showing the Last Result"
    ));
    assert_eq!(
        host(&mut screen, settings),
        "Studio Mac, 1,000 · Couldn’t load"
    );
    screen.computer.host.relay().fails(false);
    screen.click(settings, ("try-relay-usage-again", 0_usize));
    assert_eq!(host(&mut screen, settings), "Studio Mac, 1,000");
}

#[gpui_kit::test]
fn a_usage_that_cannot_be_read_is_explained(cx: &mut TestAppContext) {
    let computer = used(1_000);
    computer.host.relay().fails(true);
    let (mut screen, settings) = open_usage(computer, cx);
    assert!(screen.shows(settings, "Couldn’t Load Relay Usage by Host"));
    assert!(!screen.has(settings, ("relay-quota", 0_usize)));
    screen.computer.host.relay().fails(false);
    screen.click(settings, ("try-relay-usage-again", 0_usize));
    assert_eq!(host(&mut screen, settings), "Studio Mac, 1,000");
}

#[gpui_kit::test]
fn without_a_relay_i_am_led_to_set_one_up(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_hosts_page(&mut screen);
    screen.come_back(settings);
    screen.click(settings, "category-usage");
    assert!(screen.shows(
        settings,
        "No Relay Usage shows here after you set up a relay service."
    ));
    screen.click(settings, "set-up-relay-for-usage");
    assert!(screen.has(settings, "create-token"));
}

#[gpui_kit::test]
fn the_relay_usage_is_written_in_chinese_too(cx: &mut TestAppContext) {
    let computer = used(412_600);
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    computer.open("en-US").apply(chinese);
    let (mut screen, settings) = open_usage(computer, cx);
    assert_eq!(
        label(&mut screen, settings, "relay-quota"),
        format!(
            "今天的免費額度, 21%, 約 412,600 / 2,000,000 則 · {} 重設",
            resets_at()
        )
    );
    assert_eq!(host(&mut screen, settings), "Studio Mac, 412,600 則");
}

#[gpui_kit::test]
fn a_relay_no_host_uses_has_no_numbers(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = open_hosts_page(&mut screen);
    screen.come_back(settings);
    screen.click(settings, "set-up-relay");
    type_text(&mut screen, CLOUDFLARE_TOKEN);
    screen.press("enter");
    screen.click(settings, "finish-relay-setup");
    screen.click(settings, "category-usage");
    assert!(!screen.has(settings, ("relay-quota", 0_usize)));
    assert!(screen.shows(
        settings,
        "No Host on This Computer Uses This Relay Usage shows here after a host has a relay connection."
    ));
}
