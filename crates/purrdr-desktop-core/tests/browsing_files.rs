use purrdr_desktop_core::{
    Action, Area, FileOrder, FileSelect, FileSort, FilesAct, FilesQuestion, FilesTrouble,
    FolderName, OpenHow, Typed, WindowPlacement,
};
use support::Running;
use support::files::{LEDGER, there};

use crate::support;

#[test]
fn files_stay_closed_until_you_allow_them_for_that_host() {
    let mut running = Running::with_a_host();
    let host = running.host_id();
    running
        .managed_files()
        .has_file("/home/ada/notes.md", "hello");

    running.apply(Action::OpenFiles(host.clone()));
    assert!(!running.window().is_allowed);
    assert!(!running.state().may_manage_files(&host));
    assert!(running.window().items.is_empty());
    let allowed = running.window().allowed.folders.iter();
    let allowed: Vec<_> = allowed.map(|folder| folder.shown.as_str()).collect();
    assert_eq!(allowed, ["~"]);
    assert_eq!(running.computer.asked().get("files.list"), None);
    running.on_files(FilesAct::NewFolder);
    assert_eq!(running.managed_files().names_in("/home/ada"), ["notes.md"]);

    running.on_files(FilesAct::Allow);
    assert!(running.window().is_allowed);
    assert!(running.state().may_manage_files(&host));
    assert_eq!(running.listed(), ["notes.md"]);

    running.apply(Action::AllowFiles(host.clone(), false));
    assert!(!running.window().is_allowed);
    assert!(running.window().items.is_empty());
}

#[test]
fn the_choice_and_the_window_are_there_after_reopening() {
    let mut running = Running::with_files(&["README.md"]);
    let host = running.host_id();
    let placement = WindowPlacement {
        display: None,
        area: Area {
            x: 10.,
            y: 20.,
            width: 900.,
            height: 600.,
        },
        maximized: false,
    };
    running.apply(Action::PlaceFiles(host.clone(), placement.clone()));

    let mut running = running.reopen();
    assert!(running.state().may_manage_files(&host));
    assert_eq!(running.window().placement.as_ref(), Some(&placement));
    assert!(running.window().folder.is_some());

    running.apply(Action::CloseFiles(host.clone()));
    assert!(running.state().files_window(&host).is_none());
    let mut running = running.reopen();
    assert!(running.state().files_window(&host).is_none());
    running.apply(Action::OpenFiles(host.clone()));
    assert_eq!(running.window().placement.as_ref(), Some(&placement));
    running.apply(Action::OpenFiles(host));
    assert_eq!(running.state().files_windows.len(), 1);
}

#[test]
fn folders_lead_down_and_back_up() {
    let mut running = Running::with_files(&["Sources/main.swift", "README.md"]);
    running.on_files(FilesAct::Open(there("Sources")));
    assert_eq!(running.listed(), ["main.swift"]);
    let trail = running.window().trail.clone();
    let paths: Vec<_> = trail.iter().map(|step| step.path.as_str()).collect();
    assert_eq!(paths, ["/home/ada", LEDGER, "/home/ada/ledger/Sources"]);
    assert!(trail[0].name == FolderName::Home);

    running.on_files(FilesAct::GoUp);
    assert_eq!(running.window().folder.as_deref(), Some(LEDGER));
    assert!(running.window().selected.contains(&there("Sources")));
    running.on_files(FilesAct::GoBack);
    assert_eq!(running.listed(), ["main.swift"]);
    running.on_files(FilesAct::GoForward);
    assert_eq!(running.listed(), ["Sources", "README.md"]);

    running.on_files(FilesAct::Go("/home/ada".into()));
    assert!(!running.window().can_go_up);
    running.on_files(FilesAct::Go("/etc".into()));
    assert_eq!(running.window().folder.as_deref(), Some("/home/ada"));
}

#[test]
fn a_folder_can_be_sorted_and_searched() {
    let mut running = Running::with_files(&["b.txt", "a.txt", "large.csv"]);
    running
        .managed_files()
        .was_changed_at(&there("a.txt"), 1_000_000_000_000);
    running
        .managed_files()
        .was_changed_at(&there("b.txt"), 3_000_000_000_000);
    running
        .managed_files()
        .was_changed_at(&there("large.csv"), 2_000_000_000_000);
    running.on_files(FilesAct::Reload);
    assert_eq!(running.listed(), ["a.txt", "b.txt", "large.csv"]);

    let sorted = |by, descending| FilesAct::Sort(FileSort { by, descending });
    running.on_files(sorted(FileOrder::Modified, true));
    assert_eq!(running.listed(), ["b.txt", "large.csv", "a.txt"]);
    running.on_files(sorted(FileOrder::Size, true));
    assert_eq!(running.listed()[0], "large.csv");
    running.on_files(sorted(FileOrder::Name, true));
    assert_eq!(running.listed(), ["large.csv", "b.txt", "a.txt"]);

    running.on_files(FilesAct::Search(Typed::new("TXT")));
    assert_eq!(running.listed(), ["b.txt", "a.txt"]);
    assert_eq!(running.window().total, 3);
    running.on_files(FilesAct::Search(Typed::new("nothing")));
    assert!(running.listed().is_empty());
    running.on_files(FilesAct::Search(Typed::new("")));
    assert_eq!(running.listed().len(), 3);
}

