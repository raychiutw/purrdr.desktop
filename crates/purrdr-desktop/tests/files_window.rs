use crate::support;

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, ExternalPaths, FileDropEvent, MouseMoveEvent, OwnedMenuItem, PlatformInput,
    TestAppContext, VisualTestContext, px, size,
};
use purrdr_desktop::{MenuLine, System};
use purrdr_desktop_core::{Action, Language, LanguageChoice};
use purrdr_desktop_testing::Computer;
use support::{
    LEDGER, Notices, SELECT_ALL, Screen, add_host, open_files, open_host_page, strike, tab_until,
    there, with_files,
};

const MIB: u64 = 1024 * 1024;

fn status(screen: &mut Screen, files: AnyWindowHandle) -> String {
    let shown = screen.find(files, "files-status");
    shown.label().expect("狀態列").to_owned()
}

fn banner(screen: &mut Screen, files: AnyWindowHandle, id: &'static str) -> String {
    let shown = screen.find(files, id);
    shown.label().expect("提示").to_owned()
}

fn is_selected(screen: &mut Screen, files: AnyWindowHandle, name: &str) -> bool {
    screen.find(files, there(name)).selected() == Some(true)
}

fn has_row(screen: &mut Screen, files: AnyWindowHandle, name: &str) -> bool {
    let id = there(name);
    screen.step(files, |window, _| window.try_find(id).is_some())
}

fn select(screen: &mut Screen, files: AnyWindowHandle, name: &str) {
    screen.click(files, there(name));
}

fn delete_key(system: System) -> &'static str {
    match system {
        System::Mac => "cmd-backspace",
        System::Windows | System::Linux => "delete",
    }
}

fn rename_key(system: System) -> &'static str {
    match system {
        System::Mac => "enter",
        System::Windows | System::Linux => "f2",
    }
}

fn menu_on(screen: &mut Screen, files: AnyWindowHandle, name: &str) -> Vec<String> {
    screen.right_click(files, there(name));
    let lines = screen.panels.menu().expect("系統選單").into_iter();
    let lines = lines.map(|line| match line {
        MenuLine::Choice { name, .. }
        | MenuLine::Pictured { name, .. }
        | MenuLine::Heading(name) => name,
        MenuLine::Separator => "-".into(),
    });
    lines.collect()
}

fn on_this_computer(screen: &Screen, name: &str, contents: &str) -> PathBuf {
    let folder = screen.computer.folder().join("mine");
    std::fs::create_dir_all(&folder).expect("資料夾");
    let path = folder.join(name);
    std::fs::write(&path, contents).expect("檔案");
    path
}

fn move_pointer(screen: &mut Screen, files: AnyWindowHandle) {
    let moved = MouseMoveEvent {
        position: screen.find(files, "files").bounds().center(),
        ..Default::default()
    };
    screen.step(files, |window, cx| {
        window.dispatch_event(PlatformInput::MouseMove(moved), cx);
    });
}

fn drop_on(screen: &mut Screen, files: AnyWindowHandle, id: String, paths: Vec<PathBuf>) {
    let position = screen.find(files, id).bounds().center();
    let entered = FileDropEvent::Entered {
        position,
        paths: ExternalPaths(paths.into()),
    };
    for event in [
        entered,
        FileDropEvent::Pending { position },
        FileDropEvent::Submit { position },
    ] {
        screen.step(files, |window, cx| {
            window.dispatch_event(PlatformInput::FileDrop(event), cx);
        });
    }
}

fn asks_before_showing_files(system: System, cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.managed_files()
        .has_file(&there("README.md"), "read me");
    let files = open_files(&mut screen);
    assert_eq!(
        screen.title_of(files).as_deref(),
        Some("Files — Studio Mac")
    );
    assert!(screen.shows(files, "File Management Isn’t On Yet"));
    assert!(screen.shows(files, "Download and upload files"));
    assert_eq!(
        screen.find(files, "files-title").label(),
        Some("File Management")
    );
    assert_eq!(screen.computer.asked().get("files.list"), None);

    screen.click(files, "files-later");
    assert!(!screen.is_open(files));
    let files = open_files(&mut screen);
    screen.click(files, "allow-files");
    screen.double_click(files, LEDGER.to_owned());
    assert!(has_row(&mut screen, files, "README.md"));
}

#[gpui_kit::test]
fn a_mac_asks_before_showing_files(cx: &mut TestAppContext) {
    asks_before_showing_files(System::Mac, cx);
}

#[gpui_kit::test]
fn windows_asks_before_showing_files(cx: &mut TestAppContext) {
    asks_before_showing_files(System::Windows, cx);
}

fn each_host_has_one_window(system: System, cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(system, &["README.md"], cx);
    let main = screen.main;
    let known = screen.cx.windows();
    let keys = if system == System::Mac {
        "shift-cmd-o"
    } else {
        "ctrl-shift-o"
    };
    screen.press_in(main, keys);
    assert_eq!(screen.opened_since(&known), None);
    assert_eq!(
        screen.cx.read(gpui_kit::App::active_window),
        Some(files),
        "原本的視窗到前面"
    );
}

#[gpui_kit::test]
fn a_mac_has_one_files_window_per_host(cx: &mut TestAppContext) {
    each_host_has_one_window(System::Mac, cx);
}

#[gpui_kit::test]
fn windows_has_one_files_window_per_host(cx: &mut TestAppContext) {
    each_host_has_one_window(System::Windows, cx);
}

#[gpui_kit::test]
fn the_window_comes_back_where_it_was(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["README.md"], cx);
    let wanted = size(px(1100.), px(700.));
    screen.cx.simulate_window_resize(files, wanted);
    screen.settle();
    screen.close(files);
    assert!(!screen.is_open(files));
    let files = open_files(&mut screen);
    let shown = screen.step(files, |window, _| window.bounds().size);
    assert_eq!(shown, wanted);
    assert!(!screen.shows(files, "File Management Isn’t On Yet"));
}

fn folders_are_walked(system: System, cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(system, &["src/main.rs", "README.md"], cx);
    assert_eq!(status(&mut screen, files), "2 items");
    screen.double_click(files, there("src"));
    assert!(has_row(&mut screen, files, "src/main.rs"));
    screen.click(files, "files-back");
    assert!(has_row(&mut screen, files, "README.md"));
    screen.click(files, "files-forward");
    assert!(has_row(&mut screen, files, "src/main.rs"));
    let up = if system == System::Mac {
        "cmd-up"
    } else {
        "alt-up"
    };
    screen.press_in(files, up);
    assert!(has_row(&mut screen, files, "README.md"));
}

#[gpui_kit::test]
fn folders_are_walked_on_a_mac(cx: &mut TestAppContext) {
    folders_are_walked(System::Mac, cx);
}

#[gpui_kit::test]
fn folders_are_walked_on_windows(cx: &mut TestAppContext) {
    folders_are_walked(System::Windows, cx);
}

fn the_keyboard_moves_the_selection(system: System, cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(system, &["a.txt", "b.txt", "c.txt"], cx);
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "down");
    assert!(is_selected(&mut screen, files, "b.txt"));
    assert!(!is_selected(&mut screen, files, "a.txt"));
    screen.press_in(files, "shift-down");
    assert!(is_selected(&mut screen, files, "b.txt"));
    assert!(is_selected(&mut screen, files, "c.txt"));
    screen.press_in(files, "a");
    assert!(is_selected(&mut screen, files, "a.txt"));
    assert!(!is_selected(&mut screen, files, "c.txt"));
    let all = if system == System::Mac {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    screen.press_in(files, all);
    let told = match system {
        System::Mac => "3 of 3 selected",
        System::Windows | System::Linux => "3 of 3 selected · 15 bytes",
    };
    assert_eq!(status(&mut screen, files), told);
}

#[gpui_kit::test]
fn the_keyboard_moves_the_selection_on_a_mac(cx: &mut TestAppContext) {
    the_keyboard_moves_the_selection(System::Mac, cx);
}

