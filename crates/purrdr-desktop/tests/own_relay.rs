use crate::support;

use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, ClipboardItem, TestAppContext};
use jiff::{ToSpan, ZonedDateTime};
use purrdr_desktop::System;
use purrdr_desktop_core::relay_service_version;
use purrdr_desktop_testing::{CLOUDFLARE_TOKEN, Certificate, Computer, FakeHost, PERSONAL};
use support::{
    Screen, add_host, in_chinese, mentions, misses, names_host, open_tall_hosts, says, tab_until,
    type_text,
};

fn over_https(cx: &mut TestAppContext) -> Screen<'_> {
    let computer = Computer::new();
    computer.host.relay().is("not_configured");
    computer
        .host
        .answers_at("https://studio.example", Certificate::Trusted);
    let mut screen = in_chinese(computer, System::Mac, cx);
    let host = screen.computer.host.clone();
    joins(&mut screen, &host, "Studio Mac");
    screen
}

fn time_passes(screen: &mut Screen, seconds: u64) {
    let time = Duration::from_secs(seconds);
    screen.computer.wait(time);
    screen.cx.executor().advance_clock(time);
    screen.settle();
}

fn joins(screen: &mut Screen, host: &FakeHost, name: &str) {
    screen.press(support::add_host_keys(screen.system));
    let link = host.link_without_a_relay();
    screen
        .cx
        .update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(link)));
    screen.press(support::PASTE);
    screen.press("enter");
    host.approve();
    time_passes(screen, 3);
    names_host(screen, name);
}

fn enter_token(screen: &mut Screen, settings: AnyWindowHandle) {
    screen.click(settings, "set-up-relay");
    submit(screen, settings);
}

fn submit(screen: &mut Screen, settings: AnyWindowHandle) {
    screen.click(settings, "cloudflare-token");
    type_text(screen, CLOUDFLARE_TOKEN);
    screen.click(settings, "submit-token");
}

fn showing_the_code(cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let mut screen = over_https(cx);
    let settings = open_tall_hosts(&mut screen);
    enter_token(&mut screen, settings);
    screen.click(settings, ("let-host-use", 0_usize));
    (screen, settings)
}

fn with_a_relay_of<'a>(version: &str, cx: &'a mut TestAppContext) -> (Screen<'a>, AnyWindowHandle) {
    let computer = Computer::new();
    let address = computer.cloudflare.has_relay(PERSONAL, "ada", version);
    computer.host.relay().moves_to(&address);
    let mut screen = in_chinese(computer, System::Mac, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = open_tall_hosts(&mut screen);
    screen.click(settings, ("show-relay", 0_usize));
    (screen, settings)
}

fn with_a_token_for<'a>(
    version: &str,
    cx: &'a mut TestAppContext,
) -> (Screen<'a>, AnyWindowHandle) {
    let (mut screen, settings) = with_a_relay_of(version, cx);
    screen.click(settings, "add-token");
    submit(&mut screen, settings);
    if screen.has(settings, "finish-relay-setup") {
        screen.click(settings, "finish-relay-setup");
    }
    if screen.has(settings, ("show-relay", 0_usize)) {
        screen.click(settings, ("show-relay", 0_usize));
    }
    (screen, settings)
}

fn explains_the_token(system: System, store: &str, cx: &mut TestAppContext) {
    let mut screen = in_chinese(Computer::new(), system, cx);
    let settings = open_tall_hosts(&mut screen);
    says(&mut screen, settings, &["中繼服務"]);
    screen.click(settings, "set-up-relay");
    says(
        &mut screen,
        settings,
        &[store, "Workers Scripts", "建立權杖"],
    );
    let submit = |screen: &mut Screen| screen.find(settings, "submit-token").disabled();
    assert_eq!(submit(&mut screen), Some(true));
    screen.click(settings, "cloudflare-token");
    type_text(&mut screen, "   ");
    assert_eq!(submit(&mut screen), Some(true), "只有空白");
    screen.click(settings, "create-token");
    let opened = screen.browser.opened();
    assert_eq!(opened.len(), 1);
    assert!(opened[0].starts_with("https://dash.cloudflare.com/"));
    assert!(opened[0].contains("workers_scripts"), "{opened:?}");
}

