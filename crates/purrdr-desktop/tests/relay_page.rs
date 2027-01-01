use crate::support;

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, ClipboardItem, TestAppContext};
use purrdr_desktop::System;
use purrdr_desktop_core::{
    Action, CLOUDFLARE_TOKEN_PAGE, Language, LanguageChoice, relay_service_version,
};
use purrdr_desktop_testing::{CLOUDFLARE_TOKEN, Certificate, Computer, FakeCloudflare, PERSONAL};
use support::{Notices, Screen, mentions, names_host, open_tall_hosts, pair, strike, type_text};

const WAIT: Duration = Duration::from_secs(5);
const TWO_MINUTES: Duration = Duration::from_secs(121);
const HIDDEN: &str = "Setup code, hidden";
const LEAVE: &str = "Leave This Screen?";

fn open_on(
    computer: Computer,
    system: System,
    cx: &mut TestAppContext,
) -> (Screen<'_>, AnyWindowHandle) {
    let home = "https://studio.example";
    computer.host.answers_at(home, Certificate::Trusted);
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    pair(&mut screen);
    screen.computer.host.approve();
    time_passes(&mut screen, Duration::from_secs(3));
    names_host(&mut screen, "Studio Mac");
    let settings = open_tall_hosts(&mut screen);
    screen.come_back(settings);
    (screen, settings)
}

fn open(cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    open_on(Computer::new(), System::CURRENT, cx)
}

fn asks_for_token(cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let (mut screen, settings) = open(cx);
    screen.click(settings, "set-up-relay");
    (screen, settings)
}

fn cloudflare(screen: &Screen) -> FakeCloudflare {
    screen.computer.cloudflare.clone()
}

fn enter(screen: &mut Screen, token: &str) {
    type_text(screen, token);
    screen.press("enter");
}

fn ready(cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let (mut screen, settings) = asks_for_token(cx);
    enter(&mut screen, CLOUDFLARE_TOKEN);
    (screen, settings)
}

fn has_code(cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let (mut screen, settings) = ready(cx);
    screen.computer.host.relay().is("not_configured");
    screen.click(settings, ("let-host-use", 0_usize));
    (screen, settings)
}

fn host_joins(screen: &mut Screen) {
    let relay = screen.saved().state().relays[0].address.clone();
    screen.computer.host.relay().moves_to(&relay);
    screen.computer.host.relay().is("connected");
    time_passes(screen, WAIT);
    time_passes(screen, WAIT);
}

fn on_service_page(cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let (mut screen, settings) = ready(cx);
    screen.click(settings, "finish-relay-setup");
    screen.click(settings, ("show-relay", 0_usize));
    (screen, settings)
}

fn clipboard(screen: &mut Screen) -> String {
    let item = screen.cx.update(|cx| cx.read_from_clipboard());
    item.and_then(|item| item.text()).unwrap_or_default()
}

fn time_passes(screen: &mut Screen, time: Duration) {
    screen.cx.executor().advance_clock(time);
    screen.computer.wait(time);
    screen.settle();
}

fn code(screen: &mut Screen, window: AnyWindowHandle) -> String {
    let found = screen.find(window, "setup-code");
    found.label().expect("名稱").to_owned()
}

#[gpui_kit::test]
fn a_relay_is_set_up_with_the_keyboard(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(cx);
    let entry = "Not Set Up, Uses your own Cloudflare account to reach hosts from any network.";
    assert_eq!(screen.find(settings, "set-up-relay").label(), Some(entry));
    screen.click(settings, "set-up-relay");
    let title = screen.find(settings, "host-name");
    assert_eq!(title.label(), Some("Set Up Relay"));
    let submit = screen.find(settings, "submit-token");
    assert_eq!(submit.disabled(), Some(true));
    enter(&mut screen, CLOUDFLARE_TOKEN);
    assert!(screen.shows(settings, "Your Relay Is Ready"));
    screen.click(settings, "finish-relay-setup");
    let relay = screen.find(settings, ("show-relay", 0_usize));
    let told = format!("Version {} · Not used by any host", relay_service_version());
    let label = relay.label().expect("名稱");
    assert!(label.ends_with(&told), "{label}");
    assert!(!label.contains("https://"));
}

