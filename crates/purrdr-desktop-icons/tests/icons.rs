use std::fs;

use purrdr_desktop_icons::{ICO_SIZES, PNG_SIZES, files, folder};
use resvg::tiny_skia::Pixmap;

const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n";
const ROUNDING: u8 = 2;

fn committed(name: &str) -> Vec<u8> {
    fs::read(folder().join(name)).unwrap_or_else(|_| panic!("packaging/icons 沒有 {name}"))
}

fn images(file: &[u8]) -> Vec<Pixmap> {
    let starts: Vec<usize> = file
        .windows(PNG_START.len())
        .enumerate()
        .filter_map(|(at, bytes)| (bytes == PNG_START).then_some(at))
        .collect();
    starts
        .into_iter()
        .map(|at| Pixmap::decode_png(&file[at..]).expect("PNG 讀不懂"))
        .collect()
}

fn alike(saved: &[u8], expected: &[u8]) -> bool {
    saved.len() == expected.len()
        && saved
            .iter()
            .zip(expected)
            .all(|(saved, expected)| saved.abs_diff(*expected) <= ROUNDING)
}

fn bitmaps(ico: &[u8]) -> &[u8] {
    let end = ico
        .windows(PNG_START.len())
        .position(|bytes| bytes == PNG_START)
        .expect("purrdr.ico 沒有大圖示");
    &ico[6 + 16 * ICO_SIZES.len()..end]
}

fn made(name: &str) -> Vec<u8> {
    let found = files().into_iter().find(|(file, _)| file == name);
    found.expect("沒有產生這個檔案").1
}

fn sizes(name: &str) -> Vec<u32> {
    images(&committed(name))
        .iter()
        .inspect(|image| assert_eq!(image.width(), image.height(), "{name}"))
        .map(Pixmap::width)
        .collect()
}

#[test]
fn committed_icons_come_from_the_paw() {
    for (name, expected) in files() {
        let (saved, expected) = (images(&committed(&name)), images(&expected));
        assert_eq!(saved.len(), expected.len(), "{name}");
        for (saved, expected) in saved.iter().zip(&expected) {
            assert_eq!(saved.width(), expected.width(), "{name}");
            assert!(
                alike(saved.data(), expected.data()),
                "{name} 要重新產生:cargo run -p purrdr-desktop-icons"
            );
        }
    }
}

#[test]
fn committed_windows_bitmaps_come_from_the_paw() {
    let (saved, expected) = (committed("purrdr.ico"), made("purrdr.ico"));
    assert!(alike(bitmaps(&saved), bitmaps(&expected)));
}

#[test]
fn committed_svg_comes_from_the_paw() {
    let name = "purrdr-desktop.svg";
    let text = |file| String::from_utf8(file).expect("SVG 要是文字");
    assert_eq!(text(committed(name)).trim(), text(made(name)).trim());
}

#[test]
fn every_platform_has_the_sizes_it_shows() {
    assert_eq!(
        sizes("purrdr.icns"),
        [16, 32, 128, 256, 512, 1024, 32, 64, 256, 512]
    );
    for size in PNG_SIZES {
        assert_eq!(sizes(&format!("purrdr-desktop-{size}.png")), [size]);
    }
}
