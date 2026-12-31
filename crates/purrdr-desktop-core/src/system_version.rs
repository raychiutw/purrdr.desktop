#[cfg(target_os = "macos")]
pub(crate) fn read() -> Option<String> {
    let file = "/System/Library/CoreServices/SystemVersion.plist";
    let list = std::fs::read_to_string(file).ok()?;
    let (_, after) = list.split_once("<key>ProductVersion</key>")?;
    let (_, version) = after.split_once("<string>")?;
    let (version, _) = version.split_once("</string>")?;
    Some(version.to_owned())
}

#[cfg(target_os = "linux")]
pub(crate) fn read() -> Option<String> {
    let release = std::fs::read_to_string("/etc/os-release").ok()?;
    let mut lines = release.lines();
    let name = lines.find_map(|line| line.strip_prefix("PRETTY_NAME="))?;
    Some(name.trim_matches('"').to_owned())
}

#[cfg(target_os = "windows")]
pub(crate) fn read() -> Option<String> {
    let key = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let version = windows_registry::LOCAL_MACHINE.open(key).ok()?;
    let build = version.get_string("CurrentBuildNumber").ok()?;
    let patch = version.get_u32("UBR").unwrap_or_default();
    Some(format!("{build}.{patch}"))
}
