#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
pub use linux::quit_when_asked;
#[cfg(target_os = "macos")]
pub use macos::quit_when_asked;

#[cfg(target_os = "windows")]
pub fn quit_when_asked(_: &mut gpui_kit::App) {}