#[test]
fn the_keyboard_and_pointer_select_like_a_file_list() {
    let mut running = Running::with_files(&["a", "b", "c", "d"]);
    let selected = |running: &Running| -> Vec<String> {
        let items = running.window().selected_items();
        items.iter().map(|item| item.name.clone()).collect()
    };
    running.select_file("b");
    running.on_files(FilesAct::Select(FileSelect::Extend(there("d"))));
    assert_eq!(selected(&running), ["b", "c", "d"]);
    running.on_files(FilesAct::Select(FileSelect::Toggle(there("c"))));
    assert_eq!(selected(&running), ["b", "d"]);
    running.on_files(FilesAct::Select(FileSelect::All));
    assert_eq!(selected(&running).len(), 4);
    running.on_files(FilesAct::Select(FileSelect::Named(Typed::new("c"))));
    assert_eq!(selected(&running), ["c"]);
    running.on_files(FilesAct::Select(FileSelect::Nothing));
    assert!(selected(&running).is_empty());
}

#[test]
fn opening_files_follows_the_same_rules_everywhere() {
    let mut running = Running::with_files(&["photo.png", "page.html", "setup.command", "notes.md"]);
    running.on_files(FilesAct::Open(there("photo.png")));
    let opened = running.desktop.take_files_to_open();
    assert_eq!(opened[0].how, OpenHow::DefaultProgram);
    assert_eq!(std::fs::read(&opened[0].path).unwrap(), b"photo.png");

    running.select_file("photo.png");
    running.on_files(FilesAct::QuickLook { can_preview: true });
    assert_eq!(
        running.desktop.take_files_to_open()[0].how,
        OpenHow::QuickLook
    );

    running.on_files(FilesAct::Open(there("page.html")));
    assert!(running.window().question == Some(FilesQuestion::OpenPage("page.html".into())));
    running.on_files(FilesAct::Answer(false));
    assert!(running.desktop.take_files_to_open().is_empty());
    running.on_files(FilesAct::Open(there("page.html")));
    running.on_files(FilesAct::Answer(true));
    assert_eq!(
        running.desktop.take_files_to_open()[0].how,
        OpenHow::Browser
    );

    running.on_files(FilesAct::Open(there("setup.command")));
    assert!(matches!(
        running.window().question,
        Some(FilesQuestion::CannotOpen { .. })
    ));
    running.on_files(FilesAct::Answer(true));
    assert!(running.desktop.take_files_to_open().is_empty());

    running.on_files(FilesAct::Open(there("notes.md")));
    assert_eq!(running.state().editors[0].name, "notes.md");
}

#[test]
fn a_program_with_another_name_is_not_opened() {
    let mut running = Running::with_files(&["photo.png"]);
    running
        .managed_files()
        .has_file(&there("photo.png"), "#!/bin/sh\n");
    running.select_file("photo.png");
    for act in [
        FilesAct::Open(there("photo.png")),
        FilesAct::QuickLook { can_preview: false },
    ] {
        running.on_files(act);
        assert!(running.desktop.take_files_to_open().is_empty());
        assert!(matches!(
            running.window().question,
            Some(FilesQuestion::CannotOpen { .. })
        ));
        running.on_files(FilesAct::Answer(false));
    }
}

#[test]
fn a_program_that_looks_like_a_page_is_not_opened() {
    let mut running = Running::with_files(&["page.html"]);
    running
        .managed_files()
        .has_file(&there("page.html"), "#!/bin/sh\n");
    running.on_files(FilesAct::Open(there("page.html")));
    running.on_files(FilesAct::Answer(true));
    assert!(running.desktop.take_files_to_open().is_empty());
    assert!(matches!(
        running.window().question,
        Some(FilesQuestion::CannotOpen { .. })
    ));
}

#[test]
fn looking_quickly_at_a_page_asks_first() {
    let mut running = Running::with_files(&["page.html"]);
    running.select_file("page.html");
    running.on_files(FilesAct::QuickLook { can_preview: true });
    assert!(running.window().question == Some(FilesQuestion::LookAtPage("page.html".into())));
    assert!(running.desktop.take_files_to_open().is_empty());
    running.on_files(FilesAct::Answer(true));
    assert_eq!(
        running.desktop.take_files_to_open()[0].how,
        OpenHow::QuickLook
    );
}

