mod support;

use std::fs::{self, File};
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AppContext as _, ClipboardEntry, ClipboardItem, ClipboardString, ExternalPaths, FileDropEvent,
    Image, ImageFormat, PlatformInput, SharedString, TestAppContext,
};
use purrdr_desktop::System;
use purrdr_desktop_core::{Action, Language, LanguageChoice, Viewer};
use purrdr_desktop_testing::{Certificate, Computer, FakeChat, FakeMessage};
use support::{Notices, PASTE, Screen, add_host, in_chinese, open_host_page, type_text};
use tempfile::TempDir;

const FIELD: &str = "Message Claude Code";
const REFUNDS: &str = "Refund retries, Idle, Studio Mac";
const ATTACH: &str = if cfg!(target_os = "macos") {
    "shift-cmd-a"
} else {
    "ctrl-shift-a"
};
const MEGABYTE: u64 = 1024 * 1024;

struct Files(TempDir);

impl Files {
    fn new() -> Self {
        Self(TempDir::new().expect("資料夾"))
    }

    fn of_size(&self, name: &str, size: u64) -> PathBuf {
        let path = self.0.path().join(name);
        let file = File::create(&path).expect("建立檔案");
        file.set_len(size).expect("調整大小");
        path
    }

    fn notes(&self) -> PathBuf {
        let path = self.0.path().join("notes.txt");
        fs::write(&path, b"notes").expect("寫入檔案");
        path
    }
}

fn talking(cx: &mut TestAppContext) -> Screen<'_> {
    talking_on(Screen::open(cx), REFUNDS)
}

fn talking_on<'a>(mut screen: Screen<'a>, chat: &str) -> Screen<'a> {
    screen.resize(1080.);
    let host = screen.computer.host.clone();
    host.writes("t1", [FakeMessage::agent("m1", "Hello")]);
    add_host(&mut screen, "Studio Mac");
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.click_label(main, chat);
    let input = screen
        .cx
        .update(|cx| purrdr_desktop::composer_input(&Viewer::Main, cx));
    let id = ("input", input.expect("有輸入框").entity_id());
    screen.click(main, id);
    screen
}

