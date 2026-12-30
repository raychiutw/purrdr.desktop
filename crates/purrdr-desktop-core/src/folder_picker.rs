use purrdr_relay_client::{Connection, Error, Folder, FolderListing};

use crate::cause::Cause;
use crate::{Blocked, Step};

#[derive(Clone, PartialEq, Eq)]
pub struct FolderPicker {
    pub trail: Vec<FolderChoice>,
    pub above: Option<String>,
    pub folders: Vec<FolderChoice>,
    pub selected: Option<String>,
    pub is_loading: bool,
    pub is_shortened: bool,
    pub trouble: Option<FolderTrouble>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct FolderChoice {
    pub path: String,
    pub name: FolderName,
}

#[derive(Clone, PartialEq, Eq)]
pub enum FolderName {
    Home,
    Named(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderTrouble {
    Gone,
    NotAllowed,
    Unreadable,
    HostTooOld,
    Offline,
    Unknown,
}

impl FolderPicker {
    pub fn can_use(&self) -> bool {
        !self.is_loading && self.trouble.is_none() && !self.trail.is_empty()
    }
}

impl FolderChoice {
    pub(crate) fn of(path: &str, home: Option<&str>) -> Self {
        let last = trail(path, home).pop();
        last.unwrap_or_else(|| Self {
            path: path.to_owned(),
            name: FolderName::Named(path.to_owned()),
        })
    }
}

impl From<Error> for FolderTrouble {
    fn from(error: Error) -> Self {
        match error {
            Error::FolderNotFound | Error::InvalidFolder => Self::Gone,
            Error::FolderNotAllowed => Self::NotAllowed,
            Error::FolderUnreadable => Self::Unreadable,
            error => match Cause::from(error) {
                Cause::HostTooOld => Self::HostTooOld,
                Cause::Line(_) => Self::Offline,
                _ => Self::Unknown,
            },
        }
    }
}

impl From<Blocked> for FolderTrouble {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::HostTooOld => Self::HostTooOld,
            Blocked::Offline | Blocked::ChatClosed => Self::Offline,
            Blocked::ReadOnly | Blocked::Herdr | Blocked::NotOffered | Blocked::Source(_) => {
                Self::Unknown
            }
        }
    }
}

pub(crate) struct ToList {
    ticket: u64,
    folder: Option<String>,
}

pub(crate) struct Listed {
    ticket: u64,
    listing: Result<FolderListing, Error>,
}

impl ToList {
    pub async fn run(self, connection: &Connection) -> Listed {
        Listed {
            ticket: self.ticket,
            listing: connection.folders(self.folder.as_deref()).await,
        }
    }
}

enum Look {
    Wanted,
    UnderWay(u64),
    Done(Vec<Folder>, bool),
    Failed(Error),
}

pub(crate) struct Picking {
    home: Option<String>,
    folder: Option<String>,
    above: Option<String>,
    selected: Option<String>,
    look: Look,
}

impl Picking {
    pub fn new(folder: Option<String>, home: Option<String>) -> Self {
        let mut picking = Self {
            folder: None,
            home: home.clone(),
            above: None,
            selected: None,
            look: Look::Wanted,
        };
        if let Some(folder) = folder.or(home) {
            picking.open(folder);
        }
        picking
    }

    pub fn open(&mut self, folder: String) {
        let trail = trail(&folder, self.home.as_deref());
        self.above = trail.into_iter().rev().nth(1).map(|above| above.path);
        self.folder = Some(folder);
        self.selected = None;
        self.look = Look::Wanted;
    }

    pub fn select(&mut self, folder: String) {
        if self.folders().iter().any(|kept| kept.path == folder) {
            self.selected = Some(folder);
        }
    }

    pub fn step(&mut self, step: Step) {
        let folders = self.folders();
        let selected = self.selected.as_ref();
        let at = folders.iter().position(|kept| Some(&kept.path) == selected);
        let last = folders.len().saturating_sub(1);
        let next = match (at, step) {
            (None, Step::Next) => 0,
            (None, Step::Previous) => last,
            (Some(at), Step::Next) => (at + 1).min(last),
            (Some(at), Step::Previous) => at.saturating_sub(1),
        };
        let next = folders.get(next).map(|folder| folder.path.clone());
        self.selected = next;
    }

    pub fn look_again(&mut self) {
        if matches!(self.look, Look::Failed(_)) {
            self.look = Look::Wanted;
        }
    }

    pub fn wants_a_look(&mut self, ticket: u64) -> Option<ToList> {
        if !matches!(self.look, Look::Wanted) {
            return None;
        }
        self.look = Look::UnderWay(ticket);
        let folder = self.folder.clone();
        Some(ToList { ticket, folder })
    }

    pub fn listed(&mut self, listed: Listed) {
        if !matches!(self.look, Look::UnderWay(ticket) if ticket == listed.ticket) {
            return;
        }
        self.look = match listed.listing {
            Ok(listing) => {
                if self.folder.is_none() {
                    self.home = Some(listing.path.clone());
                }
                self.folder = Some(listing.path);
                self.above = listing.parent;
                Look::Done(listing.folders, listing.truncated)
            }
            Err(error) => Look::Failed(error),
        };
    }