#[test]
fn files_opened_here_are_gone_after_quitting() {
    let mut running = Running::with_files(&["photo.png"]);
    running.on_files(FilesAct::Open(there("photo.png")));
    let opened = running.desktop.take_files_to_open().remove(0).path;
    assert!(opened.exists());
    let Running { desktop, .. } = running;
    drop(desktop);
    assert!(!opened.exists());
}

#[test]
fn a_file_from_a_chat_is_shown_where_it_is() {
    let mut running = Running::with_files(&["out/report.html"]);
    let host = running.host_id();
    running.apply(Action::ShowInFiles(
        host.clone(),
        "~/ledger/out/report.html".into(),
    ));
    assert_eq!(
        running.window().folder.as_deref(),
        Some("/home/ada/ledger/out")
    );
    assert!(
        running
            .window()
            .selected
            .contains(&there("out/report.html"))
    );

    running.apply(Action::ShowInFiles(host, "/srv/designs/logo.png".into()));
    assert_eq!(
        running.window().outside.as_deref(),
        Some("/srv/designs/logo.png")
    );
    running.on_files(FilesAct::DismissOutside);
    assert!(running.window().outside.is_none());
}

#[test]
fn the_host_page_lists_the_allowed_folders() {
    let mut running = Running::with_a_host();
    let host = running.host_id();
    running.managed_files().allows("/srv/reports");
    running.apply(Action::AllowFiles(host.clone(), true));
    running.apply(Action::ShowHostPage(host));
    let allowed = &running.state().allowed_folders;
    assert!(allowed.is_known);
    let shown: Vec<_> = allowed.folders.iter().map(|folder| &folder.shown).collect();
    assert_eq!(shown, ["~", "/srv/reports"]);
    assert!(allowed.add_command.contains("file-roots add"));
}

#[test]
fn trouble_reading_a_folder_is_told_and_can_be_tried_again() {
    let mut running = Running::with_files(&["secret/a.txt"]);
    running
        .managed_files()
        .refuses(&there("secret"), "files_permission_denied");
    running.on_files(FilesAct::Open(there("secret")));
    assert_eq!(running.window().trouble, Some(FilesTrouble::AccessDenied));
    running.managed_files().accepts(&there("secret"));
    running.on_files(FilesAct::Reload);
    assert_eq!(running.window().trouble, None);
    assert_eq!(running.listed(), ["a.txt"]);
}

#[test]
fn a_long_folder_shows_its_start_and_loads_more() {
    let mut running = Running::with_a_host();
    for number in 0..5 {
        running
            .managed_files()
            .has_file(&there(&format!("{number}")), "");
    }
    running.managed_files().lists_at_once(2);
    running.apply(Action::OpenFiles(running.host_id()));
    running.on_files(FilesAct::Allow);
    running.on_files(FilesAct::Go(LEDGER.into()));
    assert_eq!(running.listed(), ["0", "1"]);
    assert!(running.window().has_more);
    running.on_files(FilesAct::LoadMore);
    assert_eq!(running.listed(), ["0", "1", "2", "3"]);
    running.on_files(FilesAct::LoadMore);
    assert_eq!(running.listed().len(), 5);
    assert!(!running.window().has_more);
}

#[test]
fn searching_or_sorting_a_long_folder_loads_the_rest() {
    let backwards = FileSort::by(FileOrder::Name).chosen_again(FileOrder::Name);
    for (act, first) in [
        (FilesAct::Search(Typed::new("e")), "e"),
        (FilesAct::Sort(FileSort::by(FileOrder::Size)), "a"),
        (FilesAct::Sort(backwards), "e"),
    ] {
        let running = Running::with_a_host();
        running.managed_files().lists_at_once(2);
        let mut running = running.showing(&["a", "b", "c", "d", "e"]);
        assert!(running.window().has_more && !running.window().is_loading_rest);
        running.computer.host.holds("files.list");
        running.on_files(act);
        assert!(running.window().is_loading_rest);
        running.computer.host.answers_again("files.list");
        running.settle();
        let window = running.window();
        assert!(!window.has_more && !window.is_loading_rest);
        assert_eq!(window.total, 5);
        assert_eq!(running.listed()[0], first);
    }
}

#[test]
fn searching_while_a_long_folder_reloads_is_still_loading() {
    let running = Running::with_a_host();
    running.managed_files().lists_at_once(2);
    let mut running = running.showing(&["a", "b", "c"]);
    running.computer.host.holds("files.list");
    running.on_files(FilesAct::Reload);
    assert!(!running.window().is_loading_rest);
    running.on_files(FilesAct::Search(Typed::new("c")));
    assert!(running.window().is_loading_rest);
    running.computer.host.answers_again("files.list");
    running.settle();
    assert!(!running.window().is_loading_rest);
    assert_eq!(running.listed(), ["c"]);
}

