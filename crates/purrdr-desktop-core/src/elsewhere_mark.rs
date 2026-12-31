use std::fs;
use std::path::Path;

use tokio::task::spawn_blocking;

pub(crate) async fn mark_as_from_elsewhere(place: &Path) {
    let place = place.to_owned();
    spawn_blocking(move || mark_all(&place)).await.ok();
}

fn mark_all(place: &Path) {
    let Ok(about) = place.symlink_metadata() else {
        return;
    };
    if about.is_symlink() {
        return;
    }
    if about.is_dir() {
        for inside in fs::read_dir(place).into_iter().flatten().flatten() {
            mark_all(&inside.path());
        }
    }
    mark(place);
}

#[cfg(target_os = "macos")]
fn mark(place: &Path) {
    use std::time::{SystemTime, UNIX_EPOCH};

    use rustix::fs::{XattrFlags, setxattr};

    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.unwrap_or_default().as_secs();
    let value = format!("0081;{now:08x};Purrdr;");
    let name = "com.apple.quarantine";
    setxattr(place, name, value.as_bytes(), XattrFlags::empty()).ok();
}

#[cfg(target_os = "windows")]
fn mark(place: &Path) {
    let mut mark = place.as_os_str().to_owned();
    mark.push(":Zone.Identifier");
    if !place.is_dir() {
        fs::write(mark, "[ZoneTransfer]\r\nZoneId=3\r\n").ok();
    }
}

#[cfg(target_os = "linux")]
fn mark(_: &Path) {}