#[gpui_kit::test]
fn the_token_is_hidden_and_the_page_to_make_one_opens(cx: &mut TestAppContext) {
    let (mut screen, settings) = asks_for_token(cx);
    screen.click(settings, "create-token");
    assert_eq!(screen.browser.opened(), [CLOUDFLARE_TOKEN_PAGE]);
    screen.click(settings, "cloudflare-token");
    type_text(&mut screen, CLOUDFLARE_TOKEN);
    let read = screen.read_by_screen_reader(settings).join("\n");
    assert!(read.contains("Cloudflare Token"));
    assert!(!read.contains(CLOUDFLARE_TOKEN));
    screen.click(settings, "submit-token");
    assert!(screen.shows(settings, "Your Relay Is Ready"));
}

#[gpui_kit::test]
fn a_token_that_does_not_work_is_explained_and_asked_for_again(cx: &mut TestAppContext) {
    let (mut screen, settings) = asks_for_token(cx);
    cloudflare(&screen).revokes(CLOUDFLARE_TOKEN);
    enter(&mut screen, CLOUDFLARE_TOKEN);
    let told = "Cloudflare Didn’t Accept This Token Create a new one, then paste it here.";
    assert!(screen.shows(settings, told));
    let submit = screen.find(settings, "submit-token");
    assert_eq!(submit.disabled(), Some(true));
    screen.click(settings, "create-another-token");
    assert_eq!(screen.browser.opened(), [CLOUDFLARE_TOKEN_PAGE]);
    cloudflare(&screen).gives("cf-another", None);
    screen.click(settings, "cloudflare-token");
    enter(&mut screen, "cf-another");
    assert!(screen.shows(settings, "Your Relay Is Ready"));
}

#[gpui_kit::test]
fn cloudflare_out_of_reach_can_be_tried_again(cx: &mut TestAppContext) {
    let (mut screen, settings) = asks_for_token(cx);
    cloudflare(&screen).is_offline(true);
    enter(&mut screen, CLOUDFLARE_TOKEN);
    let told = "Couldn’t Reach Cloudflare Check your internet connection, then try again.";
    assert!(screen.shows(settings, told));
    cloudflare(&screen).is_offline(false);
    screen.click(settings, "try-relay-setup-again");
    assert!(screen.shows(settings, "Your Relay Is Ready"));
}

#[gpui_kit::test]
fn i_choose_between_accounts(cx: &mut TestAppContext) {
    let (mut screen, settings) = asks_for_token(cx);
    cloudflare(&screen).has_account("acc1studio", "Small Tools Studio");
    enter(&mut screen, CLOUDFLARE_TOKEN);
    assert!(screen.shows(settings, "Choose a Cloudflare Account"));
    screen.click(settings, ("relay-account", 1_usize));
    screen.click(settings, "use-relay-account");
    assert!(screen.shows(settings, "Your Relay Is Ready"));
    let deployed = cloudflare(&screen).relay_version_in("acc1studio");
    assert_eq!(deployed.as_deref(), Some(relay_service_version()));
    assert_eq!(cloudflare(&screen).relay_version_in(PERSONAL), None);
}

#[gpui_kit::test]
fn a_relay_set_up_elsewhere_is_found(cx: &mut TestAppContext) {
    let (mut screen, settings) = asks_for_token(cx);
    let version = relay_service_version();
    cloudflare(&screen).has_relay(PERSONAL, "demo", version);
    enter(&mut screen, CLOUDFLARE_TOKEN);
    let told = format!(
        "Found Your Existing Relay and Added It Here \
         Version {version}, already up to date. Nothing new was created."
    );
    assert!(screen.shows(settings, &told));
}

#[gpui_kit::test]
fn each_step_is_told_while_it_works(cx: &mut TestAppContext) {
    let (mut screen, settings) = asks_for_token(cx);
    cloudflare(&screen).holds("/workers/scripts/purrdr-relay");
    enter(&mut screen, CLOUDFLARE_TOKEN);
    assert!(screen.shows(settings, "Check the token, Done"));
    assert!(screen.shows(settings, "Set up the relay, In progress"));
    screen.click(settings, "cancel-relay-setup");
    assert!(screen.has(settings, "set-up-relay"));
}