#[gpui_kit::test]
fn the_keyboard_moves_the_selection_on_windows(cx: &mut TestAppContext) {
    the_keyboard_moves_the_selection(System::Windows, cx);
}

#[gpui_kit::test]
fn searching_and_sorting_change_what_is_listed(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt", "bigger.md"], cx);
    screen.click(files, "Name");
    let row = |screen: &mut Screen, name: &str| screen.find(files, there(name)).bounds().top();
    assert!(row(&mut screen, "bigger.md") < row(&mut screen, "a.txt"));

    screen.press_in(files, "cmd-f");
    screen.write_in(files, "BIG");
    assert!(has_row(&mut screen, files, "bigger.md"));
    assert!(!has_row(&mut screen, files, "a.txt"));
    screen.write_in(files, "zzz");
    assert!(screen.shows(files, "No “BIGzzz” in “ledger”"));
    assert!(screen.shows(files, "The folder you want may not be allowed yet."));
    let known = screen.cx.windows();
    screen.click(files, "see-allowed-folders");
    let settings = screen.opened_since(&known).expect("設定視窗");
    assert!(screen.has(settings, "manage-files"));
}

#[gpui_kit::test]
fn a_long_folder_says_when_the_rest_is_loaded(cx: &mut TestAppContext) {
    let names = ["many/a", "many/b", "many/c"];
    let (mut screen, files) = with_files(System::Mac, &names, cx);
    let host = screen.computer.host.clone();
    host.managed_files().lists_at_once(2);
    screen.double_click(files, there("many"));
    assert_eq!(
        banner(&mut screen, files, "files-more"),
        "Showing the first 2 items. Searching or sorting loads the rest."
    );
    host.holds("files.list");
    screen.press_in(files, "cmd-f");
    screen.write_in(files, "a");
    assert_eq!(
        banner(&mut screen, files, "files-more"),
        "Loading the rest of this folder… 2 items so far."
    );
    screen.write_in(files, "zz");
    assert!(!screen.shows(files, "No “azz” in “many”"));
    assert!(screen.has(files, "loading-files"));
    host.answers_again("files.list");
    screen.settle();
    assert!(screen.shows(files, "No “azz” in “many”"));
}

#[gpui_kit::test]
fn a_long_folder_says_when_the_rest_could_not_be_loaded(cx: &mut TestAppContext) {
    let names = ["many/a", "many/b", "many/c"];
    let (mut screen, files) = with_files(System::Mac, &names, cx);
    let host = screen.computer.host.clone();
    host.managed_files().lists_at_once(2);
    screen.double_click(files, there("many"));
    host.refuses("files.list", "internal_error");
    screen.press_in(files, "cmd-f");
    screen.write_in(files, "a");
    let heard = screen.read_by_screen_reader(files).join("\n");
    let told = "Only the first 2 items were loaded. Search and sort don’t cover the rest.";
    assert!(heard.contains(told), "{heard}");
    assert!(heard.contains("Can’t Show This Folder"), "{heard}");
    screen.write_in(files, "zz");
    assert_eq!(banner(&mut screen, files, "files-more"), told);
    screen.press_in(files, SELECT_ALL);
    screen.write_in(files, "a");
    host.accepts("files.list");
    screen.click(files, "load-more-files");
    assert!(!screen.has(files, "load-more-files"));
}

#[gpui_kit::test]
fn a_right_click_offers_what_a_mac_offers(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["README.md"], cx);
    assert_eq!(
        menu_on(&mut screen, files, "README.md"),
        [
            "Open",
            "Quick Look",
            "-",
            "Download…",
            "Move To…",
            "Copy To…",
            "Rename",
            "Copy Path",
            "-",
            "Delete…",
        ]
    );
    assert!(is_selected(&mut screen, files, "README.md"));
    screen.pick(files, "Copy Path");
    let copied = screen.cx.read_from_clipboard().and_then(|it| it.text());
    assert_eq!(copied, Some(there("README.md")));
}

#[gpui_kit::test]
fn a_read_only_pairing_can_only_browse_and_download(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let mut screen = Screen::open_with(computer, System::Mac, support::Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.managed_files()
        .has_file(&there("README.md"), "read me");
    let files = open_files(&mut screen);
    screen.click(files, "allow-files");
    screen.double_click(files, LEDGER.to_owned());
    assert_eq!(
        banner(&mut screen, files, "files-read-only"),
        "This computer is paired as read-only. You can only browse and download. To change files, pair again on Studio Mac."
    );
    let menu = menu_on(&mut screen, files, "README.md");
    assert!(menu.contains(&"Download…".to_owned()));
    assert!(!menu.contains(&"Rename".to_owned()));
    assert!(menu.contains(&"Read-Only: Can’t Change Files".to_owned()));
    let report = on_this_computer(&screen, "report.csv", "1");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    assert_eq!(host.managed_files().names_in(LEDGER), ["README.md"]);
    let told = "This computer is paired as read-only and can’t upload. You can still drag files out to download them.";
    assert_eq!(banner(&mut screen, files, "files-read-only"), told);
    screen.computer.wait(Duration::from_secs(8));
    screen.cx.executor().advance_clock(Duration::from_secs(8));
    screen.settle();
    assert_ne!(banner(&mut screen, files, "files-read-only"), told);
    let read_only = "Read-Only: Can’t Change Files";
    assert!(file_menu(&mut screen).contains(&read_only.to_owned()));
}

#[gpui_kit::test]
fn space_looks_at_a_file_on_a_mac(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "space");
    let shown = VisualTestContext::from_window(files, screen.cx).previewed_file();
    let (path, closes) = shown.expect("快速查看");
    assert_eq!(
        path.file_name().and_then(|name| name.to_str()),
        Some("a.txt")
    );
    assert_eq!(std::fs::read_to_string(path).expect("檔案"), "a.txt");
    assert!(!closes.is_empty());
}

#[gpui_kit::test]
fn space_opens_a_file_on_windows_but_never_a_program(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Windows, &["photo.png", "setup.exe"], cx);
    select(&mut screen, files, "setup.exe");
    screen.press_in(files, "space");
    assert_eq!(screen.cx.opened_path(), None);
    screen.answer(files, false);
    select(&mut screen, files, "photo.png");
    screen.press_in(files, "space");
    assert!(screen.cx.opened_path().is_some());
}

fn files_open_as_they_do_in_a_chat(system: System, cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(system, &["photo.png", "page.html", "tool.sh"], cx);
    screen.double_click(files, there("photo.png"));
    let opened = screen.cx.opened_path().expect("用預設程式打開");
    assert_eq!(
        opened.file_name().and_then(|it| it.to_str()),
        Some("photo.png")
    );

    screen.double_click(files, there("page.html"));
    let asked = "Open “page.html” in Your Browser?";
    assert!(screen.is_asked(files, asked));
    screen.answer(files, false);
    assert_eq!(screen.cx.opened_path(), Some(opened));
}

#[gpui_kit::test]
fn files_open_as_they_do_in_a_chat_on_a_mac(cx: &mut TestAppContext) {
    files_open_as_they_do_in_a_chat(System::Mac, cx);
}

#[gpui_kit::test]
fn files_open_as_they_do_in_a_chat_on_windows(cx: &mut TestAppContext) {
    files_open_as_they_do_in_a_chat(System::Windows, cx);
}