#[gpui_kit::test]
fn setting_up_explains_the_token_on_a_mac(cx: &mut TestAppContext) {
    explains_the_token(System::Mac, "鑰匙圈", cx);
}

#[gpui_kit::test]
fn setting_up_explains_the_token_on_windows(cx: &mut TestAppContext) {
    explains_the_token(System::Windows, "認證管理員", cx);
}

#[gpui_kit::test]
fn setting_up_explains_the_token_on_linux(cx: &mut TestAppContext) {
    explains_the_token(System::Linux, "密碼儲存區", cx);
}

#[gpui_kit::test]
fn each_failure_tells_its_own_words_and_what_to_press(cx: &mut TestAppContext) {
    type Breaks = fn(&Computer);
    let failures: [(Breaks, [&str; 3]); 7] = [
        (
            |computer| computer.cloudflare.revokes(CLOUDFLARE_TOKEN),
            [
                "Cloudflare 不接受這個權杖",
                "請建立一個新的，再貼到這裡。",
                "建立權杖",
            ],
        ),
        (
            |computer| computer.cloudflare.turns_off(CLOUDFLARE_TOKEN),
            [
                "這個權杖已過期或被關閉",
                "請建立一個新的，再貼到這裡。",
                "建立權杖",
            ],
        ),
        (
            |computer| computer.cloudflare.may_only_look(true),
            [
                "這個權杖沒有設定中繼的權限",
                "按「建立權杖」，權限會幫你選好，再貼上新的。",
                "建立權杖",
            ],
        ),
        (
            |computer| computer.cloudflare.has_no_account(),
            [
                "這個權杖看不到任何 Cloudflare 帳號",
                "按「建立權杖」，權限會幫你選好，再貼上新的。",
                "建立權杖",
            ],
        ),
        (
            |computer| computer.cloudflare.is_offline(true),
            [
                "連不上 Cloudflare",
                "請檢查網路連線，再試一次。",
                "再試一次",
            ],
        ),
        (
            |computer| computer.cloudflare.refuses_changes(Some((400, 10021))),
            [
                "Cloudflare 無法設定中繼",
                "請再試一次。一直失敗時，請更新 Purrdr。",
                "再試一次",
            ],
        ),
        (
            |computer| computer.secrets.cannot_save.store(true, Ordering::SeqCst),
            [
                "無法把權杖存在這台電腦",
                "請確認系統的密碼儲存區已解鎖、磁碟還有空間，再試一次。",
                "再試一次",
            ],
        ),
    ];
    let mut missing = Vec::new();
    for (breaks, told) in failures {
        let mut screen = in_chinese(Computer::new(), System::Mac, cx);
        breaks(&screen.computer);
        let settings = open_tall_hosts(&mut screen);
        enter_token(&mut screen, settings);
        missing.extend(misses(&mut screen, settings, &told));
        assert!(!mentions(&mut screen, settings, "你的中繼已經準備好了"));
        screen.close(settings);
        let main = screen.main;
        screen.close(main);
    }
    assert_eq!(missing, Vec::<String>::new());
}

#[gpui_kit::test]
fn waiting_for_the_host_tells_how_it_goes(cx: &mut TestAppContext) {
    let (mut screen, settings) = showing_the_code(cx);
    for _ in 0..4 {
        screen.computer.wait(Duration::from_mins(2));
        screen.settle();
    }
    let not_yet = [
        "Studio Mac 還沒有接到中繼",
        "請確認主機的終端機顯示已設定完成。設定碼還可以用。",
        "重新檢查",
    ];
    says(&mut screen, settings, &not_yet);
    let address = screen.saved().state().relays[0].address.clone();
    screen.computer.host.relay().moves_to(&address);
    screen.computer.host.relay().is("connected");
    screen.click(settings, "check-host-relay");
    for _ in 0..2 {
        screen.computer.wait(Duration::from_secs(5));
        screen.settle();
    }
    let done = [
        "Studio Mac 已經可以用中繼連線。",
        "加在連線方式的最後一個，可以在主機頁改順序。",
    ];
    says(&mut screen, settings, &done);
}

