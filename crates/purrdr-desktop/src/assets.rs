use std::borrow::Cow;

use gpui_kit::assets::{Assets as KitAssets, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};

pub const PAW: &str = "purrdr/paw.svg";

icon_assets!(
    MoreIcons,
    [
        BatteryMedium,
        BellOff,
        Contrast,
        Download,
        GripVertical,
        Monitor,
        Power,
        Terminal,
        Volume1,
        Wifi
    ]
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == PAW {
            return Ok(Some(Cow::Borrowed(include_bytes!("../assets/paw.svg"))));
        }
        match MoreIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => KitAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut found = KitAssets.list(path)?;
        found.extend(MoreIcons.list(path)?);
        if PAW.starts_with(path) {
            found.push(PAW.into());
        }
        Ok(found)
    }
}
