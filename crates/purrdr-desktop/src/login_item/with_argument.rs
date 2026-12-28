use std::env;

use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};
use purrdr_desktop_core::LoginItemStatus;

use super::went_wrong;

const NAME: &str = "Purrdr";
const AT_LOGIN: &str = "--at-login";

type Failure = Box<dyn std::error::Error + Send + Sync>;

pub fn opened_at_login() -> bool {
    env::args_os().skip(1).any(|argument| argument == AT_LOGIN)
}

pub struct Item(Option<AutoLaunch>);

impl Item {
    pub fn new() -> Self {
        Self(entry().map_err(|error| went_wrong(&error)).ok())
    }

    pub fn status(&self) -> LoginItemStatus {
        let is_on = self.0.as_ref().is_some_and(|entry| {
            let is_on = entry.is_enabled().map_err(Failure::from);
            is_on
                .and_then(|is_on| Ok(is_on && !is_turned_off_elsewhere()?))
                .unwrap_or_else(|error| {
                    went_wrong(&error);
                    false
                })
        });
        if is_on {
            LoginItemStatus::On
        } else {
            LoginItemStatus::Off
        }
    }

    pub fn turn(&self, on: bool) {
        let Some(entry) = &self.0 else {
            return;
        };
        let turned = if on { entry.enable() } else { entry.disable() };
        if let Err(error) = turned {
            went_wrong(&error);
        }
        if on
            && self.status() == LoginItemStatus::Off
            && let Err(error) = entry.disable()
        {
            went_wrong(&error);
        }
    }
}

fn entry() -> Result<AutoLaunch, Failure> {
    let program = env::current_exe()?;
    let program = program.to_str().ok_or("程式的位置不是 UTF-8")?;
    let entry = AutoLaunchBuilder::new()
        .set_app_name(NAME)
        .set_app_path(program)
        .set_args(&[AT_LOGIN])
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .build()?;
    Ok(entry)
}

#[cfg(target_os = "windows")]
fn is_turned_off_elsewhere() -> Result<bool, Failure> {
    Ok(false)
}

#[cfg(target_os = "linux")]
fn is_turned_off_elsewhere() -> Result<bool, Failure> {
    let read_by_the_desktop = dirs::config_dir().ok_or("找不到設定的資料夾")?;
    let file = read_by_the_desktop
        .join("autostart")
        .join(format!("{NAME}.desktop"));
    let entry = std::fs::read_to_string(file)?;
    Ok(entry
        .lines()
        .any(|line| matches!(line, "Hidden=true" | "X-GNOME-Autostart-enabled=false")))
}