#[gpui_kit::test]
fn what_cannot_be_shown_is_explained(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["shut/a.txt", "README.md"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .refuses(&there("shut"), "files_permission_denied");
    screen.double_click(files, there("shut"));
    assert!(screen.shows(
        files,
        "The host doesn’t have permission to read this folder."
    ));
    screen.click(files, "files-back");
    host.goes_offline();
    screen.settle();
    assert_eq!(
        banner(&mut screen, files, "files-offline"),
        "Studio Mac Is Offline This folder reloads when you reconnect."
    );
    assert!(has_row(&mut screen, files, "README.md"));
}

#[gpui_kit::test]
fn an_old_host_is_told_to_update(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.managed_files().is_too_old();
    computer.host.is_version("0.22.0");
    let mut screen = Screen::open_with(computer, System::Mac, support::Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let files = open_files(&mut screen);
    screen.click(files, "allow-files");
    assert!(screen.shows(files, "Update the Host Service to Manage Files"));
    let told = "The host service on Studio Mac is 0.22.0. This needs 0.24.0 or later.";
    assert!(screen.shows(files, told));
}

#[gpui_kit::test]
fn the_host_page_turns_files_off_again(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["README.md"], cx);
    screen.close(files);
    let settings = open_host_page(&mut screen);
    let door = |screen: &mut Screen| {
        let door = screen.find(settings, "open-files-page");
        door.label().map(str::to_owned)
    };
    let expected = "File Management, 1 allowed folder";
    assert_eq!(door(&mut screen).as_deref(), Some(expected));
    screen.click(settings, "open-files-page");
    assert!(screen.shows(settings, "~"));
    screen.click(settings, "manage-files");
    screen.click(settings, "leave-host");
    assert_eq!(door(&mut screen).as_deref(), Some("File Management, Off"));
    screen.click(settings, "open-files-page");
    let known = screen.cx.windows();
    screen.click(settings, "open-files-window");
    let files = screen.opened_since(&known).expect("檔案視窗");
    assert!(screen.shows(files, "File Management Isn’t On Yet"));
}

fn a_file_is_renamed_in_place(system: System, cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(system, &["draft.md", "taken.md"], cx);
    let host = screen.computer.host.clone();
    select(&mut screen, files, "draft.md");
    screen.press_in(files, rename_key(system));
    assert!(screen.shows(files, "New name for “draft.md”"));
    screen.write_in(files, "a/b");
    screen.press_in(files, "enter");
    let trouble = screen.find(files, "file-name-trouble");
    let told = trouble.label().expect("說明").to_owned();
    assert!(told.starts_with("You can’t use this name."), "{told}");
    let row = screen.find(files, there("draft.md")).bounds();
    assert!(row.bottom() <= trouble.bounds().top());
    screen.press_in(files, SELECT_ALL);
    screen.write_in(files, "taken.md");
    screen.press_in(files, "enter");
    let taken =
        "An item with this name already exists in this folder. What’s on the host hasn’t changed.";
    assert_eq!(banner(&mut screen, files, "file-name-trouble"), taken);
    assert!(!screen.has(files, "keep-both"));
    screen.press_in(files, SELECT_ALL);
    screen.write_in(files, "taken-2.md");
    screen.press_in(files, "enter");
    assert_eq!(
        host.managed_files().names_in(LEDGER),
        ["taken-2.md", "taken.md"]
    );

    select(&mut screen, files, "taken.md");
    screen.press_in(files, rename_key(system));
    screen.write_in(files, "other");
    screen.press_in(files, "escape");
    assert_eq!(
        host.managed_files().names_in(LEDGER),
        ["taken-2.md", "taken.md"]
    );
}

#[gpui_kit::test]
fn a_file_is_renamed_in_place_on_a_mac(cx: &mut TestAppContext) {
    a_file_is_renamed_in_place(System::Mac, cx);
}

#[gpui_kit::test]
fn a_file_is_renamed_in_place_on_windows(cx: &mut TestAppContext) {
    a_file_is_renamed_in_place(System::Windows, cx);
}

#[gpui_kit::test]
fn a_new_folder_is_named_at_once(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["README.md"], cx);
    screen.click(files, "new-folder");
    screen.write_in(files, "Exports");
    screen.press_in(files, "enter");
    let host = screen.computer.host.clone();
    assert_eq!(
        host.managed_files().names_in(LEDGER),
        ["Exports", "README.md"]
    );
}

fn deleting_asks_first(system: System, cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(system, &["a.txt", "b.txt"], cx);
    let host = screen.computer.host.clone();
    select(&mut screen, files, "a.txt");
    screen.press_in(files, delete_key(system));
    let told = "It will be permanently deleted from Studio Mac. You can’t get it back.";
    assert!(screen.is_asked(files, "Delete “a.txt”?"));
    assert!(screen.is_asked(files, told));
    if system == System::Mac {
        assert!(screen.panels.question().expect("問題").is_destructive);
    }
    screen.answer(files, false);
    assert_eq!(host.managed_files().names_in(LEDGER), ["a.txt", "b.txt"]);
    screen.press_in(files, delete_key(system));
    screen.answer(files, true);
    assert_eq!(host.managed_files().names_in(LEDGER), ["b.txt"]);
}

#[gpui_kit::test]
fn deleting_asks_first_on_a_mac(cx: &mut TestAppContext) {
    deleting_asks_first(System::Mac, cx);
}

#[gpui_kit::test]
fn deleting_asks_first_on_windows(cx: &mut TestAppContext) {
    deleting_asks_first(System::Windows, cx);
}

#[gpui_kit::test]
fn the_delete_key_edits_text_while_searching(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Windows, &["a.txt"], cx);
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "ctrl-f");
    screen.press_in(files, "delete");
    assert!(!screen.is_asked(files, "Delete “a.txt”?"));
}

#[gpui_kit::test]
fn what_was_not_deleted_is_listed(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt", "b.txt", "c.txt"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .refuses(&there("b.txt"), "files_permission_denied");
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "cmd-a");
    screen.press_in(files, "cmd-backspace");
    screen.answer(files, true);
    assert_eq!(host.managed_files().names_in(LEDGER), ["b.txt"]);
    assert!(screen.shows(files, "“b.txt” Wasn’t Deleted"));
    assert!(screen.shows(files, "The other 2 were deleted."));
    host.managed_files().accepts(&there("b.txt"));
    screen.click(files, "close-outcome");
    assert!(!screen.shows(files, "“b.txt” Wasn’t Deleted"));
    assert_eq!(host.managed_files().names_in(LEDGER), ["b.txt"]);

    host.managed_files()
        .refuses(&there("b.txt"), "files_permission_denied");
    select(&mut screen, files, "b.txt");
    screen.press_in(files, "cmd-backspace");
    screen.answer(files, true);
    host.managed_files().accepts(&there("b.txt"));
    strike(&mut screen, "enter");
    assert!(host.managed_files().names_in(LEDGER).is_empty());
}