fn wait_for(screen: &mut Screen, label: &str) {
    let main = screen.main;
    for _ in 0..200 {
        if screen.shows(main, label) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("沒有出現:{label}");
}

fn choose(screen: &mut Screen, paths: impl IntoIterator<Item = PathBuf>) {
    screen.press(ATTACH);
    assert!(screen.cx.did_prompt_for_paths());
    let paths = paths.into_iter().collect();
    screen.cx.simulate_path_prompt_response(|options| {
        assert!(options.files && options.multiple && !options.directories);
        Some(paths)
    });
    screen.settle();
}

fn copy(screen: &mut Screen, entries: Vec<ClipboardEntry>) {
    let copied = ClipboardItem { entries };
    screen.cx.update(|cx| cx.write_to_clipboard(copied));
}

fn draft(screen: &mut Screen) -> String {
    screen.look_up(FIELD).value().unwrap_or_default().to_owned()
}

fn prompts(screen: &Screen) -> Vec<String> {
    screen.computer.host.agent().prompts()
}

#[gpui_kit::test]
fn a_chosen_file_goes_with_the_message(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    choose(&mut screen, [files.notes()]);
    wait_for(&mut screen, "notes.txt, 5 bytes");
    assert_eq!(screen.times_read(main, "notes.txt, 5 bytes"), 1);
    assert_eq!(screen.times_read(main, "Remove notes.txt"), 1);
    assert_eq!(screen.times_read(main, "Attach Files…"), 1);
    type_text(&mut screen, "Read this");
    screen.press("enter");
    assert_eq!(prompts(&screen), ["Read this\n/tmp/purrdr-uploads/0.txt"]);
    assert!(!screen.shows(main, "notes.txt, 5 bytes"));
}

#[gpui_kit::test]
fn a_file_can_be_removed_or_go_alone(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    choose(&mut screen, [files.notes(), files.of_size("spec.pdf", 9)]);
    wait_for(&mut screen, "spec.pdf, 9 bytes");
    screen.click_label(main, "Remove notes.txt");
    assert!(!screen.shows(main, "notes.txt, 5 bytes"));
    screen.click(main, "send");
    assert_eq!(prompts(&screen), ["/tmp/purrdr-uploads/0.pdf"]);
}

#[gpui_kit::test]
fn images_and_copied_files_are_pasted_but_text_stays_text(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    let image = Image::from_bytes(ImageFormat::Png, b"picture".to_vec());
    copy(&mut screen, vec![ClipboardEntry::Image(image.clone())]);
    screen.press(PASTE);
    assert!(screen.shows(main, "Pasted image.png, 7 bytes"));

    let text = |text: &str| ClipboardEntry::String(ClipboardString::new(text.into()));
    copy(
        &mut screen,
        vec![text("Only words"), ClipboardEntry::Image(image)],
    );
    screen.press(PASTE);
    assert_eq!(draft(&mut screen), "Only words");
    assert_eq!(screen.times_read(main, "Pasted image.png, 7 bytes"), 1);

    let paths = ExternalPaths([files.notes()].into_iter().collect());
    let copied = vec![ClipboardEntry::ExternalPaths(paths), text("notes.txt")];
    copy(&mut screen, copied);
    screen.press(PASTE);
    wait_for(&mut screen, "notes.txt, 5 bytes");
    assert_eq!(draft(&mut screen), "Only words");
}

#[gpui_kit::test]
fn files_can_be_dropped_on_the_conversation(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    let paths = ExternalPaths([files.notes()].into_iter().collect());
    let position = screen.look_up(FIELD).bounds().center();
    let dropping = [
        FileDropEvent::Entered { position, paths },
        FileDropEvent::Pending { position },
        FileDropEvent::Submit { position },
    ];
    for event in dropping {
        screen.step(main, |window, cx| {
            window.dispatch_event(PlatformInput::FileDrop(event), cx);
        });
    }
    wait_for(&mut screen, "notes.txt, 5 bytes");
}

#[gpui_kit::test]
fn what_cannot_be_added_is_told(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    choose(
        &mut screen,
        [files.of_size("recording.mov", 64 * MEGABYTE), files.notes()],
    );
    wait_for(&mut screen, "“recording.mov” Wasn’t Added");
    assert!(screen.shows(
        main,
        "It’s 67 MB. Images can be up to 20 MB, and other files up to 25 MB."
    ));
    assert!(screen.shows(main, "notes.txt, 5 bytes"));
    screen.click(main, "dismiss-not-attached");
    assert!(!screen.has(main, "attaching-told"));

    let more = (0..12).map(|place| files.of_size(&format!("{place}.txt"), 1));
    let more: Vec<_> = more.collect();
    choose(&mut screen, more);
    wait_for(&mut screen, "You Can Attach up to 10 Items");
    assert!(screen.shows(main, "The other 3 weren’t added."));
}

#[gpui_kit::test]
fn quota_is_asked_about_before_a_large_upload(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    choose(
        &mut screen,
        [files.of_size("export spec.pdf", 18 * MEGABYTE)],
    );
    wait_for(&mut screen, "export spec.pdf, 19 MB");
    screen.click(main, "send");
    let told = "“export spec.pdf” is 19 MB. Sending it through the relay uses part of your Cloudflare free quota.";
    assert!(screen.is_asked(main, "Use Cloudflare Quota?"));
    assert!(screen.is_asked(main, told));
    screen.answer(main, false);
    assert!(screen.computer.host.uploads().is_empty());
    assert!(screen.shows(main, "export spec.pdf, 19 MB"));

    screen.click(main, "send");
    screen.answer(main, true);
    assert_eq!(prompts(&screen), ["/tmp/purrdr-uploads/0.pdf"]);
}

fn the_relay_takes_over(mut screen: Screen, chat: &str, told: &[&str], asks: &str) {
    let files = Files::new();
    let main = screen.main;
    let host = screen.computer.host.clone();
    add_host(&mut screen, "Studio Mac");
    let settings = open_host_page(&mut screen);
    host.answers_at("https://192.0.2.20:47821", Certificate::Trusted);
    screen.click(settings, "add-connection");
    screen.step(main, |window, _| window.activate_window());
    screen.click(main, "enter-address");
    for (field, text) in [
        ("host-address", "192.0.2.20:47821"),
        ("pairing-code", "K7QM-2XPA"),
    ] {
        screen.click(main, field);
        screen.write_in(main, text);
    }
    screen.click(main, "pair-at-address");
    host.approve();
    screen.computer.wait(Duration::from_secs(3));
    screen.settle();
    screen.click(main, "add-connection-method");
    screen.click(main, "back-to-connections");
    let methods = screen.saved().state().hosts[0].connections.clone();
    let [relay, home] = [0, 1].map(|place| methods.all()[place].id.as_str().to_owned());
    screen.click(settings, format!("use-connection-{home}"));
    screen.computer.wait(Duration::from_secs(30));
    screen.settle();

    host.writes("t1", [FakeMessage::agent("m1", "Hello")]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    screen.click_label(main, chat);
    let paths = vec![files.notes(), files.of_size("spec.pdf", 18 * MEGABYTE)];
    screen.step(main, |window, _| window.activate_window());
    screen.press(ATTACH);
    screen.cx.simulate_path_prompt_response(|_| Some(paths));
    screen.settle();
    wait_for(&mut screen, "spec.pdf, 19 MB");
    let click = |screen: &mut Screen, window, id: String| {
        screen
            .cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                window.click(SharedString::from(id), cx);
            })
            .expect("視窗");
    };
    click(&mut screen, main, "send".into());
    screen.computer.settle();
    click(&mut screen, settings, format!("use-connection-{relay}"));
    screen.settle();
    screen.computer.wait(Duration::from_secs(30));
    screen.settle();
    for told in told {
        assert!(screen.shows(main, told), "{told}");
    }
    assert!(prompts(&screen).is_empty());
    screen.click(main, "upload-again");
    assert!(screen.is_asked(main, asks));
}