#[gpui_kit::test]
fn updating_asks_with_the_hosts_it_interrupts_and_tells_every_outcome(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_a_token_for("1.4.0", cx);
    says(
        &mut screen,
        settings,
        &["1.4.0", relay_service_version(), "更新中繼"],
    );
    screen.click(settings, "update-relay");
    let question = screen.panels.question().expect("先問");
    assert!(
        format!("{question:?}").contains("Studio Mac"),
        "{question:?}"
    );
    screen.answer(settings, false);
    assert!(screen.computer.cloudflare.changes().is_empty());

    screen
        .computer
        .cloudflare
        .refuses_changes(Some((500, 10013)));
    screen.click(settings, "update-relay");
    screen.answer(settings, true);
    let failed = [
        "沒有更新中繼",
        "還是 1.4.0，可以繼續使用。請檢查網路連線與權杖，再試一次。",
        "再試一次",
    ];
    let mut missing = misses(&mut screen, settings, &failed);
    screen.computer.cloudflare.refuses_changes(None);

    screen.computer.cloudflare.is_cut_off_by_the_next_change();
    screen.click(settings, "try-relay-again");
    let unsure = [
        "不確定中繼有沒有更新",
        "重新檢查會讀取目前的版本，不會再更新一次。",
        "重新檢查",
    ];
    missing.extend(misses(&mut screen, settings, &unsure));
    screen.computer.cloudflare.is_offline(false);
    screen.click(settings, "look-at-relay-again");
    let updated = format!("中繼已更新到 {}。", relay_service_version());
    missing.extend(misses(&mut screen, settings, &[&updated]));
    assert_eq!(missing, Vec::<String>::new());
    assert!(!screen.has(settings, "update-relay"));
}

#[gpui_kit::test]
fn removing_and_deleting_the_token_ask_with_their_own_words(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_a_token_for(relay_service_version(), cx);
    screen.click(settings, "delete-token");
    let question = screen.panels.question().expect("先問");
    assert_eq!(question.title, "要刪除 Cloudflare 權杖嗎？");
    assert!(
        question.told.starts_with("中繼照常可以連線。"),
        "{}",
        question.told
    );
    assert_eq!((&*question.yes, question.is_destructive), ("刪除", true));
    screen.answer(settings, false);

    screen.click(settings, "remove-relay");
    let question = screen.panels.question().expect("先問");
    assert_eq!(question.title, "要從這台電腦移除這個中繼服務嗎？");
    let told = "存在這裡的權杖會刪除。Cloudflare 上的中繼與你其他的裝置不受影響。";
    assert_eq!((&*question.told, &*question.yes), (told, "移除"));
    screen.answer(settings, true);
    let told = [
        "已從這台電腦移除中繼服務",
        "請到 Cloudflare 撤銷為 Purrdr 建立的權杖，避免它被繼續使用。",
        "打開 Cloudflare",
    ];
    says(&mut screen, settings, &told);
    screen.click(settings, "open-cloudflare");
    assert_eq!(screen.browser.opened().len(), 1);
}

#[gpui_kit::test]
fn deleting_from_cloudflare_lists_every_host_and_tells_who_is_left(cx: &mut TestAppContext) {
    let (mut screen, settings) = with_a_token_for(relay_service_version(), cx);
    screen.click(settings, "delete-relay");
    let question = format!("{:?}", screen.panels.question().expect("先問"));
    for part in ["Studio Mac", "手機", "復原"] {
        assert!(question.contains(part), "{part}：{question}");
    }
    screen.computer.cloudflare.is_cut_off_by_the_next_change();
    screen.answer(settings, true);
    let unsure = [
        "不確定中繼有沒有刪除",
        "重新檢查會看 Cloudflare 上還有沒有這個中繼，不會再刪一次。",
    ];
    let mut missing = misses(&mut screen, settings, &unsure);
    screen.computer.cloudflare.is_offline(false);
    screen.click(settings, "look-at-relay-again");
    let gone = [
        "已從 Cloudflare 刪除中繼",
        "Studio Mac 沒有連線方式了",
        "主機留在清單裡，新增一種連線方式就能再用。",
        "新增連線方式",
    ];
    missing.extend(misses(&mut screen, settings, &gone));
    assert_eq!(missing, Vec::<String>::new());
    assert!(screen.has(settings, ("add-connection-for", 0_usize)));
}