    pub fn chosen(&self) -> Option<String> {
        if !self.shown().can_use() {
            return None;
        }
        self.selected.clone().or_else(|| self.folder.clone())
    }

    pub fn shown_when(&self, blocked: Option<Blocked>) -> FolderPicker {
        let shown = self.shown();
        match blocked {
            Some(blocked) if shown.is_loading => FolderPicker {
                is_loading: false,
                trouble: Some(blocked.into()),
                ..shown
            },
            _ => shown,
        }
    }

    fn shown(&self) -> FolderPicker {
        let folders = self.folders().iter().map(|folder| FolderChoice {
            path: folder.path.clone(),
            name: FolderName::Named(folder.name.clone()),
        });
        let folder = self.folder.as_deref();
        FolderPicker {
            trail: folder
                .map(|folder| trail(folder, self.home.as_deref()))
                .unwrap_or_default(),
            above: self.above.clone(),
            folders: folders.collect(),
            selected: self.selected.clone(),
            is_loading: matches!(self.look, Look::Wanted | Look::UnderWay(_)),
            is_shortened: matches!(self.look, Look::Done(_, true)),
            trouble: match self.look {
                Look::Failed(error) => Some(error.into()),
                _ => None,
            },
        }
    }

    fn folders(&self) -> &[Folder] {
        match &self.look {
            Look::Done(folders, _) => folders,
            _ => &[],
        }
    }
}

pub(crate) fn separators(path: &str) -> &'static [char] {
    let has_drive = path
        .strip_prefix(|first: char| first.is_ascii_alphabetic())
        .is_some_and(|rest| rest.starts_with(':'));
    if has_drive || path.starts_with(r"\\") {
        &['\\', '/']
    } else {
        &['/']
    }
}

fn trail(path: &str, home: Option<&str>) -> Vec<FolderChoice> {
    let separators = separators(path);
    let whole = path.trim_end_matches(separators);
    let home = home.map(|home| home.trim_end_matches(separators));
    let below_home = home.filter(|home| {
        let below = whole.strip_prefix(home);
        !home.is_empty()
            && below.is_some_and(|below| below.is_empty() || below.starts_with(separators))
    });
    let (first, from) = match below_home {
        Some(home) => (FolderName::Home, home.len()),
        None => {
            let top = top_of(path, separators);
            let name = path[..top].trim_end_matches(separators);
            let name = if name.is_empty() { &path[..top] } else { name };
            (FolderName::Named(name.to_owned()), top)
        }
    };
    let mut trail = vec![FolderChoice {
        path: path[..from].to_owned(),
        name: first,
    }];
    let mut at = from;
    for part in path[from..].split_inclusive(separators) {
        at += part.len();
        let name = part.trim_end_matches(separators);
        if !name.is_empty() {
            trail.push(FolderChoice {
                path: path[..at].trim_end_matches(separators).to_owned(),
                name: FolderName::Named(name.to_owned()),
            });
        }
    }
    trail
}

fn top_of(path: &str, separators: &[char]) -> usize {
    let skipped = if path.starts_with(r"\\") { 4 } else { 1 };
    let mut ends = path.match_indices(separators);
    ends.nth(skipped - 1).map_or(path.len(), |(at, _)| at + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(path: &str, home: Option<&str>) -> Vec<(String, String)> {
        let trail = trail(path, home).into_iter();
        let told = trail.map(|folder| match folder.name {
            FolderName::Home => ("~".to_owned(), folder.path),
            FolderName::Named(name) => (name, folder.path),
        });
        told.collect()
    }

    type Told = &'static [(&'static str, &'static str)];

    #[test]
    fn a_folder_is_told_from_the_top_or_from_home() {
        let cases: [(&str, Option<&str>, Told); 7] = [
            ("/", None, &[("/", "/")]),
            (
                "/srv/tools/",
                None,
                &[("/", "/"), ("srv", "/srv"), ("tools", "/srv/tools")],
            ),
            (
                "/home/ada/code",
                Some("/home/ada"),
                &[("~", "/home/ada"), ("code", "/home/ada/code")],
            ),
            (
                "/home/adam",
                Some("/home/ada"),
                &[("/", "/"), ("home", "/home"), ("adam", "/home/adam")],
            ),
            (r"C:\", None, &[("C:", r"C:\")]),
            (
                r"C:\Users\ada\code",
                Some(r"C:\Users\ada"),
                &[("~", r"C:\Users\ada"), ("code", r"C:\Users\ada\code")],
            ),
            (
                r"\\nas\share\a",
                None,
                &[(r"\\nas\share", r"\\nas\share\"), ("a", r"\\nas\share\a")],
            ),
        ];
        for (path, home, expected) in cases {
            let told = told(path, home);
            let told: Vec<_> = told.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            assert_eq!(told, expected, "{path}");
        }
    }
}
