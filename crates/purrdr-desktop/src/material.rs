use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, NativeView, Window, div};

use crate::system::habits;
use crate::theme;

pub fn sidebar_fill(window: &mut Window, cx: &mut App) -> Div {
    let opaque = cx.theme().sidebar;
    let fill = div().absolute().inset_0();
    if !habits(cx).mac_look {
        return fill.bg(opaque);
    }
    let material =
        window.use_keyed_state("sidebar-material-view", cx, |window, cx| attach(window, cx));
    if !window.is_window_active() || theme::needs(cx).less_transparency {
        return fill.bg(opaque);
    }
    let material = material.read(cx).clone();
    fill.child(
        div()
            .id("sidebar-material")
            .test_support()
            .size_full()
            .when(material.is_none(), |fill| fill.bg(opaque))
            .children(material),
    )
    .child(div().absolute().inset_0().occlude())
}

#[cfg(target_os = "macos")]
fn attach(window: &mut Window, cx: &mut App) -> Option<NativeView> {
    use std::ptr::NonNull;

    use objc2_app_kit::{
        NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView,
    };
    use objc2_foundation::MainThreadMarker;

    let view = NSVisualEffectView::new(MainThreadMarker::new()?);
    view.setMaterial(NSVisualEffectMaterial::Sidebar);
    view.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    view.setState(NSVisualEffectState::Active);
    unsafe { NativeView::new(NonNull::from(&*view).cast(), window, cx) }.ok()
}

#[cfg(not(target_os = "macos"))]
fn attach(_: &mut Window, _: &mut App) -> Option<NativeView> {
    None
}