#[gpui_kit::test]
fn the_setup_code_is_hidden_until_i_ask(cx: &mut TestAppContext) {
    let (mut screen, settings) = has_code(cx);
    assert!(screen.shows(settings, "Set Up the Relay on Studio Mac"));
    assert_eq!(code(&mut screen, settings), HIDDEN);
    let command = screen.find(settings, "relay-setup-command");
    assert_eq!(command.label(), Some("Copy the command in step 1"));
    let copy = screen.find(settings, "copy-setup-code");
    assert_eq!(copy.label(), Some("Copy Setup Code"));
    screen.click_label(settings, "Show Setup Code");
    let shown = code(&mut screen, settings);
    assert!(shown.starts_with("Setup code, purrdr-relay-v1:"));
    screen.click_label(settings, "Hide Setup Code");
    assert_eq!(code(&mut screen, settings), HIDDEN);
}

#[gpui_kit::test]
fn the_copied_code_leaves_the_clipboard_after_two_minutes(cx: &mut TestAppContext) {
    let (mut screen, settings) = has_code(cx);
    let copied = "Copied. It’s cleared from the clipboard in 2 minutes.";
    screen.click(settings, "copy-setup-code");
    assert!(clipboard(&mut screen).starts_with("purrdr-relay-v1:"));
    assert!(screen.shows(settings, copied));
    host_joins(&mut screen);
    screen.click(settings, "finish-host-relay");
    time_passes(&mut screen, TWO_MINUTES);
    assert_eq!(clipboard(&mut screen), "");
}

#[gpui_kit::test]
fn what_i_copied_after_the_code_stays(cx: &mut TestAppContext) {
    let (mut screen, settings) = has_code(cx);
    screen.click(settings, "copy-setup-code");
    let other = ClipboardItem::new_string("demo".to_owned());
    screen.cx.update(|cx| cx.write_to_clipboard(other));
    time_passes(&mut screen, TWO_MINUTES);
    assert_eq!(clipboard(&mut screen), "demo");
}

#[gpui_kit::test]
fn the_copied_code_is_cleared_when_i_quit(cx: &mut TestAppContext) {
    let (mut screen, settings) = has_code(cx);
    screen.click(settings, "copy-setup-code");
    screen.cx.update(|cx| cx.shutdown());
    assert_eq!(clipboard(&mut screen), "");
}

#[gpui_kit::test]
fn leaving_an_unfinished_code_is_asked_first(cx: &mut TestAppContext) {
    let (mut screen, settings) = has_code(cx);
    screen.click(settings, "leave-relay");
    assert!(screen.is_asked(settings, LEAVE));
    screen.answer(settings, false);
    assert_eq!(code(&mut screen, settings), HIDDEN);
    screen.click(settings, "category-general");
    assert!(screen.is_asked(settings, LEAVE));
    screen.answer(settings, true);
    assert!(screen.has(settings, "language"));
    screen.click(settings, "category-hosts");
    assert!(!screen.has(settings, "setup-code"));
    assert!(screen.has(settings, ("show-relay", 0_usize)));
}

#[gpui_kit::test]
fn i_see_when_the_host_is_on_the_relay(cx: &mut TestAppContext) {
    let (mut screen, settings) = has_code(cx);
    assert!(screen.shows(settings, "Waiting for Studio Mac to finish…"));
    host_joins(&mut screen);
    let told = "Studio Mac can now connect through the relay. \
                It’s last in the list of connections. You can change the order on the host page.";
    assert!(screen.shows(settings, told));
    assert!(!screen.has(settings, "setup-code"));
    screen.click(settings, "leave-relay");
    assert!(!screen.is_asked(settings, LEAVE));
    assert!(screen.shows(settings, "Your Relay Is Ready"));
}

#[gpui_kit::test]
fn a_relay_that_could_not_be_added_can_be_tried_again(cx: &mut TestAppContext) {
    let (mut screen, settings) = has_code(cx);
    screen
        .computer
        .host
        .refuses("relay.access", "internal_error");
    host_joins(&mut screen);
    let told = "Couldn’t Add the Relay to Studio Mac \
                The host is on the relay, but Purrdr couldn’t save how to connect through it.";
    assert!(screen.shows(settings, told));
    screen.computer.host.accepts("relay.access");
    screen.click(settings, "check-host-relay");
    time_passes(&mut screen, WAIT);
    time_passes(&mut screen, WAIT);
    assert!(!screen.shows(settings, told));
    assert!(!screen.has(settings, "setup-code"));
}