#[test]
fn reloading_keeps_what_was_there_until_the_new_list_arrives() {
    let mut running = Running::with_files(&["old.txt"]);
    running.computer.host.holds("files.list");
    running.managed_files().has_file(&there("new.txt"), "");
    running.apply(Action::ReloadHosts);
    assert_eq!(running.listed(), ["old.txt"]);
    assert!(running.window().is_loading);
    running.computer.host.answers_again("files.list");
    running.settle();
    assert_eq!(running.listed(), ["new.txt", "old.txt"]);
    assert!(!running.window().is_loading);
}

#[test]
fn an_offline_host_keeps_the_list_and_reads_again_when_it_is_back() {
    let mut running = Running::with_files(&["old.txt"]);
    running.computer.host.goes_offline();
    running.settle();
    assert!(!running.window().is_reached);
    assert_eq!(running.listed(), ["old.txt"]);
    running.on_files(FilesAct::Go("/home/ada".into()));
    running.computer.host.comes_back();
    running.finish_retries();
    assert!(running.window().is_reached);
    assert_eq!(running.listed(), ["ledger"]);
}

#[test]
fn an_old_host_says_so() {
    let running = Running::with_a_host();
    running.computer.host.managed_files().is_too_old();
    let mut running = running.reopen();
    running.apply(Action::OpenFiles(running.host_id()));
    running.on_files(FilesAct::Allow);
    assert!(running.window().is_too_old);
}

#[test]
fn removing_a_host_closes_its_files() {
    let mut running = Running::with_files(&["a.txt"]);
    let host = running.host_id();
    running.apply(Action::RemoveHost(host.clone()));
    assert!(running.state().files_window(&host).is_none());
    assert!(!running.settings().contains("\"files\""));
}

#[test]
fn a_kind_nobody_knows_can_only_be_downloaded() {
    let mut running = Running::with_files(&["help.chm", "setup.pkg"]);
    for (name, is_known) in [("help.chm", false), ("setup.pkg", true)] {
        running.select_file(name);
        for act in [
            FilesAct::Open(there(name)),
            FilesAct::QuickLook { can_preview: true },
        ] {
            running.on_files(act);
            let Some(FilesQuestion::CannotOpen { is_program, .. }) = running.window().question
            else {
                panic!("應該說只能存檔");
            };
            assert_eq!(is_program, is_known, "{name}");
            running.on_files(FilesAct::Answer(false));
            assert!(running.window().transfers.is_empty());
        }
    }
}

#[test]
fn a_page_that_looks_like_a_picture_is_asked_about_first() {
    let mut running = Running::with_files(&["photo.png"]);
    running
        .managed_files()
        .has_file(&there("photo.png"), "<svg onload='x()'/>");
    running.on_files(FilesAct::Open(there("photo.png")));
    assert!(running.desktop.take_files_to_open().is_empty());
    assert!(running.window().question == Some(FilesQuestion::OpenPage("photo.png".into())));
    running.on_files(FilesAct::Answer(true));
    assert_eq!(
        running.desktop.take_files_to_open()[0].how,
        OpenHow::Browser
    );

    running.select_file("photo.png");
    running.on_files(FilesAct::QuickLook { can_preview: true });
    assert!(running.desktop.take_files_to_open().is_empty());
    assert!(running.window().question == Some(FilesQuestion::LookAtPage("photo.png".into())));
    running.on_files(FilesAct::Answer(true));
    assert_eq!(
        running.desktop.take_files_to_open()[0].how,
        OpenHow::QuickLook
    );
}

#[test]
fn a_script_is_read_in_the_editor_instead_of_quick_look() {
    let mut running = Running::with_files(&["deploy.sh"]);
    running.select_file("deploy.sh");
    running.on_files(FilesAct::QuickLook { can_preview: true });
    assert!(running.desktop.take_files_to_open().is_empty());
    assert_eq!(running.state().editors[0].name, "deploy.sh");
}

#[test]
fn reloading_a_folder_that_is_being_read_does_not_read_it_twice() {
    let mut running = Running::with_files(&["old.txt"]);
    let asked = |running: &Running| {
        let asked = running.computer.asked();
        ["files.list", "files.roots"].map(|kind| asked.get(kind).copied().unwrap_or_default())
    };
    let [listed, rooted] = asked(&running);
    for kind in ["files.list", "files.roots"] {
        running.computer.host.holds(kind);
    }
    running.on_files(FilesAct::Reload);
    running.on_files(FilesAct::Reload);
    running.apply(Action::ReloadHosts);
    for kind in ["files.list", "files.roots"] {
        running.computer.host.answers_again(kind);
    }
    running.settle();
    assert_eq!(asked(&running), [listed + 1, rooted + 1]);
}
