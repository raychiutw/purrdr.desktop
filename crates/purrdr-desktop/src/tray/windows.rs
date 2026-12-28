use std::thread;

use tray_icon::menu::{ContextMenu as _, Menu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows::Win32::System::Registry::{HKEY, REG_NOTIFY_CHANGE_LAST_SET, RegNotifyChangeKeyValue};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    GUI_INMENUMODE, GUI_POPUPMENUMODE, GUITHREADINFO, GetGUIThreadInfo, GetSystemMetrics, HMENU,
    SM_CXSMICON, SetMenuDefaultItem,
};
use windows_registry::{CURRENT_USER, Key};

use super::super::drawn::{self, Colors, Failure};
use super::super::{TrayChoice, TrayEvents, TrayItem, TrayLook};

const COLORS: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const LIGHT_TASKBAR: &str = "SystemUsesLightTheme";
const SMALLEST: i32 = 16;

pub fn follow(events: TrayEvents) {
    let following = thread::Builder::new().name("taskbar-colors".into());
    let following = following.spawn(move || {
        let Ok(colors) = CURRENT_USER.open(COLORS) else {
            return;
        };
        while change_in(&colors) {
            events.ask_again();
        }
    });
    if let Err(error) = following {
        drawn::not_shown(&error);
    }
}

fn change_in(key: &Key) -> bool {
    let key = HKEY(key.as_raw());
    unsafe { RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, None, false) }.is_ok()
}

pub fn icon(look: &TrayLook) -> Result<Icon, Failure> {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(SMALLEST);
    let colors = Colors::on(!has_light_taskbar());
    drawn::icon(look.needs_you, &colors, size.unsigned_abs(), 1.)
}

fn has_light_taskbar() -> bool {
    let colors = CURRENT_USER.open(COLORS);
    colors.is_ok_and(|colors| colors.get_u32(LIGHT_TASKBAR).is_ok_and(|light| light != 0))
}

pub fn with_icon(builder: TrayIconBuilder, icon: Icon) -> TrayIconBuilder {
    builder.with_icon(icon)
}

pub fn set_icon(placed: &TrayIcon, icon: Icon) -> tray_icon::Result<()> {
    placed.set_icon(Some(icon))
}

pub fn menu(look: &TrayLook) -> Result<Menu, Failure> {
    let menu = drawn::menu(look)?;
    let opens = |item: &TrayItem| {
        matches!(
            item,
            TrayItem::Choice {
                choice: TrayChoice::OpenPurrdr,
                ..
            }
        )
    };
    if let Some(place) = look.items.iter().position(opens) {
        let handle = HMENU(menu.hpopupmenu() as _);
        unsafe { SetMenuDefaultItem(handle, place as u32, 1) }?;
    }
    Ok(menu)
}

pub fn menu_is_open() -> bool {
    let mut now = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    let is_known = unsafe { GetGUIThreadInfo(GetCurrentThreadId(), &mut now) }.is_ok();
    is_known && now.flags.0 & (GUI_INMENUMODE.0 | GUI_POPUPMENUMODE.0) != 0
}
