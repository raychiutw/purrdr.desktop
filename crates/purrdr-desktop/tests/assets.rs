use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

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

fn in_kebab_case(name: &str) -> String {
    let mut path = String::new();
    let mut before = None::<char>;
    for letter in name.chars() {
        let starts = letter.is_uppercase() || letter.is_ascii_digit();
        let goes_on = before.is_none_or(|it| letter.is_ascii_digit() && it.is_ascii_digit());
        if starts && !goes_on {
            path.push('-');
        }
        path.extend(letter.to_lowercase());
        before = Some(letter);
    }
    path
}

fn sources(folder: &Path, found: &mut String) {
    for entry in fs::read_dir(folder).expect("讀得到原始碼") {
        let path = entry.expect("讀得到原始碼").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            found.push_str(&fs::read_to_string(path).expect("讀得到原始碼"));
        }
    }
}

#[test]
fn every_icon_named_in_the_code_can_be_loaded() {
    let mut code = String::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut code,
    );
    let named = ["MoreIcons::", "IconName::"].into_iter().flat_map(|of| {
        code.split(of).skip(1).map(|after| {
            let end = after.find(|letter: char| !letter.is_ascii_alphanumeric());
            &after[..end.unwrap_or(after.len())]
        })
    });
    let named: BTreeSet<_> = named
        .filter(|name| name.starts_with(|it: char| it.is_ascii_uppercase()))
        .collect();
    assert!(named.len() > 50, "{named:?}");
    let is_there = |name: &str| {
        let path = format!("icons/{}.svg", in_kebab_case(name));
        matches!(Assets.load(&path), Ok(Some(file)) if !file.is_empty())
    };
    let missing: Vec<_> = named.into_iter().filter(|name| !is_there(name)).collect();
    assert!(missing.is_empty(), "缺 {missing:?}");
}
