#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::{Path, PathBuf};

use gpui_kit::application;
use purrdr_desktop::{
    Assets, Links, Opening, System, link_of_this_run, listen_for_links, listen_for_opening, reopen,
    start_as, system_login_item, system_message, system_notifier, system_tray,
};
use purrdr_desktop_core::{AlreadyOpen, Desktop, LanguageChoice, OnlyOne, Services, Text, Typed};

fn main() {
    let system_languages: Vec<String> = sys_locale::get_locales().collect();
    let explain = |text: Text| {
        let language = LanguageChoice::System.language(&system_languages);
        system_message::show(text, language);
    };
    let ours = |folder: PathBuf| folder.join("purrdr-desktop");
    let folder = dirs::config_dir().map(ours);
    let local = dirs::config_local_dir().map(ours);
    system_message::let_the_first_one_come_forward();
    let link = link_of_this_run();
    let claim = |folder: &Path| match Opening::of_this_run() {
        Opening::ByHand => OnlyOne::claim_with(folder, link.as_ref()),
        Opening::AtLogin => OnlyOne::claim_quietly(folder),
    };
    let mut only_one = match folder.as_deref().map(claim).transpose() {
        Ok(only_one) => only_one,
        Err(AlreadyOpen::BroughtForward | AlreadyOpen::LeftAlone) => return,
        Err(AlreadyOpen::NotAnswering) => return explain(Text::AlreadyOpen),
    };
    let services = match Services::system(folder.as_deref()) {
        Ok(services) => services.with_local_folder(local),
        Err(error) => {
            eprintln!("Purrdr could not start / Purrdr 開不起來:{error}");
            return explain(Text::CannotStart);
        }
    };
    let opened_again = only_one.as_mut().and_then(OnlyOne::take_opened_again);
    let settings_file = folder.map(|folder| folder.join("settings.json"));
    let desktop = Desktop::open(settings_file, system_languages, services);
    desktop.note_panics(cfg!(debug_assertions));
    let app = application().with_assets(Assets);
    app.on_reopen(reopen);
    let (links, opened) = Links::new();
    if let Some(link) = link {
        links.open(link);
    }
    app.on_open_urls(move |urls| {
        for url in urls {
            links.open(Typed::new(url));
        }
    });
    app.run(move |cx| {
        let opening = Opening::of_this_run();
        start_as(
            System::CURRENT,
            opening,
            desktop,
            system_notifier(),
            system_tray(),
            system_login_item(),
            cx,
        );
        #[cfg(target_os = "linux")]
        purrdr_desktop::quit_when_asked(cx);
        if let Some(opened_again) = opened_again {
            listen_for_opening(opened_again, cx);
        }
        listen_for_links(opened, cx);
        if opening == Opening::ByHand {
            cx.activate(true);
        }
    });
    drop(only_one);
}
