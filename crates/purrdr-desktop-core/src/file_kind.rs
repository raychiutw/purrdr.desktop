use std::fmt;

use crate::HostId;
use crate::host_files::safe_name;

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct HostPath {
    pub(crate) host: HostId,
    path: String,
}

impl fmt::Debug for HostPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("HostPath(..)")
    }
}

impl HostPath {
    pub fn new(host: &HostId, path: impl Into<String>) -> Self {
        Self {
            host: host.clone(),
            path: path.into(),
        }
    }

    pub fn host(&self) -> &HostId {
        &self.host
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn name(&self) -> &str {
        file_name(&self.path)
    }

    pub fn kind(&self) -> FileKind {
        FileKind::of(&self.path)
    }

    pub fn is_undrawable_picture(&self) -> bool {
        is_undrawable_picture(&self.path)
    }
}

pub fn file_name(path: &str) -> &str {
    let is_split = |letter: char| letter == '/' || letter == '\\';
    let name = path.rsplit(is_split).find(|part| !part.is_empty());
    name.unwrap_or(path)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Picture,
    UndrawablePicture,
    Video,
    Audio,
    Pdf,
    WebPage,
    Text,
    Table,
    Document,
    Program,
    Other,
}

impl FileKind {
    pub fn of(path: &str) -> Self {
        match Self::named(&safe_name(file_name(path))) {
            Self::Program => Self::Program,
            _ => Self::named(path),
        }
    }

    fn named(path: &str) -> Self {
        match extension(path).as_str() {
            "png" | "jpg" | "jpeg" | "jfif" | "gif" | "webp" | "bmp" | "tif" | "tiff" => {
                Self::Picture
            }
            "heic" | "heif" | "avif" | "ico" => Self::UndrawablePicture,
            "mp4" | "mov" | "m4v" | "webm" | "mkv" | "avi" => Self::Video,
            "mp3" | "m4a" | "wav" | "aac" | "flac" | "ogg" => Self::Audio,
            "pdf" => Self::Pdf,
            "html" | "htm" | "xhtml" | "xht" | "shtml" | "shtm" | "mhtml" | "mht" | "svg"
            | "webarchive" => Self::WebPage,
            "csv" | "tsv" => Self::Table,
            "txt" | "text" | "log" | "md" | "markdown" | "mdx" | "json" | "jsonl" | "yaml"
            | "yml" | "toml" | "xml" | "ini" | "conf" | "diff" | "patch" | "swift" | "kt"
            | "java" | "rs" | "go" | "c" | "h" | "cc" | "cpp" | "hpp" | "m" | "mm" | "cs"
            | "ts" | "tsx" | "jsx" | "sql" | "css" | "scss" | "lua" | "dart" | "scala" => {
                Self::Text
            }
            "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp" | "rtf"
            | "pages" | "numbers" | "key" | "epub" => Self::Document,
            "sh" | "bash" | "zsh" | "fish" | "command" | "tool" | "app" | "exe" | "com" | "bat"
            | "cmd" | "msi" | "msix" | "appx" | "ps1" | "psm1" | "vbs" | "vbe" | "js" | "jse"
            | "mjs" | "cjs" | "wsf" | "wsh" | "hta" | "scr" | "pif" | "cpl" | "reg" | "lnk"
            | "url" | "webloc" | "jar" | "py" | "pyw" | "pyz" | "rb" | "pl" | "php" | "tcl"
            | "scpt" | "scptd" | "applescript" | "workflow" | "action" | "pkg" | "mpkg" | "dmg"
            | "iso" | "terminal" | "deb" | "rpm" | "appimage" | "run" | "desktop" | "dll"
            | "so" | "dylib" | "bin" | "out" | "o" | "appref-ms" | "apk" | "csh" | "gadget"
            | "inf" | "ins" | "ipa" | "ksh" | "mobileconfig" | "msc" | "msp" | "mst"
            | "prefpane" | "scf" => Self::Program,
            _ => Self::Other,
        }
    }
}

const SAVED_FOR_SOMEONE: [&str; 16] = [
    "md", "markdown", "command", "app", "exe", "msi", "msix", "appx", "pkg", "mpkg", "dmg", "iso",
    "appimage", "deb", "rpm", "jar",
];

pub(crate) fn may_be_drawn(path: &str) -> bool {
    matches!(FileKind::of(path), FileKind::Picture | FileKind::Other)
}

pub(crate) fn is_undrawable_picture(path: &str) -> bool {
    FileKind::of(path) == FileKind::UndrawablePicture || extension(path) == "svg"
}

pub(crate) fn is_shown_as_a_card(path: &str) -> bool {
    match FileKind::of(path) {
        FileKind::Text | FileKind::Program => SAVED_FOR_SOMEONE.contains(&&*extension(path)),
        FileKind::Other => false,
        _ => true,
    }
}

pub(crate) fn extension(path: &str) -> String {
    let name = file_name(path).trim_matches(|letter: char| letter == '.' || letter.is_whitespace());
    let extension = name
        .rsplit_once('.')
        .filter(|(before, _)| !before.is_empty());
    extension.map_or(String::new(), |(_, after)| after.to_lowercase())
}

const STARTS_PROGRAMS: [&[u8]; 9] = [
    b"#!",
    b"MZ",
    b"\x7fELF",
    b"\xfe\xed\xfa\xce",
    b"\xfe\xed\xfa\xcf",
    b"\xce\xfa\xed\xfe",
    b"\xcf\xfa\xed\xfe",
    b"\xca\xfe\xba\xbe",
    b"\xca\xfe\xba\xbf",
];

pub(crate) fn runs(content: &[u8]) -> bool {
    STARTS_PROGRAMS
        .iter()
        .any(|start| content.starts_with(start))
}

pub fn told_file_size(bytes: u64) -> String {
    if bytes == 1 {
        return "1 byte".to_owned();
    }
    let units = ["bytes", "KB", "MB", "GB"];
    let mut unit = 0;
    let mut whole = bytes;
    let mut rest = 0;
    while whole >= 1000 && unit + 1 < units.len() {
        rest = whole % 1000;
        whole /= 1000;
        unit += 1;
    }
    let tenth = rest / 100;
    if unit >= 2 && whole < 10 && tenth > 0 {
        return format!("{whole}.{tenth} {}", units[unit]);
    }
    let rounds_up = unit > 0 && rest >= 500;
    format!("{} {}", whole + u64::from(rounds_up), units[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_never_hides_a_program() {
        for name in [
            format!("{}.bat.xxxxxxxxxxx", "a".repeat(116)),
            format!("{}.mobileconfig", "a".repeat(200)),
        ] {
            assert_eq!(FileKind::of(&name), FileKind::Program, "{name}");
        }
        assert_eq!(FileKind::of("photo.png"), FileKind::Picture);
    }
}
