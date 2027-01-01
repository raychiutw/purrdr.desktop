use crate::support;

use gpui_kit::{AnyWindowHandle, TestAppContext, px};
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::{Computer, FakePlan};
use support::{Screen, add_host, open_tall_hosts, strike};

const ME: &str = "demo@example.com";
const READ: &str = "2025-11-05T04:00:00Z";
const LATER: &str = "2999-01-02T03:00:00Z";
const EMAIL_HIDDEN: &str = "d•••@example.com";

fn claude() -> FakePlan {
    FakePlan::of(ME, READ)
        .used("five_hour", 73., LATER)
        .used("week", 28., LATER)
}

fn open_usage<'a>(
    computer: Computer,
    name: &str,
    cx: &'a mut TestAppContext,
) -> (Screen<'a>, AnyWindowHandle) {
    let mut screen = Screen::open_on(computer, cx);
    add_host(&mut screen, name);
    let settings = open_tall_hosts(&mut screen);
    screen.click(settings, "category-usage");
    (screen, settings)
}

fn with(plan: FakePlan, cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let computer = Computer::new();
    computer.host.usage().is("claude", plan);
    open_usage(computer, "Studio Mac", cx)
}

fn label(screen: &mut Screen, window: AnyWindowHandle, id: &str) -> String {
    let found = screen.find(window, id.to_owned());
    found.label().expect("名稱").to_owned()
}

#[gpui_kit::test]
fn a_plan_is_shown_with_its_periods(cx: &mut TestAppContext) {
    let (mut screen, settings) = with(claude(), cx);
    let first = label(&mut screen, settings, "plan-0-limit-0");
    assert_eq!(first, "Claude, 5 hours, Used 73%, Resets 1/2");
    let second = label(&mut screen, settings, "plan-0-limit-1");
    assert_eq!(second, "Claude, 7 days, Used 28%, Resets 1/2");
    assert!(screen.shows(settings, "A plan found on several hosts is shown once."));
}

#[gpui_kit::test]
fn what_is_left_can_be_shown_instead(cx: &mut TestAppContext) {
    let (mut screen, settings) = with(claude(), cx);
    screen.click_label(settings, "Left");
    let first = label(&mut screen, settings, "plan-0-limit-0");
    assert_eq!(first, "Claude, 5 hours, Left 27%, Resets 1/2");
    assert!(screen.saved().state().shows_usage_left);
}

#[gpui_kit::test]
fn the_email_is_neither_shown_nor_read_out_until_asked_for(cx: &mut TestAppContext) {
    let (mut screen, settings) = with(claude(), cx);
    let heard = screen.read_by_screen_reader(settings).join("\n");
    assert!(heard.contains("Email hidden"));
    assert!(!heard.contains(ME));
    assert!(!heard.contains(EMAIL_HIDDEN));
    screen.click(settings, "show-account-email");
    let heard = screen.read_by_screen_reader(settings).join("\n");
    assert!(heard.contains(ME));
    assert!(screen.saved().state().shows_account_email);
}

#[gpui_kit::test]
fn one_plan_can_be_read_again_with_the_keyboard(cx: &mut TestAppContext) {
    let (mut screen, settings) = with(claude(), cx);
    let host = screen.computer.host.clone();
    let id = "read-usage-again";
    let again = screen.find(settings, (id, 0_usize));
    assert_eq!(again.label(), Some("Read Claude usage again"));
    let about = screen.find(settings, ("plan", 0_usize)).bounds();
    let off_center = again.bounds().center().y - about.center().y;
    assert!(off_center.abs() < px(1.), "{off_center:?}");
    while screen.find(settings, (id, 0_usize)).focused() != Some(true) {
        screen.press("tab");
    }
    let newer = FakePlan::of(ME, READ).used("five_hour", 80., LATER);
    host.usage().is("claude", newer);
    strike(&mut screen, "space");
    let first = label(&mut screen, settings, "plan-0-limit-0");
    assert!(first.contains("Used 80%"), "{first}");
}

