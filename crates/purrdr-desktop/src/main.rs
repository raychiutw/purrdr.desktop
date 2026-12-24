#![cfg_attr(windows, windows_subsystem = "windows")]

use gpui_kit::application;
use gpui_kit::assets::Assets;
use purrdr_desktop::{reopen, start};
use purrdr_desktop_core::Desktop;

fn main() {
    let settings_file =
        dirs::config_dir().map(|folder| folder.join("purrdr-desktop").join("settings.json"));
    let desktop = Desktop::open(settings_file, sys_locale::get_locales().collect());
    let app = application().with_assets(Assets);
    app.on_reopen(reopen);
    app.run(move |cx| {
        start(desktop, cx);
        cx.activate(true);
    });
}
