use std::borrow::Cow;

use gpui_kit::assets::{Assets as KitAssets, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};

pub const PAW: &str = "purrdr/paw.svg";
pub const ICON: &str = "purrdr/icon.png";
pub const FILTER: &str = "purrdr/filter.svg";

const OURS: [(&str, &[u8]); 3] = [
    (PAW, include_bytes!("../assets/paw.svg")),
    (ICON, include_bytes!("../assets/icon.png")),
    (FILTER, include_bytes!("../assets/filter.svg")),
];

icon_assets!(
    MoreIcons,
    [
        ArrowUpDown,
        Ban,
        BatteryMedium,
        BellOff,
        Circle,
        CircleArrowDown,
        CircleUserRound,
        Clock,
        Cloud,
        Contrast,
        Cpu,
        Download,
        File,
        FileImage,
        FilePlay,
        FolderPlus,
        Gamepad2,
        Globe,
        Gauge,
        GitBranch,
        GripVertical,
        HardDrive,
        House,
        Image,
        Key,
        KeyRound,
        Laptop,
        Lock,
        MessageSquare,
        Monitor,
        MonitorSmartphone,
        Music,
        Paperclip,
        PcCase,
        Pencil,
        Power,
        RotateCw,
        Reply,
        Server,
        Sparkle,
        SquarePlay,
        SquareTerminal,
        Terminal,
        TextQuote,
        Trash,
        TvMinimal,
        Upload,
        UsersRound,
        Volume1,
        Wifi,
        WifiOff
    ]
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, ours)) = OURS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(ours)));
        }
        match MoreIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => KitAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut found = KitAssets.list(path)?;
        found.extend(MoreIcons.list(path)?);
        let ours = OURS.iter().map(|(name, _)| *name);
        found.extend(ours.filter(|name| name.starts_with(path)).map(Into::into));
        Ok(found)
    }
}