#[gpui_kit::test]
fn a_host_that_is_not_ready_in_time_is_explained(cx: &mut TestAppContext) {
    let (mut screen, settings) = has_code(cx);
    for _ in 0..4 {
        time_passes(&mut screen, Duration::from_mins(2));
    }
    let told = "Studio Mac Isn’t on the Relay Yet \
                Make sure the terminal on the host says it’s done. The code still works.";
    assert!(screen.shows(settings, told));
    screen.click(settings, "check-host-relay");
    assert!(screen.shows(settings, "Waiting for Studio Mac to finish…"));
}

#[gpui_kit::test]
fn an_offline_host_has_to_be_connected_first(cx: &mut TestAppContext) {
    let (mut screen, settings) = asks_for_token(cx);
    screen.computer.host.goes_offline();
    time_passes(&mut screen, Duration::from_secs(60));
    enter(&mut screen, CLOUDFLARE_TOKEN);
    assert!(screen.shows(settings, "Studio Mac, Offline. Connect to it first"));
    let use_it = screen.find(settings, ("let-host-use", 0_usize));
    assert_eq!(use_it.disabled(), Some(true));
}

#[gpui_kit::test]
fn a_new_host_pairs_with_the_link_it_shows(cx: &mut TestAppContext) {
    let (mut screen, settings) = ready(cx);
    screen.click(settings, "let-new-host-use");
    assert!(screen.shows(settings, "Set Up the Relay on a Host"));
    let told = "The Host Shows a Pairing Link When It’s Done \
                Paste it in Add Host to pair through the relay.";
    assert!(screen.shows(settings, told));
    screen.click(settings, "finish-host-relay");
    assert!(screen.shows(settings, "Your Relay Is Ready"));
}

#[gpui_kit::test]
fn the_token_can_be_deleted_and_added_again(cx: &mut TestAppContext) {
    let (mut screen, settings) = on_service_page(cx);
    assert!(screen.shows(settings, "Expires, Never"));
    screen.click(settings, "delete-token");
    assert!(screen.is_asked(settings, "Delete the Cloudflare Token?"));
    screen.answer(settings, false);
    assert!(screen.has(settings, "delete-token"));
    screen.click(settings, "delete-token");
    screen.answer(settings, true);
    assert!(screen.shows(settings, "Cloudflare Token, Not on this computer"));
    screen.click(settings, "add-token");
    let title = screen.find(settings, "host-name");
    assert_eq!(title.label(), Some("Add Token"));
    enter(&mut screen, CLOUDFLARE_TOKEN);
    assert!(screen.has(settings, "delete-token"));
}

#[gpui_kit::test]
fn a_token_that_stops_working_is_told_with_the_relays(cx: &mut TestAppContext) {
    let (mut screen, settings) = asks_for_token(cx);
    let soon = jiff::Timestamp::now() + jiff::Span::new().hours(6 * 24);
    let soon = soon.to_string();
    cloudflare(&screen).gives("cf-soon", Some(&soon));
    enter(&mut screen, "cf-soon");
    screen.click(settings, "finish-relay-setup");
    let told = "Your Cloudflare Token Expires in 6 Days Create a new one to keep updating \
                the relay. Connections aren’t affected.";
    assert!(screen.shows(settings, told));
    screen.click(settings, ("renew-expiring-token", 0_usize));
    let title = screen.find(settings, "host-name");
    assert_eq!(title.label(), Some("Replace Token"));
}

#[gpui_kit::test]
fn token_reminders_can_be_turned_off(cx: &mut TestAppContext) {
    let (mut screen, settings) = open(cx);
    screen.click(settings, "category-notifications");
    screen.click(settings, "notify");
    assert!(screen.saved().state().notifies_about_tokens);
    screen.click(settings, "notify-about-tokens");
    assert!(!screen.saved().state().notifies_about_tokens);
}

