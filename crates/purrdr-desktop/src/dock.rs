use std::rc::Rc;

use gpui_kit::{App, Global};

pub trait Dock {
    fn show(&self, number: Option<usize>);
}

struct Shown(Rc<dyn Dock>);

impl Global for Shown {}

pub fn use_dock(dock: Rc<dyn Dock>, cx: &mut App) {
    cx.set_global(Shown(dock));
}

pub fn show(number: usize, cx: &App) {
    let number = (number > 0).then_some(number);
    match cx.try_global::<Shown>() {
        Some(dock) => dock.0.show(number),
        None => show_in_system(number),
    }
}

#[cfg(target_os = "macos")]
fn show_in_system(number: Option<usize>) {
    mac::show(number);
}

#[cfg(not(target_os = "macos"))]
fn show_in_system(_: Option<usize>) {}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSString;

    pub fn show(number: Option<usize>) {
        let Some(main_thread) = MainThreadMarker::new() else {
            return;
        };
        let label = number.map(|number| NSString::from_str(&number.to_string()));
        NSApplication::sharedApplication(main_thread)
            .dockTile()
            .setBadgeLabel(label.as_deref());
    }
}
