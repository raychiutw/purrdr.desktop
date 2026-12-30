use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use purrdr_relay_client::TEXT_LIMIT;
use uuid::Uuid;

use crate::HostId;

const MOST_BYTES: u64 = 500 << 20;

const PROGRAMS: [&str; 46] = [
    "action",
    "app",
    "appimage",
    "appref-ms",
    "apk",
    "bat",
    "bin",
    "cmd",
    "com",
    "command",
    "cpl",
    "csh",
    "deb",
    "desktop",
    "dmg",
    "exe",
    "gadget",
    "hta",
    "inf",
    "ins",
    "ipa",
    "iso",
    "jar",
    "jse",
    "ksh",
    "lnk",
    "mobileconfig",
    "mpkg",
    "msc",
    "msi",
    "msp",
    "mst",
    "pif",
    "pkg",
    "prefpane",
    "reg",
    "rpm",
    "run",
    "scf",
    "scpt",
    "scr",
    "terminal",
    "url",
    "vbe",
    "webloc",
    "workflow",
];
const PAGES: [&str; 8] = [
    "htm",
    "html",
    "mht",
    "mhtml",
    "shtml",
    "svg",
    "webarchive",
    "xhtml",
];
const TEXTS: [&str; 82] = [
    "astro",
    "bash",
    "c",
    "cc",
    "cfg",
    "clj",
    "cmake",
    "conf",
    "cpp",
    "cs",
    "css",
    "csv",
    "cts",
    "dart",
    "diff",
    "env",
    "ex",
    "exs",
    "fish",
    "fs",
    "go",
    "gql",
    "gradle",
    "graphql",
    "h",
    "hpp",
    "hs",
    "ini",
    "java",
    "jl",
    "js",
    "json",
    "json5",
    "jsonc",
    "jsx",
    "kt",
    "kts",
    "less",
    "lock",
    "log",
    "lua",
    "m",
    "markdown",
    "md",
    "mdx",
    "mjs",
    "mm",
    "mts",
    "nix",
    "patch",
    "php",
    "pl",
    "plist",
    "prisma",
    "properties",
    "proto",
    "ps1",
    "psm1",
    "py",
    "r",
    "rb",
    "rs",
    "rst",
    "sass",
    "scala",
    "scss",
    "sh",
    "sql",
    "svelte",
    "swift",
    "tex",
    "tf",
    "toml",
    "ts",
    "tsv",
    "tsx",
    "txt",
    "vbs",
    "vue",
    "wsf",
    "xml",
    "yaml",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    Program,
    Page,
    Text,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpenHow {
    DefaultProgram,
    Browser,
    QuickLook,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileToOpen {
    pub host: HostId,
    pub path: PathBuf,
    pub how: OpenHow,
}

impl FileKind {
    pub fn of(name: &str, size: Option<u64>) -> Self {
        let extension = match name.rsplit_once('.') {
            Some((stem, extension)) if !stem.is_empty() => extension.to_lowercase(),
            _ => String::new(),
        };
        let extension = extension.as_str();
        let is_small = size.is_none_or(|size| size <= TEXT_LIMIT);
        if PROGRAMS.contains(&extension) {
            Self::Program
        } else if PAGES.contains(&extension) {
            Self::Page
        } else if extension.is_empty() || TEXTS.contains(&extension) || extension == "yml" {
            if is_small || is_script(extension) {
                Self::Text
            } else {
                Self::Other
            }
        } else {
            Self::Other
        }
    }
}

fn is_script(extension: &str) -> bool {
    matches!(
        extension,
        "" | "bash"
            | "fish"
            | "js"
            | "mjs"
            | "pl"
            | "ps1"
            | "psm1"
            | "py"
            | "rb"
            | "sh"
            | "vbs"
            | "wsf"
    )
}

pub(crate) struct TemporaryFiles {
    parent: PathBuf,
    folder: Option<PathBuf>,
    kept: VecDeque<(PathBuf, u64)>,
    last: u64,
}

impl TemporaryFiles {
    pub fn within(parent: PathBuf) -> Self {
        Self {
            parent,
            folder: None,
            kept: VecDeque::new(),
            last: 0,
        }
    }

    pub fn room_for(&mut self, size: u64) -> io::Result<PathBuf> {
        let mut total = size + self.kept.iter().map(|(_, size)| size).sum::<u64>();
        while total > MOST_BYTES
            && let Some((oldest, size)) = self.kept.pop_front()
        {
            fs::remove_dir_all(oldest).ok();
            total -= size;
        }
        let folder = self.folder()?.to_owned();
        self.last += 1;
        let room = folder.join(self.last.to_string());
        fs::create_dir(&room)?;
        self.kept.push_back((room.clone(), size));
        Ok(room)
    }

    fn folder(&mut self) -> io::Result<&Path> {
        if self.folder.is_none() {
            let folder = self.parent.join(format!("purrdr-{}", Uuid::new_v4()));
            create_private(&folder)?;
            self.folder = Some(folder);
        }
        Ok(self.folder.as_deref().unwrap_or(&self.parent))
    }

    pub fn clear(&mut self) {
        self.kept.clear();
        if let Some(folder) = self.folder.take() {
            fs::remove_dir_all(folder).ok();
        }
    }
}

impl Drop for TemporaryFiles {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(unix)]
fn create_private(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(folder)
}

#[cfg(not(unix))]
fn create_private(folder: &Path) -> io::Result<()> {
    fs::create_dir(folder)
}

pub(crate) fn shown_as_source(path: PathBuf) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let source = path.with_file_name(format!("{name}.txt"));
    match fs::rename(&path, &source) {
        Ok(()) => source,
        Err(_) => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_files_make_room_for_new_ones_and_all_go_in_the_end() {
        let parent = tempfile::tempdir().expect("暫存資料夾");
        let mut files = TemporaryFiles::within(parent.path().into());
        let first = files.room_for(300 << 20).expect("位置");
        let second = files.room_for(150 << 20).expect("位置");
        assert!(first.exists() && second.exists());
        let third = files.room_for(100 << 20).expect("位置");
        assert_eq!(
            [first, second, third].map(|room| room.exists()),
            [false, true, true]
        );
        drop(files);
        assert_eq!(fs::read_dir(parent.path()).expect("資料夾").count(), 0);
    }

    #[test]
    fn what_a_file_opens_with_follows_its_name() {
        for (name, size, kind) in [
            ("setup.EXE", 1, FileKind::Program),
            ("Notes.app", 1, FileKind::Program),
            ("index.html", 1, FileKind::Page),
            ("logo.svg", 1, FileKind::Page),
            ("README.md", 1, FileKind::Text),
            (".env", 1, FileKind::Text),
            ("Makefile", 1, FileKind::Text),
            ("deploy.sh", 2 << 20, FileKind::Text),
            ("export.csv", 2 << 20, FileKind::Other),
            ("photo.png", 1, FileKind::Other),
        ] {
            assert_eq!(FileKind::of(name, Some(size)), kind, "{name}");
        }
    }
}