#[gpui_kit::test]
fn the_rest_cannot_be_tried_again_until_the_host_is_back(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["b.txt"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .refuses(&there("b.txt"), "files_permission_denied");
    select(&mut screen, files, "b.txt");
    screen.press_in(files, "cmd-backspace");
    screen.answer(files, true);
    host.managed_files().accepts(&there("b.txt"));
    let offline = "Studio Mac is offline. Try again when it’s back online.";
    let is_off = |screen: &mut Screen| screen.find(files, "try-files-again").disabled();
    assert_ne!(is_off(&mut screen), Some(true));
    assert!(!screen.shows(files, offline));

    host.goes_offline();
    screen.settle();
    assert_eq!(is_off(&mut screen), Some(true));
    assert!(screen.shows(files, offline));
    strike(&mut screen, "enter");
    assert!(screen.shows(files, "“b.txt” Wasn’t Deleted"));

    host.comes_back();
    screen.computer.wait(Duration::from_secs(150));
    screen.settle();
    assert_ne!(is_off(&mut screen), Some(true));
    assert!(!screen.shows(files, offline));
    assert_eq!(host.managed_files().names_in(LEDGER), ["b.txt"]);
    strike(&mut screen, "enter");
    assert!(host.managed_files().names_in(LEDGER).is_empty());
}

fn becomes_read_only(screen: &mut Screen) {
    let host = screen.computer.host.clone();
    host.terminal().is_read_only();
    host.goes_offline();
    screen.settle();
    host.comes_back();
    screen.computer.wait(Duration::from_secs(150));
    screen.settle();
}

#[gpui_kit::test]
fn the_rest_cannot_be_tried_again_once_the_pairing_is_read_only(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["b.txt"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .refuses(&there("b.txt"), "files_permission_denied");
    select(&mut screen, files, "b.txt");
    screen.press_in(files, "cmd-backspace");
    screen.answer(files, true);
    host.managed_files().accepts(&there("b.txt"));
    becomes_read_only(&mut screen);
    let again = screen.find(files, "try-files-again");
    assert_eq!(again.disabled(), Some(true));
    let told = "This computer can only view this host, so it can’t try again.";
    assert!(screen.shows(files, told));
    strike(&mut screen, "enter");
    assert!(screen.shows(files, "“b.txt” Wasn’t Deleted"));
    assert_eq!(host.managed_files().names_in(LEDGER), ["b.txt"]);
}

#[gpui_kit::test]
fn a_file_moves_to_the_folder_that_was_picked(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt", "Exports/old.csv"], cx);
    let host = screen.computer.host.clone();
    select(&mut screen, files, "a.txt");
    screen.choose("Move To…");
    assert!(screen.shows(files, "Move “a.txt” To"));
    assert!(screen.is_painted(files, "destinations", 0xFF_FF_FF));
    screen.click_label(files, "Exports");
    screen.click(files, "place-here");
    assert_eq!(host.managed_files().names_in(LEDGER), ["Exports"]);
    assert_eq!(
        host.managed_files().names_in(&there("Exports")),
        ["a.txt", "old.csv"]
    );
}

fn a_dropped_file_with_a_known_name_asks(system: System, cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(system, &["report.csv"], cx);
    let host = screen.computer.host.clone();
    let report = on_this_computer(&screen, "report.csv", "new");
    drop_on(&mut screen, files, "files".into(), vec![report.clone()]);
    assert!(screen.shows(files, "“report.csv” Is Already in “ledger”"));
    assert!(screen.shows(files, "The new item will be named “report (1).csv”."));
    strike(&mut screen, "enter");
    assert_eq!(
        host.managed_files().names_in(LEDGER),
        ["report (1).csv", "report.csv"]
    );
    let there_now = |name: &str| host.managed_files().contents(&there(name));
    assert_eq!(there_now("report.csv").as_deref(), Some("report.csv"));

    move_pointer(&mut screen, files);
    drop_on(&mut screen, files, "files".into(), vec![report.clone()]);
    screen.click(files, "skip-file");
    assert_eq!(host.managed_files().names_in(LEDGER).len(), 2);

    drop_on(&mut screen, files, "files".into(), vec![report]);
    screen.click(files, "replace-file");
    assert_eq!(there_now("report.csv").as_deref(), Some("new"));
}

#[gpui_kit::test]
fn a_dropped_file_with_a_known_name_asks_on_a_mac(cx: &mut TestAppContext) {
    a_dropped_file_with_a_known_name_asks(System::Mac, cx);
}

#[gpui_kit::test]
fn a_dropped_file_with_a_known_name_asks_on_windows(cx: &mut TestAppContext) {
    a_dropped_file_with_a_known_name_asks(System::Windows, cx);
}

#[gpui_kit::test]
fn enter_never_replaces_the_next_file_either(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.csv", "b.csv"], cx);
    let host = screen.computer.host.clone();
    let dropped = ["a.csv", "b.csv"].map(|name| on_this_computer(&screen, name, "new"));
    drop_on(&mut screen, files, "files".into(), dropped.into());
    screen.click(files, "replace-file");
    strike(&mut screen, "enter");
    assert_eq!(
        host.managed_files().names_in(LEDGER),
        ["a.csv", "b (1).csv", "b.csv"]
    );
    let there_now = |name: &str| host.managed_files().contents(&there(name));
    assert_eq!(there_now("a.csv").as_deref(), Some("new"));
    assert_eq!(there_now("b.csv").as_deref(), Some("b.csv"));
}

#[gpui_kit::test]
fn files_dropped_on_a_folder_go_inside_it(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["Exports/old.csv", "a.txt"], cx);
    let host = screen.computer.host.clone();
    let report = on_this_computer(&screen, "report.csv", "1");
    drop_on(&mut screen, files, there("Exports"), vec![report]);
    assert_eq!(
        host.managed_files().names_in(&there("Exports")),
        ["old.csv", "report.csv"]
    );
}

#[gpui_kit::test]
fn a_download_goes_where_it_was_told_and_can_be_cancelled(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    let host = screen.computer.host.clone();
    let into = screen.computer.folder().join("chosen");
    std::fs::create_dir_all(&into).expect("資料夾");
    select(&mut screen, files, "a.txt");
    host.holds("files.download");
    screen.choose("Download…");
    let chosen = into.clone();
    screen.cx.simulate_path_prompt_response(|options| {
        assert!(options.directories && !options.files);
        Some(vec![chosen])
    });
    screen.settle();
    let transfers = screen.find(files, "transfers");
    assert_eq!(transfers.label(), Some("Transferring 1 item"));
    screen.click(files, "transfers");
    assert!(screen.has(files, ("cancel-transfer", 0_usize)));
    screen.click(files, ("cancel-transfer", 0_usize));
    host.answers_again("files.download");
    screen.settle();
    assert_eq!(std::fs::read_dir(&into).expect("資料夾").count(), 0);

    screen.choose("Download…");
    let chosen = into.clone();
    screen
        .cx
        .simulate_path_prompt_response(|_| Some(vec![chosen]));
    screen.settle();
    let saved = std::fs::read_to_string(into.join("a.txt"));
    assert_eq!(saved.expect("檔案"), "a.txt");
}

fn closing_while_transferring_asks(system: System, cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(system, &["a.txt"], cx);
    let host = screen.computer.host.clone();
    host.holds("folder.upload.start");
    let report = on_this_computer(&screen, "report.csv", "1");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    screen.close(files);
    assert!(screen.is_open(files));
    assert!(screen.is_asked(files, "Files Are Still Transferring (1)"));
    screen.answer(files, true);
    assert!(!screen.is_open(files));
    host.answers_again("folder.upload.start");
    screen.settle();
    assert_eq!(
        host.managed_files().names_in(LEDGER),
        ["a.txt", "report.csv"]
    );
}

#[gpui_kit::test]
fn closing_while_transferring_asks_on_a_mac(cx: &mut TestAppContext) {
    closing_while_transferring_asks(System::Mac, cx);
}

#[gpui_kit::test]
fn closing_while_transferring_asks_on_windows(cx: &mut TestAppContext) {
    closing_while_transferring_asks(System::Windows, cx);
}

#[gpui_kit::test]
fn quitting_says_it_stops_the_transfers(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    let main = screen.main;
    screen.computer.host.holds("folder.upload.start");
    let report = on_this_computer(&screen, "report.csv", "1");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    screen.choose("Quit Purrdr");
    let asked = screen.panels.question().expect("問題");
    assert_eq!(asked.title, "Quitting Purrdr Stops the Transfers");
    assert_eq!(asked.yes, "Quit and Stop");
    screen.answer(main, false);
    assert!(screen.is_open(files) && screen.is_open(main));
}

#[gpui_kit::test]
fn too_large_a_file_is_told_before_it_is_sent(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    let large = on_this_computer(&screen, "video.mov", "");
    let file = std::fs::File::options().write(true).open(&large);
    file.expect("檔案").set_len(200 * MIB + 1).expect("大小");
    drop_on(&mut screen, files, "files".into(), vec![large]);
    let asked = screen.panels.question().expect("問題");
    assert!(asked.title.contains("video.mov"), "{}", asked.title);
    assert!(asked.told.contains("over 50 MiB can’t"), "{}", asked.told);
    assert_eq!(asked.no, None);
    screen.answer(files, true);
    assert_eq!(
        screen.computer.host.managed_files().names_in(LEDGER),
        ["a.txt"]
    );
}

#[gpui_kit::test]
fn a_screen_reader_hears_the_files(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    let read = screen.read_by_screen_reader(files);
    assert!(read.iter().any(|label| label == "Files in ledger"));
    assert!(read.iter().any(|label| label.starts_with("a.txt, ")));
    for button in ["Back", "Forward", "New Folder", "Sort", "Search Folder"] {
        assert!(read.iter().any(|label| label == button), "{button}");
    }
}

fn is_off(screen: &mut Screen, files: AnyWindowHandle, id: &'static str) -> bool {
    screen.find(files, id).disabled() == Some(true)
}

#[gpui_kit::test]
fn the_same_name_question_waits_for_the_host_to_come_back(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["report.csv"], cx);
    let host = screen.computer.host.clone();
    let report = on_this_computer(&screen, "report.csv", "new");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    let offline = "Studio Mac is offline. Try again when it’s back online.";
    assert!(!screen.shows(files, offline));

    host.goes_offline();
    screen.settle();
    assert!(screen.shows(files, offline));
    assert!(is_off(&mut screen, files, "replace-file"));
    assert!(is_off(&mut screen, files, "keep-both"));
    assert!(!is_off(&mut screen, files, "cancel-placing"));
    assert!(screen.looks_the_same(files, "replace-file", "cancel-placing"));
    strike(&mut screen, "enter");
    assert!(screen.shows(files, "“report.csv” Is Already in “ledger”"));

    host.comes_back();
    screen.computer.wait(Duration::from_secs(150));
    screen.settle();
    assert_eq!(host.managed_files().names_in(LEDGER), ["report.csv"]);
    assert!(!screen.shows(files, offline));
    assert!(!is_off(&mut screen, files, "replace-file"));
    strike(&mut screen, "enter");
    assert_eq!(
        host.managed_files().names_in(LEDGER),
        ["report (1).csv", "report.csv"]
    );
}

