use std::fmt;

use crate::HostId;
use crate::host_files::safe_name;

const DRAWS_PHOTOS_FROM_PHONES: bool = cfg!(target_os = "macos");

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

    pub fn is_photo_from_a_phone(&self) -> bool {
        matches!(&*extension(&self.path), "heic" | "heif")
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
    Archive,
    Program,
    Other,
}

impl FileKind {
    pub fn is_only_saved(self) -> bool {
        matches!(self, Self::Program | Self::Other)
    }

    pub fn may_be_text(self) -> bool {
        match self {
            Self::WebPage | Self::Text | Self::Table | Self::Program | Self::Other => true,
            Self::Picture
            | Self::UndrawablePicture
            | Self::Video
            | Self::Audio
            | Self::Pdf
            | Self::Document
            | Self::Archive => false,
        }
    }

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
            "heic" | "heif" if DRAWS_PHOTOS_FROM_PHONES => Self::Picture,
            "heic" | "heif" | "avif" | "ico" => Self::UndrawablePicture,
            "mp4" | "mov" | "m4v" | "webm" | "mkv" | "avi" | "mpg" | "mpeg" | "3gp" | "ogv"
            | "wmv" | "flv" => Self::Video,
            "mp3" | "m4a" | "wav" | "aac" | "flac" | "ogg" | "oga" | "opus" | "aif" | "aiff"
            | "wma" => Self::Audio,
            "pdf" => Self::Pdf,
            "html" | "htm" | "xhtml" | "xht" | "shtml" | "shtm" | "mhtml" | "mht" | "svg"
            | "svgz" | "webarchive" => Self::WebPage,
            "csv" | "tsv" => Self::Table,
            "txt" | "text" | "log" | "md" | "markdown" | "mdx" | "json" | "jsonl" | "yaml"
            | "yml" | "toml" | "xml" | "ini" | "conf" | "diff" | "patch" | "swift" | "kt"
            | "java" | "rs" | "go" | "c" | "h" | "cc" | "cpp" | "hpp" | "m" | "mm" | "cs"
            | "ts" | "tsx" | "jsx" | "sql" | "css" | "scss" | "lua" | "dart" | "scala"
            | "astro" | "cfg" | "clj" | "cmake" | "cts" | "env" | "ex" | "exs" | "fs"
            | "geojson" | "gql" | "gradle" | "graphql" | "ipynb" | "json5" | "jsonc" | "kts"
            | "less" | "lock" | "mts" | "nix" | "plist" | "prisma" | "properties" | "proto"
            | "rst" | "sass" | "srt" | "svelte" | "tex" | "tf" | "vtt" | "vue" => Self::Text,
            "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp" | "rtf"
            | "pages" | "numbers" | "key" | "epub" => Self::Document,
            "zip" | "gz" | "tgz" | "tar" | "bz2" | "tbz" | "xz" | "txz" | "zst" | "7z" | "rar" => {
                Self::Archive
            }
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
        FileKind::Archive | FileKind::Other => false,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holds {
    Program,
    Page,
    Other,
}

pub(crate) const START: usize = 64 * 1024;
const STARTS_PAGES: [&str; 7] = [
    "<html",
    "<!doctype html",
    "<svg",
    "<script",
    "<?xml-stylesheet",
    "http://www.w3.org/1999/xhtml",
    "http://www.w3.org/2000/svg",
];

impl Holds {
    pub fn of(content: &[u8]) -> Self {
        let runs = |start: &&[u8]| content.starts_with(start);
        if STARTS_PROGRAMS.iter().any(runs) {
            return Self::Program;
        }
        let start = &content[..content.len().min(START)];
        let letters: Vec<u8> = start.iter().copied().filter(|byte| *byte != 0).collect();
        let text = String::from_utf8_lossy(&letters).to_ascii_lowercase();
        let is_mark = |letter: char| "\u{feff}\u{fffd}".contains(letter) || letter.is_whitespace();
        let text = text.trim_start_matches(is_mark);
        if text.starts_with('<') && STARTS_PAGES.iter().any(|start| text.contains(start)) {
            return Self::Page;
        }
        Self::Other
    }
}

pub fn told_file_size(bytes: u64) -> String {
    if bytes == 1 {
        return "1 byte".to_owned();
    }
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let mut size = 1000;
    for name in ["KB", "MB", "GB"] {
        let tenths = bytes.saturating_add(size / 20) / (size / 10);
        if size > 1000 && tenths < 100 && !tenths.is_multiple_of(10) {
            return format!("{}.{} {name}", tenths / 10, tenths % 10);
        }
        let whole = bytes.saturating_add(size / 2) / size;
        if whole < 1000 || name == "GB" {
            return format!("{whole} {name}");
        }
        size *= 1000;
    }
    String::new()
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

    #[test]
    fn a_page_is_known_by_how_it_starts() {
        for (content, holds) in [
            ("#!/bin/sh\n<html>", Holds::Program),
            ("  <!DOCTYPE HTML>", Holds::Page),
            ("<?xml version='1.0'?><!-- a --><svg/>", Holds::Page),
            (
                "<?xml version='1.0'?><?xml-stylesheet href='a'?><a/>",
                Holds::Page,
            ),
            ("<?xml version='1.0'?><rows/>", Holds::Other),
            ("The tag <html> starts a page", Holds::Other),
            ("", Holds::Other),
        ] {
            assert_eq!(Holds::of(content.as_bytes()), holds, "{content}");
        }
    }
}