fn identified() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer
}

#[gpui_kit::test]
fn an_upload_the_relay_takes_over_says_why_it_stopped(cx: &mut TestAppContext) {
    let told = [
        "Couldn’t Upload the File to the Host",
        "Purrdr is now connected through the relay, so uploading the rest uses your Cloudflare quota. Your message wasn’t sent, and your attachments are still here.",
    ];
    the_relay_takes_over(
        Screen::open_on(identified(), cx),
        REFUNDS,
        &told,
        "Use Cloudflare Quota?",
    );
}

#[gpui_kit::test]
fn an_upload_the_relay_takes_over_says_why_in_chinese(cx: &mut TestAppContext) {
    let told = ["現在改經 Cloudflare 中繼連線，繼續上傳會用到額度。訊息沒有送出，附件都還在。"];
    let screen = in_chinese(identified(), System::CURRENT, cx);
    the_relay_takes_over(
        screen,
        "Refund retries, 閒置, Studio Mac",
        &told,
        "要使用 Cloudflare 額度嗎？",
    );
}

#[gpui_kit::test]
fn a_failed_upload_can_be_tried_again(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.takes_only_chunks(0);
    choose(&mut screen, [files.notes()]);
    wait_for(&mut screen, "notes.txt, 5 bytes");
    screen.click(main, "send");
    assert!(screen.shows(main, "notes.txt, 0% uploaded"));
    let note = "Sends when the upload finishes. To leave something out, click ×.";
    assert!(screen.shows(main, note));

    screen.computer.wait(Duration::from_secs(70));
    screen.settle();
    assert!(screen.shows(main, "Couldn’t Upload the File to the Host"));
    assert!(screen.shows(main, "notes.txt, Not uploaded"));
    assert!(prompts(&screen).is_empty());
    host.takes_only_chunks(None);
    screen.click(main, "upload-again");
    assert_eq!(prompts(&screen).len(), 1);
    assert!(!screen.has(main, "attaching-told"));
}

