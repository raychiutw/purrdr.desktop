use std::env::consts::{ARCH, OS};

pub fn versions() -> String {
    format!(
        "版本 {} · commit {} · GPUI {} · gpui-kit {}",
        env!("CARGO_PKG_VERSION"),
        env!("SOURCE_COMMIT"),
        env!("GPUI_VERSION"),
        env!("GPUI_KIT_VERSION"),
    )
}

pub fn environment(compositor: &str, scale_factor: f32) -> String {
    let display = if compositor.is_empty() {
        String::new()
    } else {
        format!(" · {compositor}")
    };
    format!("{OS} {ARCH}{display} · 縮放 {scale_factor}")
}
