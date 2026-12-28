use objc2_app_kit::NSEventTrackingRunLoopMode;
use objc2_foundation::NSRunLoop;
use purrdr_desktop_core::Color;
use tray_icon::menu::Menu;
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use super::super::drawn::{self, Colors, Failure};
use super::super::{TrayEvents, TrayLook};

const PIXELS: u32 = 36;
const SCALE: f64 = 2.;
const BLACK: Color = Color {
    red: 0,
    green: 0,
    blue: 0,
    opacity: 1.,
};

pub fn follow(_: TrayEvents) {}

pub fn icon(look: &TrayLook) -> Result<Icon, Failure> {
    let colors = Colors {
        paw: BLACK,
        dot: BLACK,
    };
    drawn::icon(look.needs_you, &colors, PIXELS, SCALE)
}

pub fn with_icon(builder: TrayIconBuilder, icon: Icon) -> TrayIconBuilder {
    builder.with_icon_templated(icon)
}

pub fn set_icon(placed: &TrayIcon, icon: Icon) -> tray_icon::Result<()> {
    placed.set_icon_templated(Some(icon))
}

pub fn menu(look: &TrayLook) -> Result<Menu, Failure> {
    drawn::menu(look)
}

pub fn menu_is_open() -> bool {
    let mode = NSRunLoop::currentRunLoop().currentMode();
    mode.is_some_and(|mode| *mode == *unsafe { NSEventTrackingRunLoopMode })
}