#[gpui_kit::test]
fn what_may_have_been_done_is_not_counted_as_tried_again(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt", "b.txt", "c.txt"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .refuses(&there("b.txt"), "files_permission_denied");
    host.managed_files().says_nothing_about(&there("c.txt"));
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "cmd-a");
    screen.press_in(files, "cmd-backspace");
    screen.answer(files, true);
    let again = screen.find(files, "try-files-again");
    assert_eq!(again.label(), Some("Try 1 Again"));
    let told = "The connection dropped before the host replied. Purrdr won’t repeat it by itself. Check the files first.";
    assert!(screen.shows(files, told));
}

#[gpui_kit::test]
fn an_upload_that_may_have_arrived_is_not_sent_again(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    let host = screen.computer.host.clone();
    host.holds("folder.upload.chunk");
    let report = on_this_computer(&screen, "report.csv", "1");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    host.goes_offline();
    screen.settle();
    host.answers_again("folder.upload.chunk");
    host.comes_back();
    screen.computer.wait(Duration::from_secs(150));
    screen.settle();
    screen.click(files, "transfers");
    assert!(screen.shows(files, "report.csv, Not sure it finished"));
    assert!(screen.shows(files, "Didn’t Finish (1)"));
    assert!(!screen.has(files, "try-transfers-again"));
    let told =
        "Purrdr won’t resend anything that may have finished. Check the folder on the host first.";
    assert!(screen.shows(files, told));
}

fn a_folder(screen: &Screen, name: &str) -> PathBuf {
    let folder = screen.computer.folder().join("mine").join(name);
    std::fs::create_dir_all(&folder).expect("資料夾");
    std::fs::write(folder.join("1.txt"), "one").expect("檔案");
    folder
}

#[gpui_kit::test]
fn a_folder_that_was_cut_off_says_a_part_may_be_left(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    screen.computer.host.holds("folder.upload.start");
    let photos = a_folder(&screen, "Photos");
    drop_on(&mut screen, files, "files".into(), vec![photos]);
    screen.close(files);
    let asked = screen.panels.question().expect("問題");
    let part = "If you cancel, part of a folder may stay on the host.";
    assert!(asked.told.ends_with(part), "{}", asked.told);
}

#[gpui_kit::test]
fn quitting_while_a_folder_goes_up_says_a_part_may_be_left(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    screen.computer.host.holds("folder.upload.start");
    let photos = a_folder(&screen, "Photos");
    drop_on(&mut screen, files, "files".into(), vec![photos]);
    screen.choose("Quit Purrdr");
    let asked = screen.panels.question().expect("問題");
    assert_eq!(
        asked.told,
        "Items not finished: 1. Unfinished files aren’t kept, but part of a folder may stay on the host."
    );
}

#[gpui_kit::test]
fn a_cancelled_folder_says_a_part_may_be_left(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    screen.computer.host.holds("folder.upload.start");
    let photos = a_folder(&screen, "Photos");
    drop_on(&mut screen, files, "files".into(), vec![photos]);
    screen.click(files, "transfers");
    screen.click(files, ("cancel-transfer", 0_usize));
    assert!(screen.shows(
        files,
        "The upload was interrupted. Part of the folder may be left on the host."
    ));
    assert!(!screen.shows(
        files,
        "The upload was interrupted. No files were left on the host."
    ));
}

fn a_whole_folder_goes_up(cx: &mut TestAppContext) -> (Screen<'_>, AnyWindowHandle) {
    let computer = Computer::new();
    let host = computer.host.clone();
    host.managed_files().takes_whole_folders();
    host.managed_files().has_file(&there("a.txt"), "a");
    let mut screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let files = open_files(&mut screen);
    screen.click(files, "allow-files");
    screen.double_click(files, LEDGER.to_owned());
    screen.computer.host.holds("folder.upload.start");
    let photos = a_folder(&screen, "Photos");
    drop_on(&mut screen, files, "files".into(), vec![photos]);
    (screen, files)
}

#[gpui_kit::test]
fn a_whole_folder_that_was_cut_off_says_nothing_was_left(cx: &mut TestAppContext) {
    let (mut screen, files) = a_whole_folder_goes_up(cx);
    let host = screen.computer.host.clone();
    host.goes_offline();
    screen.computer.wait(Duration::from_secs(200));
    screen.settle();
    host.answers_again("folder.upload.start");
    host.comes_back();
    screen.computer.finish_retries();
    screen.settle();
    screen.computer.wait(Duration::from_secs(30));
    screen.settle();
    if !screen.has(files, "clear-failed-transfers") {
        screen.click(files, "transfers");
    }
    let nothing = "The upload was interrupted. No files were left on the host.";
    let part = "The upload was interrupted. Part of the folder may be left on the host.";
    assert!(screen.shows(files, nothing));
    assert!(!screen.shows(files, part));
}

#[gpui_kit::test]
fn closing_while_a_whole_folder_goes_up_does_not_warn_about_parts(cx: &mut TestAppContext) {
    let (mut screen, files) = a_whole_folder_goes_up(cx);
    screen.close(files);
    let asked = screen.panels.question().expect("問題");
    assert!(!asked.told.contains("part of a folder"), "{}", asked.told);
}