#[gpui_kit::test]
fn an_offline_host_makes_attachments_wait(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    choose(&mut screen, [files.notes()]);
    wait_for(&mut screen, "notes.txt, 5 bytes");
    screen.computer.host.goes_offline();
    screen.settle();
    let note = "The host is offline. Messages with attachments can’t be sent until it’s back. Remove them to queue the text.";
    assert!(screen.shows(main, note));
    assert!(!screen.has(main, "cannot-queue"));
    assert_eq!(screen.find(main, "send").disabled(), Some(true));

    type_text(&mut screen, "Read this");
    screen.press("enter");
    assert!(screen.shows(main, "Messages with Attachments Can’t Wait in Line. Send it when you’re connected, or remove the attachment. Your message stays here."));
    assert!(!screen.shows(main, note));
    assert_eq!(draft(&mut screen), "Read this");

    screen.click_label(main, "Remove notes.txt");
    assert!(!screen.has(main, "cannot-queue"));
    let waits = "Messages you send offline wait in line and go out when you reconnect. You can’t attach files or change the model offline.";
    assert!(screen.shows(main, waits));
}

#[gpui_kit::test]
fn a_file_still_being_read_shows_and_can_be_removed(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    type_text(&mut screen, "Read this");
    screen.press(ATTACH);
    let notes = files.notes();
    screen
        .cx
        .simulate_path_prompt_response(|_| Some(vec![notes]));
    screen.cx.run_until_parked();
    screen
        .cx
        .update_window(main, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find_by_label("notes.txt, Reading…").is_some());
            assert_eq!(window.find("send").disabled(), Some(true));
            window.click(("remove-attachment", 1_u64), cx);
        })
        .expect("主視窗");
    screen.settle();
    std::thread::sleep(Duration::from_millis(50));
    screen.settle();
    assert!(!screen.has(main, "attachments"));
    assert_ne!(screen.find(main, "send").disabled(), Some(true));
}

#[gpui_kit::test]
fn an_upload_cut_off_by_the_connection_still_says_to_wait(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.takes_only_chunks(0);
    choose(&mut screen, [files.notes()]);
    wait_for(&mut screen, "notes.txt, 5 bytes");
    screen.click(main, "send");
    screen.computer.wait(Duration::from_secs(70));
    screen.settle();
    host.goes_offline();
    screen.settle();
    assert!(screen.shows(main, "Couldn’t Upload the File to the Host"));
    screen.press("enter");
    let note = "The host is offline. Messages with attachments can’t be sent until it’s back. Remove them to queue the text.";
    assert!(screen.shows(main, note));
}

#[gpui_kit::test]
fn an_older_host_has_to_be_updated_first(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.is_version("0.6.0");
    let mut screen = talking_on(Screen::open_on(computer, cx), REFUNDS);
    let main = screen.main;
    assert!(screen.shows(main, "Update the Host Service to Attach Files"));
    assert!(screen.has(main, "update-to-attach"));
    assert_eq!(screen.find(main, "attach").disabled(), Some(true));
    screen.press(ATTACH);
    assert!(!screen.cx.did_prompt_for_paths());
}

#[gpui_kit::test]
fn attachments_are_told_in_chinese(cx: &mut TestAppContext) {
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    let computer = Computer::new();
    let language = Action::ChooseLanguage(chinese);
    computer.open("en-US").apply(language);
    let screen = Screen::open_with(computer, System::CURRENT, Notices::default(), cx);
    let mut screen = talking_on(screen, "Refund retries, 閒置, Studio Mac");
    let (main, files) = (screen.main, Files::new());
    choose(&mut screen, [files.of_size("recording.mov", 64 * MEGABYTE)]);
    wait_for(&mut screen, "「recording.mov」沒有加入");
    let attach = if cfg!(target_os = "macos") {
        "附加檔案⋯"
    } else {
        "附加檔案…"
    };
    for told in [
        "它有 67 MB。圖片最多 20 MB，其他檔案最多 25 MB。",
        "知道了",
        attach,
    ] {
        assert!(screen.shows(main, told), "{told}");
    }
}

