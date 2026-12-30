use purrdr_relay_client::{Connection, Error, FolderListing};

use crate::cause::Cause;
use crate::{Blocked, Step};

const EVERY_ROOT: &str = "";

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
        let is_somewhere = !self.trail.is_empty() || self.selected.is_some();
        !self.is_loading && self.trouble.is_none() && is_somewhere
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
    asks_what_is_allowed: bool,
}

pub(crate) struct Listed {
    ticket: u64,
    allowed: Result<Option<Vec<String>>, Error>,
    home: Option<String>,
    listing: Result<FolderListing, Error>,
}

impl ToList {
    pub async fn run(self, connection: &Connection) -> Listed {
        let allowed = match self.asks_what_is_allowed {
            true => match connection.allowed_roots().await {
                Ok(allowed) => {
                    let roots = allowed.roots.into_iter();
                    Some(roots.map(|root| root.path).collect::<Vec<_>>())
                }
                Err(error) => {
                    return Listed {
                        ticket: self.ticket,
                        allowed: Err(error),
                        home: None,
                        listing: Err(error),
                    };
                }
            },
            false => None,
        };
        let mut listing = connection.folders(self.folder.as_deref()).await;
        let home = listing.as_ref().ok().map(|listing| listing.path.clone());
        let home = home.filter(|_| self.folder.is_none());
        if let Some(roots) = &allowed
            && !listing.as_ref().is_ok_and(|it| is_in(&it.path, roots))
        {
            listing = match roots.first() {
                Some(root) => connection.folders(Some(root)).await,
                None => Err(Error::FolderNotAllowed),
            };
        }
        Listed {
            ticket: self.ticket,
            allowed: Ok(allowed),
            home,
            listing,
        }
    }
}

enum Look {
    Wanted,
    UnderWay(u64),
    Done(Vec<FolderChoice>, bool),
    Failed(Error),
}

pub(crate) struct Picking {
    home: Option<String>,
    folder: Option<String>,
    above: Option<String>,
    selected: Option<String>,
    look: Look,
    limits: Limits,
}

enum Limits {
    None,
    Wanted,
    Known(Vec<String>),
}

impl Picking {
    pub fn new(folder: Option<String>, home: Option<String>) -> Self {
        let mut picking = Self {
            folder: None,
            home: home.clone(),
            above: None,
            selected: None,
            look: Look::Wanted,
            limits: Limits::None,
        };
        if let Some(folder) = folder.or(home) {
            picking.open(folder);
        }
        picking
    }

    pub fn where_allowed() -> Self {
        Self {
            limits: Limits::Wanted,
            ..Self::new(None, None)
        }
    }

    pub fn open(&mut self, folder: String) {
        self.selected = None;
        if folder == EVERY_ROOT {
            self.folder = None;
            self.above = None;
            self.look = Look::Done(self.roots(), false);
            return;
        }
        if !self.allows(&folder) {
            return;
        }
        let trail = trail(&folder, self.home.as_deref());
        let above = trail.into_iter().rev().nth(1).map(|above| above.path);
        self.above = self.above_within(&folder, above);
        self.folder = Some(folder);
        self.look = Look::Wanted;
    }

    pub fn read_again(&mut self) {
        self.look = Look::Wanted;
    }

    pub fn look_for(&mut self, folder: String) {
        self.read_again();
        self.selected = Some(folder);
    }

    pub fn folder(&self) -> Option<&str> {
        self.folder.as_deref()
    }

    fn allows(&self, folder: &str) -> bool {
        match &self.limits {
            Limits::Known(roots) => is_in(folder, roots),
            Limits::None | Limits::Wanted => true,
        }
    }

    fn above_within(&self, folder: &str, above: Option<String>) -> Option<String> {
        let Limits::Known(roots) = &self.limits else {
            return above;
        };
        let has_others = roots.len() > 1 && is_in(folder, roots);
        let above = above.filter(|above| is_in(above, roots));
        above.or_else(|| has_others.then(|| EVERY_ROOT.to_owned()))
    }

    fn roots(&self) -> Vec<FolderChoice> {
        let Limits::Known(roots) = &self.limits else {
            return Vec::new();
        };
        let roots = roots.iter().map(|root| FolderChoice {
            path: root.clone(),
            name: FolderName::Named(root.clone()),
        });
        roots.collect()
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
        Some(ToList {
            ticket,
            folder,
            asks_what_is_allowed: matches!(self.limits, Limits::Wanted),
        })
    }

    pub fn listed(&mut self, listed: Listed) {
        if !matches!(self.look, Look::UnderWay(ticket) if ticket == listed.ticket) {
            return;
        }
        if listed.home.is_some() {
            self.home = listed.home;
        }
        if let Ok(Some(roots)) = listed.allowed {
            self.limits = Limits::Known(roots);
        }
        self.look = match listed.listing {
            Ok(listing) => {
                self.above = self.above_within(&listing.path, listing.parent);
                self.folder = Some(listing.path);
                let folders = listing.folders.into_iter().map(|folder| FolderChoice {
                    path: folder.path,
                    name: FolderName::Named(folder.name),
                });
                Look::Done(folders.collect(), listing.truncated)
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
        let folder = self.folder.as_deref();
        FolderPicker {
            trail: folder
                .map(|folder| trail(folder, self.home.as_deref()))
                .unwrap_or_default()
                .into_iter()
                .filter(|step| self.allows(&step.path))
                .collect(),
            above: self.above.clone(),
            folders: self.folders().to_vec(),
            selected: self.selected.clone(),
            is_loading: matches!(self.look, Look::Wanted | Look::UnderWay(_)),
            is_shortened: matches!(self.look, Look::Done(_, true)),
            trouble: match self.look {
                Look::Failed(error) => Some(error.into()),
                _ => None,
            },
        }
    }

    fn folders(&self) -> &[FolderChoice] {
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

fn is_in(folder: &str, roots: &[String]) -> bool {
    roots.iter().any(|root| {
        let separators = separators(root);
        let below = folder.strip_prefix(root.trim_end_matches(separators));
        below.is_some_and(|below| below.is_empty() || below.starts_with(separators))
    })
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