#[gpui_kit::test]
fn a_file_the_host_is_using_says_so(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["b.txt"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .refuses(&there("b.txt"), "files_in_use");
    select(&mut screen, files, "b.txt");
    screen.press_in(files, "cmd-backspace");
    screen.answer(files, true);
    let read = screen.read_by_screen_reader(files);
    let told = "In use by another program";
    assert!(read.iter().any(|text| text.contains(told)), "{read:?}");
}

#[gpui_kit::test]
fn a_name_the_host_does_not_allow_is_explained(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["b.txt"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .does_not_allow_the_name(&there("b.txt"));
    select(&mut screen, files, "b.txt");
    screen.press_in(files, rename_key(System::Mac));
    screen.press_in(files, SELECT_ALL);
    screen.write_in(files, "aux");
    screen.press_in(files, "enter");
    let told = banner(&mut screen, files, "file-name-trouble");
    assert!(told.starts_with("You can’t use this name."), "{told}");
}

#[gpui_kit::test]
fn a_file_kept_next_to_another_tells_its_new_name(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["report.csv"], cx);
    let report = on_this_computer(&screen, "report.csv", "1");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    screen.click(files, "keep-both");
    screen.click(files, "transfers");
    let told = "A file with this name exists, so it was saved as “report (1).csv”., Uploaded";
    assert!(screen.shows(files, told));
    assert!(screen.shows(files, "Uploaded 1 file · 1 byte"));
}

fn file_menu(screen: &mut Screen) -> Vec<String> {
    let menus = screen.cx.update(|cx| cx.get_menus()).expect("選單列");
    let mut menus = menus.into_iter().filter(|menu| menu.name == "File");
    let items = menus.next().expect("檔案選單").items.into_iter();
    let names = items.map(|item| match item {
        OwnedMenuItem::Action { name, .. } => name,
        OwnedMenuItem::Submenu(menu) => menu.name.to_string(),
        _ => "-".to_owned(),
    });
    names.collect()
}

#[gpui_kit::test]
fn the_file_menu_lists_what_opens_a_file_first(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.pdf", "b.pdf"], cx);
    select(&mut screen, files, "a.pdf");
    let menu = file_menu(&mut screen);
    let first = menu.iter().position(|name| name == "Open").expect("打開");
    let of_files = [
        "Open",
        "Quick Look",
        "Download…",
        "-",
        "New Folder",
        "Upload File…",
        "Move To…",
        "Copy To…",
        "Rename",
        "Delete…",
    ];
    assert_eq!(menu[first..first + of_files.len()], of_files);
    screen.press_in(files, "cmd-a");
    assert!(screen.can_choose("Quick Look"));
}

#[gpui_kit::test]
fn a_narrow_window_leaves_room_for_the_files(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.pdf"], cx);
    let resize = |screen: &mut Screen, width: f32| {
        screen
            .cx
            .simulate_window_resize(files, size(px(width), px(560.)));
        screen.cx.run_until_parked();
    };
    resize(&mut screen, 1080.);
    assert!(screen.has(files, "cannot-find-folder"));
    resize(&mut screen, 740.);
    assert!(!screen.has(files, "cannot-find-folder"));
    assert!(screen.has(files, "search-files"));
    resize(&mut screen, 568.);
    assert!(!screen.has(files, "search-files"));
    screen.click(files, "show-file-search");
    screen.write_in(files, "a");
    assert!(screen.has(files, "search-files"));
    screen.press_in(files, SELECT_ALL);
    screen.press_in(files, "backspace");
    select(&mut screen, files, "a.pdf");
    assert!(!screen.has(files, "search-files"));
    screen.press_in(files, "cmd-f");
    assert!(screen.has(files, "search-files"));
}

#[gpui_kit::test]
fn deleting_a_few_files_names_them(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt", "b.txt"], cx);
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "cmd-a");
    screen.press_in(files, "cmd-backspace");
    assert!(screen.is_asked(files, "Delete These 2 Files?"));
    let told = "“a.txt” and “b.txt” will be permanently deleted from Studio Mac. You can’t get deleted files back.";
    assert!(screen.is_asked(files, told));
}

#[gpui_kit::test]
fn protected_files_are_told_in_the_window(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["keys/id"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .refuses(&there("keys"), "files_protected");
    select(&mut screen, files, "keys");
    screen.press_in(files, "cmd-backspace");
    assert_eq!(screen.panels.question(), None);
    assert_eq!(
        banner(&mut screen, files, "files-protected"),
        "Can’t Delete “keys” It contains protected files such as keys or passwords. Nothing was deleted."
    );
    screen.click(files, "dismiss-protected");
    assert!(!screen.has(files, "files-protected"));
}

#[gpui_kit::test]
fn a_delete_that_may_have_finished_says_what_it_was(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    let host = screen.computer.host.clone();
    host.managed_files().says_nothing_about(&there("a.txt"));
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "cmd-backspace");
    screen.answer(files, true);
    assert!(screen.is_asked(files, "Not Sure the Delete Finished"));
}

#[gpui_kit::test]
fn transfers_are_between_sorting_and_searching(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    screen.computer.host.holds("folder.upload.start");
    let photos = ["Photos", "Videos", "Scans"].map(|name| a_folder(&screen, name));
    drop_on(&mut screen, files, "files".into(), photos.into());
    let at = |screen: &mut Screen, id: &'static str| screen.find(files, id).bounds();
    let transfers = at(&mut screen, "transfers");
    assert!(at(&mut screen, "sort-files").right() <= transfers.left());
    assert!(transfers.right() <= at(&mut screen, "search-files").left());
    screen.click(files, "transfers");
    assert!(screen.shows(files, "Scans (folder), Waiting · 1 file"));
}

#[gpui_kit::test]
fn both_folders_of_the_same_name_say_how_much_they_hold(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["Photos/a", "Photos/b"], cx);
    let photos = a_folder(&screen, "Photos");
    drop_on(&mut screen, files, "files".into(), vec![photos]);
    let read = screen.read_by_screen_reader(files);
    let has = |start: &str, item: &str| {
        let mut read = read.iter();
        read.any(|label| label.starts_with(start) && label.contains(item))
    };
    assert!(has("On the Host, ", "2 items"), "{read:?}");
    assert!(has("To Upload, ", "1 item"), "{read:?}");
    for card in ["On the Host", "To Upload"] {
        assert!(screen.has_edge(files, card), "{card}");
    }
    assert!(screen.looks_the_same(files, "replace-file", "skip-file"));
    screen.click(files, "replace-file");
    assert_eq!(
        banner(&mut screen, files, "files-done"),
        "Uploaded 1 item Replaced 1, kept both for 0, skipped 0."
    );
}

#[gpui_kit::test]
fn a_file_that_was_not_replaced_says_the_old_one_is_still_there(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["report.csv"], cx);
    let host = screen.computer.host.clone();
    host.refuses("folder.upload.start", "internal_error");
    let report = on_this_computer(&screen, "report.csv", "new");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    screen.click(files, "replace-file");
    screen.click(files, "transfers");
    assert!(screen.shows(files, "“report.csv” Wasn’t Replaced"));
    assert!(screen.shows(files, "What’s on the host hasn’t changed."));
    let again = screen.find(files, "try-transfers-again");
    assert_eq!(again.label(), Some("Try Again"));
}

#[gpui_kit::test]
fn a_program_has_no_quick_look_in_the_menu(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["setup.pkg", "help.chm", "a.pdf"], cx);
    let quick_look = "Quick Look".to_owned();
    assert!(!menu_on(&mut screen, files, "setup.pkg").contains(&quick_look));
    assert!(!screen.can_choose("Quick Look"));
    assert!(!menu_on(&mut screen, files, "help.chm").contains(&quick_look));
    assert!(menu_on(&mut screen, files, "a.pdf").contains(&quick_look));
    assert!(screen.can_choose("Quick Look"));

    screen.double_click(files, there("help.chm"));
    let asked = screen.panels.question().expect("問題");
    assert_eq!(asked.title, "“help.chm” Can Only Be Saved");
    assert!(
        asked
            .told
            .starts_with("Purrdr doesn’t recognize this kind of file")
    );
}

#[gpui_kit::test]
fn a_read_only_pairing_on_windows_is_told_to_use_download(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.terminal().is_read_only();
    let mut screen = Screen::open_with(computer, System::Windows, support::Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let files = open_files(&mut screen);
    screen.click(files, "allow-files");
    let report = on_this_computer(&screen, "report.csv", "1");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    assert_eq!(
        banner(&mut screen, files, "files-read-only"),
        "This computer is paired as read-only and can’t upload. You can still use Download… to save files."
    );
}

#[gpui_kit::test]
fn a_narrow_window_on_windows_shows_searching_as_a_button(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Windows, &["a.pdf"], cx);
    let narrow = size(px(568.), px(560.));
    screen.cx.simulate_window_resize(files, narrow);
    screen.cx.run_until_parked();
    assert!(!screen.has(files, "search-files"));
    screen.click(files, "show-file-search");
    screen.write_in(files, "a");
    assert!(screen.has(files, "search-files"));
}