fn sends_again_after_a_failed_upload(cx: &mut TestAppContext, send: impl FnOnce(&mut Screen)) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.takes_only_chunks(0);
    choose(&mut screen, [files.notes()]);
    wait_for(&mut screen, "notes.txt, 5 bytes");
    screen.click(main, "send");
    assert_eq!(screen.find(main, "send").disabled(), Some(true));
    screen.computer.wait(Duration::from_secs(70));
    screen.settle();
    assert!(screen.shows(main, "notes.txt, Not uploaded"));
    host.takes_only_chunks(None);
    send(&mut screen);
    assert_eq!(prompts(&screen).len(), 1);
}

#[gpui_kit::test]
fn return_sends_again_after_a_failed_upload(cx: &mut TestAppContext) {
    sends_again_after_a_failed_upload(cx, |screen| screen.press("enter"));
}

#[gpui_kit::test]
fn the_button_sends_again_after_a_failed_upload(cx: &mut TestAppContext) {
    sends_again_after_a_failed_upload(cx, |screen| {
        let main = screen.main;
        assert_ne!(screen.find(main, "send").disabled(), Some(true));
        screen.click(main, "send");
    });
}

#[gpui_kit::test]
fn an_upload_that_was_refused_says_why(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.refuses("file.upload.start", "read_only_device");
    choose(&mut screen, [files.notes()]);
    wait_for(&mut screen, "notes.txt, 5 bytes");
    screen.click(main, "send");
    assert!(screen.shows(main, "Couldn’t Upload the File to the Host"));
    let told = "This computer can only watch. Your message wasn’t sent, and your attachments are still here.";
    assert!(screen.shows(main, told));
}

#[gpui_kit::test]
fn an_upload_to_a_busy_host_says_so_and_can_be_tried_again(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.refuses("file.upload.start", "internal_error");
    choose(&mut screen, [files.notes()]);
    wait_for(&mut screen, "notes.txt, 5 bytes");
    screen.click(main, "send");
    let told = "The host is busy. Wait a moment, then try again. Your message wasn’t sent, and your attachments are still here.";
    assert!(screen.shows(main, told));
    host.accepts("file.upload.start");
    screen.click_label(main, "Try Again");
    screen.settle();
    assert!(!screen.shows(main, told));
    assert_eq!(host.uploads().len(), 1);
}

#[gpui_kit::test]
fn the_button_that_removes_an_attachment_is_large_enough_to_hit(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    choose(&mut screen, [files.notes()]);
    wait_for(&mut screen, "notes.txt, 5 bytes");
    let remove = screen.find(main, ("remove-attachment", 1_u64)).bounds();
    assert!(remove.size.width >= gpui_kit::px(20.));
}

#[gpui_kit::test]
fn an_upload_for_another_conversation_says_it_stopped(cx: &mut TestAppContext) {
    let (mut screen, files) = (talking(cx), Files::new());
    let main = screen.main;
    let host = screen.computer.host.clone();
    host.takes_only_chunks(0);
    choose(&mut screen, [files.notes()]);
    wait_for(&mut screen, "notes.txt, 5 bytes");
    type_text(&mut screen, "Read this");
    screen.click(main, "send");
    let mut chat = FakeChat::new("t1", "Refund retries");
    chat.conversation = "another-conversation".into();
    host.shows([chat]);
    screen.settle();
    assert!(screen.shows(main, "Upload Stopped"));
    assert_eq!(draft(&mut screen), "Read this");
    assert!(prompts(&screen).is_empty());
}