#[gpui_kit::test]
fn the_code_page_works_without_a_mouse(cx: &mut TestAppContext) {
    let (mut screen, settings) = has_code(cx);
    screen.press("tab");
    strike(&mut screen, "enter");
    let read = screen.read_by_screen_reader(settings);
    assert!(read.iter().any(|label| label == HIDDEN));
    assert!(read.iter().any(|label| label == "Copy Setup Code"));
    assert!(!read.join("\n").contains("purrdr-relay-v1:"));
}

#[gpui_kit::test]
fn where_the_token_is_kept_is_told_on_windows(cx: &mut TestAppContext) {
    let (mut screen, settings) = open_on(Computer::new(), System::Windows, cx);
    screen.click(settings, "set-up-relay");
    let read = screen.read_by_screen_reader(settings).join("\n");
    assert!(read.contains("The token is kept in Windows Credential Manager."));
}

#[gpui_kit::test]
fn the_relay_is_set_up_in_chinese_too(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    let (mut screen, settings) = open_on(computer, System::Mac, cx);
    screen.click(settings, "set-up-relay");
    assert!(screen.shows(settings, "把權杖貼到這裡："));
    let read = screen.read_by_screen_reader(settings).join("\n");
    assert!(read.contains("權杖存在 macOS 的「鑰匙圈」，只會送給 Cloudflare"));
    enter(&mut screen, CLOUDFLARE_TOKEN);
    assert!(screen.shows(settings, "你的中繼已經準備好了"));
    screen.computer.host.relay().is("not_configured");
    screen.click(settings, ("let-host-use", 0_usize));
    assert!(screen.shows(settings, "在 Studio Mac 設定中繼"));
    assert_eq!(code(&mut screen, settings), "設定碼，已隱藏");
}

fn closes_with_a_code(
    system: System,
    close: impl Fn(&mut Screen, AnyWindowHandle),
    cx: &mut TestAppContext,
) {
    let (mut screen, settings) = open_on(Computer::new(), system, cx);
    screen.click(settings, "set-up-relay");
    enter(&mut screen, CLOUDFLARE_TOKEN);
    screen.computer.host.relay().is("not_configured");
    screen.click(settings, ("let-host-use", 0_usize));
    close(&mut screen, settings);
    assert!(screen.is_open(settings));
    assert!(screen.is_asked(settings, LEAVE));
    screen.answer(settings, false);
    assert_eq!(code(&mut screen, settings), HIDDEN);
    close(&mut screen, settings);
    screen.answer(settings, true);
    screen.settle();
    assert!(!screen.is_open(settings));
}

#[gpui_kit::test]
fn closing_the_window_with_an_unfinished_code_is_asked_first(cx: &mut TestAppContext) {
    closes_with_a_code(System::Mac, |screen, settings| screen.close(settings), cx);
}

#[gpui_kit::test]
fn the_close_button_of_windows_asks_first(cx: &mut TestAppContext) {
    let close = |screen: &mut Screen, settings| screen.click(settings, "close-settings");
    closes_with_a_code(System::Windows, close, cx);
}

#[gpui_kit::test]
fn closing_it_with_the_keyboard_is_asked_first_too(cx: &mut TestAppContext) {
    let close = |screen: &mut Screen, settings| {
        screen.come_back(settings);
        screen.press("ctrl-shift-w");
    };
    closes_with_a_code(System::Windows, close, cx);
}

#[gpui_kit::test]
fn a_window_without_a_code_closes_at_once(cx: &mut TestAppContext) {
    let (mut screen, settings) = ready(cx);
    screen.close(settings);
    assert!(!screen.is_open(settings));
}

fn edits_relay(system: System, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let (mut screen, settings) = open_on(Computer::new(), system, cx);
    let office = screen.computer.another_host();
    screen.click(settings, "set-up-relay");
    enter(&mut screen, CLOUDFLARE_TOKEN);
    screen.computer.host.relay().is("not_configured");
    screen.click(settings, ("let-host-use", 0_usize));
    host_joins(&mut screen);
    screen.click(settings, "finish-host-relay");
    screen.click(settings, "finish-relay-setup");
    let main = screen.main;
    screen.press_in(main, support::add_host_keys(system));
    let link = ClipboardItem::new_string(office.link());
    screen.cx.update(|cx| cx.write_to_clipboard(link));
    screen.press_in(main, support::PASTE);
    screen.press_in(main, "enter");
    office.approve();
    screen.settle();
    screen.click(main, "show-chats");
    screen.click_label(settings, "Studio Mac");
    screen.click_label(settings, "More for Relay Service");
    screen.pick(settings, "Edit…");
    (screen, settings)
}

