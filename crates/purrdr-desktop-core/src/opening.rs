use std::collections::VecDeque;
use std::fs;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::file_kind::{Holds, START, extension};
use crate::{FileKind, HostId};

const MOST_BYTES: u64 = 500 << 20;

const ALSO_EDITED: [&str; 22] = [
    "bash", "cjs", "csh", "fish", "hs", "jl", "js", "ksh", "mjs", "php", "pl", "ps1", "psm1", "py",
    "r", "rb", "sh", "vbs", "wsf", "xsl", "xslt", "zsh",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpensAs {
    Program,
    Unknown,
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

impl From<FileKind> for OpensAs {
    fn from(kind: FileKind) -> Self {
        match kind {
            FileKind::Program => Self::Program,
            FileKind::Other => Self::Unknown,
            FileKind::WebPage => Self::Page,
            _ => Self::Other,
        }
    }
}

impl OpensAs {
    pub fn in_files(name: &str) -> Self {
        let extension = extension(name);
        let kind = FileKind::of(name);
        let is_text = extension.is_empty()
            || ALSO_EDITED.contains(&extension.as_str())
            || matches!(kind, FileKind::Text | FileKind::Table);
        if is_text { Self::Text } else { kind.into() }
    }

    pub fn looked_at_in_files(name: &str) -> Self {
        match (Self::in_files(name), FileKind::of(name).is_only_saved()) {
            (Self::Text, false) => Self::Other,
            (opens, _) => opens,
        }
    }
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

pub(crate) fn holds(place: &Path) -> Holds {
    let mut start = Vec::new();
    let opened = fs::File::open(place);
    let read = opened.and_then(|file| file.take(START as u64).read_to_end(&mut start));
    match read {
        Ok(_) => Holds::of(&start),
        Err(_) => Holds::Program,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_cannot_be_read_may_be_a_program() {
        let folder = tempfile::tempdir().expect("暫存資料夾");
        let missing = folder.path().join("missing.png");
        assert_eq!(holds(&missing), Holds::Program);
    }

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
        for (name, kind) in [
            ("setup.EXE", OpensAs::Program),
            ("Notes.app", OpensAs::Program),
            ("index.html", OpensAs::Page),
            ("logo.svg", OpensAs::Page),
            ("README.md", OpensAs::Text),
            (".env", OpensAs::Text),
            ("Makefile", OpensAs::Text),
            ("deploy.sh", OpensAs::Text),
            ("deploy.zsh", OpensAs::Text),
            ("notes.", OpensAs::Text),
            ("setup.exe.", OpensAs::Program),
            ("export.csv", OpensAs::Text),
            ("profile.mobileconfig", OpensAs::Program),
            ("saved.webarchive", OpensAs::Page),
            ("photo.png", OpensAs::Other),
            ("logs.zip", OpensAs::Other),
            ("help.chm", OpensAs::Unknown),
        ] {
            assert_eq!(OpensAs::in_files(name), kind, "{name}");
        }
        let long = format!("{}.mobileconfig", "a".repeat(200));
        assert_eq!(OpensAs::in_files(&long), OpensAs::Program);
    }
}
