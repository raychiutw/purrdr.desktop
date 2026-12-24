#![cfg_attr(windows, windows_subsystem = "windows")]

use gpui_kit::application;
use purrdr_desktop::{Assets, reopen, start};
use purrdr_desktop_core::{Desktop, Services};

fn main() {
    let settings_file =
        dirs::config_dir().map(|folder| folder.join("purrdr-desktop").join("settings.json"));
    let services = match Services::system() {
        Ok(services) => services,
        Err(error) => {
            eprintln!("Purrdr 開不起來:{error}");
            return;
        }
    };
    let desktop = Desktop::open(settings_file, sys_locale::get_locales().collect(), services);
    let app = application().with_assets(Assets);
    app.on_reopen(reopen);
    app.run(move |cx| {
        start(desktop, cx);
        cx.activate(true);
    });
}