#[gpui_kit::test]
fn reloading_the_page_reads_it_again(cx: &mut TestAppContext) {
    let (mut screen, settings) = with(claude(), cx);
    let host = screen.computer.host.clone();
    assert_eq!(host.usage().asked("claude"), [false]);
    screen.step(settings, |window, _| window.activate_window());
    assert_eq!(host.usage().asked("claude"), [false, false]);
    let key = if cfg!(target_os = "macos") {
        "cmd-r"
    } else {
        "f5"
    };
    screen.press(key);
    screen.settle();
    assert_eq!(host.usage().asked("claude"), [false, false, true]);
}

#[gpui_kit::test]
fn nothing_is_read_after_the_page_is_left(cx: &mut TestAppContext) {
    let (mut screen, settings) = with(claude(), cx);
    let host = screen.computer.host.clone();
    screen.click(settings, "category-general");
    screen.leave(settings);
    screen.come_back(settings);
    assert_eq!(host.usage().asked("claude"), [false]);
    screen.click(settings, "category-usage");
    assert_eq!(host.usage().asked("claude"), [false, false]);
    screen.step(settings, |window, _| window.remove_window());
    host.goes_offline();
    screen.settle();
    host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    assert_eq!(host.usage().asked("claude"), [false, false]);
}

#[gpui_kit::test]
fn a_failure_and_an_offline_host_are_told(cx: &mut TestAppContext) {
    let (mut screen, settings) = with(claude(), cx);
    let host = screen.computer.host.clone();
    host.usage().fails("claude", "claude_usage_failed");
    screen.click(settings, ("read-usage-again", 0_usize));
    let old = screen.find(settings, ("old-usage", 0_usize));
    let told = old.label().expect("說明").to_owned();
    let failed = "That didn’t update. These are the last numbers. Updated ";
    assert!(told.starts_with(failed), "{told}");
    host.goes_offline();
    screen.settle();
    let old = screen.find(settings, ("old-usage", 0_usize));
    let told = old.label().expect("說明").to_owned();
    assert!(told.starts_with("Studio Mac is offline"), "{told}");
}

#[gpui_kit::test]
fn an_agent_that_is_off_leads_to_its_integration(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let off = FakePlan::of_antigravity(None, false);
    computer.host.usage().is("antigravity", off);
    let (mut screen, settings) = open_usage(computer, "Studio Mac", cx);
    assert!(screen.shows(
        settings,
        "Antigravity, Turn on Antigravity in Agent Integration on Studio Mac to see its usage."
    ));
    let told = screen.find(settings, ("no-plan-usage", 0_usize)).bounds();
    let next = screen.find(settings, ("go-to-agents", 0_usize)).bounds();
    assert!(told.right() <= next.left(), "{told:?} {next:?}");
    screen.click(settings, ("go-to-agents", 0_usize));
    assert!(screen.shows(settings, "Agent Integration"));
    assert!(screen.has(settings, "turn-agent-agy"));
}

#[gpui_kit::test]
fn a_host_that_is_too_old_leads_to_its_update(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.is_version("0.18.2");
    let (mut screen, settings) = open_usage(computer, "Studio Mac", cx);
    assert!(screen.shows(
        settings,
        "Studio Mac, To see usage, update the host service to 0.19.0 or later first."
    ));
    screen.click(settings, ("update-host-for-usage", 0_usize));
    assert!(screen.shows(settings, "Host Service"));
}

#[gpui_kit::test]
fn a_page_without_usage_says_what_comes(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let settings = support::open_hosts_page(&mut screen);
    screen.click(settings, "category-usage");
    assert!(screen.shows(
        settings,
        "No Usage Yet. After Purrdr connects to a host, it reads the usage of Claude Code and Codex by itself."
    ));
}

#[gpui_kit::test]
fn the_page_is_written_in_chinese_too(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let chinese = Action::ChooseLanguage(LanguageChoice::Fixed(Language::TraditionalChinese));
    computer.open("en-US").apply(chinese);
    computer.host.usage().is("claude", claude());
    let (mut screen, settings) = open_usage(computer, "Studio Mac", cx);
    let first = label(&mut screen, settings, "plan-0-limit-0");
    assert_eq!(first, "Claude, 5 小時, 已用 73%, 1/2 重設");
    let plan = screen.find(settings, ("plan", 0_usize));
    let plan = plan.label().expect("名稱").to_owned();
    assert!(
        plan.starts_with("Claude, 電子郵件已遮住, Studio Mac"),
        "{plan}"
    );
}