#[gpui_kit::test]
fn deleting_a_few_files_names_them_in_chinese(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    let mut screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    for name in ["a.txt", "b.txt"] {
        host.managed_files().has_file(&there(name), name);
    }
    let files = open_files(&mut screen);
    screen.click(files, "allow-files");
    screen.double_click(files, LEDGER.to_owned());
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "cmd-a");
    screen.press_in(files, "cmd-backspace");
    assert!(screen.is_asked(files, "要刪除這 2 個檔案嗎？"));
    let told = "「a.txt」與「b.txt」會從 Studio Mac 永久刪除。刪除的檔案無法復原。";
    assert!(screen.is_asked(files, told));
    screen.answer(files, false);
}

#[gpui_kit::test]
fn what_was_not_downloaded_is_counted(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt", "b.txt"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .refuses(&there("b.txt"), "files_permission_denied");
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "cmd-a");
    screen.choose("Download…");
    let into = screen.computer.folder().join("chosen");
    std::fs::create_dir_all(&into).expect("資料夾");
    screen
        .cx
        .simulate_path_prompt_response(|_| Some(vec![into]));
    screen.settle();
    if !screen.has(files, "clear-failed-transfers") {
        screen.click(files, "transfers");
    }
    assert!(screen.shows(files, "1 of 2 Files Wasn’t Downloaded"));
}

#[gpui_kit::test]
fn deleting_a_folder_with_a_file_tells_how_much_is_lost(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["src/1", "src/2", "a.txt"], cx);
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "cmd-a");
    screen.press_in(files, "cmd-backspace");
    let asked = screen.panels.question().expect("問題");
    assert_eq!(asked.title, "Delete These 2 Items?");
    assert_eq!(
        asked.told,
        "Files deleted from Studio Mac right away: 3. You can’t undo it."
    );
}

#[gpui_kit::test]
fn protected_files_do_not_hold_up_other_questions(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["keys/id", "report.csv"], cx);
    let host = screen.computer.host.clone();
    host.managed_files()
        .refuses(&there("keys"), "files_protected");
    select(&mut screen, files, "keys");
    screen.press_in(files, "cmd-backspace");
    assert!(screen.has(files, "files-protected"));
    let report = on_this_computer(&screen, "report.csv", "new");
    move_pointer(&mut screen, files);
    drop_on(&mut screen, files, "files".into(), vec![report]);
    assert!(!screen.has(files, "files-protected"));
    screen.click(files, "keep-both");
    assert_eq!(host.managed_files().names_in(LEDGER).len(), 3);
}

#[gpui_kit::test]
fn a_search_stays_open_while_it_is_emptied(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.pdf"], cx);
    let narrow = size(px(568.), px(560.));
    screen.cx.simulate_window_resize(files, narrow);
    screen.cx.run_until_parked();
    screen.click(files, "show-file-search");
    screen.write_in(files, "a");
    select(&mut screen, files, "a.pdf");
    screen.click(files, "search-files");
    screen.press_in(files, SELECT_ALL);
    screen.press_in(files, "backspace");
    assert!(screen.has(files, "search-files"));
}

#[gpui_kit::test]
fn an_upload_is_not_tried_again_once_the_pairing_is_read_only(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    let host = screen.computer.host.clone();
    host.refuses("folder.upload.start", "internal_error");
    let report = on_this_computer(&screen, "report.csv", "new");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    becomes_read_only(&mut screen);
    if !screen.has(files, "try-transfers-again") {
        screen.click(files, "transfers");
    }
    let again = screen.find(files, "try-transfers-again");
    assert_eq!(again.disabled(), Some(true));
}

#[gpui_kit::test]
fn skipping_everything_does_not_say_something_was_uploaded(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["report.csv"], cx);
    let report = on_this_computer(&screen, "report.csv", "new");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    screen.click(files, "skip-file");
    assert_eq!(
        banner(&mut screen, files, "files-done"),
        "Replaced 0, kept both for 0, skipped 1."
    );
}

#[gpui_kit::test]
fn a_narrow_window_still_leads_to_every_allowed_folder(cx: &mut TestAppContext) {
    let computer = Computer::new();
    computer.host.managed_files().allows("/srv/reports");
    let mut screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let files = open_files(&mut screen);
    screen.click(files, "allow-files");
    assert!(!screen.has(files, "switch-allowed-folder"));
    let narrow = size(px(600.), px(560.));
    screen.cx.simulate_window_resize(files, narrow);
    screen.cx.run_until_parked();
    screen.click(files, "switch-allowed-folder");
    screen.pick(files, "reports");
    let switch = screen.find(files, "switch-allowed-folder");
    assert_eq!(switch.label(), Some("Allowed Folders: reports"));
}

#[gpui_kit::test]
fn a_folder_that_was_not_deleted_may_have_lost_some_files(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["src/1", "src/2", "a.txt"], cx);
    let host = screen.computer.host.clone();
    let told = "Some of what was in the folder may already be deleted.";
    select(&mut screen, files, "src");
    screen.press_in(files, "cmd-backspace");
    host.managed_files()
        .refuses(&there("src"), "files_permission_denied");
    screen.answer(files, true);
    assert!(screen.shows(files, "“src” Wasn’t Deleted"));
    assert!(screen.shows(files, told));
    assert!(!screen.shows(files, "What’s on the host hasn’t changed."));
    screen.click(files, "close-outcome");

    host.managed_files()
        .refuses(&there("a.txt"), "files_permission_denied");
    select(&mut screen, files, "a.txt");
    screen.press_in(files, "cmd-backspace");
    screen.answer(files, true);
    assert!(screen.shows(files, "What’s on the host hasn’t changed."));
    assert!(!screen.shows(files, told));
}

#[gpui_kit::test]
fn a_skipped_file_is_not_counted_as_uploaded(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["report.csv"], cx);
    let both = ["report.csv", "new.csv"].map(|name| on_this_computer(&screen, name, "new"));
    drop_on(&mut screen, files, "files".into(), both.into());
    screen.click(files, "skip-file");
    if !screen.has(files, "clear-transfers") {
        screen.click(files, "transfers");
    }
    assert!(screen.shows(files, "Uploaded 1 file · 3 bytes"));
    assert!(screen.shows(files, "new.csv, Uploaded"));
    assert!(!screen.shows(files, "report.csv, Uploaded"));
}

#[gpui_kit::test]
fn only_downloads_are_tried_again_once_the_pairing_is_read_only(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    let host = screen.computer.host.clone();
    host.refuses("folder.upload.start", "internal_error");
    let report = on_this_computer(&screen, "report.csv", "new");
    drop_on(&mut screen, files, "files".into(), vec![report]);
    host.managed_files()
        .refuses(&there("a.txt"), "files_permission_denied");
    select(&mut screen, files, "a.txt");
    screen.choose("Download…");
    let into = screen.computer.folder().join("chosen");
    std::fs::create_dir_all(&into).expect("資料夾");
    screen
        .cx
        .simulate_path_prompt_response(|_| Some(vec![into]));
    screen.settle();
    becomes_read_only(&mut screen);
    if !screen.has(files, "try-transfers-again") {
        screen.click(files, "transfers");
    }
    let again = screen.find(files, "try-transfers-again");
    assert_ne!(again.disabled(), Some(true));
    assert_eq!(again.label(), Some("Try Again"));
    let told = "This computer can only view this host, so uploads can’t be tried again.";
    assert!(screen.shows(files, told));
    host.managed_files().accepts(&there("a.txt"));
    screen.click(files, "try-transfers-again");
    assert!(screen.shows(files, "a.txt, Downloaded"));
}

fn deletes_part_of_out(screen: &mut Screen, files: AnyWindowHandle, kept: &[&str], tells: bool) {
    let kept: Vec<_> = kept.iter().map(|path| there(path)).collect();
    let kept: Vec<_> = kept.iter().map(String::as_str).collect();
    let host = screen.computer.host.clone();
    let managed = host.managed_files();
    managed.deletes_all_but(&there("out"), &kept, tells);
    select(screen, files, "out");
    screen.press_in(files, delete_key(screen.system));
    screen.answer(files, true);
}

