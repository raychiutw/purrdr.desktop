use std::rc::Rc;

use gpui_kit::{App, Global};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisplayNeeds {
    pub more_contrast: bool,
    pub less_transparency: bool,
}

struct Told(Rc<dyn Fn() -> DisplayNeeds>);

impl Global for Told {}

pub fn tell_display_needs(needs: impl Fn() -> DisplayNeeds + 'static, cx: &mut App) {
    cx.set_global(Told(Rc::new(needs)));
}

pub fn display_needs(cx: &App) -> DisplayNeeds {
    match cx.try_global::<Told>() {
        Some(told) => told.0(),
        None => of_this_system(),
    }
}

#[cfg(target_os = "macos")]
fn of_this_system() -> DisplayNeeds {
    let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
    DisplayNeeds {
        more_contrast: workspace.accessibilityDisplayShouldIncreaseContrast(),
        less_transparency: workspace.accessibilityDisplayShouldReduceTransparency(),
    }
}

#[cfg(not(target_os = "macos"))]
fn of_this_system() -> DisplayNeeds {
    DisplayNeeds::default()
}
