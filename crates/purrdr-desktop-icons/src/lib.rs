use std::path::PathBuf;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

const PAW: &str = include_str!("../../purrdr-desktop/assets/paw.svg");
const PLATE_TOP: &str = "#FFFFFF";
const PLATE_BOTTOM: &str = "#F1ECE8";
const CANVAS: u32 = 1024;

pub const ICO_SIZES: [u32; 7] = [16, 20, 24, 32, 48, 64, LARGEST_IN_ICO];
const LARGEST_IN_ICO: u32 = 256;
const ICNS_SIZES: [(&[u8; 4], u32); 10] = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic09", 512),
    (b"ic10", 1024),
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic13", 256),
    (b"ic14", 512),
];
pub const PNG_SIZES: [u32; 7] = [16, 24, 32, 48, 128, 256, 512];

pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packaging/icons")
}

pub fn files() -> Vec<(String, Vec<u8>)> {
    let mac = plate(824, 185);
    let desktop = plate(960, 216);
    let mut files = vec![
        ("purrdr.icns".into(), icns(&mac)),
        ("purrdr.ico".into(), ico(&desktop)),
        ("purrdr-desktop.svg".into(), desktop.clone().into_bytes()),
    ];
    files.extend(PNG_SIZES.map(|size| (format!("purrdr-desktop-{size}.png"), png(&desktop, size))));
    files
}

fn plate(side: u32, corner: u32) -> String {
    let edge = (CANVAS - side) / 2;
    let scale = f64::from(side) / f64::from(CANVAS);
    let paw = PAW
        .split_once('>')
        .and_then(|(_, rest)| rest.trim_end().strip_suffix("</svg>"))
        .expect("貓掌要是一個 <svg>");
    format!(
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {canvas} {canvas}">"#,
            r#"<defs><linearGradient id="plate" x1="0" y1="0" x2="0" y2="1">"#,
            r#"<stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/>"#,
            r#"</linearGradient></defs>"#,
            r##"<rect x="{edge}" y="{edge}" width="{side}" height="{side}" rx="{corner}" "##,
            r##"fill="url(#plate)" stroke="#000000" stroke-opacity="0.12" stroke-width="6"/>"##,
            r#"<g transform="translate({edge} {edge}) scale({scale})">{paw}</g></svg>"#,
            "\n"
        ),
        canvas = CANVAS,
        top = PLATE_TOP,
        bottom = PLATE_BOTTOM,
        edge = edge,
        side = side,
        corner = corner,
        scale = scale,
        paw = paw,
    )
}

fn draw(svg: &str, size: u32) -> Pixmap {
    let tree = Tree::from_str(svg, &Options::default(), &Resolvers::default());
    let tree = tree.expect("圖示的 SVG 讀不懂");
    let mut image = Pixmap::new(size, size).expect("圖示大小要大於 0");
    let scale = size as f32 / CANVAS as f32;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut image.as_mut(),
    );
    image
}

fn png(svg: &str, size: u32) -> Vec<u8> {
    draw(svg, size).encode_png().expect("PNG 寫不出來")
}

fn bitmap(svg: &str, size: u32) -> Vec<u8> {
    let mut file = 40u32.to_le_bytes().to_vec();
    file.extend(size.to_le_bytes());
    file.extend((size * 2).to_le_bytes());
    file.extend([1, 0, 32, 0]);
    file.extend([0; 24]);
    let image = draw(svg, size);
    for row in image.pixels().chunks(size as usize).rev() {
        for pixel in row {
            let color = pixel.demultiply();
            file.extend([color.blue(), color.green(), color.red(), color.alpha()]);
        }
    }
    let mask_row = size.div_ceil(32) * 4;
    file.extend(vec![0; (mask_row * size) as usize]);
    file
}

fn ico(svg: &str) -> Vec<u8> {
    let images = ICO_SIZES.map(|size| match size {
        LARGEST_IN_ICO => (0, png(svg, size)),
        _ => (size as u8, bitmap(svg, size)),
    });
    let count = images.len() as u16;
    let mut file = [0u16, 1, count].map(u16::to_le_bytes).concat();
    let mut offset = 6 + 16 * u32::from(count);
    for (side, image) in &images {
        file.extend([*side, *side, 0, 0, 1, 0, 32, 0]);
        file.extend((image.len() as u32).to_le_bytes());
        file.extend(offset.to_le_bytes());
        offset += image.len() as u32;
    }
    file.extend(images.into_iter().flat_map(|(_, image)| image));
    file
}

fn icns(svg: &str) -> Vec<u8> {
    let mut entries = Vec::new();
    for (kind, size) in ICNS_SIZES {
        let image = png(svg, size);
        entries.extend(kind);
        entries.extend((image.len() as u32 + 8).to_be_bytes());
        entries.extend(image);
    }
    let mut file = b"icns".to_vec();
    file.extend((entries.len() as u32 + 8).to_be_bytes());
    file.extend(entries);
    file
}