const OUT: [&str; 5] = [
    "out/a.js",
    "out/b.js",
    "out/lib/c.js",
    "out/lib/d.js",
    "z.txt",
];

#[gpui_kit::test]
fn a_partly_deleted_folder_counts_and_can_go_on(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &OUT, cx);
    deletes_part_of_out(&mut screen, files, &["out/lib/c.js"], true);
    assert!(screen.shows(files, "Not Everything in “out” Was Deleted"));
    let told = "3 files were deleted. 1 file and 1 folder are still on the host.";
    assert!(screen.shows(files, told));
    assert!(screen.shows(files, "Continue Deleting"));
    let host = screen.computer.host.clone();
    host.managed_files().deletes_everything();
    strike(&mut screen, "enter");
    assert!(!screen.has(files, "close-outcome"));
    assert_eq!(host.managed_files().names_in(LEDGER), ["out", "z.txt"]);

    deletes_part_of_out(&mut screen, files, &["out/lib/c.js"], true);
    host.managed_files().deletes_everything();
    for _ in 0..4 {
        if screen.find(files, "try-files-again").focused() == Some(true) {
            break;
        }
        screen.press_in(files, "tab");
    }
    strike(&mut screen, "enter");
    assert_eq!(host.managed_files().names_in(LEDGER), ["z.txt"]);
}

#[gpui_kit::test]
fn a_partly_deleted_folder_is_told_in_chinese(cx: &mut TestAppContext) {
    let computer = Computer::new();
    let chinese = LanguageChoice::Fixed(Language::TraditionalChinese);
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(chinese));
    let mut screen = Screen::open_with(computer, System::Mac, Notices::default(), cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    for name in OUT {
        let host = screen.computer.host.clone();
        host.managed_files().has_file(&there(name), name);
    }
    let files = open_files(&mut screen);
    screen.click(files, "allow-files");
    screen.double_click(files, LEDGER.to_owned());
    deletes_part_of_out(&mut screen, files, &["out/lib/c.js"], true);
    assert!(screen.shows(files, "「out」沒有全部刪除"));
    let told = "已刪除 3 個檔案，還有 1 個檔案與 1 個資料夾留在主機上。";
    assert!(screen.shows(files, told));
    assert!(screen.shows(files, "繼續刪除"));
}

#[gpui_kit::test]
fn what_is_left_of_a_folder_is_only_told_when_it_is_known(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &OUT, cx);
    deletes_part_of_out(&mut screen, files, &["out/lib/c.js"], false);
    let told = "3 files were deleted. Purrdr can’t tell how much is still on the host.";
    assert!(screen.shows(files, told));
    screen.click(files, "close-outcome");
    deletes_part_of_out(&mut screen, files, &[], true);
    let told = "1 file and 1 folder were deleted. Only the empty folder is still on the host.";
    assert!(screen.shows(files, told));
}

#[gpui_kit::test]
fn deleting_cannot_go_on_while_the_host_is_away(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &OUT, cx);
    deletes_part_of_out(&mut screen, files, &["out/lib/c.js"], true);
    let host = screen.computer.host.clone();
    host.goes_offline();
    screen.settle();
    let again = screen.find(files, "try-files-again");
    assert_eq!(again.disabled(), Some(true));
    assert!(screen.looks_the_same(files, "try-files-again", "close-outcome"));
    let offline = "Studio Mac is offline. Try again when it’s back online.";
    assert!(screen.shows(files, offline));
}

#[gpui_kit::test]
fn several_items_tell_how_much_of_each_folder_went(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &OUT, cx);
    let host = screen.computer.host.clone();
    let managed = host.managed_files();
    managed.deletes_all_but(&there("out"), &[&there("out/lib/c.js")], true);
    select(&mut screen, files, "z.txt");
    screen.press_in(files, "cmd-a");
    screen.press_in(files, "cmd-backspace");
    screen.answer(files, true);
    let heard = screen.read_by_screen_reader(files).join("\n");
    let told = "3 files were deleted. 1 file and 1 folder are still on the host.";
    assert!(heard.contains(told), "{heard}");
    assert!(screen.shows(files, "The other one was deleted."));
    assert!(screen.shows(files, "Continue Deleting"));
    managed.deletes_everything();
    strike(&mut screen, "enter");
    assert!(!screen.has(files, "close-outcome"));
    assert_eq!(managed.names_in(LEDGER), ["out"]);
}

#[gpui_kit::test]
fn going_on_without_getting_further_does_not_say_nothing_changed(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &OUT, cx);
    deletes_part_of_out(&mut screen, files, &["out/lib/c.js"], true);
    screen.click(files, "try-files-again");
    let told = "3 files were deleted. 1 file and 1 folder are still on the host.";
    assert!(screen.shows(files, told));
    assert!(screen.shows(files, "Continue Deleting"));
    assert!(!screen.shows(files, "What’s on the host hasn’t changed."));
}

fn a_delete_agreed_to_too_late_says_why(system: System, cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(system, &["a.txt"], cx);
    let host = screen.computer.host.clone();
    select(&mut screen, files, "a.txt");
    screen.press_in(files, delete_key(system));
    becomes_read_only(&mut screen);
    screen.answer(files, true);
    assert!(screen.shows(files, "“a.txt” Wasn’t Deleted"));
    assert!(screen.shows(files, "What’s on the host hasn’t changed."));
    let told = "This computer can only view this host, so it can’t try again.";
    assert!(screen.shows(files, told));
    assert_eq!(host.managed_files().names_in(LEDGER), ["a.txt"]);
}

#[gpui_kit::test]
fn a_delete_agreed_to_too_late_says_why_on_macos(cx: &mut TestAppContext) {
    a_delete_agreed_to_too_late_says_why(System::Mac, cx);
}

#[gpui_kit::test]
fn a_delete_agreed_to_too_late_says_why_on_windows(cx: &mut TestAppContext) {
    a_delete_agreed_to_too_late_says_why(System::Windows, cx);
}

#[gpui_kit::test]
fn a_delete_agreed_to_while_offline_is_not_done_later(cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(System::Mac, &["a.txt"], cx);
    let host = screen.computer.host.clone();
    select(&mut screen, files, "a.txt");
    screen.press_in(files, delete_key(System::Mac));
    host.goes_offline();
    screen.settle();
    screen.answer(files, true);
    assert!(screen.shows(files, "“a.txt” Wasn’t Deleted"));
    host.comes_back();
    screen.computer.wait(Duration::from_secs(150));
    screen.settle();
    assert_eq!(host.managed_files().names_in(LEDGER), ["a.txt"]);
}

fn the_keyboard_moves_to_the_list_when_the_sidebar_goes(system: System, cx: &mut TestAppContext) {
    let (mut screen, files) = with_files(system, &["a.txt", "b.txt"], cx);
    select(&mut screen, files, "a.txt");
    let sidebar = ("allowed-folder", 0_usize);
    let is_there = tab_until(&mut screen, files, |window| {
        window.find(sidebar).focused() == Some(true)
    });
    assert!(is_there);
    let narrow = size(px(600.), px(560.));
    screen.cx.simulate_window_resize(files, narrow);
    screen.cx.run_until_parked();
    screen.settle();
    assert!(!screen.has(files, sidebar));
    screen.press_in(files, "down");
    assert!(is_selected(&mut screen, files, "b.txt"));
}

#[gpui_kit::test]
fn the_keyboard_moves_to_the_list_when_the_sidebar_goes_on_macos(cx: &mut TestAppContext) {
    the_keyboard_moves_to_the_list_when_the_sidebar_goes(System::Mac, cx);
}

#[gpui_kit::test]
fn the_keyboard_moves_to_the_list_when_the_sidebar_goes_on_windows(cx: &mut TestAppContext) {
    the_keyboard_moves_to_the_list_when_the_sidebar_goes(System::Windows, cx);
}
