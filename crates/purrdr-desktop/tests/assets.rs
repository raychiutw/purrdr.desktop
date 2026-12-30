use gpui_kit::AssetSource;
use purrdr_desktop::Assets;

#[test]
fn the_paw_and_every_icon_on_screen_can_be_loaded() {
    for path in [
        "purrdr/paw.svg",
        "purrdr/icon.png",
        "purrdr/filter.svg",
        "icons/bell-off.svg",
        "icons/contrast.svg",
        "icons/download.svg",
        "icons/monitor.svg",
        "icons/terminal.svg",
        "icons/arrow-down.svg",
        "icons/arrow-up.svg",
        "icons/copy.svg",
        "icons/search.svg",
        "icons/loader-circle.svg",
        "icons/check.svg",
        "icons/triangle-alert.svg",
        "icons/loader.svg",
        "icons/settings.svg",
        "icons/info.svg",
        "icons/plus.svg",
        "icons/panel-left.svg",
        "icons/arrow-left.svg",
        "icons/menu.svg",
        "icons/chevron-right.svg",
        "icons/chevron-left.svg",
        "icons/ellipsis.svg",
        "icons/external-link.svg",
        "icons/grip-vertical.svg",
        "icons/chevron-down.svg",
        "icons/window-close.svg",
    ] {
        let file = Assets.load(path).expect("讀得到資源");
        assert!(file.is_some_and(|file| !file.is_empty()), "缺 {path}");
    }
}