fn picks_the_other_relay(screen: &mut Screen, settings: AnyWindowHandle) {
    screen.click(settings, "edited-relay");
    screen.pick(settings, "relay.example");
    screen.click(settings, "save-connection");
    time_passes(screen, WAIT);
}

fn a_connection_moves_to_another_relay(system: System, cx: &mut TestAppContext) {
    let (mut screen, settings) = edits_relay(system, cx);
    assert!(screen.shows(settings, "Edit Relay Connection"));
    let warned =
        "After you switch to another relay service, this host must be able to reach it too.";
    assert!(screen.shows(settings, warned));
    let promise = "Save tests the connection first and only changes it if it works.";
    assert!(screen.shows(settings, promise));
    let relay = "https://relay.example";
    screen.computer.host.relay().moves_to(relay);
    picks_the_other_relay(&mut screen, settings);
    assert!(!screen.shows(settings, "Edit Relay Connection"));
    screen.click_label(settings, "More for Relay Service");
    screen.pick(settings, "Edit…");
    let chosen = screen.find(settings, "edited-relay");
    let chosen = chosen.label().expect("選中的中繼服務");
    assert!(chosen.contains("relay.example"), "{chosen}");
}

#[gpui_kit::test]
fn a_connection_moves_to_another_relay_on_macos(cx: &mut TestAppContext) {
    a_connection_moves_to_another_relay(System::Mac, cx);
}

#[gpui_kit::test]
fn a_connection_moves_to_another_relay_on_windows(cx: &mut TestAppContext) {
    a_connection_moves_to_another_relay(System::Windows, cx);
}

#[gpui_kit::test]
fn a_host_not_on_that_relay_can_be_set_up_from_there(cx: &mut TestAppContext) {
    let (mut screen, settings) = edits_relay(System::CURRENT, cx);
    picks_the_other_relay(&mut screen, settings);
    assert!(screen.shows(settings, "This Host Isn’t on That Relay Yet"));
    assert!(!screen.has(settings, "save-anyway"));
    screen.click(settings, "set-host-on-relay");
    assert!(!screen.shows(settings, "Edit Relay Connection"));
    assert!(screen.shows(settings, "Set Up the Relay on Studio Mac"));
}

#[gpui_kit::test]
fn escape_leaves_the_relay_as_it_was(cx: &mut TestAppContext) {
    let (mut screen, settings) = edits_relay(System::CURRENT, cx);
    screen.press_in(settings, "escape");
    assert!(!screen.shows(settings, "Edit Relay Connection"));
}

#[gpui_kit::test]
fn a_connection_that_followed_the_host_to_a_third_relay_says_so(cx: &mut TestAppContext) {
    let (mut screen, settings) = edits_relay(System::CURRENT, cx);
    let third = "https://third.example";
    screen.computer.host.relay().moves_to(third);
    picks_the_other_relay(&mut screen, settings);
    assert!(screen.shows(settings, "This Host Uses a Different Relay"));
    let told = "This connection now uses the relay the host is on. To use the relay you chose, set it up on this host first, then try again.";
    assert!(screen.shows(settings, told));
    assert!(screen.has(settings, "set-host-on-relay"));
}

#[gpui_kit::test]
fn a_host_this_computer_only_watches_cannot_be_moved_to_the_relay(cx: &mut TestAppContext) {
    let (mut screen, settings) = ready(cx);
    let host = screen.computer.host.clone();
    host.terminal().is_read_only();
    host.goes_offline();
    screen.settle();
    host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    let use_it = screen.find(settings, ("let-host-use", 0_usize));
    assert_eq!(use_it.disabled(), Some(true));
    assert!(mentions(&mut screen, settings, "Can only watch"));
}