#[gpui_kit::test]
fn an_expiring_token_is_told_on_top_of_the_relays(cx: &mut TestAppContext) {
    let told = [
        (28, "你的 Cloudflare 權杖 28 天後到期"),
        (1, "你的 Cloudflare 權杖明天到期"),
    ];
    let mut missing = Vec::new();
    for (days, words) in told {
        let mut screen = in_chinese(Computer::new(), System::Mac, cx);
        let expires = ZonedDateTime::now();
        let expires = expires
            .checked_add(days.days())
            .expect("時間")
            .timestamp()
            .to_string();
        screen
            .computer
            .cloudflare
            .gives(CLOUDFLARE_TOKEN, Some(&expires));
        let settings = open_tall_hosts(&mut screen);
        enter_token(&mut screen, settings);
        screen.click(settings, "finish-relay-setup");
        missing.extend(misses(&mut screen, settings, &[words, "換新權杖"]));
        assert!(screen.has(settings, ("renew-expiring-token", 0_usize)));
        screen.click(settings, "category-notifications");
        missing.extend(misses(
            &mut screen,
            settings,
            &[
                "Cloudflare 權杖快到期",
                "到期前 30 天、7 天與 1 天各通知一次。",
            ],
        ));
        screen.close(settings);
        let main = screen.main;
        screen.close(main);
    }
    assert_eq!(missing, Vec::<String>::new());
}

fn opens_usage(screen: &mut Screen) -> AnyWindowHandle {
    let settings = open_tall_hosts(screen);
    screen.click(settings, "category-usage");
    screen.computer.finish_retries();
    screen.settle();
    settings
}

#[gpui_kit::test]
fn relay_usage_that_cannot_be_read_never_says_zero(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.relay().fails(true);
    let mut screen = in_chinese(computer, System::Mac, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = opens_usage(&mut screen);
    says(
        &mut screen,
        settings,
        &["讀不到各主機的中繼用量", "再試一次"],
    );
    assert!(!mentions(&mut screen, settings, "0%"));
}

#[gpui_kit::test]
fn every_control_on_the_way_is_reached_by_tab(cx: &mut TestAppContext) {
    let mut screen = in_chinese(Computer::new(), System::Mac, cx);
    let settings = open_tall_hosts(&mut screen);
    screen.click(settings, "set-up-relay");
    screen.click(settings, "cloudflare-token");
    type_text(&mut screen, CLOUDFLARE_TOKEN);
    for control in ["create-token", "submit-token", "cancel-relay-setup"] {
        let reached = tab_until(&mut screen, settings, |window| {
            window.find(control).focused() == Some(true)
        });
        assert!(reached, "{control}");
    }
}

#[gpui_kit::test]
fn updating_names_no_host_when_none_uses_the_relay(cx: &mut TestAppContext) {
    let mut screen = over_https(cx);
    let settings = open_tall_hosts(&mut screen);
    enter_token(&mut screen, settings);
    screen.click(settings, "finish-relay-setup");
    let cloudflare = screen.computer.cloudflare.clone();
    let address = screen.saved().state().relays[0].address.clone();
    let account = address
        .trim_start_matches("https://purrdr-relay.")
        .split('.')
        .next()
        .expect("名稱")
        .to_owned();
    cloudflare.has_relay(PERSONAL, &account, "1.4.0");
    screen.click(settings, ("show-relay", 0_usize));
    screen.click(settings, "update-relay");
    let question = screen.panels.question().expect("先問");
    assert!(question.told.contains("沒有主機經中繼連線"));
    assert!(!question.told.contains("Studio Mac"), "{}", question.told);
}

#[gpui_kit::test]
fn a_host_too_old_to_tell_its_relay_usage_asks_for_an_update(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.is_version("0.25.0");
    let mut screen = in_chinese(computer, System::Mac, cx);
    add_host(&mut screen, "Studio Mac");
    let settings = opens_usage(&mut screen);
    says(
        &mut screen,
        settings,
        &["Studio Mac", "要看用量，請先更新主機服務。"],
    );
    for wrong in ["0%", "讀不到各主機的中繼用量"] {
        assert!(!mentions(&mut screen, settings, wrong), "{wrong}");
    }
    screen.click(settings, "update-host-for-relay-usage");
    let title = screen.find(settings, "host-name");
    assert_eq!(title.label(), Some("主機服務"));
}
